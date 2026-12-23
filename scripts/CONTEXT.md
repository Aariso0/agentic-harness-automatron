# scripts/

Repository build and release helpers.

| File | Purpose |
|---|---|
| `release-metadata.sh` | Prints `[release] name` or `[release] version` from the root `release.toml` |
| `sync-version.sh` | Stamps the `release.toml` version into the Cargo manifests before a release build |

`sync-version.sh` is the only writer of manifest versions. See
[D33](../docs/adr/0033-release-metadata-lives-in-release-toml.md) and
[`../docs/operations/release.md`](../docs/operations/release.md).
