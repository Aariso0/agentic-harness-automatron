use fs_permission_gate::{
    AllowList, AllowListConfig, AuditLoggerSync, AutomatedConsentHandler, ChannelConsentBridge,
    ConsentRequest, ConsentResponse, DecisionOutcome, PasswordVault, PathOperation,
    PermissionDecision, FsPermissionGate, ScopeExpansion, SecretManager,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

fn create_temp_audit_file() -> (PathBuf, PathBuf) {
    let temp_dir = std::env::temp_dir().join(format!("perm_gate_test_{}", uuid::Uuid::new_v4()));
    let _ = fs::create_dir_all(&temp_dir);
    let log_path = temp_dir.join("audit.log");
    (temp_dir, log_path)
}

fn vault(password: &str) -> Arc<dyn SecretManager> {
    Arc::new(PasswordVault::new(Some(password.to_string())))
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
        high_risk_paths: vec![],
        ..Default::default()
    };

    let gate = FsPermissionGate::new(
        AllowList::from_config(config),
        audit,
        consent,
        vault("unused"),
        None,
    );

    // Reading allowed file
    let dec = gate
        .check_permission(Some("agent-1"), Path::new("/workspace/src/main.rs"), PathOperation::Read)
        .await;
    assert_eq!(dec, PermissionDecision::Granted);

    let _ = fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_capability_kill_is_absolute() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());

    let config = AllowListConfig {
        read_paths: vec!["/secure/**".into()],
        denied_paths: vec!["/secure/**".into()],
        can_delete: false,
        ..Default::default()
    };

    // Even a correct credential must not unlock a disabled capability.
    let gate = FsPermissionGate::new(
        AllowList::from_config(config),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, Some("right-pw".into()))),
        vault("right-pw"),
        None,
    );

    let dec = gate
        .check_permission(Some("agent-1"), Path::new("/secure/db.sqlite"), PathOperation::Delete)
        .await;
    match dec {
        PermissionDecision::Denied { reason } => assert!(reason.contains("Deletion")),
        other => panic!("Expected absolute Denied, got {:?}", other),
    }

    assert_eq!(
        audit.read_recent(1).unwrap()[0].outcome,
        DecisionOutcome::DeniedCapabilityDisabled
    );

    let _ = fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_deny_override_audit_classification() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());

    let config = AllowListConfig {
        read_paths: vec!["/workspace/**".into()],
        write_paths: vec!["/workspace/**".into()],
        denied_paths: vec!["/workspace/.git/**".into()],
        high_risk_paths: vec![],
        ..Default::default()
    };

    // No credential configured => the gate can never be satisfied.
    let gate = FsPermissionGate::new(
        AllowList::from_config(config),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, Some("pw".into()))),
        vault("other-pw"),
        None,
    );

    let dec = gate
        .check_permission(Some("agent-1"), Path::new("/workspace/.git/HEAD"), PathOperation::Read)
        .await;
    assert!(!dec.is_granted());

    // A failed credential is a non-repudiable auth failure, not a plain deny.
    assert_eq!(
        audit.read_recent(1).unwrap()[0].outcome,
        DecisionOutcome::DeniedHighRiskAuthFailed
    );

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
        high_risk_paths: vec![],
        ..Default::default()
    };

    let gate = FsPermissionGate::new(
        AllowList::from_config(config),
        Arc::clone(&audit),
        consent_bridge,
        vault("unused"),
        None,
    );

    // Spawn task to simulate UI operator approval
    tokio::spawn(async move {
        if let Some((req, resp_tx)) = rx.recv().await {
            assert_eq!(req.path, PathBuf::from("/workspace/images/logo.png"));
            // Tier 1 general consent: no credential challenge.
            assert!(!req.is_high_risk);
            assert!(!req.requires_password);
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

// ---------------------------------------------------------------------------
// Tier 2 — Credential Gate
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_high_risk_bypasses_general_consent() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());

    let (tx, mut rx) = mpsc::channel::<(ConsentRequest, oneshot::Sender<ConsentResponse>)>(10);
    let consent_bridge = Arc::new(ChannelConsentBridge::new(tx, Some("vault-pw".into())));

    let config = AllowListConfig {
        read_paths: vec!["/vault/**".into()],
        write_paths: vec![],
        denied_paths: vec![],
        high_risk_paths: vec!["/vault/**".into()],
        ..Default::default()
    };

    let gate = FsPermissionGate::new(
        AllowList::from_config(config),
        Arc::clone(&audit),
        consent_bridge,
        vault("vault-pw"),
        None,
    );

    tokio::spawn(async move {
        if let Some((req, resp_tx)) = rx.recv().await {
            // Credential Gate challenge, not a general Yes/No.
            assert!(req.is_high_risk);
            assert!(req.requires_password);
            let response = ConsentResponse {
                request_id: req.id,
                approved: true,
                scope_expansion: ScopeExpansion::Session,
                operator_notes: None,
                password_provided: Some("vault-pw".into()),
            };
            let _ = resp_tx.send(response);
        }
    });

    // In read_paths, yet high-risk wins and demands a credential.
    // NB: the name is deliberately NOT `*.key`/`*.pem` — those are credential
    // material and die on the absolute floor before the Credential Gate is
    // ever reached (see `floor_blocks_credential_material_*`).
    let dec = gate
        .check_permission(Some("agent-sec"), Path::new("/vault/archive.bin"), PathOperation::Read)
        .await;
    assert_eq!(dec, PermissionDecision::Granted);
    assert!(dec.is_granted());

    let _ = fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_credential_gate_invalid_password_denies() {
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

    let gate = FsPermissionGate::new(
        AllowList::from_config(config),
        Arc::clone(&audit),
        consent_bridge,
        vault("correct-password"),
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
            assert!(reason.contains("invalid credential"), "got: {}", reason);
        }
        other => panic!("Expected Denied with credential error, got {:?}", other),
    }

    assert_eq!(
        audit.read_recent(1).unwrap()[0].outcome,
        DecisionOutcome::DeniedHighRiskAuthFailed
    );

    let _ = fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_credential_gate_missing_password_denies() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());

    // Handler presents nothing at all.
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec![],
            high_risk_paths: vec!["/secure/**".into()],
            ..Default::default()
        }),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, None)),
        vault("correct-password"),
        None,
    );

    let dec = gate
        .check_permission(Some("agent-sec"), Path::new("/secure/db.sqlite"), PathOperation::Read)
        .await;
    assert!(!dec.is_granted());
    assert_eq!(
        audit.read_recent(1).unwrap()[0].outcome,
        DecisionOutcome::DeniedHighRiskAuthFailed
    );

    let _ = fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_credential_grant_persists_for_session() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());

    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec!["/secure/**".into()],
            high_risk_paths: vec![],
            ..Default::default()
        }),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, Some("pw".into()))),
        vault("pw"),
        None,
    );

    let target = Path::new("/secure/db.sqlite");
    assert_eq!(
        gate.check_permission(Some("a"), target, PathOperation::Read).await,
        PermissionDecision::Granted
    );

    // A handler that now presents nothing must not matter: the session grant
    // already unlocked this exact path.
    let decoy = FsPermissionGate::new(
        gate.allowlist().read().await.clone(),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, None)),
        vault("pw"),
        None,
    );

    assert_eq!(
        decoy.check_permission(Some("a"), target, PathOperation::Read).await,
        PermissionDecision::Granted
    );

    // Exact-path scope: a sibling file stays behind the Credential Gate.
    let sibling = decoy
        .check_permission(Some("a"), Path::new("/secure/other.sqlite"), PathOperation::Read)
        .await;
    assert!(!sibling.is_granted());

    let _ = fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_credential_overrides_denied_paths_for_session() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());

    let config = AllowListConfig {
        read_paths: vec!["/workspace/**".into()],
        write_paths: vec!["/workspace/**".into()],
        // Explicitly excluded, but the operator wants it for this session.
        // Deliberately NOT `.env` or `*.key`: those are blocked absolutely at the
        // rullama policy-engine layer and can never be credential-overridden.
        denied_paths: vec!["/workspace/private/**".into()],
        high_risk_paths: vec![],
        ..Default::default()
    };

    let gate = FsPermissionGate::new(
        AllowList::from_config(config),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, Some("pw".into()))),
        vault("pw"),
        None,
    );

    let dec = gate
        .check_permission(Some("agent-1"), Path::new("/workspace/private/notes.md"), PathOperation::Read)
        .await;
    assert_eq!(dec, PermissionDecision::Granted);

    // Recorded distinctly for non-repudiation.
    assert_eq!(
        audit.read_recent(1).unwrap()[0].outcome,
        DecisionOutcome::GrantedCredentialOverride
    );

    let _ = fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_engine_denied_path_is_never_credential_overridable() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());

    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec!["/workspace/**".into()],
            write_paths: vec!["/workspace/**".into()],
            denied_paths: vec![],
            high_risk_paths: vec![],
            ..Default::default()
        }),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, Some("pw".into()))),
        vault("pw"),
        None,
    );

    // Blocked at the policy-engine layer: no credential can release it, and the
    // General Consent Gate never gets a chance to widen it either.
    let dec = gate
        .check_permission(Some("a"), Path::new("/workspace/.env"), PathOperation::Read)
        .await;
    match dec {
        PermissionDecision::Denied { reason } => {
            assert!(reason.contains(".env"), "got: {}", reason)
        }
        other => panic!("Expected engine Denied, got {:?}", other),
    }

    assert_eq!(
        audit.read_recent(1).unwrap()[0].outcome,
        DecisionOutcome::DeniedByPolicy
    );

    let _ = fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_consent_channel_timeout_denies() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());

    // A channel whose receiver is dropped => nobody ever answers.
    let (tx, rx) = mpsc::channel::<(ConsentRequest, oneshot::Sender<ConsentResponse>)>(10);
    drop(rx);

    let consent_bridge = Arc::new(ChannelConsentBridge::with_secret_manager(
        tx,
        vault("pw"),
        Duration::from_millis(50),
    ));

    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec![],
            high_risk_paths: vec!["/secure/**".into()],
            ..Default::default()
        }),
        Arc::clone(&audit),
        consent_bridge,
        vault("pw"),
        None,
    );

    let dec = gate
        .check_permission(Some("a"), Path::new("/secure/db.sqlite"), PathOperation::Read)
        .await;
    assert!(!dec.is_granted());

    let _ = fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_high_risk_master_switch_falls_back_to_general_consent() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());

    let config = AllowListConfig {
        read_paths: vec![],
        write_paths: vec![],
        denied_paths: vec![],
        high_risk_paths: vec!["/secure/**".into()],
        // High-risk degrades to a plain Yes/No prompt...
        require_password_for_high_risk: false,
        ..Default::default()
    };

    let gate = FsPermissionGate::new(
        AllowList::from_config(config),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, None)),
        vault("pw"),
        None,
    );

    let dec = gate
        .check_permission(Some("a"), Path::new("/secure/db.sqlite"), PathOperation::Read)
        .await;
    assert_eq!(dec, PermissionDecision::Granted);
    // General consent, not a credential override.
    assert_eq!(
        audit.read_recent(1).unwrap()[0].outcome,
        DecisionOutcome::GrantedUserConsent
    );

    let _ = fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_deny_override_ignores_master_switch() {
    let (dir, log_path) = create_temp_audit_file();
    let audit = Arc::new(AuditLoggerSync::new(&log_path).unwrap());

    // A deny match must ALWAYS demand a credential, even with the switch off.
    let config = AllowListConfig {
        read_paths: vec![],
        write_paths: vec![],
        denied_paths: vec!["/secure/**".into()],
        high_risk_paths: vec![],
        require_password_for_high_risk: false,
        ..Default::default()
    };

    let gate = FsPermissionGate::new(
        AllowList::from_config(config),
        Arc::clone(&audit),
        // Presents nothing => must fail.
        Arc::new(AutomatedConsentHandler::new(true, None)),
        vault("pw"),
        None,
    );

    let dec = gate
        .check_permission(Some("a"), Path::new("/secure/db.sqlite"), PathOperation::Read)
        .await;
    assert!(!dec.is_granted());
    assert_eq!(
        audit.read_recent(1).unwrap()[0].outcome,
        DecisionOutcome::DeniedHighRiskAuthFailed
    );

    let _ = fs::remove_dir_all(dir);
}
