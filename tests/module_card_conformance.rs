//! Conformance tests for `modules/fs-permission-gate.md`.
//!
//! Every test here maps to a specific, checkable claim in the module card, so a
//! behaviour change in the code that contradicts the card fails the build.
//!
//! All paths are synthetic ("dummy") inputs. Nothing outside the workspace is
//! read or written: audit sinks live under `target/conformance-tests/`, per the
//! module card's Build Note #4 (strict workspace isolation).

use fs_permission_gate::{
    AllowList, AllowListConfig, AuditLoggerSync, AutomatedConsentHandler, ChannelConsentBridge,
    ConsentRequest, ConsentResponse, DecisionOutcome, FsPermissionGate, PasswordVault, PathOperation,
    PermissionDecision, ScopeExpansion, SecretManager,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

const OPERATOR_PASSWORD: &str = "op-password-1";

/// Workspace-local scratch dir for audit sinks (never `/tmp`).
fn scratch_dir(tag: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("conformance-tests")
        .join(tag);
    let _ = fs::create_dir_all(&dir);
    dir
}

fn audit_sink(tag: &str) -> (PathBuf, Arc<AuditLoggerSync>) {
    let dir = scratch_dir(tag);
    let log = dir.join("audit.log");
    let _ = fs::remove_file(&log);
    (dir, Arc::new(AuditLoggerSync::new(&log).expect("audit sink")))
}

fn vault() -> Arc<dyn SecretManager> {
    Arc::new(PasswordVault::new(Some(OPERATOR_PASSWORD.to_string())))
}

/// Dummy operator: auto-approves and presents the correct password.
fn approving_handler() -> Arc<AutomatedConsentHandler> {
    Arc::new(AutomatedConsentHandler::new(true, Some(OPERATOR_PASSWORD.to_string())))
}

fn last_outcome(audit: &AuditLoggerSync) -> DecisionOutcome {
    audit.read_recent(1).expect("read audit")[0].outcome
}

// ===========================================================================
// Tier Resolution Order — the card's 7-row table
// ===========================================================================

/// Row 1: the absolute floor — policy engine + credential material — is absolute.
#[tokio::test]
async fn row1_engine_floor_is_absolute() {
    let (_d, audit) = audit_sink("row1");
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            // Deliberately allow everything the floor will block, to prove the
            // floor — not the allowlist — is what denies.
            read_paths: vec!["/workspace/**".into(), "/vault/**".into()],
            write_paths: vec!["/workspace/**".into()],
            denied_paths: vec![],
            high_risk_paths: vec!["/vault/**".into()],
            ..Default::default()
        }),
        Arc::clone(&audit),
        approving_handler(),
        vault(),
        None,
    );

    // Engine keyword rules, credential-material suffixes and names, the
    // "secret in path" rule (which reports `DenyWithMessage`, not `Deny`), and
    // a private key that would otherwise be high-risk.
    for path in [
        "/workspace/.env",
        "/workspace/.env.production",
        "/workspace/server.key",
        "/workspace/tls.pem",
        "/workspace/keystore.p12",
        "/workspace/.netrc",
        "/workspace/credentials.json",
        "/workspace/secret.json",
        "/workspace/id_rsa",
        "/vault/archive.key",
    ] {
        let dec = gate
            .check_permission(Some("a"), Path::new(path), PathOperation::Read)
            .await;
        assert!(!dec.is_granted(), "{} must be floor-denied", path);
        assert_eq!(last_outcome(&audit), DecisionOutcome::DeniedByPolicy, "{}", path);
    }
}

/// Public counterparts must stay reachable — the floor is not a blanket ban on
/// every file that could plausibly be a certificate.
#[tokio::test]
async fn row1_floor_does_not_block_public_material() {
    let (_d, audit) = audit_sink("row1-public");
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec!["/workspace/**".into()],
            denied_paths: vec![],
            high_risk_paths: vec![],
            ..Default::default()
        }),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(false, None)),
        vault(),
        None,
    );

    for path in [
        "/workspace/id_rsa.pub",
        "/workspace/server.crt",
        "/workspace/monkey.png",
        "/workspace/README.pem.md",
        "/workspace/keyboard.json",
    ] {
        assert!(
            gate.check_permission(Some("a"), Path::new(path), PathOperation::Read)
                .await
                .is_granted(),
            "{} is public and must stay reachable",
            path
        );
    }
}

/// `is_credential_material` is a pure, non-configurable predicate.
#[test]
fn floor_predicate_is_name_based_and_total() {
    use fs_permission_gate::is_credential_material as m;

    for p in [
        "/a/.env",
        "/a/.env.production",
        "/a/b.key",
        "/a/b.PEM",
        "/a/b.p12",
        "/a/id_rsa",
        "/a/id_rsa.old",
        "/a/id_dsa",
        "/a/.git-credentials",
    ] {
        assert!(m(Path::new(p)), "{} must be credential material", p);
    }
    for p in [
        "/a/id_rsa.pub",
        "/a/b.env",
        "/a/b.crt",
        "/a/keyboard.json",
        "/a/monkey.png",
        "/",
        "/a/b",
    ] {
        assert!(!m(Path::new(p)), "{} must not be credential material", p);
    }
}

/// Row 2: the capability kill-switch is absolute, even with a valid credential.
#[tokio::test]
async fn row2_capability_kill_is_absolute() {
    let (_d, audit) = audit_sink("row2");
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec!["/vault/**".into()],
            write_paths: vec!["/vault/**".into()],
            denied_paths: vec![],
            high_risk_paths: vec!["/vault/**".into()],
            can_delete: false,
            ..Default::default()
        }),
        Arc::clone(&audit),
        approving_handler(),
        vault(),
        None,
    );

    let dec = gate
        .check_permission(Some("a"), Path::new("/vault/keys.json"), PathOperation::Delete)
        .await;
    assert!(!dec.is_granted());
    assert_eq!(last_outcome(&audit), DecisionOutcome::DeniedCapabilityDisabled);
}

/// Rows 3 -> 4: a session grant is honoured before the restricted scan re-fires.
/// This is also Build Note #6.
#[tokio::test]
async fn row3_session_grant_precedes_restricted_scan() {
    let (_d, audit) = audit_sink("row3");
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec!["/vault/**".into()],
            high_risk_paths: vec![],
            ..Default::default()
        }),
        Arc::clone(&audit),
        approving_handler(),
        vault(),
        None,
    );

    let target = Path::new("/vault/keys.json");
    assert_eq!(
        gate.check_permission(Some("a"), target, PathOperation::Read).await,
        PermissionDecision::Granted
    );

    // Second access: the handler could not answer again, yet it still grants.
    // If the restricted scan ran first, this would re-prompt and fail.
    let deaf = FsPermissionGate::new(
        gate.allowlist().read().await.clone(),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, None)),
        vault(),
        None,
    );
    assert_eq!(
        deaf.check_permission(Some("a"), target, PathOperation::Read).await,
        PermissionDecision::Granted
    );
    assert_eq!(last_outcome(&audit), DecisionOutcome::GrantedAllowed);
}

/// Row 4: a `denied_paths` match is classified `overrode_deny: true`.
#[tokio::test]
async fn row4_denied_scan_routes_to_credential_gate() {
    let (_d, audit) = audit_sink("row4");
    let allowlist = AllowList::from_config(AllowListConfig {
        read_paths: vec!["/project/**".into()],
        write_paths: vec!["/project/**".into()],
        denied_paths: vec!["/project/internal/**".into()],
        high_risk_paths: vec!["/project/internal/**".into()],
        ..Default::default()
    });

    let probe = allowlist.check_path(Path::new("/project/internal/api.rs"), PathOperation::Read);
    match probe {
        fs_permission_gate::AllowCheckResult::HighRisk { overrode_deny, matched_pattern } => {
            assert!(overrode_deny, "denied_paths must win classification");
            assert_eq!(matched_pattern, "/project/internal/**");
        }
        other => panic!("expected HighRisk, got {:?}", other),
    }
    let _ = audit;
}

/// Row 5: a `high_risk_paths` match is classified `overrode_deny: false`.
#[tokio::test]
async fn row5_high_risk_scan_routes_to_credential_gate() {
    let allowlist = AllowList::from_config(AllowListConfig {
        read_paths: vec!["/vault/**".into()],
        write_paths: vec![],
        denied_paths: vec![],
        high_risk_paths: vec!["/vault/**".into()],
        ..Default::default()
    });

    // Present in read_paths, yet high-risk wins.
    match allowlist.check_path(Path::new("/vault/master.key"), PathOperation::Read) {
        fs_permission_gate::AllowCheckResult::HighRisk { overrode_deny, matched_pattern } => {
            assert!(!overrode_deny);
            assert_eq!(matched_pattern, "/vault/**");
        }
        other => panic!("expected HighRisk, got {:?}", other),
    }
}

/// Row 6: an in-scope, unrestricted path grants immediately with no prompt.
#[tokio::test]
async fn row6_allowlist_match_grants() {
    let (_d, audit) = audit_sink("row6");
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec!["/workspace/src/**".into()],
            write_paths: vec!["/workspace/out/**".into()],
            denied_paths: vec![],
            high_risk_paths: vec![],
            ..Default::default()
        }),
        Arc::clone(&audit),
        // A rejecting handler proves no prompt happened.
        Arc::new(AutomatedConsentHandler::new(false, None)),
        vault(),
        None,
    );

    assert_eq!(
        gate.check_permission(Some("a"), Path::new("/workspace/src/main.rs"), PathOperation::Read)
            .await,
        PermissionDecision::Granted
    );
    assert_eq!(last_outcome(&audit), DecisionOutcome::GrantedAllowed);
}

/// Row 7: anything else routes to the General Consent Gate.
#[tokio::test]
async fn row7_out_of_scope_routes_to_general_consent() {
    let (_d, audit) = audit_sink("row7");
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec!["/workspace/src/**".into()],
            write_paths: vec![],
            denied_paths: vec![],
            high_risk_paths: vec![],
            ..Default::default()
        }),
        Arc::clone(&audit),
        approving_handler(),
        vault(),
        None,
    );

    assert_eq!(
        gate.check_permission(Some("a"), Path::new("/elsewhere/notes.txt"), PathOperation::Read)
            .await,
        PermissionDecision::Granted
    );
    assert_eq!(last_outcome(&audit), DecisionOutcome::GrantedUserConsent);
}

// ===========================================================================
// Credential Gate Semantics
// ===========================================================================

/// "Password only. A Credential Gate challenge is not a Yes/No."
#[tokio::test]
async fn semantics_password_only_no_yes_no_path() {
    let (_d, audit) = audit_sink("pwonly");

    let (tx, mut rx) = mpsc::channel::<(ConsentRequest, oneshot::Sender<ConsentResponse>)>(4);
    let bridge = Arc::new(ChannelConsentBridge::new(tx, Some(OPERATOR_PASSWORD.to_string())));

    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec![],
            high_risk_paths: vec!["/vault/**".into()],
            ..Default::default()
        }),
        Arc::clone(&audit),
        bridge,
        vault(),
        None,
    );

    // Operator clicks "Yes" but supplies no credential -> still denied.
    tokio::spawn(async move {
        if let Some((req, resp_tx)) = rx.recv().await {
            assert!(req.is_high_risk, "must be flagged high risk");
            assert!(req.requires_password, "must demand a credential");
            assert!(!req.reason.contains("out-of-scope"), "tier 2 wording");
            let _ = resp_tx.send(ConsentResponse {
                request_id: req.id,
                approved: true,
                scope_expansion: ScopeExpansion::Once,
                operator_notes: Some("yes".into()),
                password_provided: None,
            });
        }
    });

    let dec = gate
        .check_permission(Some("a"), Path::new("/vault/archive.bin"), PathOperation::Read)
        .await;
    assert!(!dec.is_granted(), "a bare Yes must not satisfy the Credential Gate");
    assert_eq!(last_outcome(&audit), DecisionOutcome::DeniedHighRiskAuthFailed);
}

/// "Session-scoped, exact-path." A file grant must not unlock siblings.
#[tokio::test]
async fn semantics_grant_is_exact_path_only() {
    let (_d, audit) = audit_sink("exact");
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec!["/secure/**".into()],
            high_risk_paths: vec![],
            ..Default::default()
        }),
        Arc::clone(&audit),
        approving_handler(),
        vault(),
        None,
    );

    assert_eq!(
        gate.check_permission(Some("a"), Path::new("/secure/db.sqlite"), PathOperation::Read)
            .await,
        PermissionDecision::Granted
    );

    // Sibling stays locked: a deaf handler proves it re-prompts.
    let deaf = FsPermissionGate::new(
        gate.allowlist().read().await.clone(),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, None)),
        vault(),
        None,
    );
    let sibling = deaf
        .check_permission(Some("a"), Path::new("/secure/other.sqlite"), PathOperation::Read)
        .await;
    assert!(!sibling.is_granted(), "sibling file must stay locked");
}

/// "never serialized into config/permissions.json"
#[tokio::test]
async fn semantics_grants_are_never_persisted() {
    let (_d, audit) = audit_sink("persist");
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec!["/vault/**".into()],
            high_risk_paths: vec![],
            ..Default::default()
        }),
        Arc::clone(&audit),
        approving_handler(),
        vault(),
        None,
    );

    gate.check_permission(Some("a"), Path::new("/vault/keys.json"), PathOperation::Read)
        .await;

    let handle = gate.allowlist();
    let allowlist = handle.read().await;
    assert!(!allowlist.credential_grants().is_empty(), "grant should be live");
    let json = serde_json::to_string(allowlist.config()).unwrap();
    assert!(!json.contains("keys.json"), "grant leaked into config JSON: {}", json);
}

/// "Non-repudiation." Releasing a deny gets its own audit outcome.
#[tokio::test]
async fn semantics_non_repudiation_distinct_outcomes() {
    let (_d, audit) = audit_sink("nonrep");
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec!["/workspace/**".into()],
            write_paths: vec!["/workspace/**".into()],
            denied_paths: vec!["/workspace/private/**".into()],
            high_risk_paths: vec![],
            ..Default::default()
        }),
        Arc::clone(&audit),
        approving_handler(),
        vault(),
        None,
    );

    assert_eq!(
        gate.check_permission(Some("a"), Path::new("/workspace/private/notes.md"), PathOperation::Read)
            .await,
        PermissionDecision::Granted
    );
    assert_eq!(last_outcome(&audit), DecisionOutcome::GrantedCredentialOverride);

    // A plain high-risk grant uses the ordinary consent outcome instead.
    let other = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec![],
            high_risk_paths: vec!["/vault/**".into()],
            ..Default::default()
        }),
        Arc::clone(&audit),
        approving_handler(),
        vault(),
        None,
    );
    assert_eq!(
        other.check_permission(Some("a"), Path::new("/vault/a.json"), PathOperation::Read).await,
        PermissionDecision::Granted
    );
    assert_eq!(last_outcome(&audit), DecisionOutcome::GrantedUserConsent);
}

// ===========================================================================
// Configuration table
// ===========================================================================

/// `require_password_for_high_risk` gates only `high_risk_paths`.
#[tokio::test]
async fn config_master_switch_downgrades_high_risk_only() {
    let (_d, audit) = audit_sink("switch-hr");

    // Switch off: high risk -> General Consent Gate.
    let high_risk = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec![],
            high_risk_paths: vec!["/vault/**".into()],
            require_password_for_high_risk: false,
            ..Default::default()
        }),
        Arc::clone(&audit),
        // Presents no credential; must not be needed.
        Arc::new(AutomatedConsentHandler::new(true, None)),
        vault(),
        None,
    );
    assert_eq!(
        high_risk.check_permission(Some("a"), Path::new("/vault/a.json"), PathOperation::Read).await,
        PermissionDecision::Granted
    );
    assert_eq!(last_outcome(&audit), DecisionOutcome::GrantedUserConsent);
}

/// `denied_paths` demands a credential *regardless* of the master switch.
#[tokio::test]
async fn config_deny_override_ignores_master_switch() {
    let (_d, audit) = audit_sink("switch-deny");
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec!["/secure/**".into()],
            high_risk_paths: vec![],
            require_password_for_high_risk: false,
            ..Default::default()
        }),
        Arc::clone(&audit),
        Arc::new(AutomatedConsentHandler::new(true, None)),
        vault(),
        None,
    );

    let dec = gate
        .check_permission(Some("a"), Path::new("/secure/db.sqlite"), PathOperation::Read)
        .await;
    assert!(!dec.is_granted());
    assert_eq!(last_outcome(&audit), DecisionOutcome::DeniedHighRiskAuthFailed);
}

// ===========================================================================
// Build Notes
// ===========================================================================

/// Build Note #2: never emit the invalid file-as-directory glob.
#[tokio::test]
async fn note2_scope_expansion_never_emits_file_glob() {
    let (_d, audit) = audit_sink("note2");

    let (tx, mut rx) = mpsc::channel::<(ConsentRequest, oneshot::Sender<ConsentResponse>)>(4);
    let bridge = Arc::new(ChannelConsentBridge::new(tx, None));

    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec!["/workspace/docs/**".into()],
            write_paths: vec![],
            denied_paths: vec![],
            high_risk_paths: vec![],
            ..Default::default()
        }),
        Arc::clone(&audit),
        bridge,
        vault(),
        None,
    );

    tokio::spawn(async move {
        if let Some((req, resp_tx)) = rx.recv().await {
            let _ = resp_tx.send(ConsentResponse {
                request_id: req.id,
                approved: true,
                scope_expansion: ScopeExpansion::Session,
                operator_notes: None,
                password_provided: None,
            });
        }
    });

    let file = Path::new("/workspace/images/logo.png");
    assert_eq!(
        gate.check_permission(Some("a"), file, PathOperation::Read).await,
        PermissionDecision::Granted
    );

    let handle = gate.allowlist();
    let allowlist = handle.read().await;
    let read_paths = &allowlist.config().read_paths;
    assert!(read_paths.iter().any(|p| p == "/workspace/images/logo.png"), "exact path missing");
    assert!(read_paths.iter().any(|p| p == "/workspace/images/**"), "parent glob missing");
    assert!(
        !read_paths.iter().any(|p| p == "/workspace/images/logo.png/**"),
        "invalid file-as-dir glob was emitted: {:?}",
        read_paths
    );

    // And the sibling really is reachable via the parent glob.
    assert_eq!(
        gate.check_permission(Some("a"), Path::new("/workspace/images/other.png"), PathOperation::Read)
            .await,
        PermissionDecision::Granted
    );
}

/// Build Note #3: `credential` in a filename is engine-blocked.
#[tokio::test]
async fn note3_credential_keyword_is_engine_blocked() {
    let (_d, audit) = audit_sink("note3");
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec!["/workspace/**".into()],
            write_paths: vec!["/workspace/**".into()],
            denied_paths: vec![],
            high_risk_paths: vec![],
            ..Default::default()
        }),
        Arc::clone(&audit),
        approving_handler(),
        vault(),
        None,
    );

    let dec = gate
        .check_permission(Some("a"), Path::new("/workspace/credentials.json"), PathOperation::Read)
        .await;
    assert!(!dec.is_granted());
    assert_eq!(last_outcome(&audit), DecisionOutcome::DeniedByPolicy);

    // The neutral name the card recommends does work.
    assert_eq!(
        gate.check_permission(Some("a"), Path::new("/workspace/settings.json"), PathOperation::Read)
            .await,
        PermissionDecision::Granted
    );
}

/// Build Note #7: the guard allows an intentional high-risk downgrade but still
/// refuses to let a `denied_paths` match through the General Consent Gate.
#[tokio::test]
async fn note7_guard_allows_downgrade_but_blocks_deny_escape() {
    let (_d, audit) = audit_sink("note7");

    // High-risk + switch off must reach general consent (already covered by
    // config_master_switch_downgrades_high_risk_only). Here we assert the gate's
    // internal guard cannot be tripped by a deny match: even a handler that
    // reports "approved" must not release a deny without a credential.
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec!["/workspace/**".into()],
            write_paths: vec!["/workspace/**".into()],
            denied_paths: vec!["/workspace/private/**".into()],
            high_risk_paths: vec![],
            require_password_for_high_risk: false,
            ..Default::default()
        }),
        Arc::clone(&audit),
        // Approves, but presents no credential.
        Arc::new(AutomatedConsentHandler::new(true, None)),
        vault(),
        None,
    );

    let dec = gate
        .check_permission(Some("a"), Path::new("/workspace/private/notes.md"), PathOperation::Read)
        .await;
    assert!(!dec.is_granted(), "deny must not be released without a credential");
}

// ===========================================================================
// The real shipped config/permissions.json
// ===========================================================================

/// The "Known consequence" note, verified against the actual shipped config:
/// `/etc/**` sits in `denied_paths` and is therefore credential-releasable.
#[tokio::test]
async fn shipped_config_etc_is_credential_releasable() {
    let (_d, audit) = audit_sink("shipped");
    let allowlist = AllowList::load_from_file(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("config/permissions.json"),
    )
    .expect("shipped config must parse");

    let gate = FsPermissionGate::new(
        allowlist,
        Arc::clone(&audit),
        approving_handler(),
        vault(),
        None,
    );

    // Deny-override release -> the distinct override outcome.
    assert_eq!(
        gate.check_permission(Some("a"), Path::new("/etc/hosts"), PathOperation::Read).await,
        PermissionDecision::Granted
    );
    assert_eq!(last_outcome(&audit), DecisionOutcome::GrantedCredentialOverride);
}

/// The same shipped config, but the policy engine's absolute floor still holds.
#[tokio::test]
async fn shipped_config_engine_floor_still_absolute() {
    let (_d, audit) = audit_sink("shipped-floor");
    let allowlist = AllowList::load_from_file(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("config/permissions.json"),
    )
    .expect("shipped config must parse");

    let gate = FsPermissionGate::new(
        allowlist,
        Arc::clone(&audit),
        approving_handler(),
        vault(),
        None,
    );

    for path in ["/workspace/.env", "/workspace/id_rsa.pem", "/workspace/tls.key"] {
        let dec = gate.check_permission(Some("a"), Path::new(path), PathOperation::Read).await;
        assert!(!dec.is_granted(), "{} must stay unreachable", path);
        assert_eq!(last_outcome(&audit), DecisionOutcome::DeniedByPolicy, "{}", path);
    }
}

/// Regression: the engine reports its "secret in path" rule as
/// `DenyWithMessage`, not `Deny`. Matching only `Deny` let those paths through
/// the floor with no prompt and an `allowed` audit outcome.
#[tokio::test]
async fn regression_deny_with_message_is_a_denial() {
    let (_d, audit) = audit_sink("regress-denywithmessage");
    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec!["/**".into()],
            write_paths: vec!["/**".into()],
            denied_paths: vec![],
            high_risk_paths: vec![],
            ..Default::default()
        }),
        Arc::clone(&audit),
        approving_handler(),
        vault(),
        None,
    );

    for path in [
        "/workspace/secret.json",
        "/workspace/my_secret_notes.txt",
        "/opt/secretive/data.csv",
    ] {
        let dec = gate
            .check_permission(Some("a"), Path::new(path), PathOperation::Read)
            .await;
        assert!(!dec.is_granted(), "{} must not be granted", path);
        assert_eq!(last_outcome(&audit), DecisionOutcome::DeniedByPolicy, "{}", path);
    }
}

/// Setup Sequence item 4: boot the gate from the real config on disk.
#[tokio::test]
async fn shipped_config_boots_via_from_default_config() {
    let dir = scratch_dir("boot");
    let log = dir.join("audit.log");
    let _ = fs::remove_file(&log);

    let gate = FsPermissionGate::from_default_config(approving_handler(), vault())
        .expect("from_default_config must load the shipped config");

    // In-scope project file grants with no prompt.
    let in_scope = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs");
    assert!(gate.check_permission(Some("a"), &in_scope, PathOperation::Read).await.is_granted());

    // The vault prefix the card names is credential-gated. Deliberately not a
    // `*.key`/`*.pem` name: those never reach the Credential Gate at all.
    assert!(gate
        .check_permission(Some("a"), Path::new("/vault/archive.bin"), PathOperation::Read)
        .await
        .is_granted());
}

// ===========================================================================
// SecretManager behaviour
// ===========================================================================

/// Longest-prefix wins, and a prefix must land on a real path boundary.
#[tokio::test]
async fn secret_manager_longest_prefix_wins() {
    let v = PasswordVault::new(Some("default-pw".into()))
        .with_path_password("/vault/private", "private-pw");

    assert!(v.validate_credential(Path::new("/vault/private/keys.json"), Some("private-pw")));
    assert!(!v.validate_credential(Path::new("/vault/private/keys.json"), Some("default-pw")));
    assert!(v.validate_credential(Path::new("/vault/public.json"), Some("default-pw")));

    // "/vault/private-backup" must not match the "/vault/private" rule.
    assert!(v.validate_credential(Path::new("/vault/private-backup/x.json"), Some("default-pw")));

    // Empty / whitespace credentials never pass.
    assert!(!v.validate_credential(Path::new("/vault/public.json"), None));
    assert!(!v.validate_credential(Path::new("/vault/public.json"), Some("  ")));

    // A vault with no password denies everything.
    let empty = PasswordVault::new(None);
    assert!(!empty.validate_credential(Path::new("/vault/public.json"), Some("anything")));
}

/// A consent channel that never gets an answer times out and denies.
#[tokio::test]
async fn consent_bridge_times_out() {
    let (_d, audit) = audit_sink("timeout");
    let (tx, rx) = mpsc::channel::<(ConsentRequest, oneshot::Sender<ConsentResponse>)>(4);
    drop(rx);

    let bridge = Arc::new(ChannelConsentBridge::with_secret_manager(
        tx,
        vault(),
        Duration::from_millis(50),
    ));

    let gate = FsPermissionGate::new(
        AllowList::from_config(AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec![],
            high_risk_paths: vec!["/vault/**".into()],
            ..Default::default()
        }),
        Arc::clone(&audit),
        bridge,
        vault(),
        None,
    );

    let dec = gate
        .check_permission(Some("a"), Path::new("/vault/a.json"), PathOperation::Read)
        .await;
    assert!(!dec.is_granted());
    assert_eq!(last_outcome(&audit), DecisionOutcome::DeniedHighRiskAuthFailed);
}
