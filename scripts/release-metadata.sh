#!/usr/bin/env sh
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
FILE=$ROOT/release.toml
FIELD=${1:-version}

case "$FIELD" in
  name|version) ;;
  *)
    printf 'usage: %s [name|version]\n' "$0" >&2
    exit 2
    ;;
esac

VALUE=$(
  sed -n '/^\[release\]$/,/^\[/p' "$FILE" \
    | sed -n "s/^$FIELD[[:space:]]*=[[:space:]]*\"\([^\"]*\)\".*/\1/p" \
    | head -n 1
)

if [ -z "$VALUE" ]; then
  printf 'release.toml: missing [release] %s\n' "$FIELD" >&2
  exit 1
fi

printf '%s\n' "$VALUE"
