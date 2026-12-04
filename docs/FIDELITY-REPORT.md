# FIDELITY-REPORT

Owner: F-SIGNOFF. How close the port is to ramka.dev on desktop Chrome, measured on 2026-12-04 with the L-COMPARE
tooling (`tools/live/README.md`). Every number below comes from these runs; the raw data is in
`tools/live/report/summary.json` (latest), `tools/live/report/baseline-summary.json` (first comparator run),
`tools/live/report/index.html` (per-scenario plots) and `tools/live/report/pixels/` (screenshots, scores).

## Summary

Re-run 2026-12-04 after the determinism / timing pass (commits 4616192…78bc169). Raw data:
`tools/live/report/summary.json` (this run; each web row carries `spread` = median and max − min over its runs),
`report/prev-summary.json` (previous report), `report/live-spread.json` (ramka.dev's own spread).

- **Measurement first.** The web runner was non-deterministic for three reasons, all fixed in the runner:
  (1) the port's trace only started polling at the first input (no record before the jump: the 926 px / 998 px
  rows were the comparator holding the first post-input frame backwards); (2) inputs were sent at an arbitrary
  point of the 16.7 ms vsync interval (a whole frame of noise on every reaction) — t = 0 is now locked to the
  reference recording's frame phase (`record.mjs phaseLock`, achieved within 0.1–0.2 ms); (3) CDP timestamps were
  derived from node's `performance.timeOrigin`, which drifted ~40 ms from Chrome's conversion over a 25-minute
  run — each scenario now calibrates the page clock (min-RTT bracket) and the CDP timestamp mapping (one
  calibration move). Runs paced at 30 Hz by headless Chromium are detected and rerun. Every web scenario ran 3
  times: median run-to-run spread **0.88 px**; ≤ 1 px in 29/55 rows, opacity ≤ 0.02 in 51/55. The rows that still
  spread more are wheel snaps after large deltas (250/600/1000 px: 10–48 px), touch flings (flick-2000 16 px,
  interrupt 10 px, 800-desk 10 px) and two index-boundary artefacts (EMU-006 412 px, reverse 0 but bimodal live) —
  the port's web frame clock is Rune's poll time (±1 ms around the vsync) and Rune coalesces web touch moves per
  frame, see "What still differs".
- **ramka.dev's own spread.** Every scenario was recorded 3 more times on ramka.dev, calibrated and locked to the
  reference phase (`record.mjs --spread 3`). The first recordings came from one uncalibrated 24-minute run and
  disagreed with all three new runs in several scenarios (e.g. flick-4000 24 px, trackpad-long 11 px, open-click
  focus 233 ms): the medoid of the three new runs is now the reference (`compare.mjs --promote`, old ones in
  `recordings/legacy/`). Live-vs-live (the same comparator, the two other runs against the reference) is ≤ 1 px /
  0.01 in most scenarios; the column "live spread" below states it per scenario. **Spread gate**: per scenario the
  tolerance is max(PLAN §7.4 tolerance, live's own worst ±1f error); discrete mismatches only as many as live shows
  between its own runs. The strict gate keeps the PLAN tolerances (0.5 px / 2 % stride, 0.01 opacity); its "one
  frame" for discrete changes is now one of the recording's own frame intervals + 0.1 ms rounding (16.6–16.8 ms,
  was a fixed 16.67 + 0.01 that failed one-frame offsets measured as 16.73).
- **Gates**: headless **33 / 55** strict (was 12), 34 / 55 spread gate; web **10 / 55** strict (was 7), 10 / 55
  spread gate, each counted on the median run (passes per run in the table).

### Changes in this pass

1. **Runner determinism** (`tools/live/record.mjs`, `run-rune-web.mjs`, `compare.mjs`, `demo/src/trace.rs`):
   above. Headless trace records the presented frame's focus (the poll read the previous one: every Tab landed one
   frame late in the trace, not on screen).
2. **View Transition capture frame** (`root/lifecycle.rs`): a started transition captures the old state at the next
   frame boundary (the frame still shows it), runs its update callback before the next task or frame, and starts
   the animations (p = 0) one frame after the capture — open and close (MOR-close-escape-0 and every recorded
   close: "closing" + old state at f0, p = 0 at f1). The decode wait is **not** ramka.dev behaviour: the homepage
   passes `awaitImageDecode={false}` (`landing-demo.tsx:212`), so the port keeps its decoded images; the rest of
   ramka.dev's 60–96 ms open latency is React's `flushSync(commitPrepare)` and the capture paint on the main thread
   (frames with rAF 25–60 ms late), not scheduling.
3. **Scroll-derived index timing** (`lightbox.rs`, `root/lifecycle.rs`, `css.rs`): `setActiveIndex(derived,
   'scroll')` runs in a rAF/`scrollend`, i.e. a non-discrete React update: it now commits in the task after the
   frame that derived it (index +1 frame after the midpoint crossing, as in all 25 pixel recordings with an index
   change), and a trigger-hide transition started outside a frame starts at its first rendered frame (+1 more for
   that unforced scroll commit: fade t0 +2 frames; keyboard/arrow commits t0 = the first frame after the key, as
   UI-006/EMU-006 show).
4. **Wheel latency** (`scroller.rs`): always on (the option is gone; the acceptance harness waits for the wheel to
   reach the scroll), counted in frames from the dispatch frame; a wheel dispatched while the carousel scrolls shows
   one frame later (3notches 2nd/3rd notch, trackpad streams from the 3rd event); a phase-less wheel gesture ends in
   such a gap (the snap starts there, as in GES-154-trackpad-stream-small).
5. **Zoomed Tab at 412** (`parts/content.rs`, `parts/slides.rs`): with the scroller the only Tab stop, Content owns
   Tab like ramka's focus guards: scroller ↔ Content, Shift+Tab → Content (AT-F05 passes, unignored).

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

Before = the previous report (`prev-summary.json`; headless "before" was measured against the old references).
Web after = median of 3 runs ± (max − min). Gate columns: strict / spread gate on the median run, and how many of
the 3 web runs pass the strict gate. Live spread = worst ±1f error of ramka.dev's own repeats against the reference.

| group | scenario | web px ±1f before → median ±spread (3 runs) | web opacity ±1f before → median ±spread | web strict/spread gate (strict passes) | headless px ±1f before → after | headless opacity ±1f | headless strict/spread | live spread px / opacity / discrete ms |
|---|---|---|---|---|---|---|---|---|
| morph | MOR-open-click-0 | 0.51 → 0.17 ±0.05 | 0.08 → 0.06 ±0.00 | ✗/✗ (0/3) | 0.24 → 0.06 | 0.08 | ✗/✗ | 0.20 / 0.00 / 16.70 |
| morph | MOR-open-tap-narrow | 0.26 → 3.71 ±0.15 | 0.20 → 0.08 ±0.02 | ✗/✗ (0/3) | 0.18 → 0.24 | 0.07 | ✗/✗ | 0.26 / 0.00 / 33.40 |
| morph | MOR-close-escape-0 | 2.89 → 0.24 ±0.10 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 0.05 → 0.22 | 0.00 | ✓/✓ | 0.11 / 0.00 / 0.10 |
| morph | FID-escape-narrow | 0.39 → 0.51 ±0.63 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 0.06 → 0.08 | 0.00 | ✓/✓ | 0.31 / 0.00 / 0.10 |
| morph | FID-close-button-desk | 4.19 → 0.71 ±0.43 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 0.60 → 0.34 | 0.00 | ✓/✓ | 0.30 / 0.00 / 0.10 |
| morph | EMU-006-close-far | 1.53 → 381 ±412 | 0.02 → 0.13 ±0.10 | ✗/✗ (0/3) | 1.55 → 1.71 | 0.00 | ✓/✓ | 416 / 0.14 / 33.40 |
| morph | OPN-reduced-motion-open | 0.00 → 0.00 ±0.00 | 0.47 → 0.40 ±0.01 | ✗/✗ (0/3) | 0.00 → 0.00 | 0.26 | ✗/✗ | 0.00 / 0.00 / 66.60 |
| morph | CLS-003-reduced-motion-close | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 0.00 → 0.00 | 0.00 | ✗/✗ | 0.00 / 0.00 / 0.10 |
| navigation | UI-006-arrow-right | 1.15 → 1.59 ±0.54 | 0.04 → 0.05 ±0.02 | ✗/✗ (0/3) | 0.37 → 0.37 | 0.00 | ✓/✓ | 0.12 / 0.01 / 0.20 |
| navigation | FID-thumb-click-desk | 8.85 → 7.24 ±2.12 | 0.08 → 0.06 ±0.11 | ✗/✗ (0/3) | 1.07 → 1.07 | 0.00 | ✓/✓ | 0.10 / 0.00 / 0.10 |
| navigation | UI-110-key-repeat | 125 → 137 ±1.31 | 0.08 → 0.07 ±0.23 | ✗/✗ (0/3) | 18.09 → 13.42 | 0.25 | ✗/✗ | 185 / 0.01 / 33.40 |
| wheel | GES-156-wheel-notch-40 | 1.24 → 1.04 ±0.04 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.43 → 0.43 | 0.00 | ✓/✓ | 0.07 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-100 | 1.71 → 1.34 ±1.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.40 → 1.40 | 0.00 | ✓/✓ | 0.08 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-100-back | 5.00 → 1.85 ±0.14 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.68 → 0.66 | 0.00 | ✓/✓ | 0.15 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-250 | 252 → 15.92 ±9.73 | 0.09 → 0.01 ±0.01 | ✗/✗ (0/3) | 1.57 → 1.59 | 0.00 | ✓/✓ | 2.37 / 0.00 / 0.10 |
| wheel | GES-156-wheel-notch-600 | 14.61 → 46.89 ±31.93 | 0.02 → 0.01 ±0.01 | ✗/✗ (0/3) | 3.34 → 3.31 | 0.14 | ✗/✗ | 4.13 / 0.00 / 16.70 |
| wheel | GES-156-wheel-3notches | 118 → 7.35 ±4.79 | 0.24 → 0.02 ±0.00 | ✗/✗ (0/3) | 22.06 → 3.45 | 0.00 | ✓/✓ | 0.58 / 0.00 / 0.10 |
| wheel | UI-711-wheel-1000 | 926 → 72.67 ±47.46 | 0.12 → 0.02 ±0.01 | ✗/✗ (0/3) | 1.04 → 2.33 | 0.00 | ✓/✓ | 0.10 / 0.00 / 16.70 |
| wheel | GES-154-trackpad-stream | 20.24 → 5.76 ±4.11 | 0.33 → 0.02 ±0.01 | ✗/✗ (0/3) | 30.06 → 6.91 | 0.00 | ✗/✗ | 2.33 / 0.01 / 0.20 |
| wheel | GES-154-trackpad-stream-small | 12.28 → 2.25 ±1.11 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 5.22 → 3.26 | 0.00 | ✓/✓ | 1.00 / 0.00 / 0.00 |
| wheel | GES-154-trackpad-long | 52.19 → 10.59 ±17.82 | 0.92 → 0.03 ±0.01 | ✗/✗ (0/3) | 65.26 → 36.16 | 0.00 | ✗/✗ | 2.60 / 0.01 / 16.70 |
| wheel | FID-trackpad-back-desk | 144 → 140 ±1.22 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 27.02 → 7.04 | 0.00 | ✗/✗ | 2.33 / 0.00 / 16.60 |
| wheel | FID-wheel-edge-start-desk | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| wheel | FID-wheel-edge-end-desk | 0.34 → 0.34 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.34 → 0.34 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| wheel | GES-154-synth-mouse-gesture | 33.81 → 43.32 ±5.07 | 0.02 → 0.27 ±0.03 | ✗/✗ (0/3) | 403 → 403 | 0.00 | ✗/✗ | 6.25 / 0.03 / 15.60 |
| touch | GES-V1-swipe | 8.13 → 4.65 ±1.24 | 0.43 → 0.04 ±0.01 | ✗/✗ (0/3) | 4.30 → 4.31 | 0.00 | ✓/✓ | 1.14 / 0.00 / 16.70 |
| touch | GES-V4b-flick-300-pixel | 23.24 → 2.75 ±0.85 | 0.78 → 0.02 ±0.01 | ✗/✗ (0/3) | 2.11 → 3.16 | 0.00 | ✓/✓ | 3.11 / 0.00 / 33.30 |
| touch | GES-V4b-flick-800-pixel | 4.23 → 4.15 ±4.58 | 0.86 → 0.04 ±0.01 | ✗/✗ (0/3) | 3.28 → 3.28 | 0.00 | ✓/✓ | 0.28 / 0.00 / 0.10 |
| touch | GES-V4b-flick-2000-pixel | 16.00 → 9.45 ±16.36 | 0.75 → 0.04 ±0.01 | ✗/✗ (0/3) | 7.87 → 7.58 | 0.00 | ✓/✓ | 6.82 / 0.00 / 16.70 |
| touch | GES-V4b-flick-4000-pixel | 433 → 91.30 ±1.07 | 0.50 → 0.39 ±0.01 | ✗/✗ (0/3) | 24.81 → 15.16 | 0.00 | ✗/✓ | 18.32 / 0.00 / 16.70 |
| touch | GES-V4b-flick-800-desk | 19.15 → 8.06 ±9.77 | 0.14 → 0.01 ±0.00 | ✗/✗ (0/3) | 10.55 → 10.73 | 0.00 | ✗/✗ | 1.00 / 0.00 / 0.10 |
| touch | GES-V4a-drag-0.4-pixel | 18.34 → 4.09 ±1.57 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.69 → 3.01 | 0.00 | ✓/✓ | 12.76 / 0.00 / 0.00 |
| touch | GES-V4a-drag-0.6-pixel | 7.59 → 4.51 ±0.88 | 0.67 → 0.03 ±0.01 | ✗/✗ (0/3) | 3.34 → 3.35 | 0.00 | ✗/✗ | 3.04 / 0.00 / 0.20 |
| touch | GES-V4c-reverse-pixel | 56.00 → 431 ±0.00 | 0.75 → 0.02 ±0.02 | ✗/✗ (0/3) | 8.00 → 432 | 0.00 | ✗/✗ | 432 / 0.00 / 16.80 |
| touch | GES-152-edge-pixel | 0.26 → 0.26 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.01 → 0.01 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| touch | GES-155-interrupt-pixel | 20.49 → 10.16 ±10.00 | 0.77 → 0.04 ±0.01 | ✗/✗ (0/3) | 7.72 → 7.54 | 0.00 | ✓/✓ | 3.27 / 0.00 / 16.70 |
| zoom | GES-V8-double-click-desk | 6.95 → 7.69 ±0.58 | 0.06 → 0.06 ±0.00 | ✗/✗ (0/3) | 0.10 → 0.06 | 0.00 | ✓/✓ | 0.32 / 0.00 / 0.00 |
| zoom | FID-dblclick-zoom-out-desk | 59.74 → 2.06 ±1.41 | 0.28 → 0.09 ±0.00 | ✗/✗ (0/3) | 0.18 → 0.09 | 0.00 | ✓/✓ | 0.14 / 0.01 / 0.00 |
| zoom | GES-V8-double-tap-pixel | 138 → 48.39 ±1.27 | 0.45 → 0.18 ±0.00 | ✗/✗ (0/3) | 52.30 → 52.29 | 0.19 | ✗/✗ | 0.23 / 0.00 / 0.00 |
| zoom | GES-V8-ctrl-wheel-pinch | 154 → 15.54 ±1.67 | 0.25 → 0.03 ±0.00 | ✗/✗ (0/3) | 132 → 132 | 0.00 | ✗/✗ | 11.09 / 0.00 / 0.20 |
| zoom | FID-pan-coast-desk | 60.99 → 1.55 ±0.03 | 0.23 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.48 → 0.52 | 0.00 | ✓/✓ | 0.42 / 0.00 / 0.00 |
| zoom | FID-pan-coast-pixel | 164 → 46.18 ±1.56 | 0.53 → 0.18 ±0.00 | ✗/✗ (0/3) | 104 → 52.33 | 0.19 | ✗/✗ | 0.27 / 0.00 / 0.00 |
| zoom | GES-V8-plus-keys | 7.38 → 2.65 ±1.05 | 0.01 → 0.09 ±0.00 | ✗/✗ (0/3) | 0.17 → 0.23 | 0.10 | ✗/✗ | 2.32 / 0.00 / 17.10 |
| zoom | FID-zoom-buttons-desk | 9.72 → 10.34 ±1.16 | 0.06 → 0.06 ±0.00 | ✗/✗ (0/3) | 0.09 → 0.18 | 0.00 | ✓/✓ | 0.36 / 0.00 / 0.10 |
| zoom | AT-F09-zoom-in-disable-focus | 14.68 → 13.25 ±1.28 | 0.06 → 0.06 ±0.00 | ✗/✗ (0/3) | 0.26 → 0.21 | 0.00 | ✓/✓ | 0.73 / 0.00 / 0.10 |
| pull | GES-V6-pull-90 | 5.55 → 0.95 ±0.00 | 0.10 → 0.02 ±0.01 | ✗/✗ (0/3) | 1.87 → 1.28 | 0.01 | ✓/✓ | 1.84 / 0.01 / 0.00 |
| pull | GES-V6-pull-110-narrow | 15.85 → 16.12 ±0.28 | 0.18 → 0.02 ±0.00 | ✗/✗ (0/3) | 16.25 → 16.21 | 0.19 | ✗/✗ | 2.06 / 0.01 / 16.70 |
| pull | GES-V6-flick-30-narrow | 24.31 → 13.91 ±0.00 | 0.99 → 0.93 ±0.01 | ✗/✗ (0/3) | 20.28 → 3.07 | 0.00 | ✓/✓ | 6.81 / 0.05 / 16.70 |
| pull | UI-700-pull-release-100 | 22.04 → 14.58 ±0.16 | 0.54 → 0.16 ±0.01 | ✗/✗ (0/3) | 14.63 → 14.57 | 0.19 | ✗/✗ | 1.01 / 0.01 / 0.00 |
| pull | UI-700-pull-reverse-midflight | 6.27 → 1.60 ±0.67 | 0.47 → 0.13 ±0.00 | ✗/✗ (0/3) | 4.60 → 1.12 | 0.01 | ✓/✓ | 1.11 / 0.01 / 0.00 |
| pull | GES-850-wheel-pull | 7.46 → 0.75 ±0.04 | 0.18 → 0.02 ±0.00 | ✗/✗ (0/3) | 7.66 → 0.43 | 0.00 | ✓/✓ | 0.14 / 0.00 / 0.00 |
| pull | GES-850-wheel-pull-dismiss | 46.23 → 46.61 ±0.21 | 0.20 → 0.01 ±0.02 | ✗/✗ (0/3) | 15.30 → 10.77 | 0.00 | ✗/✗ | 0.15 / 0.00 / 0.10 |
| keys | UI-202-tab-order | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.10 |
| keys | UI-208-escape-ring | 1.27 → 0.49 ±0.17 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 0.08 → 0.16 | 0.00 | ✓/✓ | 0.13 / 0.00 / 0.10 |
| keys | UI-710-layout-toggle | 0.00 → 0.00 ±0.00 | 0.49 → 0.20 ±0.00 | ✗/✗ (0/3) | 0.00 → 0.00 | 0.13 | ✗/✗ | 0.00 / 0.00 / 0.00 |

Reading the table:

- **Morph**: flight shapes match within 0.06–0.7 px on both lanes; close morphs pass headless (the capture frame
  closed the 1-frame start offset); web morph rows still fail on discrete timing — ramka.dev's open shows p = 0
  60–96 ms after the click because its main thread renders the prepared overlay and the capture (environment), the
  port's now 1 frame + capture frame. OPN-reduced-motion-open 0.26–0.40 opacity: Content's fade starts 2 frames
  later on ramka.dev (its first frame is 25–50 ms long).
- **Wheel**: single notches ≤ 1.9 px, 3 notches 3.5 px headless (was 22) with the dispatch-while-moving slip;
  trackpad streams 3–7 px headless (trackpad-long 36 px: the coalesced events of a busy main thread are not
  modelled). Web: notch-250/600/1000 and the long stream still spread 10–48 px between runs (snap after a large jump,
  sampled on Rune's poll clock).
- **Touch**: trigger-fade opacity errors are gone (0.4–0.9 → 0.00 headless, 0.02–0.04 web); flings 3–8 px headless,
  4000 px/s 15 px (within live's own 18 px). Reverse-pixel is bimodal on ramka.dev itself (one of the two repeats
  lands a slide further: 432 px live spread).
- **Zoom**: desktop zoom rows ≤ 0.2 px headless; touch double-tap / pan coast 46–52 px from the late double-tap
  zoom start on ramka.dev (not modelled, see below).
- **Pull**: wheel pull 0.43 px headless (was 7.7), 0.75 web; dismissing pulls 10–16 px (dismiss commit timing).

## Pixel gates

Re-run 2026-12-04 after this pass: every region's SSIM within 0.006 of the table below (largest change
open-1280-dark icon_zoom_in 0.939 → 0.945); no rendering changed in this pass.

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
- ramka.dev's main thread is slower than the port's: the open morph starts 3–5 frames after the click there (React
  mount + capture paint; the port now spends the same commit and capture frames but not the CPU time), the touch
  double-tap zoom starts ~2 frames later than a mouse double click, and long frames after an index change push
  ramka.dev's trigger fade 1–2 frames further when they happen.
- Zoomed touch pan: ramka.dev's page receives each touch move ~8 ms later (Chrome's ack-gated touchmove queue);
  not modelled (FID-pan-coast-pixel 46–52 px).
- Pull dismiss commits 1 frame earlier on the port (10–16 px on the dismiss flight).
- Desktop 800 px/s flick 10.7 px and 4000 px/s 15 px (release during ramka.dev's re-render); the web lane's touch
  samples are Rune's per-frame coalesced moves (Chrome's compositor sees every 8 ms move).
- Web frame clock: the port samples its animations at Rune's poll time (±1 ms around the vsync) — the remaining web
  run-to-run spread on large wheel snaps and flings.
- Touch pinch is synthesised from Rune's two-finger magnify events; physical trackpad/touch hardware has not been
  recorded (CDP cannot synthesise phases or momentum).
- Per-slide zoom props are not wired (homepage unaffected); the Mini fixture's text field is not rendered.
- Not done in this pass: AT-H09 icon rendering against ramka.dev at 1x/2x (the ring-vs-stroke check), AT-L17's
  assertions against the TS interruption table, the zoomed-touch-pan and pull-dismiss timing models.
