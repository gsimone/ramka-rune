# FIDELITY-REPORT

Owner: F-SIGNOFF. How close the port is to ramka.dev on desktop Chrome, measured on 2026-12-04 with the L-COMPARE
tooling (`tools/live/README.md`). Every number below comes from these runs; the raw data is in
`tools/live/report/summary.json` (latest), `tools/live/report/baseline-summary.json` (first comparator run),
`tools/live/report/index.html` (per-scenario plots) and `tools/live/report/pixels/` (screenshots, scores).

## Summary

- 55 scenarios × 2 lanes. **Strict gate** (PLAN §7.4 tolerances with a one-frame allowance, no discrete
  mismatch) on the web lane: **8 / 55** pass — GES-156-wheel-notch-40, GES-156-wheel-notch-100-back,
  FID-wheel-edge-start-desk, FID-wheel-edge-end-desk, GES-V4a-drag-0.4-pixel, GES-V4a-drag-0.6-pixel,
  GES-152-edge-pixel, UI-202-tab-order.
- **Shape gate** (same tolerances after the best constant latency shift, discrete timing not gated): **14 / 55** —
  the 8 above plus MOR-close-escape-0, FID-escape-narrow, FID-close-button-desk, CLS-003-reduced-motion-close,
  UI-006-arrow-right, UI-208-escape-ring.
- The rest fail mainly on (a) the port reacting 1–5 frames earlier than ramka.dev (its main thread stalls),
  (b) browser-native scroll physics the port approximates (fling start, wheel snap retargeting), (c) opacity
  timing of chrome/trigger fades tied to (a). The behaviour (which slide, open/closed, dismiss vs snap back,
  focus target, zoom level) matches in every scenario except the reduced-motion backdrop and the element a mouse press on the media focuses (dialog layer vs Content, no ring either way).

## Method

- **Reference:** 57 recordings of https://ramka.dev in Playwright Chromium 159 (headless, CDP input, the scenarios
  in `tools/live/scenarios/`; 55 used here). Narrow (412 × 839) touch scenarios that open or close the lightbox use a
  desktop user agent (`*-narrow`): the Pixel 7 emulation sends an Android UA, which takes ramka's Android-Blink
  morph path, and the reference engine is desktop Chrome (docs/DECISIONS.md).
- **Web lane:** the Rune web build (`scripts/web.sh`, WebGPU) in the same browser, same viewport/DPR/scheme, the same
  CDP input sequence and timing. Morph scenarios ran three times; the median run is reported.
- **Headless lane:** the same steps replayed through Rune's in-process `Runtime` (`demo/examples/replay.rs`, 60 Hz
  virtual clock). CDP synthesised gestures (`synthesizeScrollGesture`) have no equivalent there and are skipped.
- **Time base:** `t = 0` is the first input event the page saw; each side is stamped with its frame time
  (ramka.dev: rAF timestamp; port: lightbox clock mapped onto `performance.now()`).
- **Metrics** (per scenario, max over channels; positions in CSS px, opacity 0–1):
  - *px ±1f / opacity ±1f*: max |port − live| at the live frame times, allowing a one-frame time shift.
    Channels: carousel scroll offset, active item's on-screen box (`item_rect`, includes track, zoom and pull),
    zoom matrix, strip track, flight rect (endpoint-normalised when the two pages put the tile elsewhere),
    backdrop/content/chrome/placard/strip/trigger opacities, pull/zoom progress.
  - *latency-aligned px*: the same error after the single time shift (±66 ms) that best aligns the two traces;
    *latency ms* is that shift (negative = the port reacts earlier). For morph scenarios both traces are aligned on
    the flight's first moving frame and the latency is the input → morph delay difference.
  - *discrete mismatches*: index / open / focus / disabled / hidden-tile changes present on one side only.
  - Tolerances (PLAN §7.4): 0.5 px (carousel motion: 2 % of the slide stride, 8.05 px desk / 8.64 px narrow),
    opacity 0.01, discrete events one frame (16.7 ms).
- *Before* = the first comparator run (commit eda29fb, comparator v1: sample-time stamps, no latency alignment, Pixel
  UA for narrow morphs); *after* = commit of this report. Part of the before → after change is the comparator
  getting more accurate (frame-time stamps, close ghost = page focus, desktop UA), the rest are the port fixes
  listed below.

## Fixes made in this pass

1. **Web raw input order** (`crates/ramka/src/raw_web.rs`): the pointer-type/timestamp tap ran *after* Rune's own
   canvas handlers, so every web pointer down/up used the previous event's timestamp. Visible as a pull snap-back
   that finished on its first frame (`GES-V6-pull-90` web: item 94 px → 4.4 px).
2. **Strip scrub start** (`crates/ramka-core/src/strip.rs`): ramka's `track.animate()` is pending until the next
   frame, which shows the from value; the port started the curve at the click time (`UI-110`, `FID-thumb-click`).
3. **Layout toggle crossfade** (UI-710): the 250 ms plus-lighter crossfade from the outgoing frame and the strip dock
   re-fade (`UI-710-layout-toggle` opacity 1.00 → 0.12).
4. Comparator/trace corrections that changed numbers but not the port: close ghost reported as page focus, frame-time
   stamps, endpoint-normalised flights, desktop-UA narrow variants, the cursor moved to the wheel point (CDP
   wheels do not move Rune's pointer, which anchors Ctrl+wheel zoom).

## Per-scenario errors (motion and geometry)

| group | scenario | web px ±1f before → after | web px latency-aligned | web opacity ±1f before → after | latency ms | discrete mismatches | headless px ±1f / opacity |
|---|---|---|---|---|---|---|---|
| morph | MOR-open-click-0 | 3.82 → 0.30 | 0.30 | 0.11 → 0.09 | -86.50 | 0 | 0.24 / 0.03 |
| morph | MOR-open-tap-narrow | – → 0.43 | 0.43 | – → 0.22 | -74.40 | 0 | 0.22 / 0.19 |
| morph | MOR-close-escape-0 | 13.93 → 3.04 | 3.04 | 0.00 → 0.00 | -27.30 | 1 | 0.05 / 0.00 |
| morph | FID-escape-narrow | – → 3.81 | 3.81 | – → 0.00 | -34.40 | 1 | 0.06 / 0.00 |
| morph | FID-close-button-desk | 11.03 → 2.48 | 2.48 | 0.00 → 0.00 | -26.50 | 1 | 0.60 / 0.00 |
| morph | EMU-006-close-far | 326 → 2.23 | 2.23 | 0.05 → 0.04 | -16.60 | 7 | 1.55 / 0.00 |
| morph | OPN-reduced-motion-open | 0.00 → 0.00 | 0.00 | 0.41 → 0.61 | 44.00 | 0 | 0.00 / 0.67 |
| morph | CLS-003-reduced-motion-close | 0.00 → 0.00 | 0.00 | 0.00 → 0.00 | 0.00 | 1 | 0.00 / 0.00 |
| navigation | UI-006-arrow-right | 1.58 → 1.04 | 0.66 | 0.05 → 0.04 | -2.00 | 1 | 0.37 / 0.00 |
| navigation | FID-thumb-click-desk | 6.93 → 8.20 | 1.07 | 0.05 → 0.06 | 14.00 | 2 | 4.55 / 0.02 |
| navigation | UI-110-key-repeat | 131 → 124 | 168 | 0.21 → 0.06 | -2.00 | 20 | 882 / 0.01 |
| wheel | GES-156-wheel-notch-40 | 1.40 → 6.25 | 8.25 | 0.00 → 0.00 | -18.00 | 0 | 8.11 / 0.00 |
| wheel | GES-156-wheel-notch-100 | 19.59 → 20.04 | 20.47 | 0.00 → 0.00 | 4.00 | 0 | 19.44 / 0.00 |
| wheel | GES-156-wheel-notch-100-back | 3.77 → 3.26 | 20.27 | 0.00 → 0.00 | -4.00 | 0 | 19.60 / 0.00 |
| wheel | GES-156-wheel-notch-250 | 254 → 252 | 51.03 | 0.26 → 0.08 | -10.00 | 0 | 51.03 / 0.29 |
| wheel | GES-156-wheel-notch-600 | 399 → 107 | 108 | 0.26 → 0.37 | 14.00 | 0 | 106 / 0.39 |
| wheel | GES-156-wheel-3notches | 352 → 145 | 45.44 | 0.41 → 0.44 | 26.00 | 0 | 146 / 0.46 |
| wheel | UI-711-wheel-1000 | 924 → 0.69 | 97.76 | 0.33 → 0.39 | 0.00 | 0 | 97.22 / 0.43 |
| wheel | GES-154-trackpad-stream | 371 → 85.02 | 38.59 | 0.39 → 0.51 | 36.00 | 0 | 35.02 / 0.39 |
| wheel | GES-154-trackpad-stream-small | 116 → 46.59 | 20.57 | 0.00 → 0.00 | 66.00 | 0 | 18.41 / 0.00 |
| wheel | GES-154-trackpad-long | 434 → 227 | 88.07 | 0.94 → 0.98 | 50.00 | 0 | 89.34 / 0.94 |
| wheel | FID-trackpad-back-desk | 299 → 150 | 147 | 0.00 → 0.00 | 24.00 | 3 | 39.01 / 0.40 |
| wheel | FID-wheel-edge-start-desk | 0.00 → 0.00 | 0.00 | 0.00 → 0.00 | 0.00 | 0 | 0.00 / 0.00 |
| wheel | FID-wheel-edge-end-desk | 0.34 → 0.34 | 0.34 | 0.00 → 0.00 | 0.00 | 0 | 0.34 / 0.00 |
| wheel | GES-154-synth-mouse-gesture | 39.84 → 30.36 | 29.32 | 0.01 → 0.01 | -18.00 | 0 | 403 / 0.00 |
| touch | GES-V1-swipe | 32.67 → 41.08 | 20.02 | 0.19 → 0.28 | -30.00 | 0 | 62.03 / 0.04 |
| touch | GES-V4b-flick-300-pixel | 27.81 → 20.88 | 22.72 | 0.81 → 0.82 | 0.00 | 0 | 39.46 / 0.73 |
| touch | GES-V4b-flick-800-pixel | 21.28 → 18.14 | 28.84 | 0.83 → 0.81 | 18.00 | 0 | 29.60 / 0.44 |
| touch | GES-V4b-flick-2000-pixel | 31.11 → 23.15 | 24.26 | 0.67 → 0.55 | -10.00 | 0 | 40.28 / 0.17 |
| touch | GES-V4b-flick-4000-pixel | 115 → 135 | 57.15 | 0.42 → 0.45 | -2.00 | 0 | 75.00 / 0.38 |
| touch | GES-V4b-flick-800-desk | 12.19 → 9.54 | 23.91 | 0.02 → 0.02 | 0.00 | 0 | 28.22 / 0.02 |
| touch | GES-V4a-drag-0.4-pixel | 6.66 → 4.59 | 8.25 | 0.00 → 0.00 | -2.00 | 0 | 6.06 / 0.00 |
| touch | GES-V4a-drag-0.6-pixel | 26.52 → 7.43 | 21.99 | 0.44 → 0.01 | 0.00 | 0 | 7.43 / 0.00 |
| touch | GES-V4c-reverse-pixel | 71.81 → 71.81 | 74.11 | 0.68 → 0.43 | 14.00 | 0 | 432 / 0.43 |
| touch | GES-152-edge-pixel | 0.26 → 0.26 | 0.26 | 0.00 → 0.00 | 0.00 | 0 | 0.01 / 0.00 |
| touch | GES-155-interrupt-pixel | 117 → 121 | 126 | 0.61 → 0.52 | 40.00 | 0 | 180 / 0.06 |
| zoom | GES-V8-double-click-desk | 2.48 → 5.91 | 1.14 | 0.05 → 0.06 | 10.00 | 1 | 4.26 / 0.02 |
| zoom | FID-dblclick-zoom-out-desk | 8.93 → 3.95 | 2.01 | 0.08 → 0.16 | 16.00 | 1 | 5.60 / 0.02 |
| zoom | GES-V8-double-tap-pixel | 75.08 → 60.30 | 0.66 | 0.27 → 0.21 | 36.00 | 0 | 10.85 / 0.11 |
| zoom | GES-V8-ctrl-wheel-pinch | 31573918 → 102 | 102 | 0.25 → 0.03 | 0.00 | 0 | 102 / 0.00 |
| zoom | FID-pan-coast-desk | 6.91 → 3.59 | 16.00 | 0.08 → 0.09 | 16.00 | 1 | 8.00 / 0.02 |
| zoom | FID-pan-coast-pixel | 60.20 → 93.44 | 62.60 | 0.21 → 0.32 | 46.00 | 0 | 29.55 / 0.15 |
| zoom | GES-V8-plus-keys | 12.46 → 9.75 | 9.75 | 0.02 → 0.01 | 0.00 | 0 | 8.29 / 0.02 |
| zoom | FID-zoom-buttons-desk | 3.90 → 12.23 | 3.24 | 0.05 → 0.06 | 10.00 | 0 | 13.62 / 0.03 |
| zoom | AT-F09-zoom-in-disable-focus | 20.72 → 15.54 | 6.07 | 0.07 → 0.06 | 10.00 | 0 | 16.51 / 0.03 |
| pull | GES-V6-pull-90 | 1.83 → 4.44 | 17.15 | 0.04 → 0.01 | -10.00 | 0 | 2.96 / 0.83 |
| pull | GES-V6-pull-110-narrow | – → 16.01 | 16.01 | – → 0.01 | -24.20 | 1 | 16.25 / 0.01 |
| pull | GES-V6-flick-30-narrow | – → 19.90 | 19.90 | – → 0.97 | -55.10 | 1 | 20.28 / 0.93 |
| pull | UI-700-pull-release-100 | 14.27 → 14.61 | 16.32 | 0.05 → 0.16 | 14.00 | 0 | 1.98 / 0.03 |
| pull | UI-700-pull-reverse-midflight | 5.01 → 4.77 | 6.81 | 0.26 → 0.32 | 24.00 | 0 | 0.73 / 0.03 |
| pull | GES-850-wheel-pull | 12.27 → 11.96 | 9.18 | 0.36 → 0.37 | 26.00 | 0 | 0.51 / 0.01 |
| pull | GES-850-wheel-pull-dismiss | 10.37 → 44.99 | 44.99 | 0.01 → 0.00 | -7.00 | 1 | 15.30 / 0.20 |
| keys | UI-202-tab-order | 0.00 → 0.00 | 0.00 | 0.00 → 0.00 | 0.00 | 0 | 0.00 / 0.00 |
| keys | UI-208-escape-ring | 6.19 → 0.83 | 0.83 | 0.00 → 0.00 | -30.90 | 1 | 0.08 / 0.00 |
| keys | UI-710-layout-toggle | 0.00 → 0.00 | 0.00 | 1.00 → 0.12 | 24.00 | 0 | 0.00 / 0.03 |

Reading the table:

- **Morph** (open, close, far close, Escape, Close button): flight shapes match within 0.05–1.6 px headless and
  0.3–3.8 px on the web after aligning the start; pull dismisses 16–45 px; the port starts the open morph 74–87 ms earlier
  (ramka.dev stalls its main thread for React + image `decode()` before the View Transition; the port's photos are
  decoded at startup) and the close morph 26–34 ms earlier. Reduced-motion open differs (backdrop, see
  DEVIATIONS OPN-020).
- **Keys, arrows, thumbnails, Tab order, edges**: within tolerance (UI-202 identical focus order and wrap; edge
  clamps 0–0.34 px). Held-arrow key repeat drifts on the strip (124 px): each repeat restarts the scrub, and
  ramka.dev's restarts land a frame later than the port's.
- **Wheel**: single notches ≤ 20 px (one-frame earlier application); large single wheels and fast notch sequences
  45–110 px mid-snap (Chrome retargets its snap animation while the delta is applied; not modelled); phase-less
  CDP streams are compared only while they drive the scroll (Chrome under CDP never snaps them).
- **Touch**: slow drags pass; flicks 18–135 px, all in the first 2–4 frames after release (Chrome's fling start),
  then the snap tail matches within a few px; interrupt-and-hold 121 px.
- **Zoom**: double click/tap, zoom buttons and Enter-on-button match within 0.7–6 px after latency alignment
  (ramka.dev starts the zoom 10–36 ms later); `+`/`-` keys 9.75 px (8.3 headless); Ctrl+wheel pinch overshoot reaches the same 1.3·10⁵ scale and settles at the same pose (the
  102 content-px residual is the time offset of an exponential blow-up); touch pan coast differs (37–63 px).
- **Pull**: slow pull + snap-back 2–5 px (±1f, both lanes), the short-pull release 2 px headless / 15 px web; the
  same dismiss/snap-back decision in every scenario; dismiss flights 16–45 px; wheel pull progress lags ~2 frames
  (0.37).

## Pixel gates

`node tools/live/pixels.mjs`: ramka.dev and the Rune web build in the same state, viewport and scheme at DPR 2;
per region SSIM (luma, 8×8 windows; 1 = identical) / mean absolute RGB difference (0–255). Side-by-side images:
`tools/live/report/pixels/<state>-<viewport>-<scheme>.side.jpg` (live left, port right, regions outlined).

| state | viewport | scheme | region SSIM / mean abs RGB diff |
|---|---|---|---|
| home | 1280x720 | light | tiles 0.884 / 6.0 |
| open | 1280x720 | light | close 0.994 / 4.0; zoom_capsule 0.966 / 6.1; layout_toggle 0.993 / 3.8; icon_close 0.998 / 6.4; icon_zoom_in 0.991 / 7.8; caption 0.860 / 11.1; strip 0.977 / 1.8; media 0.698 / 7.8 |
| zoomed | 1280x720 | light | close 0.996 / 0.8; zoom_capsule 0.973 / 1.7; layout_toggle 1.000 / 0.0; icon_close 1.000 / 0.9; icon_zoom_in 0.992 / 2.9; caption 0.544 / 17.7; strip 0.771 / 6.6; media 0.723 / 7.3 |
| pull | 1280x720 | light | close 1.000 / 0.0; zoom_capsule 1.000 / 0.0; layout_toggle 1.000 / 0.0; icon_close 1.000 / 0.0; icon_zoom_in 1.000 / 0.0; caption 0.688 / 10.8; strip 0.569 / 40.4; media 0.774 / 6.3 |
| tooltip | 1280x720 | light | close 0.994 / 3.8; zoom_capsule 0.966 / 6.1; layout_toggle 0.993 / 3.8; icon_close 0.998 / 6.2; icon_zoom_in 0.991 / 7.8; caption 0.860 / 11.1; strip 0.977 / 1.8; media 0.698 / 7.8; tooltip 0.934 / 5.2 |
| focus | 1280x720 | light | close 0.995 / 4.1; zoom_capsule 0.966 / 6.1; layout_toggle 0.993 / 3.8; icon_close 0.998 / 6.4; icon_zoom_in 0.991 / 7.8; caption 0.860 / 11.1; strip 0.977 / 1.8; media 0.698 / 7.8 |
| home | 1280x720 | dark | tiles 0.878 / 5.9 |
| open | 1280x720 | dark | close 0.878 / 8.0; zoom_capsule 0.837 / 10.7; layout_toggle 0.918 / 6.7; icon_close 0.838 / 14.3; icon_zoom_in 0.939 / 13.9; caption 0.813 / 14.1; strip 0.976 / 1.9; media 0.698 / 7.9 |
| zoomed | 1280x720 | dark | close 0.994 / 1.0; zoom_capsule 0.992 / 0.9; layout_toggle 1.000 / 0.0; icon_close 0.992 / 1.8; icon_zoom_in 0.991 / 3.1; caption 0.544 / 17.7; strip 0.771 / 6.6; media 0.724 / 7.3 |
| pull | 1280x720 | dark | close 1.000 / 0.0; zoom_capsule 1.000 / 0.0; layout_toggle 1.000 / 0.0; icon_close 1.000 / 0.0; icon_zoom_in 1.000 / 0.0; caption 0.688 / 10.8; strip 0.459 / 42.1; media 0.775 / 6.3 |
| tooltip | 1280x720 | dark | close 0.958 / 7.9; zoom_capsule 0.837 / 10.7; layout_toggle 0.918 / 6.7; icon_close 0.950 / 14.1; icon_zoom_in 0.939 / 13.9; caption 0.813 / 14.1; strip 0.976 / 1.9; media 0.698 / 7.9; tooltip 0.952 / 4.1 |
| focus | 1280x720 | dark | close 0.885 / 8.2; zoom_capsule 0.837 / 10.7; layout_toggle 0.918 / 6.7; icon_close 0.838 / 14.3; icon_zoom_in 0.939 / 13.9; caption 0.813 / 14.1; strip 0.976 / 1.9; media 0.699 / 7.9 |
| home | 412x839 | light | tiles 0.911 / 5.4 |
| open | 412x839 | light | close 0.996 / 0.5; icon_close 1.000 / 0.1; caption 0.860 / 11.1; strip 0.985 / 1.5; media 0.887 / 4.0 |
| zoomed | 412x839 | light | close 1.000 / 0.7; icon_close 1.000 / 0.7; caption 0.872 / 7.8; strip 0.827 / 7.2; media 0.853 / 5.5 |
| pull | 412x839 | light | close 0.797 / 3.7; icon_close 0.649 / 7.1; caption 0.791 / 50.0; strip 0.527 / 69.4; media 0.865 / 4.5 |
| tooltip | 412x839 | light | close 0.995 / 0.6; icon_close 1.000 / 0.1; caption 0.860 / 11.1; strip 0.985 / 1.5; media 0.887 / 4.0; tooltip 0.935 / 5.0 |
| focus | 412x839 | light | close 0.996 / 0.7; icon_close 1.000 / 0.1; caption 0.860 / 11.1; strip 0.985 / 1.5; media 0.887 / 4.0 |
| home | 412x839 | dark | tiles 0.908 / 5.4 |
| open | 412x839 | dark | close 0.981 / 1.8; icon_close 0.979 / 2.9; caption 0.813 / 14.1; strip 0.982 / 1.6; media 0.887 / 4.0 |
| zoomed | 412x839 | dark | close 1.000 / 0.7; icon_close 1.000 / 0.7; caption 0.871 / 7.8; strip 0.826 / 7.2; media 0.852 / 5.5 |
| pull | 412x839 | dark | close 0.483 / 9.4; icon_close 0.128 / 18.3; caption 0.052 / 88.5; strip 0.128 / 58.3; media 0.866 / 4.6 |
| tooltip | 412x839 | dark | close 0.993 / 2.3; icon_close 0.994 / 3.8; caption 0.813 / 14.1; strip 0.982 / 1.6; media 0.887 / 4.0; tooltip 0.950 / 4.0 |
| focus | 412x839 | dark | close 0.980 / 2.1; icon_close 0.979 / 2.9; caption 0.813 / 14.1; strip 0.982 / 1.6; media 0.887 / 4.0 |

Notes:

- **Chrome buttons and icons** (close, zoom capsule, layout toggle and their glyphs) score 0.97–1.00 in light mode;
  dark mode 0.84–0.94 at rest (the dark glass lacks `saturate(1.5)` and its fill/ring differ slightly), ≥ 0.99 when
  zoomed (opaque chrome).
- **Tooltip** 0.93–0.95: same text, size and placement; Rune's triangle arrow and text rasterisation differ.
- **Caption** 0.81–0.87 and the **homepage tiles** 0.88–0.91: text antialiasing and image resampling (Rune's GPU
  sampler vs Chrome's high-quality downscale); **media** 0.70–0.89 for the same reason (the photo is downscaled from
  2–3× its size).
- **Mid-pull** chrome/caption/strip regions are not meaningful: the chrome is faded out and the translucent backdrop
  shows the page behind, which is the gallery section only in the port and the hero on ramka.dev (UI-600).
- **Focus ring** state (Tab to Close at 1280, ring visible): the Close region scores 0.995 (light) / 0.885 (dark); at 412 0.996 / 0.980.

## What still differs

See docs/DEVIATIONS.md for the full list with spec ids. In plain language:

- Rune cannot snapshot a view, so the morph and the layout crossfade redraw their endpoints instead of using
  frozen pictures, and the flight's elliptical corner radii are drawn as circles.
- The frosted glass buttons have the blur but not the extra colour saturation of ramka's glass; tooltips have a
  plain triangle arrow and no slide-in.
- The port reacts sooner than ramka.dev (no main thread to stall): the open morph starts ~80 ms earlier, other
  discrete reactions 1–2 frames earlier; the active slide index flips one frame earlier during scrolls.
- Some browser-native scroll physics are approximations: the first frames of a touch fling, wheel snaps that
  retarget mid-animation, and the snap after a trackpad gesture with momentum.
- Touch pinch is synthesised from Rune's two-finger magnify events (no raw touches), touch pan coast differs, and
  physical trackpad/touch hardware has not been recorded (CDP cannot synthesise phases or momentum).
- Reduced-motion open fades the backdrop that ramka.dev shows at once; per-slide zoom props are not wired
  (homepage unaffected); the Mini fixture's text field is not rendered.
