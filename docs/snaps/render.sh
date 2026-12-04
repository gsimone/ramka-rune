#!/usr/bin/env bash
# Renders the docs/snaps PNGs with the demo's headless snapshot lane (Rune `--snap`, light theme, scale 1).
# Images are uploaded over the first ~3 s of virtual time, so every interaction starts at t = 3 s.
set -euo pipefail
cd "$(dirname "$0")/../.."
cargo build -q -p ramka-demo
B=target/debug/ramka-demo
S=docs/snaps
C="--scale 1 --theme light"
$B --snap $S/home-1280x720.png $C --at 4.0 --size 1280x720 &
$B --snap $S/home-412x839.png $C --at 4.0 --size 412x839 &
$B --snap $S/open-1280x720.png $C --at 4.8 --size 1280x720 --script $S/scripts/open-1280.json &
$B --snap $S/open-412x839.png $C --at 4.8 --size 412x839 --script $S/scripts/open-412.json &
# Mid-morph: 180 ms after the click (≈ half of the 360 ms default preset).
$B --snap $S/morph-mid-1280x720.png $C --at 3.18 --size 1280x720 --script $S/scripts/open-1280.json &
$B --snap $S/zoomed-1280x720.png $C --at 5.8 --size 1280x720 --script $S/scripts/zoom-1280.json &
$B --snap $S/pull-mid-1280x720.png $C --at 4.9 --size 1280x720 --scene pull &
wait
