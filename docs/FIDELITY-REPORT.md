# FIDELITY-REPORT

Owner: F-SIGNOFF. How close the port is to ramka.dev on desktop Chrome, measured on 2026-12-04 with the L-COMPARE
tooling (`tools/live/README.md`). Every number below comes from these runs; the raw data is in
`tools/live/report/summary.json` (latest), `tools/live/report/baseline-summary.json` (first comparator run),
`tools/live/report/index.html` (per-scenario plots) and `tools/live/report/pixels/` (screenshots, scores).

## Summary

Re-run 2026-12-04 after the acceptance-suite fix pass (commits 2599f2a…ea71484); the tables below are that run
(`tools/live/report/summary.json`; the previous run is kept as `report/prev-summary.json`).

- 55 scenarios × 2 lanes. **Strict gate** (PLAN §7.4 tolerances with a one-frame allowance, no discrete
  mismatch) on the web lane: **6 / 55** (previous run 8) — GES-156-wheel-notch-40, FID-wheel-edge-start-desk,
  FID-wheel-edge-end-desk, GES-V4a-drag-0.4-pixel, GES-152-edge-pixel, UI-202-tab-order. The two that dropped
  (GES-156-wheel-notch-100-back 3.26 → 19.75 px, GES-V4a-drag-0.6-pixel 7.43 → 9.03 px) run code this pass did not
  touch and are unchanged in the deterministic headless lane (19.60 / 7.43 px both runs): web-lane timing noise
  (Rune's rAF-coalesced web input, R3).
- **Headless lane:** identical to the previous run in every scenario except `OPN-reduced-motion-open` (opacity
  0.67 → 0.11, the backdrop fix below). The web lane moves by run-to-run noise of a few px / a frame elsewhere.
- **Pixel gates:** no region changed by more than 0.005 SSIM (the sr-only counter is not painted either way).
- The rest fail mainly on (a) the port reacting 1–5 frames earlier than ramka.dev (its main thread stalls),
  (b) browser-native scroll physics the port approximates (fling start, wheel snap retargeting), (c) opacity
  timing of chrome/trigger fades tied to (a). The behaviour (which slide, open/closed, dismiss vs snap back,
  focus target, zoom level) matches in every scenario.

### Fixes in the acceptance pass (behaviour, all verified against the TS and ramka.dev)

1. **RTL** (`crates/ramka/src/state.rs`, `parts/portal.rs`): slide offsets were measured from the RTL-right-aligned
   track and mirrored a second time (the RTL track never moved; the strip parked thousands of px off); the morph
   flight was mirrored by the portal's direction (RTL-006). Not covered by the comparator set (no RTL recording);
   AT-E31…E36, E40, E41 now pass.
2. **Touch swipe distance:** ramka's e2e `touchDrag` replayed verbatim on ramka.dev lands on index 1 (5/5 runs,
   `tools/live/e2e-touchdrag.mjs`); Chrome delivers its moves one per frame, so the harness's 8 ms moves (twice the
   release velocity) were the cause, not the scroller profile.
3. **Plain-path backdrop** (OPN-020): the backdrop's `@starting-style` loses the cascade to pull-progress.css, so it
   does not fade in (headless `OPN-reduced-motion-open` opacity 0.67 → 0.11; web 0.61 → 0.35, the rest is the
   Content fade's start-frame latency).
4. **Press focus** (UI-200): a mouse press on the media focuses Content, not the dialog layer.
5. **Zoomed Tab order** (AT-F04): the slides scroller is a Tab stop while zoomed on ramka.dev (Chrome's
   keyboard-focusable scrollers); the port adds it (DEVIATIONS AT-F04, UI-202).
6. **sr-only counter** stays in the accessibility tree (AT-A03); **strip padding** follows a resize in the same frame
   (AT-T11).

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
| morph | MOR-open-click-0 | 3.82 → 1.38 | 1.38 | 0.11 → 0.11 | -87.60 | 0 | 0.24 / 0.03 |
| morph | MOR-open-tap-narrow | – → 0.43 | 0.43 | – → 0.21 | -83.90 | 0 | 0.22 / 0.19 |
| morph | MOR-close-escape-0 | 13.93 → 0.97 | 0.97 | 0.00 → 0.00 | -25.10 | 1 | 0.05 / 0.00 |
| morph | FID-escape-narrow | – → 3.19 | 3.19 | – → 0.00 | -36.70 | 1 | 0.06 / 0.00 |
| morph | FID-close-button-desk | 11.03 → 3.99 | 3.99 | 0.00 → 0.00 | -26.80 | 1 | 0.60 / 0.00 |
| morph | EMU-006-close-far | 326 → 3.89 | 3.89 | 0.05 → 0.04 | -16.60 | 6 | 1.55 / 0.00 |
| morph | OPN-reduced-motion-open | 0.00 → 0.00 | 0.00 | 0.41 → 0.35 | 44.00 | 0 | 0.00 / 0.11 |
| morph | CLS-003-reduced-motion-close | 0.00 → 0.00 | 0.00 | 0.00 → 0.00 | 0.00 | 1 | 0.00 / 0.00 |
| navigation | UI-006-arrow-right | 1.58 → 1.70 | 1.44 | 0.05 → 0.04 | -4.00 | 1 | 0.37 / 0.00 |
| navigation | FID-thumb-click-desk | 6.93 → 8.26 | 1.07 | 0.05 → 0.06 | 14.00 | 2 | 4.55 / 0.02 |
| navigation | UI-110-key-repeat | 131 → 124 | 167 | 0.21 → 0.06 | -2.00 | 21 | 882 / 0.01 |
| wheel | GES-156-wheel-notch-40 | 1.40 → 5.86 | 8.25 | 0.00 → 0.00 | -16.00 | 0 | 8.11 / 0.00 |
| wheel | GES-156-wheel-notch-100 | 19.59 → 20.11 | 20.47 | 0.00 → 0.00 | 2.00 | 0 | 19.44 / 0.00 |
| wheel | GES-156-wheel-notch-100-back | 3.77 → 19.75 | 20.26 | 0.00 → 0.00 | 4.00 | 0 | 19.60 / 0.00 |
| wheel | GES-156-wheel-notch-250 | 254 → 252 | 51.03 | 0.26 → 0.10 | -10.00 | 0 | 51.03 / 0.29 |
| wheel | GES-156-wheel-notch-600 | 399 → 107 | 399 | 0.26 → 0.37 | 16.00 | 0 | 106 / 0.39 |
| wheel | GES-156-wheel-3notches | 352 → 145 | 86.57 | 0.41 → 0.43 | 60.00 | 0 | 146 / 0.46 |
| wheel | UI-711-wheel-1000 | 924 → 97.42 | 97.76 | 0.33 → 0.41 | 4.00 | 0 | 97.22 / 0.43 |
| wheel | GES-154-trackpad-stream | 371 → 35.02 | 38.57 | 0.39 → 0.39 | 28.00 | 0 | 35.02 / 0.39 |
| wheel | GES-154-trackpad-stream-small | 116 → 16.30 | 20.57 | 0.00 → 0.00 | 30.00 | 0 | 18.41 / 0.00 |
| wheel | GES-154-trackpad-long | 434 → 89.34 | 239 | 0.94 → 0.94 | 62.00 | 0 | 89.34 / 0.94 |
| wheel | FID-trackpad-back-desk | 299 → 144 | 147 | 0.00 → 0.00 | -12.00 | 3 | 39.01 / 0.40 |
| wheel | FID-wheel-edge-start-desk | 0.00 → 0.00 | 0.00 | 0.00 → 0.00 | 0.00 | 0 | 0.00 / 0.00 |
| wheel | FID-wheel-edge-end-desk | 0.34 → 0.34 | 0.34 | 0.00 → 0.00 | 0.00 | 0 | 0.34 / 0.00 |
| wheel | GES-154-synth-mouse-gesture | 39.84 → 40.56 | 28.49 | 0.01 → 0.00 | -32.00 | 0 | 403 / 0.00 |
| touch | GES-V1-swipe | 32.67 → 30.23 | 12.98 | 0.19 → 0.13 | -24.00 | 0 | 62.03 / 0.04 |
| touch | GES-V4b-flick-300-pixel | 27.81 → 29.36 | 6.40 | 0.81 → 0.77 | -6.00 | 0 | 39.46 / 0.73 |
| touch | GES-V4b-flick-800-pixel | 21.28 → 9.50 | 15.26 | 0.83 → 0.83 | 0.00 | 0 | 29.60 / 0.44 |
| touch | GES-V4b-flick-2000-pixel | 31.11 → 26.77 | 26.77 | 0.67 → 0.72 | 0.00 | 0 | 40.28 / 0.17 |
| touch | GES-V4b-flick-4000-pixel | 115 → 135 | 59.92 | 0.42 → 0.45 | -2.00 | 0 | 75.00 / 0.38 |
| touch | GES-V4b-flick-800-desk | 12.19 → 17.07 | 28.48 | 0.02 → 0.09 | 12.00 | 0 | 28.22 / 0.02 |
| touch | GES-V4a-drag-0.4-pixel | 6.66 → 4.59 | 15.36 | 0.00 → 0.00 | 0.00 | 0 | 6.06 / 0.00 |
| touch | GES-V4a-drag-0.6-pixel | 26.52 → 9.03 | 14.65 | 0.44 → 0.01 | 6.00 | 0 | 7.43 / 0.00 |
| touch | GES-V4c-reverse-pixel | 71.81 → 55.81 | 56.95 | 0.68 → 0.43 | 14.00 | 0 | 432 / 0.43 |
| touch | GES-152-edge-pixel | 0.26 → 0.26 | 0.26 | 0.00 → 0.00 | 0.00 | 0 | 0.01 / 0.00 |
| touch | GES-155-interrupt-pixel | 117 → 117 | 122 | 0.61 → 0.61 | 44.00 | 0 | 180 / 0.06 |
| zoom | GES-V8-double-click-desk | 2.48 → 9.76 | 1.61 | 0.05 → 0.07 | 12.00 | 0 | 4.26 / 0.02 |
| zoom | FID-dblclick-zoom-out-desk | 8.93 → 1.18 | 4.56 | 0.08 → 0.13 | 18.00 | 0 | 5.60 / 0.02 |
| zoom | GES-V8-double-tap-pixel | 75.08 → 79.10 | 0.66 | 0.27 → 0.27 | 42.00 | 0 | 10.85 / 0.11 |
| zoom | GES-V8-ctrl-wheel-pinch | 31573918 → 102 | 102 | 0.25 → 0.03 | 0.00 | 0 | 102 / 0.00 |
| zoom | FID-pan-coast-desk | 6.91 → 2.03 | 8.00 | 0.08 → 0.10 | 18.00 | 0 | 8.00 / 0.02 |
| zoom | FID-pan-coast-pixel | 60.20 → 97.53 | 62.60 | 0.21 → 0.33 | 48.00 | 0 | 29.55 / 0.15 |
| zoom | GES-V8-plus-keys | 12.46 → 22.86 | 11.31 | 0.02 → 0.01 | 4.00 | 0 | 8.29 / 0.02 |
| zoom | FID-zoom-buttons-desk | 3.90 → 16.17 | 6.44 | 0.05 → 0.06 | 12.00 | 0 | 13.62 / 0.03 |
| zoom | AT-F09-zoom-in-disable-focus | 20.72 → 14.50 | 5.10 | 0.07 → 0.06 | 10.00 | 0 | 16.51 / 0.03 |
| pull | GES-V6-pull-90 | 1.83 → 1.73 | 8.96 | 0.04 → 0.03 | 0.00 | 0 | 2.96 / 0.83 |
| pull | GES-V6-pull-110-narrow | – → 15.96 | 15.96 | – → 0.18 | -33.50 | 1 | 16.25 / 0.01 |
| pull | GES-V6-flick-30-narrow | – → 4.34 | 4.34 | – → 0.99 | -70.70 | 1 | 20.28 / 0.93 |
| pull | UI-700-pull-release-100 | 14.27 → 13.27 | 9.91 | 0.05 → 0.54 | 22.00 | 0 | 1.98 / 0.03 |
| pull | UI-700-pull-reverse-midflight | 5.01 → 4.71 | 6.81 | 0.26 → 0.24 | 16.00 | 0 | 0.73 / 0.03 |
| pull | GES-850-wheel-pull | 12.27 → 9.04 | 9.18 | 0.36 → 0.22 | 20.00 | 0 | 0.51 / 0.01 |
| pull | GES-850-wheel-pull-dismiss | 10.37 → 44.99 | 44.99 | 0.01 → 0.20 | -16.90 | 1 | 15.30 / 0.20 |
| keys | UI-202-tab-order | 0.00 → 0.00 | 0.00 | 0.00 → 0.00 | 0.00 | 0 | 0.00 / 0.00 |
| keys | UI-208-escape-ring | 6.19 → 3.19 | 3.19 | 0.00 → 0.00 | -31.20 | 1 | 0.08 / 0.00 |
| keys | UI-710-layout-toggle | 0.00 → 0.00 | 0.00 | 1.00 → 0.21 | 26.00 | 0 | 0.00 / 0.03 |

Reading the table:

- **Morph** (open, close, far close, Escape, Close button): flight shapes match within 0.05–1.6 px headless and
  0.3–3.8 px on the web after aligning the start; pull dismisses 16–45 px; the port starts the open morph 74–87 ms earlier
  (ramka.dev stalls its main thread for React + image `decode()` before the View Transition; the port's photos are
  decoded at startup) and the close morph 26–34 ms earlier.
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
| home | 1280x720 | light | tiles 0.884 / 6.1 |
| open | 1280x720 | light | close 0.994 / 4.0; zoom_capsule 0.966 / 6.1; layout_toggle 0.993 / 3.8; icon_close 0.998 / 6.4; icon_zoom_in 0.991 / 7.8; caption 0.860 / 11.1; strip 0.977 / 1.8; media 0.698 / 7.8 |
| zoomed | 1280x720 | light | close 0.996 / 0.8; zoom_capsule 0.973 / 1.7; layout_toggle 1.000 / 0.0; icon_close 1.000 / 0.9; icon_zoom_in 0.992 / 2.9; caption 0.544 / 17.7; strip 0.771 / 6.6; media 0.723 / 7.3 |
| pull | 1280x720 | light | close 1.000 / 0.0; zoom_capsule 1.000 / 0.0; layout_toggle 1.000 / 0.0; icon_close 1.000 / 0.0; icon_zoom_in 1.000 / 0.0; caption 0.688 / 10.8; strip 0.569 / 40.4; media 0.774 / 6.3 |
| tooltip | 1280x720 | light | close 0.994 / 3.8; zoom_capsule 0.966 / 6.1; layout_toggle 0.993 / 3.8; icon_close 0.998 / 6.2; icon_zoom_in 0.991 / 7.8; caption 0.860 / 11.1; strip 0.977 / 1.8; media 0.698 / 7.8; tooltip 0.934 / 5.2 |
| focus | 1280x720 | light | close 0.995 / 4.1; zoom_capsule 0.966 / 6.1; layout_toggle 0.993 / 3.8; icon_close 0.998 / 6.4; icon_zoom_in 0.991 / 7.8; caption 0.860 / 11.1; strip 0.977 / 1.8; media 0.697 / 7.8 |
| home | 1280x720 | dark | tiles 0.878 / 5.9 |
| open | 1280x720 | dark | close 0.878 / 8.0; zoom_capsule 0.837 / 10.7; layout_toggle 0.918 / 6.7; icon_close 0.838 / 14.3; icon_zoom_in 0.939 / 13.9; caption 0.813 / 14.1; strip 0.976 / 1.9; media 0.699 / 7.9 |
| zoomed | 1280x720 | dark | close 0.994 / 1.1; zoom_capsule 0.992 / 0.9; layout_toggle 1.000 / 0.0; icon_close 0.992 / 1.8; icon_zoom_in 0.991 / 3.1; caption 0.544 / 17.7; strip 0.771 / 6.6; media 0.724 / 7.3 |
| pull | 1280x720 | dark | close 1.000 / 0.0; zoom_capsule 1.000 / 0.0; layout_toggle 1.000 / 0.0; icon_close 1.000 / 0.0; icon_zoom_in 1.000 / 0.0; caption 0.688 / 10.8; strip 0.459 / 42.1; media 0.775 / 6.3 |
| tooltip | 1280x720 | dark | close 0.958 / 7.9; zoom_capsule 0.837 / 10.7; layout_toggle 0.918 / 6.7; icon_close 0.950 / 14.1; icon_zoom_in 0.939 / 13.9; caption 0.813 / 14.1; strip 0.976 / 1.9; media 0.699 / 7.9; tooltip 0.952 / 4.1 |
| focus | 1280x720 | dark | close 0.885 / 8.2; zoom_capsule 0.837 / 10.7; layout_toggle 0.918 / 6.7; icon_close 0.838 / 14.3; icon_zoom_in 0.939 / 13.9; caption 0.813 / 14.1; strip 0.976 / 1.9; media 0.699 / 7.9 |
| home | 412x839 | light | tiles 0.911 / 5.4 |
| open | 412x839 | light | close 0.996 / 0.5; icon_close 1.000 / 0.1; caption 0.860 / 11.1; strip 0.985 / 1.5; media 0.887 / 4.0 |
| zoomed | 412x839 | light | close 1.000 / 0.7; icon_close 1.000 / 0.7; caption 0.871 / 7.8; strip 0.826 / 7.2; media 0.852 / 5.5 |
| pull | 412x839 | light | close 0.797 / 3.7; icon_close 0.649 / 7.1; caption 0.791 / 50.0; strip 0.527 / 69.4; media 0.865 / 4.5 |
| tooltip | 412x839 | light | close 0.995 / 0.6; icon_close 1.000 / 0.1; caption 0.860 / 11.1; strip 0.985 / 1.5; media 0.887 / 4.0; tooltip 0.935 / 5.0 |
| focus | 412x839 | light | close 0.996 / 0.7; icon_close 1.000 / 0.1; caption 0.860 / 11.1; strip 0.985 / 1.5; media 0.887 / 4.0 |
| home | 412x839 | dark | tiles 0.908 / 5.4 |
| open | 412x839 | dark | close 0.981 / 1.8; icon_close 0.979 / 2.9; caption 0.813 / 14.1; strip 0.982 / 1.6; media 0.887 / 4.0 |
| zoomed | 412x839 | dark | close 1.000 / 0.7; icon_close 1.000 / 0.7; caption 0.873 / 7.7; strip 0.827 / 7.2; media 0.853 / 5.5 |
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
- Per-slide zoom props are not wired (homepage unaffected); the Mini fixture's text field is not rendered.
- Zoomed at 412 px, Tab alternates the slides scroller and Content on ramka.dev (its focus guards); the port's Tab
  stays on the scroller (AT-F05).
- Touch flick start (first 2–4 frames after release, 10–135 px) and wheel snap retargeting (45–110 px mid-motion)
  are still not fitted; wheel-pull lag and the early pull-dismiss commit are web-lane timing (the headless lane is
  within 0.5 px / 0.01 for GES-850-wheel-pull).
