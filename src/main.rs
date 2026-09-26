use permission_gate::{
    AllowList, AllowListConfig, AuditLoggerSync, AutomatedConsentHandler, PathOperation,
    PermissionGate,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    println!("=== Agentic Desktop Automation Harness: Permission Gate ===");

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

    // Set up automated consent handler simulating operator responses with password "secret123"
    let consent_handler = Arc::new(AutomatedConsentHandler::new(true, Some("secret123".into())));

    let gate = PermissionGate::new(
        allowlist,
        Arc::clone(&audit),
        Arc::clone(&consent_handler) as Arc<dyn permission_gate::ConsentHandler>,
        Some(config_path),
    );

    println!("\n--- Test Case 1: In-scope allowed file access ---");
    let target = Path::new("src/lib.rs");
    let decision = gate
        .check_permission(Some("agent-demo"), target, PathOperation::Read)
        .await;
    println!("Target: {} | Operation: Read", target.display());
    println!("Decision: {:?}", decision);
    assert!(decision.is_granted());

    println!("\n--- Test Case 2: In-scope file matching strict DENY-OVERRIDE rule ---");
    let target_denied = Path::new(".git/config");
    let decision_denied = gate
        .check_permission(Some("agent-demo"), target_denied, PathOperation::Read)
        .await;
    println!("Target: {} | Operation: Read", target_denied.display());
    println!("Decision: {:?}", decision_denied);
    assert!(!decision_denied.is_granted());

    println!("\n--- Test Case 3: Out-of-scope file triggering async human consent ---");
    let target_out_of_scope = Path::new("/var/log/system.log");
    let decision_consent = gate
        .check_permission(Some("agent-demo"), target_out_of_scope, PathOperation::Read)
        .await;
    println!("Target: {} | Operation: Read", target_out_of_scope.display());
    println!("Decision: {:?}", decision_consent);
    assert!(decision_consent.is_granted());

    println!("\n--- Test Case 4: High-risk path requiring password authorization ---");
    let target_high_risk = Path::new("config/settings.json");
    let decision_high_risk = gate
        .check_permission(Some("agent-demo"), target_high_risk, PathOperation::Write)
        .await;
    println!("Target: {} | Operation: Write", target_high_risk.display());
    println!("Decision: {:?}", decision_high_risk);
    assert!(decision_high_risk.is_granted());

    println!("\n--- Test Case 5: Operator denial simulation ---");
    let rejecting_consent = Arc::new(AutomatedConsentHandler::new(false, None));
    let rejecting_gate = PermissionGate::new(
        gate.allowlist().read().await.clone(),
        Arc::clone(&audit),
        rejecting_consent as Arc<dyn permission_gate::ConsentHandler>,
        None,
    );
    let target_rejected = Path::new("/opt/danger/file.bin");
    let decision_rejected = rejecting_gate
        .check_permission(Some("agent-demo"), target_rejected, PathOperation::Write)
        .await;
    println!("Target: {} | Operation: Write", target_rejected.display());
    println!("Decision: {:?}", decision_rejected);
    assert!(!decision_rejected.is_granted());

    println!("\n[3] Reading recent synchronous audit log records from '{}'...", audit_path.display());
    let recent = audit.read_recent(10)?;
    for (i, rec) in recent.iter().enumerate() {
        println!(
            "  [{}] {} | op: {:<6} | outcome: {:<20} | path: {}",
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
        println!("  - {:<30} : {}", outcome, count);
    }

    println!("\n✓ Permission gate demonstration executed successfully.");
    Ok(())
}
