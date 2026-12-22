//! Bounded action queue with per-event stop-token checks and 250 ms deadlines.
//!
//! Guarantees:
//! - Every dequeue re-checks the [`CancellationToken`] before dispatching.
//! - Every event runs under a bounded deadline (default 250 ms); a timeout
//!   cancels the rest of the queued batch and returns [`InputError::Timeout`].
//! - Calling [`InputQueue::stop`] drains the queue immediately, sends
//!   [`InputError::Cancelled`] to all waiting callers, and releases all held
//!   keys, modifiers, and mouse buttons via [`EventDispatcher::release_all`].

use crate::{InputActionResult, InputError, InputRequest};
use std::collections::VecDeque;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{oneshot, Mutex, Notify};
use tokio_util::sync::CancellationToken;

/// Default bounded capacity for the action queue.
pub const DEFAULT_QUEUE_CAPACITY: usize = 64;

/// Default per-event execution deadline (`modules/virtual-input.md`).
pub const DEFAULT_EVENT_DEADLINE: Duration = Duration::from_millis(250);

/// Sink that executes a single validated [`InputRequest`] and can release all
/// held input state on emergency stop.
pub trait EventDispatcher: Send + Sync + 'static {
    /// Executes one request against its target seat.
    fn dispatch(
        &self,
        req: InputRequest,
    ) -> impl Future<Output = Result<InputActionResult, InputError>> + Send;

    /// Releases every currently pressed key, modifier, and mouse button.
    fn release_all(&self) -> impl Future<Output = ()> + Send;
}

struct QueuedItem {
    request: InputRequest,
    reply: oneshot::Sender<Result<InputActionResult, InputError>>,
}

/// Bounded FIFO queue with a single background worker enforcing stop-before-
/// dequeue and per-event deadlines.
pub struct InputQueue {
    items: Arc<Mutex<VecDeque<QueuedItem>>>,
    notify: Arc<Notify>,
    capacity: usize,
    stopped: Arc<AtomicBool>,
    token: Arc<Mutex<CancellationToken>>,
    dispatcher: Arc<dyn DynDispatcher>,
}

/// Object-safe bridge for [`EventDispatcher`].
trait DynDispatcher: Send + Sync + 'static {
    fn dispatch_boxed<'a>(
        &'a self,
        req: InputRequest,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<InputActionResult, InputError>> + Send + 'a>>;

    fn release_all_boxed<'a>(&'a self) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + 'a>>;
}

impl<T: EventDispatcher> DynDispatcher for T {
    fn dispatch_boxed<'a>(
        &'a self,
        req: InputRequest,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<InputActionResult, InputError>> + Send + 'a>>
    {
        Box::pin(self.dispatch(req))
    }

    fn release_all_boxed<'a>(&'a self) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(self.release_all())
    }
}

impl InputQueue {
    /// Creates a new queue and spawns its single worker task.
    pub fn new<D: EventDispatcher>(
        dispatcher: Arc<D>,
        capacity: usize,
        deadline: Duration,
    ) -> Self {
        let items = Arc::new(Mutex::new(VecDeque::with_capacity(capacity.max(1))));
        let notify = Arc::new(Notify::new());
        let stopped = Arc::new(AtomicBool::new(false));
        let token = Arc::new(Mutex::new(CancellationToken::new()));
        let dyn_dispatcher: Arc<dyn DynDispatcher> = dispatcher;

        let worker_items = Arc::clone(&items);
        let worker_notify = Arc::clone(&notify);
        let worker_stopped = Arc::clone(&stopped);
        let worker_token = Arc::clone(&token);
        let worker_dispatcher = Arc::clone(&dyn_dispatcher);

        tokio::spawn(async move {
            loop {
                let active_token = worker_token.lock().await.clone();
                if active_token.is_cancelled() || worker_stopped.load(Ordering::Acquire) {
                    drain_with_error(
                        &worker_items,
                        InputError::Cancelled("emergency stop active".to_string()),
                    )
                    .await;
                    worker_dispatcher.release_all_boxed().await;
                    // Wait until reset_stop notifies us.
                    worker_notify.notified().await;
                    continue;
                }

                let next = {
                    let mut guard = worker_items.lock().await;
                    guard.pop_front()
                };

                let Some(item) = next else {
                    // Wait for a new item or a stop signal.
                    tokio::select! {
                        _ = worker_notify.notified() => {}
                        _ = active_token.cancelled() => {}
                    }
                    continue;
                };

                // Re-check stop token immediately before dispatching this event.
                if active_token.is_cancelled() || worker_stopped.load(Ordering::Acquire) {
                    let _ = item.reply.send(Err(InputError::Cancelled(
                        "cancelled before dispatch".to_string(),
                    )));
                    drain_with_error(
                        &worker_items,
                        InputError::Cancelled("emergency stop active".to_string()),
                    )
                    .await;
                    worker_dispatcher.release_all_boxed().await;
                    continue;
                }

                let outcome = tokio::select! {
                    _ = active_token.cancelled() => {
                        Err(InputError::Cancelled("cancelled during dispatch".to_string()))
                    }
                    res = tokio::time::timeout(deadline, worker_dispatcher.dispatch_boxed(item.request)) => {
                        match res {
                            Ok(inner) => inner,
                            Err(_) => {
                                let ms = deadline.as_millis() as u64;
                                Err(InputError::Timeout(ms))
                            }
                        }
                    }
                };

                let timed_out = matches!(outcome, Err(InputError::Timeout(_)));
                let cancelled = matches!(outcome, Err(InputError::Cancelled(_)));
                let _ = item.reply.send(outcome);

                if timed_out {
                    tracing::warn!("input event timed out; cancelling remaining queued batch");
                    drain_with_error(
                        &worker_items,
                        InputError::Cancelled("batch cancelled after event timeout".to_string()),
                    )
                    .await;
                    worker_dispatcher.release_all_boxed().await;
                } else if cancelled {
                    drain_with_error(
                        &worker_items,
                        InputError::Cancelled("emergency stop active".to_string()),
                    )
                    .await;
                    worker_dispatcher.release_all_boxed().await;
                }
            }
        });

        Self {
            items,
            notify,
            capacity: capacity.max(1),
            stopped,
            token,
            dispatcher: dyn_dispatcher,
        }
    }

    /// Enqueues a single request and awaits its result.
    pub async fn enqueue(&self, request: InputRequest) -> Result<InputActionResult, InputError> {
        if self.stopped.load(Ordering::Acquire) {
            return Err(InputError::Cancelled(
                "queue is stopped; call reset_stop() to resume".to_string(),
            ));
        }

        let (reply_tx, reply_rx) = oneshot::channel();
        {
            let mut guard = self.items.lock().await;
            if self.stopped.load(Ordering::Acquire) {
                return Err(InputError::Cancelled(
                    "queue is stopped; call reset_stop() to resume".to_string(),
                ));
            }
            if guard.len() >= self.capacity {
                return Err(InputError::InvalidRequest(format!(
                    "input queue full (capacity {})",
                    self.capacity
                )));
            }
            guard.push_back(QueuedItem {
                request,
                reply: reply_tx,
            });
        }
        self.notify.notify_one();

        reply_rx
            .await
            .map_err(|_| InputError::Cancelled("input worker dropped reply".to_string()))?
    }

    /// Emergency stop: cancels the active token, drains all queued requests
    /// with [`InputError::Cancelled`], and releases all pressed keys/buttons.
    ///
    /// Returns the number of queued requests that were drained.
    pub async fn stop(&self) -> usize {
        self.stopped.store(true, Ordering::Release);
        {
            let guard = self.token.lock().await;
            guard.cancel();
        }
        let drained = drain_with_error(
            &self.items,
            InputError::Cancelled("emergency stop".to_string()),
        )
        .await;
        self.dispatcher.release_all_boxed().await;
        self.notify.notify_waiters();
        drained
    }

    /// Clears the stop state with a fresh [`CancellationToken`].
    pub async fn reset_stop(&self) {
        let mut guard = self.token.lock().await;
        *guard = CancellationToken::new();
        self.stopped.store(false, Ordering::Release);
        drop(guard);
        self.notify.notify_waiters();
    }

    /// Returns whether the queue is currently stopped.
    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    /// Returns the number of pending items currently in the queue.
    pub async fn len(&self) -> usize {
        self.items.lock().await.len()
    }

    /// Returns `true` if the queue has no pending items.
    pub async fn is_empty(&self) -> bool {
        self.len().await == 0
    }
}

async fn drain_with_error(items: &Mutex<VecDeque<QueuedItem>>, err: InputError) -> usize {
    let drained: Vec<QueuedItem> = {
        let mut guard = items.lock().await;
        guard.drain(..).collect()
    };
    let count = drained.len();
    for item in drained {
        let _ = item.reply.send(Err(err.clone()));
    }
    count
}
