#!/usr/bin/env bash
# Workspace gate (PLAN §5.1, §7.5): fmt, clippy, core/ramka/demo/acceptance tests, native + wasm32 checks.
set -euo pipefail
cd "$(dirname "$0")/.."

echo "== fmt"
cargo fmt --all -- --check

echo "== clippy (native)"
cargo clippy --workspace --all-targets -- -D warnings

echo "== ramka-core tests"
cargo test -p ramka-core

echo "== ramka, demo and acceptance tests"
cargo test -p ramka -p ramka-demo -p ramka-acceptance

echo "== check native workspace"
cargo check --workspace --all-targets

echo "== check wasm32"
cargo check -p ramka-core -p ramka -p ramka-demo --target wasm32-unknown-unknown
cargo clippy -p ramka -p ramka-demo --target wasm32-unknown-unknown -- -D warnings

echo "check.sh: OK"
