# Module Context: normalizer

OS-specific accessibility role mapping to the unified 35-variant `Role` enum.

## Purpose

Different operating systems define completely different accessibility taxonomies:
- **macOS:** `AXButton`, `AXTextField`, `AXScrollArea`, etc.
- **Linux (AT-SPI2):** `"push button"`, `"entry"`, `"frame"`, `"panel"`, etc.
- **Windows (UI Automation):** `UIA_ButtonControlTypeId`, `UIA_EditControlTypeId`, etc.

The `normalizer` module decouples agent perception from host OS variations by mapping raw roles into canonical `Role` variants defined in `docs/api/schema.md` §3.

## Conformance Rule: Requirement R3 (No Silent Omission)

- **R3.1:** Every OS-specific role maps to exactly one member of the unified `Role` enum.
- **R3.2:** An unrecognized role maps to the closest unified role, or to `Role::Generic` — and emits a warning.
- **R3.3:** A node is **never dropped** because its role was unrecognized.
- **R3.4:** The controller receives an identical schema on every platform.

## Architecture

Platform-specific role tables are kept isolated in table modules (`tables/linux.rs`, `tables/macos.rs`, `tables/windows.rs`).

## Testing

```bash
cargo test -p normalizer
```
Tests verify exact table lookups, casing variants, prefix stripping, and strict adherence to R3.2 / R3.3 (fallback to `Role::Generic` without dropping nodes).
