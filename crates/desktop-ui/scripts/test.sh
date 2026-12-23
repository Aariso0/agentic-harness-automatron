#!/bin/sh
set -eu

cd "$(dirname "$0")/.."

cargo test --locked --all-targets
node --test web/render.test.mjs
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
sh scripts/check-tree.sh
