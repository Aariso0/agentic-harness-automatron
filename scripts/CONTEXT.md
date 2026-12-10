# scripts/

Repository build and release helpers.

| File | Purpose |
|---|---|
| `sync-version.sh` | Stamps the root `VERSION` into the Cargo manifests before a release build |

The script is the only writer of manifest versions. See
[D31](../docs/decisions/0031-version-file-drives-releases.md) and
[`../docs/release.md`](../docs/release.md).
