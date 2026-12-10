#!/usr/bin/env sh
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
VERSION=$(tr -d '\r\n' < "$ROOT/VERSION")

case "$VERSION" in
  ''|*[!0-9A-Za-z.+-]*)
    printf 'invalid VERSION: %s\n' "$VERSION" >&2
    exit 1
    ;;
esac

sed -i "s/^version = \".*\"$/version = \"$VERSION\"/" "$ROOT/Cargo.toml"

for manifest in "$ROOT"/crates/*/Cargo.toml; do
  if [ -f "$manifest" ]; then
    sed -i "s/^version = \".*\"$/version = \"$VERSION\"/" "$manifest"
  fi
done

printf '%s\n' "$VERSION"
