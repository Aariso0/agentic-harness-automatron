### PR #28 Update — Desktop UI Security Triage, Test Hardening & Provider Verification

- **Scope:** Follow-up verification and security resolution for `automatron-ui` (`crates/desktop-ui`) on PR #28.
- **Test credential hardening (`crates/desktop-ui/src/consent.rs`):** Refactored unit tests to generate dynamic per-process test credentials instead of static/hardcoded test values. Runtime consent handling, password gating, and OS keyring behavior were not changed.
- **CodeQL alert #20 triage (`crates/desktop-ui/src/main.rs:123`):** Investigated `rust/hard-coded-cryptographic-value` (Critical) reported on `tauri::generate_handler!`. Path inspection (`Show paths`) confirmed a false positive caused by Tauri macro expansion (a boolean `true` literal flowing into a generated `match` dispatcher), with no embedded passwords, keys, IVs, or salts. Dismissed on GitHub as **False positive** with the note: *"False positive: CodeQL flags the boolean 'true' flowing into a match inside the tauri::generate_handler! macro at main.rs:123. No hard-coded passwords or secrets exist here; credentials are entered at runtime and stored in the OS keyring."*
- **Functional & test verification:**
  - Verified `automatron-ui` `OpenAI-compatible` provider routing end-to-end against NVIDIA NIM; runtime API keys remain user-supplied via the UI and stored in the OS keyring (session-only fallback if no Secret Service collection is available).
  - Confirmed separate `automatron-harness` daemon availability is independent of provider chat calls (palette still shows `Harness offline` when no daemon socket is live).
  - Ran Rust and Node.js test suites (`cargo test`, `cargo clippy`, `cargo fmt --all --check`, `node --test web/render.test.mjs`, and `scripts/check-tree.sh` via `crates/desktop-ui/scripts/test.sh`); all checks passed.
- **Remaining merge prerequisites:** Confirm the `Code scanning results / CodeQL` check reflects the dismissal as green and obtain required reviewer approval before merging.
