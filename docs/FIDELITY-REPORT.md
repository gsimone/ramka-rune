# FIDELITY-REPORT

Owner: F-SIGNOFF. How close the port is to ramka.dev on desktop Chrome, measured on 2026-12-04 with the L-COMPARE
tooling (`tools/live/README.md`). Every number below comes from these runs; the raw data is in
`tools/live/report/summary.json` (latest), `tools/live/report/baseline-summary.json` (first comparator run),
`tools/live/report/index.html` (per-scenario plots) and `tools/live/report/pixels/` (screenshots, scores).

## Summary

Re-run 2026-12-05 after the page-geometry / input-timing pass (commits f70cc7f…7736144). Raw data:
`tools/live/report/summary.json` (this run; web rows carry `spread` over 3 runs), `report/prev-summary.json` (the
previous report), `report/live-spread.json` (ramka.dev's own spread).

- **Gates**: web **35 / 55** strict (was 35), **36 / 55** spread gate (was 36); headless **36 / 55** strict (was 34),
  38 / 55 spread gate (was 35). The comparator is stricter than in the previous report (below, 1): flights are
  compared raw, endpoints included, and every run must start from ramka.dev's page geometry.
- **Newly passing**: GES-V8-double-tap-pixel, FID-pan-coast-pixel (both lanes), GES-V8-plus-keys (headless).
  **Newly failing**: GES-V6-pull-90 (both lanes, pull_progress 0.011–0.021 against 0.01), GES-V4b-flick-800-pixel
  (web, 1/3 runs pass, 16.8 ms discrete vs a 16.8 ms frame), GES-V8-plus-keys (web: zoom_progress 0.10,
  the first key's frame), UI-006-arrow-right is back to passing on the median web run.
- **Pixel gates**: every region within 0.002 SSIM of the previous run except the mid-pull state, where the page
  behind the translucent backdrop is now ramka.dev's (strip 0.46–0.57 → 0.92, 412 dark caption 0.05 → 0.99).

### Changes in this pass

1. **Page geometry = ramka.dev's; flights compared raw** (`demo/src/landing.rs`, `tools/live/*`). The previous
   comparator skipped flight components whose live and port travels differed (the port's page had no hero, so tiles
   sat elsewhere). The port now lays out the header, hero, "Powering galleries at" line, the sections below and the
   footer in ramka.dev's measured boxes (tile 0 at page y 721.5 / 613, document 4204 / 4992 px at 1280 / 412); runners
   replay steps at the recorded coordinates (remap removed), scroll like Playwright's `scrollIntoViewIfNeeded`
   (hidden → centred, partly visible → nearest edge) and honour `scroll_page`; `ScrollPageTo` lands on whole CSS px
   like Chrome (ramka.dev's 11.25 px nearest-edge reveal → 11). The comparator compares `flight_rect` raw (no
   normalisation, no skip) and fails a run whose page scroll or any tile rect is > 0.5 px off the recording
   (measured: ≤ 0.02 px headless, 0.17 px web at 412 from the fractional canvas). Affected rows (raw now vs the
   previous skipped/normalised value, headless): GES-V6-flick-30-narrow flight 0.20 → 0.25 px (row 0.95 web),
   GES-850-wheel-pull-dismiss 2.19 → 0.43 px, GES-V6-pull-110-narrow flight 0.49 px, EMU-006-close-far 0.44 px,
   close/open morphs 0.20–0.52 px; no row changed its verdict because of the comparison change.
2. **Input timing rule** (`demo/examples/replay.rs`, `crates/ramka/src/state_web.rs`, `input.rs`, `clock.rs`):
   keys, mouse pointer events, part activations and compositor (horizontal) wheels are applied **before** the
   frame their time reaches, at its frame time (headless: the frame is held while they dispatch; web: a poll inside
   a frame whose core frame has not run). ramka's JS touch input and the wheels it owns (vertical pull, Ctrl zoom)
   stay **after** the frame (probes: handled after the frame's rAF, shown a frame later). Refits: key slack 3 →
   −1 ms (GES-V8-plus-keys keys 0.7 ms before a vsync show a frame later, UI-006 0.5 ms after one in the next); the
   zoom buttons' disabled state lands a frame after a Zoom in/out activation (AT-F09); the layout toggle runs as
   the View Transition it is on ramka.dev (capture frame, update at the next; reduced motion at once). Discrete
   one-frame lags that hid in the allowance are gone (UI-202, FID-zoom-buttons, FID-thumb-click, MOR-close-escape-0,
   CLS-003 16.7 → ≤ 0.3 ms web); scroller, fling and VT models needed no refit (the scroller counts wheel latency
   from the wheel's own time).
3. **ramka.dev's touch dispatch for ramka's JS paths** (`zoom/gestures.rs`, `LightboxCore::JsTouchDispatch`): a touch
   double tap's zoom starts two frames after the frame its touchend reaches (the touchend is handled after the rAF,
   the React render makes the next frame long); during a pull, touch input reaches the page every other frame
   after the first three frames of the pull, and a release right behind a move waits for the next such frame
   (every recorded pull shows this pattern). GES-V8-double-tap-pixel 52.8 → 0.69 px web, FID-pan-coast-pixel 52.4 →
   1.3 px, UI-700-pull-release-100 14.2 → 2.6 px, GES-V6-pull-110-narrow 5.4 → 1.4 px. Not modelled: the wheel
   queue / merged scroll update (trackpad rows unchanged on web).
4. **Open morph at ramka.dev's modal frame count** (`Root::set_open_start_frames`): p = 0 three frames after the
   capture for a click, two for a tap (the mode of live's idle runs); the update callback and the overlay's reveal
   fades run with that frame. MOR-open-click-0 discrete 33.3 → 16.8 ms web (0.1 headless), latency −16.7 → 0;
   opacity 0.07 → 0.03.

### Changes in the web-timing pass (commits 7cdac5b…8412757)

See git history (`ff3b808`); summary: web frame clock and coalesced raw input, CSS transitions at the next style recalc, close flight from the item as painted, per-slide Zoom props.

### Changes in the determinism pass (commits 4616192…78bc169)

1. **Runner determinism** (`tools/live/record.mjs`, `run-rune-web.mjs`, `compare.mjs`, `demo/src/trace.rs`):
   frame-phase lock to the recording, per-scenario CDP clock calibration, the trace polls from its start, 30 Hz-paced
   runs are rerun; ramka.dev's own spread from 3 phase-locked repeats (the medoid became the reference). Headless trace records the presented frame's focus (the poll read the previous one: every Tab landed one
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
  CDP input sequence and timing. Every scenario ran three times; the median run is reported.
- **Headless lane:** the same steps replayed through Rune's in-process `Runtime` (`demo/examples/replay.rs`, 60 Hz
  virtual clock). CDP synthesised gestures (`synthesizeScrollGesture`) have no equivalent there and are skipped.
- **Time base:** `t = 0` is the first input event the page saw; each side is stamped with its frame time
  (ramka.dev: rAF timestamp; web port: the rAF timestamp the core ran at, `raf` in the trace; headless: the
  virtual frame clock locked to the recording's frame phase).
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

Prev = the previous report (`prev-summary.json`). Web = median of 3 runs ± (max − min). Gate columns: strict /
spread gate on the median run, and how many of the 3 web runs pass the strict gate. Live spread = worst ±1f error
of ramka.dev's own repeats against the reference.

| group | scenario | web px ±1f prev → median ±spread | web opacity ±1f prev → median ±spread | web strict/spread (strict passes) | headless px ±1f prev → now | headless opacity ±1f | headless strict/spread | live spread px / opacity / discrete ms |
|---|---|---|---|---|---|---|---|---|
| morph | MOR-open-click-0 | 0.08 → 0.50 ±0.00 | 0.07 → 0.03 ±0.00 | ✗/✗ (0/3) | 0.06 → 0.50 | 0.03 | ✗/✗ | 0.20 / 0.00 / 16.70 |
| morph | MOR-open-tap-narrow | 0.27 → 0.38 ±0.01 | 0.07 → 0.03 ±0.00 | ✗/✗ (0/3) | 0.24 → 0.25 | 0.03 | ✗/✗ | 0.26 / 0.00 / 33.40 |
| morph | MOR-close-escape-0 | 0.23 → 0.50 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.22 → 0.50 | 0.00 | ✓/✓ | 0.11 / 0.00 / 0.10 |
| morph | FID-escape-narrow | 0.26 → 0.39 ±0.01 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.08 → 0.19 | 0.00 | ✓/✓ | 0.31 / 0.00 / 0.10 |
| morph | FID-close-button-desk | 0.34 → 0.50 ±0.02 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.34 → 0.52 | 0.00 | ✓/✓ | 0.30 / 0.00 / 0.10 |
| morph | EMU-006-close-far | 1.73 → 1.80 ±0.01 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.71 → 1.75 | 0.00 | ✓/✓ | 416 / 0.14 / 33.40 |
| morph | OPN-reduced-motion-open | 0.00 → 0.00 ±0.00 | 0.23 → 0.26 ±0.00 | ✗/✗ (0/3) | 0.00 → 0.00 | 0.26 | ✗/✗ | 0.00 / 0.00 / 66.60 |
| morph | CLS-003-reduced-motion-close | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✗/✗ | 0.00 / 0.00 / 0.10 |
| navigation | UI-006-arrow-right | 0.37 → 0.37 ±0.00 | 0.01 → 0.01 ±0.00 | ✓/✓ (3/3) | 0.37 → 0.37 | 0.00 | ✓/✓ | 0.12 / 0.01 / 0.20 |
| navigation | FID-thumb-click-desk | 1.07 → 1.07 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.07 → 1.09 | 0.00 | ✓/✓ | 0.10 / 0.00 / 0.10 |
| navigation | UI-110-key-repeat | 12.35 → 107 ±19.96 | 0.26 → 0.26 ±0.00 | ✗/✗ (0/3) | 13.42 → 12.75 | 0.25 | ✗/✗ | 185 / 0.01 / 33.40 |
| wheel | GES-156-wheel-notch-40 | 0.43 → 0.46 ±0.03 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.43 → 0.43 | 0.00 | ✓/✓ | 0.07 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-100 | 1.41 → 1.39 ±0.02 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.40 → 1.40 | 0.00 | ✓/✓ | 0.08 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-100-back | 0.70 → 0.70 ±0.15 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.66 → 0.66 | 0.00 | ✓/✓ | 0.15 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-250 | 1.59 → 1.59 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.59 → 1.59 | 0.00 | ✓/✓ | 2.37 / 0.00 / 0.10 |
| wheel | GES-156-wheel-notch-600 | 3.37 → 2.23 ±1.07 | 0.14 → 0.14 ±0.00 | ✗/✗ (0/3) | 3.31 → 3.31 | 0.14 | ✗/✗ | 4.13 / 0.00 / 16.70 |
| wheel | GES-156-wheel-3notches | 2.41 → 2.58 ±0.40 | 0.00 → 0.00 ±0.00 | ✓/✓ (2/3) | 3.45 → 3.45 | 0.00 | ✓/✓ | 0.58 / 0.00 / 0.10 |
| wheel | UI-711-wheel-1000 | 3.69 → 2.33 ±1.32 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 2.33 → 2.33 | 0.00 | ✓/✓ | 0.10 / 0.00 / 16.70 |
| wheel | GES-154-trackpad-stream | 6.94 → 5.01 ±1.25 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 6.91 → 4.99 | 0.00 | ✗/✗ | 2.33 / 0.01 / 0.20 |
| wheel | GES-154-trackpad-stream-small | 3.18 → 3.19 ±0.11 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.26 → 2.26 | 0.00 | ✓/✓ | 1.00 / 0.00 / 0.00 |
| wheel | GES-154-trackpad-long | 38.03 → 36.15 ±0.00 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 36.16 → 4.25 | 0.00 | ✗/✗ | 2.60 / 0.01 / 16.70 |
| wheel | FID-trackpad-back-desk | 7.10 → 7.08 ±2.32 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 7.04 → 4.81 | 0.00 | ✗/✗ | 2.33 / 0.00 / 16.60 |
| wheel | FID-wheel-edge-start-desk | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| wheel | FID-wheel-edge-end-desk | 0.34 → 0.34 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.34 → 0.34 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| wheel | GES-154-synth-mouse-gesture | 73.82 → 48.92 ±19.54 | 0.29 → 0.27 ±0.11 | ✗/✗ (0/3) | 403 → 403 | 0.00 | ✗/✗ | 6.25 / 0.03 / 15.60 |
| touch | GES-V1-swipe | 4.34 → 4.35 ±0.36 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 4.31 → 4.31 | 0.00 | ✓/✓ | 1.14 / 0.00 / 16.70 |
| touch | GES-V4b-flick-300-pixel | 4.01 → 4.02 ±0.18 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.16 → 3.16 | 0.00 | ✓/✓ | 3.11 / 0.00 / 33.30 |
| touch | GES-V4b-flick-800-pixel | 2.99 → 3.05 ±2.31 | 0.00 → 0.00 ±0.00 | ✗/✗ (1/3) | 3.28 → 3.28 | 0.00 | ✓/✓ | 0.28 / 0.00 / 0.10 |
| touch | GES-V4b-flick-2000-pixel | 7.58 → 7.68 ±0.28 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 7.58 → 7.58 | 0.00 | ✓/✓ | 6.82 / 0.00 / 16.70 |
| touch | GES-V4b-flick-4000-pixel | 15.46 → 15.46 ±0.54 | 0.00 → 0.00 ±0.00 | ✗/✓ (0/3) | 15.16 → 15.16 | 0.00 | ✗/✓ | 18.32 / 0.00 / 16.70 |
| touch | GES-V4b-flick-800-desk | 10.75 → 10.84 ±0.21 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 10.73 → 10.73 | 0.00 | ✗/✗ | 1.00 / 0.00 / 0.10 |
| touch | GES-V4a-drag-0.4-pixel | 4.01 → 3.95 ±0.24 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.01 → 3.01 | 0.00 | ✓/✓ | 12.76 / 0.00 / 0.00 |
| touch | GES-V4a-drag-0.6-pixel | 3.10 → 3.10 ±0.72 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 3.35 → 3.35 | 0.00 | ✗/✗ | 3.04 / 0.00 / 0.20 |
| touch | GES-V4c-reverse-pixel | 431 → 431 ±419 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 432 → 432 | 0.00 | ✗/✗ | 432 / 0.00 / 16.80 |
| touch | GES-152-edge-pixel | 0.26 → 0.26 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.01 → 0.01 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| touch | GES-155-interrupt-pixel | 7.64 → 7.73 ±0.19 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 7.54 → 7.54 | 0.00 | ✓/✓ | 3.27 / 0.00 / 16.70 |
| zoom | GES-V8-double-click-desk | 0.34 → 0.08 ±0.28 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.06 → 0.06 | 0.00 | ✓/✓ | 0.32 / 0.00 / 0.00 |
| zoom | FID-dblclick-zoom-out-desk | 0.08 → 0.23 ±0.15 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.09 → 0.09 | 0.00 | ✓/✓ | 0.14 / 0.01 / 0.00 |
| zoom | GES-V8-double-tap-pixel | 52.78 → 0.69 ±0.01 | 0.19 → 0.00 ±0.00 | ✓/✓ (3/3) | 52.29 → 0.34 | 0.00 | ✓/✓ | 0.23 / 0.00 / 0.00 |
| zoom | GES-V8-ctrl-wheel-pinch | 11.49 → 11.49 ±7.93 | 0.00 → 0.00 ±0.00 | ✗/✗ (1/3) | 132 → 132 | 0.00 | ✗/✗ | 11.09 / 0.00 / 0.20 |
| zoom | FID-pan-coast-desk | 0.55 → 0.13 ±0.29 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.52 → 0.12 | 0.00 | ✓/✓ | 0.42 / 0.00 / 0.00 |
| zoom | FID-pan-coast-pixel | 52.43 → 1.32 ±0.08 | 0.19 → 0.00 ±0.00 | ✓/✓ (3/3) | 52.33 → 6.10 | 0.00 | ✓/✓ | 0.27 / 0.00 / 0.00 |
| zoom | GES-V8-plus-keys | 1.39 → 1.28 ±1.15 | 0.10 → 0.10 ±0.10 | ✗/✗ (0/3) | 0.23 → 0.21 | 0.00 | ✓/✓ | 2.32 / 0.00 / 17.10 |
| zoom | FID-zoom-buttons-desk | 0.81 → 0.35 ±0.48 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.18 → 0.18 | 0.00 | ✓/✓ | 0.36 / 0.00 / 0.10 |
| zoom | AT-F09-zoom-in-disable-focus | 2.13 → 1.44 ±1.16 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.21 → 0.21 | 0.00 | ✓/✓ | 0.73 / 0.00 / 0.10 |
| pull | GES-V6-pull-90 | 1.25 → 2.92 ±0.03 | 0.01 → 0.02 ±0.00 | ✗/✗ (0/3) | 1.28 → 1.83 | 0.01 | ✗/✓ | 1.84 / 0.01 / 0.00 |
| pull | GES-V6-pull-110-narrow | 5.39 → 1.44 ±0.02 | 0.05 → 0.02 ±0.00 | ✗/✗ (0/3) | 5.84 → 2.10 | 0.01 | ✗/✗ | 2.06 / 0.01 / 16.70 |
| pull | GES-V6-flick-30-narrow | 0.95 → 0.95 ±3.01 | 0.01 → 0.00 ±0.02 | ✓/✓ (2/3) | 0.20 → 0.25 | 0.00 | ✓/✓ | 6.81 / 0.05 / 16.70 |
| pull | UI-700-pull-release-100 | 14.16 → 2.65 ±0.04 | 0.05 → 0.02 ±0.00 | ✗/✗ (0/3) | 14.57 → 2.00 | 0.02 | ✗/✗ | 1.01 / 0.01 / 0.00 |
| pull | UI-700-pull-reverse-midflight | 1.50 → 1.48 ±0.04 | 0.01 → 0.01 ±0.00 | ✓/✓ (3/3) | 1.12 → 1.12 | 0.01 | ✓/✓ | 1.11 / 0.01 / 0.00 |
| pull | GES-850-wheel-pull | 0.43 → 0.43 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.43 → 0.43 | 0.00 | ✓/✓ | 0.14 / 0.00 / 0.00 |
| pull | GES-850-wheel-pull-dismiss | 2.63 → 0.43 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 2.19 → 0.43 | 0.00 | ✓/✓ | 0.15 / 0.00 / 0.10 |
| keys | UI-202-tab-order | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.10 |
| keys | UI-208-escape-ring | 0.17 → 0.50 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.16 → 0.50 | 0.00 | ✓/✓ | 0.13 / 0.00 / 0.10 |
| keys | UI-710-layout-toggle | 0.00 → 0.00 ±0.00 | 0.13 → 0.03 ±0.00 | ✗/✗ (0/3) | 0.00 → 0.00 | 0.03 | ✗/✗ | 0.00 / 0.00 / 0.00 |

Reading the table:

- **Morph**: flights compared raw (endpoints included) within 0.25–0.52 px; closes pass on both lanes. The open rows
  fail on 0.03 opacity (the strip's slower fade-in: live 0.06 / 0.15 / 0.28 where the port follows the chrome's
  200 ms fade) and MOR-open-click-0 web on a 16.8 ms discrete pair (one frame of 16.7 + rounding); the morph start
  is now at ramka.dev's modal frame.
- **Wheel**: single notches and the wheel pull pass; trackpad-long 36 px web (4.3 headless), trackpad-stream 5.0,
  trackpad-back 4.8, notch-600 3.3 px fail on the wheel queue (not modelled, below).
- **Touch**: flings 3–8 px; flick-4000 15 px (inside live's own 18 px); flick-800-desk 10.7 px; reverse-pixel is
  bimodal on ramka.dev.
- **Zoom**: every touch and desktop zoom row ≤ 2 px except the Ctrl+wheel pinch (Rune's magnify path) and
  plus-keys on the web lane (first key's zoom start, 0.10).
- **Pull**: touch pulls within 1.4–2.9 px; they fail on `pull_progress` 0.011–0.021 (the dispatched pairs carry the
  moves that arrived by the dispatch, 2–7 ms after the vsync; the port's carry the moves up to the vsync).

## Pixel gates

Re-run 2026-12-05 after the page-geometry / input-timing pass: every region within 0.002 SSIM of the previous run
except the mid-pull rows, whose backdrop now shows ramka.dev's page behind it (both pages at the same offset).

`node tools/live/pixels.mjs`: ramka.dev and the Rune web build in the same state, viewport and scheme at DPR 2;
per region SSIM (luma, 8×8 windows; 1 = identical) / mean absolute RGB difference (0–255). Side-by-side images:
`tools/live/report/pixels/<state>-<viewport>-<scheme>.side.jpg` (live left, port right, regions outlined).

| state | viewport | scheme | region SSIM / mean abs RGB diff |
|---|---|---|---|
| home | 1280x720 | light | tiles 0.884 / 6.1 |
| open | 1280x720 | light | close 0.994 / 4.0; zoom_capsule 0.966 / 6.1; layout_toggle 0.993 / 3.8; icon_close 0.998 / 6.4; icon_zoom_in 0.991 / 7.8; caption 0.860 / 11.1; strip 0.977 / 1.8; media 0.698 / 7.8 |
| zoomed | 1280x720 | light | close 0.996 / 0.8; zoom_capsule 0.973 / 1.7; layout_toggle 1.000 / 0.0; icon_close 1.000 / 0.9; icon_zoom_in 0.992 / 2.9; caption 0.544 / 17.7; strip 0.771 / 6.6; media 0.723 / 7.3 |
| pull | 1280x720 | light | close 1.000 / 0.0; zoom_capsule 1.000 / 0.0; layout_toggle 1.000 / 0.0; icon_close 1.000 / 0.0; icon_zoom_in 1.000 / 0.0; caption 0.688 / 10.8; strip 0.926 / 2.7; media 0.774 / 6.3 |
| tooltip | 1280x720 | light | close 0.994 / 3.8; zoom_capsule 0.966 / 6.1; layout_toggle 0.993 / 3.8; icon_close 0.998 / 6.2; icon_zoom_in 0.991 / 7.8; caption 0.860 / 11.1; strip 0.977 / 1.8; media 0.698 / 7.8; tooltip 0.934 / 5.2 |
| focus | 1280x720 | light | close 0.995 / 4.1; zoom_capsule 0.966 / 6.1; layout_toggle 0.993 / 3.8; icon_close 0.998 / 6.4; icon_zoom_in 0.991 / 7.8; caption 0.860 / 11.1; strip 0.977 / 1.8; media 0.697 / 7.8 |
| home | 1280x720 | dark | tiles 0.878 / 5.9 |
| open | 1280x720 | dark | close 0.878 / 8.0; zoom_capsule 0.837 / 10.7; layout_toggle 0.918 / 6.7; icon_close 0.838 / 14.3; icon_zoom_in 0.939 / 13.9; caption 0.813 / 14.1; strip 0.976 / 1.9; media 0.699 / 7.9 |
| zoomed | 1280x720 | dark | close 0.994 / 1.1; zoom_capsule 0.992 / 0.9; layout_toggle 1.000 / 0.0; icon_close 0.992 / 1.8; icon_zoom_in 0.991 / 3.1; caption 0.544 / 17.7; strip 0.771 / 6.6; media 0.724 / 7.3 |
| pull | 1280x720 | dark | close 1.000 / 0.0; zoom_capsule 1.000 / 0.0; layout_toggle 1.000 / 0.0; icon_close 1.000 / 0.0; icon_zoom_in 1.000 / 0.0; caption 0.688 / 10.8; strip 0.924 / 2.7; media 0.775 / 6.3 |
| tooltip | 1280x720 | dark | close 0.958 / 7.9; zoom_capsule 0.837 / 10.7; layout_toggle 0.918 / 6.7; icon_close 0.950 / 14.1; icon_zoom_in 0.939 / 13.9; caption 0.813 / 14.1; strip 0.976 / 1.9; media 0.699 / 7.9; tooltip 0.952 / 4.1 |
| focus | 1280x720 | dark | close 0.885 / 8.2; zoom_capsule 0.837 / 10.7; layout_toggle 0.918 / 6.7; icon_close 0.838 / 14.3; icon_zoom_in 0.939 / 13.9; caption 0.813 / 14.1; strip 0.976 / 1.9; media 0.699 / 7.9 |
| home | 412x839 | light | tiles 0.911 / 5.4 |
| open | 412x839 | light | close 0.996 / 0.5; icon_close 1.000 / 0.1; caption 0.860 / 11.1; strip 0.985 / 1.5; media 0.887 / 4.0 |
| zoomed | 412x839 | light | close 1.000 / 0.7; icon_close 1.000 / 0.7; caption 0.871 / 7.8; strip 0.826 / 7.2; media 0.852 / 5.5 |
| pull | 412x839 | light | close 0.855 / 3.3; icon_close 0.744 / 6.4; caption 0.993 / 0.9; strip 0.922 / 3.4; media 0.869 / 4.5 |
| tooltip | 412x839 | light | close 0.995 / 0.6; icon_close 1.000 / 0.1; caption 0.860 / 11.1; strip 0.985 / 1.5; media 0.887 / 4.0; tooltip 0.935 / 5.0 |
| focus | 412x839 | light | close 0.996 / 0.7; icon_close 1.000 / 0.1; caption 0.860 / 11.1; strip 0.985 / 1.5; media 0.887 / 4.0 |
| home | 412x839 | dark | tiles 0.908 / 5.4 |
| open | 412x839 | dark | close 0.981 / 1.8; icon_close 0.979 / 2.9; caption 0.813 / 14.1; strip 0.982 / 1.6; media 0.887 / 4.0 |
| zoomed | 412x839 | dark | close 1.000 / 0.7; icon_close 1.000 / 0.7; caption 0.873 / 7.7; strip 0.827 / 7.2; media 0.853 / 5.5 |
| pull | 412x839 | dark | close 0.845 / 3.0; icon_close 0.698 / 6.8; caption 0.993 / 0.9; strip 0.919 / 3.5; media 0.866 / 4.5 |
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
- **Mid-pull** regions: the translucent backdrop shows the same page section on both sides now (the port has
  ramka.dev's page layout); the 412 close button and glyph (0.70–0.86) differ by the faded chrome's exact opacity at
  the screenshot instant.
- **Focus ring** state (Tab to Close at 1280, ring visible): the Close region scores 0.995 (light) / 0.885 (dark); at 412 0.996 / 0.980.

## What still differs

See docs/DEVIATIONS.md for the full list with spec ids. Scenarios failing the strict gate on the median run:
web 20 (list below), headless 19 (the same minus GES-V4b-flick-800-pixel and GES-V8-plus-keys, plus
CLS-003-reduced-motion-close, which fails headless only on a focus-return frame the headless replay cannot present).

**(i) Rune limitations** (draft issues in `docs/rune-issues/`, not filed):
- GES-V8-ctrl-wheel-pinch (12.2 px web, 132 headless): Ctrl+wheel goes through Rune's magnify path (−deltaY/200)
  while ramka zooms from the DOM wheel delta. The port's raw web wheel listener (`raw_web.rs`) already sees the DOM
  Ctrl wheels and could feed them to the core as `WheelInput { ctrl: true }` (bypassing Rune's magnify) — checked,
  not done in this pass; the headless lane would need Rune to deliver a Ctrl wheel as a wheel event.
- GES-154-synth-mouse-gesture: CDP `synthesizeScrollGesture` (fling with phases), web lane only; DOM wheels carry no
  phase.
- GES-V4a-drag-0.6-pixel: a discrete index-change frame (3.8 px within tolerance); the 412.19 px web canvas.

**(ii) ramka.dev run-to-run variation / environment:**
- GES-V4c-reverse-pixel: bimodal on ramka.dev (432 px live spread).
- GES-V4b-flick-4000-pixel: 15 px, inside live's own 18 px (passes the spread gate).
- UI-110-key-repeat: strip track 108 px web / 13 px headless against live's own 185 px spread; index changes now
  land in the same frame as live on the web lane (headless: 8 one-frame mismatches from the −1 ms key slack).
- MOR-open-click-0 / MOR-open-tap-narrow: emulated at live's modal start frame; strip fade-in 0.03.
- OPN-reduced-motion-open: content/strip fade 0.26 (ramka.dev's first frames after the click are 25–50 ms long).

**(iii) Port differences not fixed in this pass:**
- Wheel queue: ramka.dev's main-thread wheel queue and the merged scroll update when two wheels land in one frame
  (GES-154-trackpad-long 36 px web, trackpad-stream 5.0, FID-trackpad-back-desk 4.8, GES-156-wheel-notch-600 3.3 px
  + trigger fade 0.14) — not modelled.
- Touch pull dispatch: pulls follow ramka.dev's every-other-frame pattern, but each dispatch carries only the moves
  up to the vsync (ramka.dev's carry those up to 2–7 ms after it): GES-V6-pull-90, GES-V6-pull-110-narrow,
  UI-700-pull-release-100 fail on `pull_progress` 0.011–0.021 (px ≤ 2.9). A global 6 ms touch dispatch slack fixed
  these but broke the zoomed pan and double tap rows; not kept.
- GES-V4b-flick-800-desk 10.7 px (fling start on a release during ramka.dev's re-render); GES-V4b-flick-800-pixel
  web 1/3 runs (one discrete pair at 16.8 ms).
- GES-V8-plus-keys web: the first key's zoom start a frame early in 3/3 web runs (headless passes; the key lands
  0.7 ms before a vsync and the web lane's key slack is 0 ms, headless −1 ms).
- UI-710-layout-toggle: strip re-fade 0.03 (the toggle's View Transition timing now matches; the fade curve does not).
- Mini fixture text field and Stage pull view (library fixtures only; homepage unaffected).
