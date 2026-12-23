# Architecture Decision Records

One file per durable decision, in the format required by the project rules.

Accepted records are historical: do not rewrite a decision when the system
changes. Add a new numbered record and mark the old one superseded.

Statuses are recorded in each file and in the index below.

| # | Decision | Status |
|---|---|---|
| 0001 | [Read-only crate, action verbs not wrapped](0001-read-only-crate-action-verbs-not-wrapped.md) | accepted |
| 0002 | [Engine-agnostic `UiBackend` trait](0002-engine-agnostic-uibackend-trait.md) | accepted |
| 0003 | [`find()` is an optional trait method](0003-find-is-an-optional-trait-method.md) | accepted |
| 0004 | [Synthesized `NodeId` = structural path + content hash](0004-synthesized-nodeid-structural-path-content-hash.md) | accepted |
| 0005 | [Id-graph wire format, not nested subtrees](0005-id-graph-wire-format-not-nested-subtrees.md) | accepted |
| 0006 | [`Option<T>` for every OS-reported property](0006-option-t-for-every-os-reported-property.md) | accepted |
| 0007 | [Typed errors, never empty results](0007-typed-errors-never-empty-results.md) | accepted |
| 0008 | [Revision-stamped cache, ~50 ms, explicit invalidation](0008-revision-stamped-cache-50-ms-explicit-invalidation.md) | proposed |
| 0009 | [Core crate has no I/O dependencies](0009-core-crate-has-no-i-o-dependencies.md) | accepted |
| 0010 | [Fixture backend is mandatory, not optional](0010-fixture-backend-is-mandatory-not-optional.md) | accepted |
| 0011 | [Hidden nodes included; collapsed subtrees excluded by default](0011-hidden-nodes-included-collapsed-subtrees-excluded-by-default.md) | proposed |
| 0012 | [Engine pinned with an exact `=` version](0012-engine-pinned-with-an-exact-version.md) | accepted |
| 0013 | [Mark untrusted content, never sanitize it](0013-mark-untrusted-content-never-sanitize-it.md) | proposed |
| 0014 | [Untrusted text includes secrets](0014-untrusted-text-includes-secrets.md) | proposed |
| 0015 | [No reasoning in the read path](0015-no-reasoning-in-the-read-path.md) | accepted |
| 0016 | [Platform engines get their own crates, outside the core](0016-platform-engines-get-their-own-crates-outside-the-core.md) | accepted |
| 0017 | [The harness hosts the MCP servers; a separate agent process reasons](0017-the-harness-hosts-the-mcp-servers-a-separate-agent-process-reasons.md) | accepted |
| 0018 | [Two model tiers: a local closed-candidate grounder and a BYO-key planner](0018-two-model-tiers-a-local-closed-candidate-grounder-and-a-byo-key-planner.md) | accepted |
| 0019 | [Linux first: an isolated agent desktop plus explicit takeover, shipped as deb/rpm](0019-linux-first-an-isolated-agent-desktop-plus-explicit-takeover-shipped-as-deb-rpm.md) | accepted |
| 0020 | [Consent: reads run free, every mutation prompts with its exact target](0020-consent-reads-run-free-every-mutation-prompts-with-its-exact-target.md) | accepted |
| 0021 | [Source-available commercial license (SACL 1.0)](0021-source-available-commercial-license-sacl-1-0.md) | accepted |
| 0022 | [Model-facing MCP server uses rmcp](0022-model-facing-mcp-server-uses-rmcp.md) | accepted |
| 0023 | [IntrospectionError lives in a shared leaf crate](0023-introspectionerror-lives-in-a-shared-leaf-crate.md) | accepted |
| 0024 | [Encoder emits all NodeState keys](0024-encoder-emits-all-nodestate-keys.md) | accepted |
| 0025 | [Harness absorbs the ui-introspection pipeline](0025-harness-absorbs-the-ui-introspection-pipeline.md) | accepted |
| 0026 | [Security-critical dependency versions are measured pins](0026-security-critical-dependency-versions-are-measured-pins.md) | accepted |
| 0027 | [Root instruction files are byte-identical twins](0027-root-instruction-files-are-byte-identical-twins.md) | accepted |
| 0028 | [Durable project notes live in docs](0028-durable-project-notes-live-in-docs.md) | accepted |
| 0029 | [Explanations live in docs, not in code](0029-explanations-live-in-docs-not-in-code.md) | accepted |
| 0030 | [Dependabot manages dependency updates](0030-dependabot-manages-dependency-updates.md) | accepted |
| 0031 | [One VERSION file drives every release surface](0031-version-file-drives-releases.md) | superseded by 0033 |
| 0032 | [0.1.0 ships unsigned Linux previews, including Flatpak](0032-0-1-0-ships-unsigned-linux-previews-including-flatpak.md) | accepted |
| 0033 | [Release metadata lives in release.toml](0033-release-metadata-lives-in-release-toml.md) | accepted |
| 0034 | [Releases run the CI workflows before publishing](0034-releases-run-the-ci-workflows-first.md) | accepted |
| 0035 | [The Flatpak runs the AppRun from the copied AppDir](0035-the-flatpak-runs-the-copied-appdir-apprun.md) | accepted |
| 0036 | [The Flatpak exports the rendered PNG icon](0036-the-flatpak-exports-the-rendered-png-icon.md) | accepted |
| 0037 | [Main merges require the repository owner's approval](0037-main-merges-require-the-owners-approval.md) | accepted |
| 0038 | [The desktop client is a clean-room Tauri palette](0038-the-desktop-client-is-a-clean-room-tauri-palette.md) | accepted |
| 0039 | [The desktop UI is its own Cargo workspace](0039-the-desktop-ui-is-its-own-cargo-workspace.md) | accepted |
| 0040 | [Tauri-native packaging replaces nfpm and Flatpak](0040-tauri-native-packaging-replaces-nfpm-and-flatpak.md) | accepted |
| 0041 | [The client event keeps the unboxed daemon payload](0041-the-client-event-keeps-the-unboxed-daemon-payload.md) | accepted |
| 0042 | [The palette stays open on focus loss and is opaque without window blur](0042-the-palette-stays-open-on-focus-loss-and-is-opaque-without-window-blur.md) | accepted |
| 0043 | [The desktop UI holds the provider key in the keyring and calls the provider](0043-the-desktop-ui-holds-the-provider-key-in-the-keyring-and-calls-the-provider.md) | accepted |
| 0044 | [The palette resizes, keeps local conversation history, and renders Markdown](0044-the-palette-resizes-and-keeps-local-history-and-markdown.md) | accepted |
| 0045 | [The palette adds a sessions sidebar and a Claude-style conversation layout](0045-the-palette-adds-a-sessions-sidebar-and-bottom-composer.md) | accepted |
| 0046 | [Errors are short-lived notices and the active session is restored on launch](0046-errors-expire-and-the-active-session-survives-launch.md) | accepted |
