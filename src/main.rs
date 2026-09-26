use fs_permission_gate::{
    AllowList, AllowListConfig, AuditLoggerSync, AutomatedConsentHandler, PasswordVault, PathOperation,
    PermissionDecision, FsPermissionGate, SecretManager,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const OPERATOR_PASSWORD: &str = "secret123";

fn vault() -> Arc<dyn SecretManager> {
    Arc::new(PasswordVault::new(Some(OPERATOR_PASSWORD.to_string())))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    println!("=== Agentic Desktop Automation Harness: Permission Gate ===");
    println!("Tier 1 General Consent (out-of-scope)  |  Tier 2 Credential Gate (high-risk / denied)\n");

    let config_path = PathBuf::from("config/permissions.json");
    let audit_path = PathBuf::from("audit/audit.log");

    println!("[1] Loading configuration from '{}'...", config_path.display());
    let allowlist = if config_path.exists() {
        AllowList::load_from_file(&config_path)?
    } else {
        println!("    Config not found, initializing default AllowList...");
        AllowList::from_config(AllowListConfig::default())
    };

    println!("[2] Initializing synchronous durable audit logger at '{}'...", audit_path.display());
    let audit = Arc::new(AuditLoggerSync::new(&audit_path)?);

    // Automated operator that presents the correct password at the Credential Gate.
    let gate = FsPermissionGate::new(
        allowlist,
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, Some(OPERATOR_PASSWORD.into())))
            as Arc<dyn fs_permission_gate::ConsentHandler>,
        vault(),
        Some(config_path),
    );

    async fn probe(
        gate: &FsPermissionGate,
        label: &str,
        path: &str,
        op: PathOperation,
        expect_granted: bool,
    ) {
        let path = Path::new(path);
        let decision = gate.check_permission(Some("agent-demo"), path, op).await;
        println!("{}", label);
        println!("  target: {} | op: {}", path.display(), op);
        match &decision {
            PermissionDecision::Granted => println!("  decision: GRANTED"),
            PermissionDecision::Denied { reason } => println!("  decision: DENIED — {}", reason),
            PermissionDecision::PendingConsent { request_id } => {
                println!("  decision: PENDING CONSENT ({})", request_id)
            }
        }
        assert_eq!(
            decision.is_granted(),
            expect_granted,
            "unexpected decision for {}",
            path.display()
        );
        println!();
    }

    println!("--- Tier 1: in-scope access ---\n");
    probe(&gate, "Case 1: in-scope read (no prompt)", "src/lib.rs", PathOperation::Read, true).await;

    println!("--- Tier 1: General Consent Gate ---\n");
    probe(
        &gate,
        "Case 2: unrestricted out-of-scope -> Yes/No consent",
        "/var/log/system.log",
        PathOperation::Read,
        true,
    )
    .await;

    println!("--- Tier 2: Credential Gate (bypasses general consent) ---\n");
    probe(
        &gate,
        "Case 3: HIGH RISK path -> credential challenge, not a Yes/No",
        "config/settings.json",
        PathOperation::Write,
        true,
    )
    .await;
    probe(
        &gate,
        "Case 4: same path again -> session grant, no re-prompt",
        "config/settings.json",
        PathOperation::Write,
        true,
    )
    .await;

    println!("--- Tier 2: deny-override released by a credential ---\n");
    println!("  NOTE: /etc/** is in `denied_paths`. Under the configured policy a valid");
    println!("  credential releases that deny for the session. The gate only DECIDES;");
    println!("  it never touches the file.\n");
    probe(
        &gate,
        "Case 5: denied_paths match + valid credential -> session override",
        "/etc/hosts",
        PathOperation::Read,
        true,
    )
    .await;

    println!("--- Credential Gate rejections ---\n");

    let wrong_password_gate = FsPermissionGate::new(
        gate.allowlist().read().await.clone(),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, Some("wrong-password".into())))
            as Arc<dyn fs_permission_gate::ConsentHandler>,
        vault(),
        None,
    );
    probe(
        &wrong_password_gate,
        "Case 6: Credential Gate with an incorrect password",
        "/root/.bashrc",
        PathOperation::Read,
        false,
    )
    .await;

    let no_credential_gate = FsPermissionGate::new(
        gate.allowlist().read().await.clone(),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, None)) as Arc<dyn fs_permission_gate::ConsentHandler>,
        vault(),
        None,
    );
    probe(
        &no_credential_gate,
        "Case 7: Credential Gate with no credential presented",
        "/vault/archive.bin",
        PathOperation::Read,
        false,
    )
    .await;

    // The absolute floor. Two independent layers, neither credential-releasable.
    let engine_gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec!["/workspace/**".into()],
            ..Default::default()
        }),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, Some(OPERATOR_PASSWORD.into())))
            as Arc<dyn fs_permission_gate::ConsentHandler>,
        vault(),
        None,
    );
    probe(
        &engine_gate,
        "Case 8: policy-engine floor (.env) — no credential can release it",
        "/workspace/.env",
        PathOperation::Read,
        false,
    )
    .await;
    probe(
        &engine_gate,
        "Case 9: credential-material floor (*.key) — no credential can release it",
        "/workspace/server.key",
        PathOperation::Read,
        false,
    )
    .await;
    probe(
        &engine_gate,
        "Case 10: 'secret' in path (engine DenyWithMessage) — not a Yes/No path",
        "/workspace/secret.json",
        PathOperation::Read,
        false,
    )
    .await;

    let rejecting_gate = FsPermissionGate::new(
        gate.allowlist().read().await.clone(),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(false, None)) as Arc<dyn fs_permission_gate::ConsentHandler>,
        vault(),
        None,
    );
    probe(
        &rejecting_gate,
        "Case 11: General Consent Gate rejection",
        "/opt/danger/file.bin",
        PathOperation::Write,
        false,
    )
    .await;

    println!("[3] Reading recent synchronous audit log records from '{}'...", audit_path.display());
    let recent = audit.read_recent(10)?;
    for (i, rec) in recent.iter().enumerate() {
        println!(
            "  [{}] {} | op: {:<6} | outcome: {:<28} | path: {}",
            i + 1,
            rec.timestamp.format("%H:%M:%S%.3f"),
            rec.operation.to_string(),
            rec.outcome.to_string(),
            rec.path
        );
    }

    println!("\n[4] Durable Audit Statistics:");
    let stats = audit.statistics()?;
    for (outcome, count) in &stats {
        println!("  - {:<32} : {}", outcome, count);
    }

    println!("\n✓ Permission gate demonstration executed successfully.");
    Ok(())
}
