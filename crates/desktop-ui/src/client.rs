use crate::daemon;
use crate::endpoint::SpawnSpec;
use crate::protocol::{self, HarnessEvent, UiCommand};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const READ_TIMEOUT: Duration = Duration::from_millis(50);
const MIN_BACKOFF: Duration = Duration::from_millis(250);
const MAX_BACKOFF: Duration = Duration::from_secs(5);
const MAX_BUFFER: usize = 1 << 20;

#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum ClientEvent {
    Connected,
    Disconnected,
    Daemon(HarnessEvent),
    SpawnFailed(String),
}

pub struct ClientHandle {
    commands: Sender<UiCommand>,
    events: Arc<Mutex<Receiver<ClientEvent>>>,
    stop: Arc<AtomicBool>,
}

pub fn start(socket: PathBuf, spawn: Option<SpawnSpec>) -> ClientHandle {
    ClientHandle::start(socket, spawn)
}

impl ClientHandle {
    pub fn start(socket: PathBuf, spawn: Option<SpawnSpec>) -> Self {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        thread::spawn(move || {
            run(socket, spawn, thread_stop, event_tx, command_rx);
        });
        Self {
            commands: command_tx,
            events: Arc::new(Mutex::new(event_rx)),
            stop,
        }
    }

    pub fn event_receiver(&self) -> Arc<Mutex<Receiver<ClientEvent>>> {
        Arc::clone(&self.events)
    }

    pub fn send(&self, command: UiCommand) -> std::io::Result<()> {
        self.commands
            .send(command)
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "client stopped"))
    }

    pub fn next_event(&self) -> Option<ClientEvent> {
        self.events.lock().ok()?.recv().ok()
    }
}

impl Drop for ClientHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

fn run(
    socket: PathBuf,
    spawn: Option<SpawnSpec>,
    stop: Arc<AtomicBool>,
    events: Sender<ClientEvent>,
    commands: Receiver<UiCommand>,
) {
    let mut spawn_attempted = false;
    let mut backoff = MIN_BACKOFF;

    loop {
        if stop.load(Ordering::Acquire) {
            return;
        }
        if !spawn_attempted {
            spawn_attempted = true;
            if let Some(spec) = &spawn {
                if let Err(error) = daemon::spawn(spec) {
                    if events
                        .send(ClientEvent::SpawnFailed(error.to_string()))
                        .is_err()
                    {
                        return;
                    }
                }
            }
        }

        if let Ok(stream) = UnixStream::connect(&socket) {
            backoff = MIN_BACKOFF;
            if events.send(ClientEvent::Connected).is_err() {
                return;
            }
            serve(&stream, &stop, &events, &commands);
            if events.send(ClientEvent::Disconnected).is_err() {
                return;
            }
        }

        if !sleep_unless_stopped(backoff, &stop) {
            return;
        }
        backoff = (backoff * 2).min(MAX_BACKOFF);
    }
}

fn serve(
    mut stream: &UnixStream,
    stop: &AtomicBool,
    events: &Sender<ClientEvent>,
    commands: &Receiver<UiCommand>,
) {
    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 8192];

    loop {
        if stop.load(Ordering::Acquire) {
            return;
        }

        while let Ok(command) = commands.try_recv() {
            if stream.write_all(command.to_line().as_bytes()).is_err() {
                return;
            }
            if stream.flush().is_err() {
                return;
            }
        }

        match stream.read(&mut chunk) {
            Ok(0) => return,
            Ok(read) => {
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.len() > MAX_BUFFER {
                    buffer.clear();
                    continue;
                }
                while let Some(position) = buffer.iter().position(|byte| *byte == b'\n') {
                    let line: Vec<u8> = buffer.drain(..=position).collect();
                    let text = String::from_utf8_lossy(&line[..line.len() - 1]);
                    if let Some(event) = protocol::decode(&text) {
                        if events.send(ClientEvent::Daemon(event)).is_err() {
                            return;
                        }
                    } else if !text.trim().is_empty() {
                        eprintln!("[automatron-ui] skipped an unreadable daemon line");
                    }
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return,
        }
    }
}

fn sleep_unless_stopped(duration: Duration, stop: &AtomicBool) -> bool {
    let mut remaining = duration;
    while !remaining.is_zero() {
        if stop.load(Ordering::Acquire) {
            return false;
        }
        let step = remaining.min(Duration::from_millis(25));
        thread::sleep(step);
        remaining = remaining.saturating_sub(step);
    }
    !stop.load(Ordering::Acquire)
}
