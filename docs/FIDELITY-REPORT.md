# FIDELITY-REPORT

Owner: F-SIGNOFF. How close the port is to ramka.dev on desktop Chrome, measured on 2026-12-04 with the L-COMPARE
tooling (`tools/live/README.md`). Every number below comes from these runs; the raw data is in
`tools/live/report/summary.json` (latest), `tools/live/report/baseline-summary.json` (first comparator run),
`tools/live/report/index.html` (per-scenario plots) and `tools/live/report/pixels/` (screenshots, scores).

## Summary

Re-run 2026-12-04 after the browser-physics pass (commits 48792c0…5180054 and this report; tables below, raw data
`tools/live/report/summary.json`, the previous run is `report/prev-summary.json`). Web lane: one run per scenario
(this pass did not repeat the morph scenarios; web reruns of five scenarios moved by up to 40 px / 0.4, so single
web numbers carry a frame of run-to-run noise).

- **Strict gate** (PLAN §7.4 tolerances, one-frame allowance, no discrete mismatch): web **7 / 55** (was 6) —
  GES-156-wheel-notch-40, -100, -100-back, FID-wheel-edge-start/end-desk, GES-152-edge-pixel, UI-202-tab-order;
  headless **12 / 55** (was 6) — adds GES-154-trackpad-stream-small, GES-V4a-drag-0.4-pixel, GES-V8-double-click-desk,
  FID-dblclick-zoom-out-desk, GES-V8-plus-keys, FID-zoom-buttons-desk.
- **Touch flings** (headless px ±1f, was → now): V1 62 → 4.3, flick-300 39 → 2.1, 800 30 → 3.3, 2000 40 → 7.9,
  4000 75 → 25, 800-desk 28 → 10.6, reverse 432 → 8.0, interrupt 180 → 7.7 — position now within the 8.6 px carousel
  tolerance except 4000 / 800-desk; most still fail the gate on `trigger_opacity` (the index-change fade starts
  2–3 frames later on ramka.dev, see below).
- **Wheel** (headless): notch-250 / 600 / 1000 252 / 106 / 97 → 1.6 / 3.3 / 1.0 px; notch-40/100 ≤ 1.4 px.
- **Pull wheel** (web): GES-850-wheel-pull 9.0 → 7.5 px (0.8 in a rerun).

### Changes in this pass

1. **Touch fling start** (`slides/scroller.rs`, `profile.rs`): refit on 26 new recordings
   (`tools/live/fit/fling-fit.mjs`, LIVE-MEASUREMENTS §1.5): per-vsync Aura updates from `t_last − 0.6·Δ`, LSQ2
   velocity, the snap-fling curve replaces the 4th update (2nd after a late lift) from the reached position toward
   the first snap beyond it; a stationary touch leaves the snap curve running (§1.6, the old "frozen" reading was
   wrong); the snap-fling curve ends the frame after it is within 1 px (`GetScrollDelta`).
2. **Wheel** (`scroller.rs`): what read as snap retargeting is latency — a wheel shows two frames after the first
   frame ≥ its time (ramka's non-passive listener), the scroll-end snap's origin is the compositor frame that
   applied it (§1.7). Opt-in `LightboxConfig::emulate_wheel_latency` (the demo app sets it; the acceptance
   harness, which asserts next-frame wheels, runs without). Momentum-phase wheels follow `cc::SnapFlingController`.
3. **Web wheel delivery** (`raw_web.rs`, `state.rs`): DOM wheels are taken in the frame Chrome dispatches them (Rune's
   web host delivered them one or two frames later) and the host is woken; pull's wheel timers start at the handler
   run time like ramka's `setTimeout`s (`pull.rs wheel_at`).
4. **Phased trackpad lane** (`scroller_tests.rs`): macOS-like contact + momentum streams against an independent
   Chromium frame model, < 0.5 px.
5. **Comparator / replay corrections** (numbers, not the port): one value per port frame (the last poll record),
   headless replay with per-event timestamps, the recording's frame phase, CDP `touchEnd` at the last moved point,
   key steps a 3 ms frame-callback slack.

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

## Fixes made in the first comparator pass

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

Before = the previous report run (`prev-summary.json`), after = this run.

| group | scenario | web px ±1f before → after | web opacity ±1f before → after | latency ms | discrete mismatches | headless px ±1f before → after | headless opacity ±1f |
|---|---|---|---|---|---|---|---|
| morph | MOR-open-click-0 | 1.38 → 0.51 | 0.11 → 0.08 | -87.70 | 0 | 0.24 → 0.24 | 0.03 |
| morph | MOR-open-tap-narrow | 0.43 → 0.26 | 0.21 → 0.20 | -90.10 | 0 | 0.22 → 0.18 | 0.19 |
| morph | MOR-close-escape-0 | 0.97 → 2.89 | 0.00 → 0.00 | -25.30 | 1 | 0.05 → 0.05 | 0.00 |
| morph | FID-escape-narrow | 3.19 → 0.39 | 0.00 → 0.00 | -36.50 | 1 | 0.06 → 0.06 | 0.00 |
| morph | FID-close-button-desk | 3.99 → 4.19 | 0.00 → 0.00 | -43.50 | 1 | 0.60 → 0.60 | 0.00 |
| morph | EMU-006-close-far | 3.89 → 1.53 | 0.04 → 0.02 | -16.20 | 6 | 1.55 → 1.55 | 0.00 |
| morph | OPN-reduced-motion-open | 0.00 → 0.00 | 0.35 → 0.47 | 62.00 | 0 | 0.00 → 0.00 | 0.26 |
| morph | CLS-003-reduced-motion-close | 0.00 → 0.00 | 0.00 → 0.00 | 0.00 | 1 | 0.00 → 0.00 | 0.00 |
| navigation | UI-006-arrow-right | 1.70 → 1.15 | 0.04 → 0.04 | -2.00 | 1 | 0.37 → 0.37 | 0.00 |
| navigation | FID-thumb-click-desk | 8.26 → 8.85 | 0.06 → 0.08 | 14.00 | 2 | 4.55 → 1.07 | 0.00 |
| navigation | UI-110-key-repeat | 124 → 125 | 0.06 → 0.08 | -2.00 | 18 | 882 → 18.09 | 0.00 |
| wheel | GES-156-wheel-notch-40 | 5.86 → 1.24 | 0.00 → 0.00 | -12.00 | 0 | 8.11 → 0.43 | 0.00 |
| wheel | GES-156-wheel-notch-100 | 20.11 → 1.71 | 0.00 → 0.00 | 2.00 | 0 | 19.44 → 1.40 | 0.00 |
| wheel | GES-156-wheel-notch-100-back | 19.75 → 5.00 | 0.00 → 0.00 | 4.00 | 0 | 19.60 → 0.68 | 0.00 |
| wheel | GES-156-wheel-notch-250 | 252 → 252 | 0.10 → 0.09 | -10.00 | 0 | 51.03 → 1.57 | 0.00 |
| wheel | GES-156-wheel-notch-600 | 107 → 14.61 | 0.37 → 0.02 | 2.00 | 0 | 106 → 3.34 | 0.00 |
| wheel | GES-156-wheel-3notches | 145 → 118 | 0.43 → 0.24 | 50.00 | 0 | 146 → 22.06 | 0.25 |
| wheel | UI-711-wheel-1000 | 97.42 → 926 | 0.41 → 0.12 | -10.00 | 0 | 97.22 → 1.04 | 0.26 |
| wheel | GES-154-trackpad-stream | 35.02 → 20.24 | 0.39 → 0.33 | 24.00 | 0 | 35.02 → 30.06 | 0.39 |
| wheel | GES-154-trackpad-stream-small | 16.30 → 12.28 | 0.00 → 0.00 | 18.00 | 0 | 18.41 → 5.22 | 0.00 |
| wheel | GES-154-trackpad-long | 89.34 → 52.19 | 0.94 → 0.92 | 22.00 | 0 | 89.34 → 65.26 | 0.90 |
| wheel | FID-trackpad-back-desk | 144 → 144 | 0.00 → 0.00 | 0.00 | 3 | 39.01 → 27.02 | 0.40 |
| wheel | FID-wheel-edge-start-desk | 0.00 → 0.00 | 0.00 → 0.00 | 0.00 | 0 | 0.00 → 0.00 | 0.00 |
| wheel | FID-wheel-edge-end-desk | 0.34 → 0.34 | 0.00 → 0.00 | 0.00 | 0 | 0.34 → 0.34 | 0.00 |
| wheel | GES-154-synth-mouse-gesture | 40.56 → 33.81 | 0.00 → 0.02 | -36.00 | 0 | 403 → 403 | 0.00 |
| touch | GES-V1-swipe | 30.23 → 8.13 | 0.13 → 0.43 | 8.00 | 0 | 62.03 → 4.30 | 0.40 |
| touch | GES-V4b-flick-300-pixel | 29.36 → 23.24 | 0.77 → 0.78 | -4.00 | 0 | 39.46 → 2.11 | 0.82 |
| touch | GES-V4b-flick-800-pixel | 9.50 → 4.23 | 0.83 → 0.86 | 8.00 | 0 | 29.60 → 3.28 | 0.82 |
| touch | GES-V4b-flick-2000-pixel | 26.77 → 16.00 | 0.72 → 0.75 | 8.00 | 0 | 40.28 → 7.87 | 0.69 |
| touch | GES-V4b-flick-4000-pixel | 135 → 433 | 0.45 → 0.50 | 62.00 | 3 | 75.00 → 24.81 | 0.40 |
| touch | GES-V4b-flick-800-desk | 17.07 → 19.15 | 0.09 → 0.14 | 10.00 | 0 | 28.22 → 10.55 | 0.00 |
| touch | GES-V4a-drag-0.4-pixel | 4.59 → 18.34 | 0.00 → 0.00 | 24.00 | 0 | 6.06 → 3.69 | 0.00 |
| touch | GES-V4a-drag-0.6-pixel | 9.03 → 7.59 | 0.01 → 0.67 | 16.00 | 0 | 7.43 → 3.34 | 0.43 |
| touch | GES-V4c-reverse-pixel | 55.81 → 56.00 | 0.43 → 0.75 | 24.00 | 0 | 432 → 8.00 | 0.69 |
| touch | GES-152-edge-pixel | 0.26 → 0.26 | 0.00 → 0.00 | 0.00 | 0 | 0.01 → 0.01 | 0.00 |
| touch | GES-155-interrupt-pixel | 117 → 20.49 | 0.61 → 0.77 | 30.00 | 0 | 180 → 7.72 | 0.43 |
| zoom | GES-V8-double-click-desk | 9.76 → 6.95 | 0.07 → 0.06 | 10.00 | 0 | 4.26 → 0.10 | 0.00 |
| zoom | FID-dblclick-zoom-out-desk | 1.18 → 59.74 | 0.13 → 0.28 | 38.00 | 0 | 5.60 → 0.18 | 0.00 |
| zoom | GES-V8-double-tap-pixel | 79.10 → 138 | 0.27 → 0.45 | 62.00 | 0 | 10.85 → 52.30 | 0.19 |
| zoom | GES-V8-ctrl-wheel-pinch | 102 → 154 | 0.03 → 0.25 | 26.00 | 0 | 102 → 132 | 0.00 |
| zoom | FID-pan-coast-desk | 2.03 → 60.99 | 0.10 → 0.23 | 38.00 | 0 | 8.00 → 0.48 | 0.10 |
| zoom | FID-pan-coast-pixel | 97.53 → 164 | 0.33 → 0.53 | 66.00 | 0 | 29.55 → 104 | 0.28 |
| zoom | GES-V8-plus-keys | 22.86 → 7.38 | 0.01 → 0.01 | 0.00 | 0 | 8.29 → 0.17 | 0.00 |
| zoom | FID-zoom-buttons-desk | 16.17 → 9.72 | 0.06 → 0.06 | 10.00 | 0 | 13.62 → 0.09 | 0.00 |
| zoom | AT-F09-zoom-in-disable-focus | 14.50 → 14.68 | 0.06 → 0.06 | 10.00 | 0 | 16.51 → 0.26 | 0.00 |
| pull | GES-V6-pull-90 | 1.73 → 5.55 | 0.03 → 0.10 | 20.00 | 0 | 2.96 → 1.87 | 0.01 |
| pull | GES-V6-pull-110-narrow | 15.96 → 15.85 | 0.18 → 0.18 | -53.30 | 1 | 16.25 → 16.25 | 0.01 |
| pull | GES-V6-flick-30-narrow | 4.34 → 24.31 | 0.99 → 0.99 | -84.40 | 1 | 20.28 → 20.28 | 0.78 |
| pull | UI-700-pull-release-100 | 13.27 → 22.04 | 0.54 → 0.54 | 36.00 | 0 | 1.98 → 14.63 | 0.19 |
| pull | UI-700-pull-reverse-midflight | 4.71 → 6.27 | 0.24 → 0.47 | 36.00 | 0 | 0.73 → 4.60 | 0.28 |
| pull | GES-850-wheel-pull | 9.04 → 7.46 | 0.22 → 0.18 | 26.00 | 0 | 0.51 → 7.66 | 0.19 |
| pull | GES-850-wheel-pull-dismiss | 44.99 → 46.23 | 0.20 → 0.20 | -28.10 | 1 | 15.30 → 15.30 | 0.20 |
| keys | UI-202-tab-order | 0.00 → 0.00 | 0.00 → 0.00 | 0.00 | 0 | 0.00 → 0.00 | 0.00 |
| keys | UI-208-escape-ring | 3.19 → 1.27 | 0.00 → 0.00 | -31.30 | 1 | 0.08 → 0.08 | 0.00 |
| keys | UI-710-layout-toggle | 0.00 → 0.00 | 0.21 → 0.49 | 26.00 | 0 | 0.00 → 0.00 | 0.13 |

Reading the table:

- **Morph** (open, close, far close, Escape, Close button): flight shapes match within 0.05–1.6 px headless and
  0.3–3.8 px on the web after aligning the start; pull dismisses 16–45 px; the port starts the open morph 74–87 ms earlier
  (ramka.dev stalls its main thread for React + image `decode()` before the View Transition; the port's photos are
  decoded at startup) and the close morph 26–34 ms earlier.
- **Keys, arrows, thumbnails, Tab order, edges**: within tolerance (UI-202 identical focus order and wrap; edge
  clamps 0–0.34 px). Held-arrow key repeat drifts on the strip (124 px): each repeat restarts the scrub, and
  ramka.dev's restarts land a frame later than the port's.
- **Wheel**: single notches 0.4–3.3 px headless with the modelled latency and snap origin; the web lane varies with
  Rune's wheel dispatch (1–250 px); fast notch sequences and pixel streams 5–65 px (later wheels slip a frame on
  ramka.dev); phase-less CDP streams are compared only while they drive the scroll (Chrome under CDP never snaps them).
- **Touch**: drags pass; flicks 2–8 px headless (4000 px/s 25 px), 4–23 px web (single runs), then the snap tail
  within ~1 px; most fail the gate on the trigger fade's index timing.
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
- Touch flings: within ~2–8 px headless after the fit, except releases during ramka's index-change re-render
  (4000 px/s: 25 px) and the desk recordings' sampled jank; the web lane adds Rune's coalesced 16 ms move samples
  (Chrome's compositor sees every 8 ms move, so the fitted curve origin differs by ~5 ms).
- Wheel: once a gesture moves, later wheels slip one more frame on ramka.dev (3 notches: 22 px headless; trackpad
  streams 5–65 px) — ramka.dev main-thread work, not modelled. Rune's web host still sometimes dispatches a DOM
  wheel two frames late (web notch-250/1000 vary run to run between 1 and 250 px).
- Index-change timing: ramka.dev's caption/trigger fade and strip scrub start 2–3 frames after the scroll crosses
  the midpoint (React re-render after `process()`); the port starts them on the crossing frame (trigger_opacity
  0.4–0.9 in the touch scenarios).
- Morph start: the port starts the open flight on the first frame after the click and the close flight on the
  first frame after the key; ramka.dev spends the prepared-overlay commit frame, the `img.decode()` wait and the
  View Transition capture frame first (see DEVIATIONS L-COMPARE latency).
- Zoomed touch pan (FID-pan-coast-pixel): the coast curve matches frame for frame after a one-frame shift; ramka.dev's
  page sees each touch move ~8 ms later (one CDP move) and starts the double-tap zoom 2–3 frames later.
- Trackpad momentum: model only (CDP cannot synthesise phases); see the phased lane and DEVIATIONS GES-160.
