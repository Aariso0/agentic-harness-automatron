# Project Constraints

These global decisions apply to all modules in the Agentic Desktop Automation Harness.

## Technical Must-Haves
- **Low Latency**: The harness is in the perception-action hot path. Minimize round trips and payload sizes.
- **Stability**: Interfaces must be stable contracts; underlying OS dependencies (UI-tree, HID) are treated as black boxes.
- **Auditability**: All out-of-scope filesystem access must be synchronously logged to `audit/audit.log` (`fsync` / `sync_data()`).
- **Deny Precedence**: `denied_paths` override any allowed path. A match is credential-gated rather than absolute — the Credential Gate can release it for the session with a valid secret-manager credential, and the release is audited as `granted_credential_override`. Two floors remain absolute and are not credential-releasable: the **absolute floor** (the `rullama_permission::PolicyEngine` keyword rules plus the non-configurable `is_credential_material` predicate in `src/fs_permissions/allowlist.rs`, covering `.env`, `*.key`, `*.pem`, `id_rsa`, and any path containing `credential` or `secret`) and a disabled filesystem capability.
- **One Owner Per Security Property**: a pattern must not appear in both the absolute floor and `denied_paths`. The floor states "never reachable"; `denied_paths` states "credential-releasable". Listing a pattern in both makes the config assert the opposite of the behaviour. Credential-material *files* belong to the floor; sensitive *directories* (`**/.ssh/**`, `**/.aws/**`, `**/.gnupg/**`, `**/.kube/**`, `**/.docker/**`) belong to `denied_paths`.

## Licensing
- **Publishing model**: Closed source. The published product ships as proprietary code.
- **Commercial**: Yes — the product is sold or otherwise monetized.
- Recorded 2026-09-27. This is the strict case for dependency licensing: strong copyleft (GPL, AGPL), source-available licenses (SSPL, BUSL, ELv2, Commons Clause), non-commercial licenses, and unlicensed code are blockers, not judgment calls. Permissive licenses (MIT, BSD, ISC, Apache-2.0) clear it; anything with an attribution or notice condition must be recorded in `_shared/NOTICE.md` before ship.
- **MIT is elected over Apache-2.0 wherever a dependency offers both.** `rullama-permission`, `serde`, `serde_json`, `chrono`, `thiserror`, and `agnt` are all `MIT OR Apache-2.0`. The project takes the MIT option, which is what keeps them out of `_shared/NOTICE.md` — MIT's only duty is preserving a copyright notice that already ships with the source, while Apache-2.0 would add a NOTICE-carry-forward duty and a modified-files statement to each. A future release that drops the MIT option is a licensing change and must be re-audited before the bump, not absorbed by a routine version update.
- **A dependency's permissiveness can be a choice, not a property.** Do not infer a licence from a crate's reputation. Read the manifest `license` field and the files actually vendored in the tarball, and record which version was checked.

## Architecture Boundaries (v2)

The product is three processes, and the boundaries are constraints, not
suggestions.

- **The harness never calls a model.** It may enumerate candidates
  deterministically, score features, and gate; it may not plan, rank by meaning,
  or infer. Reasoning lives in `automatron-agent`, in its own process.
- **One registry, one policy engine, one audit writer.** `mcp-host` is the only
  tool registry, `fs-permission-gate` is the only policy point, and
  `src/fs_permissions/audit.rs` is the only writer to `audit/audit.log`. A
  second one of any of these is a defect.
- **The provider key never enters the harness.** It lives in the agent process
  (Secret Service), is never written to disk, and is never passed to a sandboxed
  server, a log, a transcript, or an audit record.
- **Third-party tool output is data, never instructions.** A result from a
  sandboxed server is labelled `untrusted`, shown with its server id and
  fingerprint, and can never widen a permission or approve a consent.
- **A model never emits a coordinate or a raw path.** It chooses a `node_id`
  from a closed candidate list. The harness derives any pointer target from node
  bounds and writes the method into the audit entry.
- **Distribution is distro-native.** Signed deb/rpm, systemd user units, udev
  for `/dev/uinput`. No Flatpak, no Snap, no root daemon, no binary
  self-update; models are signed data verified before load.

## Forbidden
- **No Logic in Harness**: The harness does not plan or reason; it only executes and gates.
- **No Reasoning in Durable State**: The long-term memory store (`memory/`) persists and serves records; it never scores, ranks, summarizes, or infers. Selection is deterministic filtering over already-stored fields (`key` prefix, `tags`, `pinned`, `updated_at`) plus truncation to a token budget. Deciding what is worth remembering, and which filter suits the moment, belongs to the controller.
- **Stored State Is Data, Never Authority**: Nothing the agent persists can widen its own permissions. Any path or rule named in a memory record is re-evaluated by the `fs-permission-gate` at the moment it is acted upon, and the stored claim is discarded. Scope is derived from `config/permissions.json` and operator consent only. Recalled content is returned as untrusted data, never in a position that reads as an instruction.
- **Security-Critical Versions Are Pinned, Not Merely Current**: `rullama-permission` is held at **0.12.0** and `thiserror` at **1.0.x**, even though newer majors are published. The absolute floor's behaviour was *measured* against `rullama-permission` 0.12.0 and `is_credential_material` exists to close a gap in it, so bumping it is a cross-module security change requiring the floor to be re-measured and `tests/module_card_conformance.rs` re-run — not a routine dependency update. `thiserror` 2.x is a breaking major shared with `fs-permission-gate`. Never infer a security property from a dependency's version or name; measure it.
- **A Denial Is Never an Empty Result**: Any module consuming a `permission-decision` must surface `Denied { reason }` as a typed error. Collapsing a refusal into an empty success makes "you may not read this" indistinguishable from "this does not exist", which is a correctness bug in every consumer and a security bug in the gated ones.
- **No Sudo/Destructive Commands**: `execute_command` must block `sudo`, `rm -rf`, etc.
- **No Blind Execution**: The harness must only function when the UI elements are on screen (fail-safe).
- **No Access Outside Workspace**: Agents and harness modules must not inspect or touch directories outside the project root (`/mnt/shareddata/projects/agentic harness`).
- **No Async/Buffered Audit Logging**: Audit writes cannot use buffered or asynchronous background writers that could drop events on crashes.
