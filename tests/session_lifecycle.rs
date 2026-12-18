#![cfg(unix)]

use std::sync::Arc;
use std::time::Duration;

use automatron_mcp::HarnessClient;
use fs_permission_gate::ipc::protocol::{ClientRole, HarnessMessage, UiMessage};
use fs_permission_gate::ipc::{run_ipc_server_with_lifecycle, UiService};
use fs_permission_gate::{
    lifecycle::SessionLifecycle, AllowList, AllowListConfig, AuditLoggerSync,
    AutomatedConsentHandler, FsPermissionGate, PasswordVault, SecretManager,
};
use harness_ipc::{UiRequest, UiResponse};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

fn gate(audit_path: &std::path::Path) -> FsPermissionGate {
    let audit = Arc::new(AuditLoggerSync::new(&audit_path).expect("create audit logger"));
    let consent = Arc::new(AutomatedConsentHandler::new(true, None));
    let vault: Arc<dyn SecretManager> = Arc::new(PasswordVault::new(None));

    FsPermissionGate::new(
        AllowList::from_config(AllowListConfig::default()),
        audit,
        consent,
        vault,
        None,
    )
}

async fn read_message<R: AsyncBufRead + Unpin>(reader: &mut R) -> HarnessMessage {
    let mut line = String::new();
    tokio::time::timeout(Duration::from_secs(2), reader.read_line(&mut line))
        .await
        .expect("IPC response timeout")
        .expect("read IPC response");
    serde_json::from_str(line.trim()).expect("decode IPC response")
}

async fn write_message<W: AsyncWrite + Unpin>(writer: &mut W, message: &UiMessage) {
    let mut line = serde_json::to_string(message).expect("encode IPC message");
    line.push('\n');
    writer
        .write_all(line.as_bytes())
        .await
        .expect("write IPC message");
    writer.flush().await.expect("flush IPC message");
}

#[tokio::test]
async fn ui_can_stop_and_resume_session_without_stopping_daemon() {
    let socket = std::path::PathBuf::from("/tmp").join(format!(
        "automatron-lifecycle-{}.sock",
        uuid::Uuid::new_v4()
    ));
    let audit_path = std::env::temp_dir().join(format!(
        "automatron-lifecycle-audit-{}.log",
        uuid::Uuid::new_v4()
    ));
    let socket_path = socket.clone();
    let daemon_audit_path = audit_path.clone();
    let lifecycle = SessionLifecycle::start_session(vec!["/workspace".to_string()]);
    let daemon_lifecycle = lifecycle.clone();
    let (consent_tx, consent_rx) = tokio::sync::mpsc::channel(8);
    let daemon = tokio::spawn(async move {
        run_ipc_server_with_lifecycle(
            socket_path.to_str().expect("socket path"),
            Arc::new(gate(&daemon_audit_path)),
            consent_rx,
            Arc::new(UiService::disabled()),
            daemon_lifecycle,
        )
        .await
    });

    for _ in 0..200 {
        if socket.exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(socket.exists(), "daemon socket was not created");

    let stream = UnixStream::connect(&socket)
        .await
        .expect("connect desktop UI");
    let (read, mut write) = stream.into_split();
    let mut read = BufReader::new(read);
    assert!(matches!(
        read_message(&mut read).await,
        HarnessMessage::StateChange { state } if state == "Idle"
    ));

    write_message(
        &mut write,
        &UiMessage::ClientHello {
            role: ClientRole::DesktopUi,
        },
    )
    .await;
    write_message(
        &mut write,
        &UiMessage::PromptSubmit {
            id: None,
            text: "read the project overview".to_string(),
        },
    )
    .await;
    assert!(matches!(
        read_message(&mut read).await,
        HarnessMessage::StateChange { state } if state == "Thinking"
    ));

    write_message(&mut write, &UiMessage::Kill { id: None }).await;
    assert!(matches!(
        read_message(&mut read).await,
        HarnessMessage::StateChange { state } if state == "Terminated"
    ));
    assert!(matches!(
        read_message(&mut read).await,
        HarnessMessage::SessionTerminated { reason } if reason == "kill_switch"
    ));
    assert!(
        tokio::time::timeout(Duration::from_millis(450), read_message(&mut read))
            .await
            .is_err(),
        "session stop should cancel in-flight work without sending idle or response chunks"
    );

    let client = HarnessClient::new(socket.to_string_lossy());
    let stopped = client
        .call(UiRequest::GetSessionStatus)
        .await
        .expect("read stopped session status");
    assert!(matches!(
        stopped,
        UiResponse::GetSessionStatus {
            running: false,
            ui_attached: true,
            scope,
        } if scope == vec!["/workspace".to_string()]
    ));
    assert!(
        !daemon.is_finished(),
        "session stop must leave daemon alive"
    );

    write_message(&mut write, &UiMessage::Resume { id: None }).await;
    assert!(matches!(
        read_message(&mut read).await,
        HarnessMessage::StateChange { state } if state == "Idle"
    ));
    let resumed = client
        .call(UiRequest::GetSessionStatus)
        .await
        .expect("read resumed session status");
    assert!(matches!(
        resumed,
        UiResponse::GetSessionStatus {
            running: true,
            ui_attached: true,
            ..
        }
    ));

    drop(write);
    drop(read);
    tokio::time::sleep(Duration::from_millis(20)).await;
    let detached = client
        .call(UiRequest::GetSessionStatus)
        .await
        .expect("read detached session status");
    assert!(matches!(
        detached,
        UiResponse::GetSessionStatus {
            running: true,
            ui_attached: false,
            ..
        }
    ));

    assert!(lifecycle.shutdown_daemon("test_complete"));
    tokio::time::timeout(Duration::from_secs(2), daemon)
        .await
        .expect("daemon shutdown timeout")
        .expect("daemon task")
        .expect("daemon result");
    drop(consent_tx);
    let _ = std::fs::remove_file(socket);
    let _ = std::fs::remove_file(audit_path);
}
