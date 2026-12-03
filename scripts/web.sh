#!/usr/bin/env bash
# Web build of the demo (RUNE-NOTES §12): Rune's web-build.sh, then copy the photo assets.
# Needs: rustup target wasm32-unknown-unknown; cargo install wasm-bindgen-cli --version 0.2.129 --locked
# Usage: scripts/web.sh [--dev|--opt] [--watch] ; serve with: python3 -m http.server 8000 -d target/web
set -euo pipefail
cd "$(dirname "$0")/.."
RUNE="${RUNE:-/Users/gsimone/Projects/00.Anomaly/rune}"
if [ ! -x "$RUNE/scripts/web-build.sh" ]; then
  echo "web.sh: set RUNE to a Rune checkout at rev cbe95190fa10cd69a309ffa26fa9ed92f47721e7" >&2
  exit 1
fi
"$RUNE/scripts/web-build.sh" ramka-demo --out target/web "$@"
mkdir -p target/web/assets
cp -R demo/assets/. target/web/assets/
echo "web.sh: target/web ready (python3 -m http.server 8000 -d target/web)"
