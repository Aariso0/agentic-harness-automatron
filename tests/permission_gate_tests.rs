use permission_gate::{
    AllowList, AllowListConfig, AuditLoggerSync, AutomatedConsentHandler, ChannelConsentBridge,
    ConsentRequest, ConsentResponse, DecisionOutcome, PathOperation, PermissionDecision,
    PermissionGate, ScopeExpansion,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};

fn create_temp_audit_file() -> (PathBuf, PathBuf) {
    let temp_dir = std::env::temp_dir().join(format!("perm_gate_test_{}", uuid::Uuid::new_v4()));
    let _ = fs::create_dir_all(&temp_dir);
    let log_path = temp_dir.join("audit.log");
    (temp_dir, log_path)
}

#[tokio::test]
async fn test_allowed_path_decision() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());
    let consent = Arc::new(AutomatedConsentHandler::new(true, None));

    let config = AllowListConfig {
        read_paths: vec!["/workspace/src/**".into()],
        write_paths: vec!["/workspace/output/**".into()],
        denied_paths: vec!["/workspace/src/secret.rs".into()],
        ..Default::default()
    };

    let gate = PermissionGate::new(
        AllowList::from_config(config),
        audit,
        consent,
        None,
    );

    // Reading allowed file
    let dec = gate
        .check_permission(Some("agent-1"), Path::new("/workspace/src/main.rs"), PathOperation::Read)
        .await;
    assert_eq!(dec, PermissionDecision::Granted);

    // Clean up
    let _ = fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_deny_overrides_allow_rule() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());
    let consent = Arc::new(AutomatedConsentHandler::new(true, None));

    let config = AllowListConfig {
        read_paths: vec!["/workspace/**".into()],
        write_paths: vec!["/workspace/**".into()],
        denied_paths: vec!["/workspace/.git/**".into()],
        ..Default::default()
    };

    let gate = PermissionGate::new(
        AllowList::from_config(config),
        Arc::clone(&audit),
        consent,
        None,
    );

    let dec = gate
        .check_permission(Some("agent-1"), Path::new("/workspace/.git/HEAD"), PathOperation::Read)
        .await;
    match dec {
        PermissionDecision::Denied { reason } => {
            assert!(reason.contains("explicit deny-override"));
        }
        other => panic!("Expected Denied, got {:?}", other),
    }

    // Verify audit logger recorded DeniedByPolicy synchronously
    let recent = audit.read_recent(1).unwrap();
    assert_eq!(recent[0].outcome, DecisionOutcome::DeniedByPolicy);

    let _ = fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_async_consent_and_scope_expansion() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());

    let (tx, mut rx) = mpsc::channel::<(ConsentRequest, oneshot::Sender<ConsentResponse>)>(10);
    let consent_bridge = Arc::new(ChannelConsentBridge::new(tx, None));

    let config = AllowListConfig {
        read_paths: vec!["/workspace/docs/**".into()],
        write_paths: vec![],
        denied_paths: vec![],
        ..Default::default()
    };

    let gate = PermissionGate::new(
        AllowList::from_config(config),
        Arc::clone(&audit),
        consent_bridge,
        None,
    );

    // Spawn task to simulate UI operator approval
    tokio::spawn(async move {
        if let Some((req, resp_tx)) = rx.recv().await {
            assert_eq!(req.path, PathBuf::from("/workspace/images/logo.png"));
            let response = ConsentResponse {
                request_id: req.id,
                approved: true,
                scope_expansion: ScopeExpansion::Session,
                operator_notes: Some("Approved by tester".into()),
                password_provided: None,
            };
            let _ = resp_tx.send(response);
        }
    });

    let dec = gate
        .check_permission(Some("agent-ui"), Path::new("/workspace/images/logo.png"), PathOperation::Read)
        .await;
    assert_eq!(dec, PermissionDecision::Granted);

    // After session expansion, subsequent checks for this directory should be allowed immediately
    let dec2 = gate
        .check_permission(Some("agent-ui"), Path::new("/workspace/images/other.png"), PathOperation::Read)
        .await;
    assert_eq!(dec2, PermissionDecision::Granted);

    let _ = fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_high_risk_password_challenge() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());

    let (tx, mut rx) = mpsc::channel::<(ConsentRequest, oneshot::Sender<ConsentResponse>)>(10);
    let consent_bridge = Arc::new(ChannelConsentBridge::new(tx, Some("correct-password".into())));

    let config = AllowListConfig {
        read_paths: vec![],
        write_paths: vec![],
        denied_paths: vec![],
        high_risk_paths: vec!["/secure/**".into()],
        require_password_for_high_risk: true,
        ..Default::default()
    };

    let gate = PermissionGate::new(
        AllowList::from_config(config),
        Arc::clone(&audit),
        consent_bridge,
        None,
    );

    // Spawn UI handler sending wrong password
    tokio::spawn(async move {
        if let Some((req, resp_tx)) = rx.recv().await {
            assert!(req.is_high_risk);
            assert!(req.requires_password);
            let response = ConsentResponse {
                request_id: req.id,
                approved: true,
                scope_expansion: ScopeExpansion::Once,
                operator_notes: None,
                password_provided: Some("wrong-password".into()),
            };
            let _ = resp_tx.send(response);
        }
    });

    let dec = gate
        .check_permission(Some("agent-sec"), Path::new("/secure/db.sqlite"), PathOperation::Write)
        .await;
    match dec {
        PermissionDecision::Denied { reason } => {
            assert!(reason.contains("invalid high-risk directory password"));
        }
        other => panic!("Expected Denied with password error, got {:?}", other),
    }

    let recent = audit.read_recent(1).unwrap();
    assert_eq!(recent[0].outcome, DecisionOutcome::DeniedHighRiskAuthFailed);

    let _ = fs::remove_dir_all(dir);
}
