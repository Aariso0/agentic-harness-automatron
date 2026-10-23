# `crates/ui-introspection/tests` — Integration Tests

Tests that take the crate as an **external user** — they see only the public API.

---

## Two kinds, and the difference matters

| Kind | Lives | Can see |
|---|---|---|
| Unit tests | beside the code, `#[cfg(test)]` mod | private items, internal invariants |
| **Integration tests** | here | **the public API, and nothing else** |

The restriction is the point.

If a requirement can only be satisfied by reaching into private internals, then
**the requirement is wrong** — the public API is what consumers actually get. An
integration test that fails for that reason has found a design defect, not a
missing `pub`.

---

## Contents

| Folder | Holds |
|---|---|
| [`conformance/`](conformance/CONTEXT.md) | One named test per requirement in [`docs/requirements.md`](../../../docs/requirements.md) |

Unit tests belong beside the code they cover, not here.

---

## Rules

1. **No display. No network.** If a test needs either, it belongs in the platform
   smoke suite, which is explicitly *not* a default test run.
2. **Use the fixture backend.** `fixture-backend` exists for exactly this.
3. **Assert on structure, not volatile values.** Never assert a node count
   against a real desktop; assert *shape*.
4. **One requirement per file.** The file name is the requirement id, so a failing
   test names the requirement it broke without anyone looking it up.
5. **A removed or weakened assertion is a finding, not a fix.** If a test is
   wrong, fix the test and record why in
   [`docs/decisions.md`](../../../docs/decisions.md).

---

## Running

```bash
cargo test -p ui-introspection                              # unit + integration
cargo test -p ui-introspection --features fixture-backend    # same, explicitly
```

The fixture backend is a **real feature**, not `cfg(test)`, so the server and CLI
can be exercised in CI too — the pipeline is worth testing end to end, not just
its parts.