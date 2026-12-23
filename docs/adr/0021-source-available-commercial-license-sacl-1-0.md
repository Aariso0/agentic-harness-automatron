# 0021: Source-available commercial license (SACL 1.0)

- Status: accepted
- Date: 2026-12-09

## Context

_Settled by: the distribution model, recorded 2026-12-09._

The project needs public source visibility and non-commercial reuse without
granting commercial rights. SACL 1.0 states that split directly, keeps
copyright with the Licensor, and keeps the existing dependency policy workable.
It is not an OSI open-source license, and the documentation must not call it
one.

## Decision

The project is released under the **Automatron Source-Available Commercial
License (SACL) 1.0** (`LicenseRef-SACL-1.0`). The full text is the root
[`LICENSE`](../../LICENSE).

SACL 1.0 permits the public to view, download, use, modify, and share the
source for non-commercial purposes. It reserves commercial use — selling,
commercial distribution, paid hosting, and incorporation into commercial
products — to the Licensor, Aaditya Soni. It names the Authorized Team Members
who may develop and contribute, and it preserves all third-party rights.

The old `LicenseRef-Proprietary` notice is superseded. Every workspace manifest
that inherited it now declares `LicenseRef-SACL-1.0`.

Third-party notices and full license texts are collected in
[`THIRD_PARTY_LICENSES/`](../../THIRD_PARTY_LICENSES/README.md): 182 resolved Rust
crates, the Python requirements, and Qt 6.

## Alternatives considered

- **Stay `LicenseRef-Proprietary`.** Simplest, but grants the public nothing;
  the source-available model was the requested change.
- **A standard OSI license (MIT/Apache-2.0).** Grants commercial rights the
  Licensor does not want to give away.
- **A copyleft license (GPL/AGPL).** Forces source disclosure on distributors
  and conflicts with the commercial model.

## Consequences

- The repository is publicly viewable and non-commercially usable, but not
  open source. Docs and package metadata must say "source-available", never
  "open source".
- Commercial use requires a separate written grant from the Licensor.
- `THIRD_PARTY_LICENSES/` is a shipping artifact, not an optional folder.
- The MPL-2.0 `option-ext` dependency and the Qt LGPL-3.0 option are recorded
  exceptions; neither is relicensed by SACL.
- The `LicenseRef-Proprietary` identifier remains only in historical chat
  notes and old commits; it must not be reintroduced in manifests or docs.
