#!/bin/sh
set -eu

cd "$(dirname "$0")/.."

cargo build --locked
./target/debug/automatron-ui --toggle &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT INT TERM

sleep 2

output="${1:-/tmp/opencode/automatron-ui.png}"
mkdir -p "$(dirname "$output")"
if command -v grim >/dev/null 2>&1; then
  grim "$output"
elif command -v gnome-screenshot >/dev/null 2>&1; then
  gnome-screenshot -f "$output"
else
  echo "no screenshot tool found; install grim or gnome-screenshot" >&2
  exit 1
fi

echo "captured $output"
