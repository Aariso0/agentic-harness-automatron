use automatron_ui::client::{ClientEvent, ClientHandle};
use automatron_ui::protocol::{HarnessEvent, UiCommand};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

fn socket_path(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "aui-{name}-{}-{:?}.sock",
        std::process::id(),
        thread::current().id()
    ));
    let _ = std::fs::remove_file(&path);
    path
}

fn collect(client: ClientHandle, send_after_connect: Option<UiCommand>) -> Vec<ClientEvent> {
    let mut events = Vec::new();
    let mut sent = false;
    while let Some(event) = client.next_event() {
        if event == ClientEvent::Connected && !sent {
            if let Some(command) = &send_after_connect {
                client.send(command.clone()).expect("send");
            }
            sent = true;
        }
        let disconnected = event == ClientEvent::Disconnected;
        events.push(event);
        if disconnected {
            break;
        }
    }
    events
}

#[test]
fn test_ac4_client_round_trip_and_disconnect() {
    let path = socket_path("round-trip");
    let listener = UnixListener::bind(&path).expect("bind");
    let received = Arc::new(Mutex::new(Vec::<String>::new()));
    let server_received = Arc::clone(&received);

    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut reader = BufReader::new(stream.try_clone().expect("clone"));
        let mut line = String::new();
        reader.read_line(&mut line).expect("read prompt");
        server_received.lock().expect("lock").push(line);
        let payload = concat!(
            "{\"type\":\"state_change\",\"state\":\"Executing\"}\n",
            "{\"type\":\"tool_event\",\"event_kind\":\"started\",\"tool_name\":\"read_audit_log\",\"args\":{},\"risk_level\":\"low\"}\n",
            "{\"type\":\"response_chunk\",\"chunk\":\"hello \"}\n",
            "{\"type\":\"response_chunk\",\"chunk\":\"world\"}\n",
            "{\"type\":\"response_complete\"}\n"
        );
        stream.write_all(payload.as_bytes()).expect("write");
        stream.flush().expect("flush");
    });

    let (done_tx, done_rx) = mpsc::channel();
    let client_path = path.clone();
    thread::spawn(move || {
        let client = ClientHandle::start(client_path, None);
        let events = collect(
            client,
            Some(UiCommand::PromptSubmit {
                text: "read the audit log".to_string(),
            }),
        );
        done_tx.send(events).expect("send events");
    });

    let events = done_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("client events timed out");
    server.join().expect("server");
    let _ = std::fs::remove_file(&path);

    assert_eq!(events.first(), Some(&ClientEvent::Connected));
    assert_eq!(events.last(), Some(&ClientEvent::Disconnected));
    assert!(
        events.contains(&ClientEvent::Daemon(Box::new(HarnessEvent::StateChange {
            state: "Executing".to_string(),
            reason: None,
        })))
    );
    let chunks: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            ClientEvent::Daemon(event) => match event.as_ref() {
                HarnessEvent::ResponseChunk { chunk } => Some(chunk.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(chunks, vec!["hello ", "world"]);
    assert!(events.contains(&ClientEvent::Daemon(Box::new(
        HarnessEvent::ResponseComplete
    ))));

    let lines = received.lock().expect("lock");
    assert_eq!(lines.len(), 1);
    let sent: serde_json::Value = serde_json::from_str(lines[0].trim()).expect("json");
    assert_eq!(sent["type"], "prompt_submit");
    assert_eq!(sent["text"], "read the audit log");
}

#[test]
fn test_ac4_malformed_line_is_skipped() {
    let path = socket_path("malformed");
    let listener = UnixListener::bind(&path).expect("bind");
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        stream
            .write_all(b"this is not json\n{\"type\":\"state_change\",\"state\":\"Idle\"}\n")
            .expect("write");
        stream.flush().expect("flush");
    });

    let (done_tx, done_rx) = mpsc::channel();
    let client_path = path.clone();
    thread::spawn(move || {
        let client = ClientHandle::start(client_path, None);
        let events: Vec<ClientEvent> = std::iter::from_fn(|| client.next_event())
            .take_while(|event| event != &ClientEvent::Disconnected)
            .collect();
        done_tx.send(events).expect("send events");
    });

    let events = done_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("client events timed out");
    server.join().expect("server");
    let _ = std::fs::remove_file(&path);

    assert_eq!(
        events,
        vec![
            ClientEvent::Connected,
            ClientEvent::Daemon(Box::new(HarnessEvent::StateChange {
                state: "Idle".to_string(),
                reason: None,
            })),
        ]
    );
}
