---
module: ui-introspection
status: drafted
consumes: []
produces: [ui-state-snapshot]
last-updated: 2026-09-27 (license audit: both items Allowed; xa11y pinned to Latest rather than a version, verdict checked at 0.15.0)
---

# What it does
Provides a unified interface for extracting a structured, hierarchical representation of the on-screen UI (the "spanning tree") by consuming native OS accessibility APIs.

# In Use
- [xa11y](https://github.com/xa11y/xa11y) - The core engine for cross-platform UI tree extraction, normalizing Windows (UIA), macOS (NSAccessibility), and Linux (AT-SPI2) into a single unified element model.
- [serde_json](https://serde.rs/) - Used to serialize the UI tree into the compact, minified JSON format required for efficient Controller processing.

### License audit
Checked 2026-09-27 against the crates.io registry API and the vendored `.crate` tarball, not against memory. Project model: **closed source, commercial** (see `_shared/project-constraints.md` § Licensing).

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| xa11y 0.15.0 (card says "Latest") | `MIT` | Allowed | MIT at every one of the crate's 25 published versions, so no version drift can change this verdict. | None |
| serde_json 1.0 | `MIT OR Apache-2.0` | Allowed | Dual-licensed; elect MIT to avoid the NOTICE-carry-forward duty. | None |

> The card's `Exact stack` row pins xa11y to "Latest" rather than a version. The verdict was checked against 0.15.0 (published 2026-09-19), the current maximum. Because every published version is MIT the verdict cannot flip, but the row is still unpinned and should carry a real version.

# Excluded
- [AccessKit](https://github.com/accesskit/accesskit) - Rejected because AccessKit is a *provider* framework (for app developers to make their apps accessible), whereas we need a *consumer* library to read existing apps.
- [PyAutoGUI](https://pyautogui.readthedocs.io/) - Rejected as it relies on image-based recognition (pixels) rather than the structured accessibility tree required by the spec.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Extraction Engine | xa11y (Rust) | Latest | Native cross-platform support for all three major OS accessibility layers. |
| Data Format | Minified JSON | N/A | Minimizes payload size in the perception-action loop. |
| Logic Layer | Rust | 1.80+ | Integrated with the `session-lifecycle` runtime for zero-latency data handoff. |

# File & Folder Layout
- `src/ui/mod.rs` - Public API for `get_ui_tree` and `find_element`.
- `src/ui/tree.rs` - Logic for materializing the full spanning tree and pruning unnecessary nodes.
- `src/ui/query.rs` - Implementation of targeted lookups (CSS-like selectors) to avoid full-tree dumps.
- `src/ui/normalization.rs` - Maps OS-specific roles to the unified Harness Role set (e.g., "UIButton" $\rightarrow$ "Button").
- `src/ui/serialization.rs` - Handles the compact JSON encoding of the `UITreeNode`.

# Setup Sequence
1. Add `xa11y` to `Cargo.toml`.
2. Configure OS-level permissions (Accessibility/Screen Recording) as required by the `xa11y` documentation.
3. Implement the `UIProvider` struct to wrap the `xa11y` session.
4. Build the `normalization.rs` layer to ensure the Controller receives a consistent schema regardless of the OS.

# Why this shape
By using `xa11y`, we treat the OS accessibility layer as a black box and only care about the normalized output. The decision to implement targeted `find_element` queries via `xa11y`'s locator API directly satisfies the Efficiency Requirement (§6) to minimize round trips and payload size.

# Connections
- **Produces**: `ui-state-snapshot` (A structured JSON tree of UI elements containing roles, names, bounding boxes, and states).

# Open Questions
- How should we handle "hidden" or "collapsed" elements in the tree? (Assuming they are included but marked as `visible: false` to allow the agent to reason about them).

# Build Notes for the Implementing Agent
- **Performance**: Use the `find_element` path for 90% of requests. Only trigger a full `get_ui_tree` dump on session start or after a major state change (e.g., window switch).
- **Normalization**: Be strict with the mapping in `normalization.rs`. If a new OS-specific role appears, it must be mapped to the closest unified role or flagged as `generic`.
- **Caching**: Implement a short-lived cache for the UI tree to avoid hitting the native accessibility API multiple times within the same millisecond.
