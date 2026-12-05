# FIDELITY-REPORT

Owner: F-SIGNOFF. How close the port is to ramka.dev on desktop Chrome, measured on 2026-12-04 with the L-COMPARE
tooling (`tools/live/README.md`). Every number below comes from these runs; the raw data is in
`tools/live/report/summary.json` (latest), `tools/live/report/baseline-summary.json` (first comparator run),
`tools/live/report/index.html` (per-scenario plots) and `tools/live/report/pixels/` (screenshots, scores).

## Summary

Re-run 2026-12-05 after the input-queue pass (commits 54575c4…58d1454), both lanes, 3 web runs per scenario.
Raw data: `tools/live/report/summary.json` (this run; web rows carry `spread` over 3 runs), `report/prev-summary.json`
(the previous report, commit 0a335bb), `report/live-spread.json` (ramka.dev's own spread).

- **Gates**: web **40 / 55** strict (was 35), 43 / 55 spread gate (was 36); headless **43 / 55** strict (was 36),
  46 / 55 spread gate (was 38). Tolerances unchanged; nothing skipped.
- **Newly passing**: GES-154-trackpad-long, FID-trackpad-back-desk, GES-156-wheel-notch-600, GES-V8-ctrl-wheel-pinch
  (both lanes), GES-V8-plus-keys and GES-154-trackpad-stream (web), CLS-003-reduced-motion-close and
  UI-700-pull-release-100 (headless). **Newly failing (web only)**: GES-V4b-flick-2000-pixel (9.23 px vs 8.64,
  0/3 runs; headless 7.58 passes), GES-156-wheel-notch-250 (16.8 ms discrete vs a 16.8 ms frame, 1/3 runs).
  GES-V4b-flick-800-pixel stays failing on web (8.54 px, 0/3; was 1/3).
- **Pixel gates**: re-run; every region within 0.001 SSIM of the previous run (no rendering change).

### Changes in the input-queue pass (commits 54575c4…58d1454)

1. **Wheel dispatch and merge** (`slides/scroller.rs`, `input::WHEEL_DISPATCH_SLACK_MS`): every wheel — compositor
   scrolled or one ramka's JS owns (pull, Ctrl zoom) — is dispatched in the main frame of the first vsync ≥
   `t − 0.5 ms`; wheels that share it merge into one update. Single notches bound the cut-off to 0.1–1.9 ms
   (notch-600 at 0.1 ms shows a frame before notch-100 / 3notches at 1.9 ms), Ctrl+wheel's merged pair to ≥ 0.4 ms.
   Within long streams ramka.dev's cut-off drifts by ~2 ms between sessions (trackpad-long reference and probes
   31–31.7 ms before the handling frame, trackpad-stream 33.0–33.7 ms), so one value cannot place every merge.
   A late-delivered wheel now takes its dispatch frame's latency: this was the trackpad-long lane gap (web 36.2 →
   4.2 px, headless 4.25 — the web host hands a wheel handled after Rune's rAF over a frame later, and the
   "moving" +1 frame was read at the arrival frame).
2. **Trigger hide start** (`root/lifecycle.rs`): a deferred trigger-hide transition held its target from the commit
   task, so the commit frame showed the new tile at 0.62 opacity (trackpad-long/back: three extra discrete
   changes). It now holds 1 until it starts.
3. **One key slack** (`input::KEY_FRAME_SLACK_MS = −1 ms`) for both lanes: GES-V8-plus-keys web 0/3 → 3/3,
   UI-110-key-repeat web 107 → 14.5 px.
4. **rAF focus return in the headless trace**: the plain close's `requestAnimationFrame(focusReturnTarget)` runs
   after ramka.dev's sampler (registered a frame earlier); the headless trace reads it a frame later too
   (CLS-003-reduced-motion-close headless passes).
5. **Ctrl+wheel**: web feeds DOM Ctrl wheels straight to the core (Rune's magnify copy skipped); headless keeps
   Rune's magnify path with the inverse mapping. The 120 ms pinch-end timer starts when the handler runs (it
   started at `event.timeStamp`: snap one frame early). GES-V8-ctrl-wheel-pinch web 11.5 → 2.2 px (3/3), headless
   132 → 0.76 px.
6. **Pull touch dispatch window** (`LightboxCore::touch_dispatch_window`, `JS_TOUCH_DISPATCH_MS = 5.95`): in the
   pull's every-other-frame phase a dispatch carries the moves up to 5.95 ms past the previous vsync (probes:
   each pair's first handler 6.0–7.4 ms after it; references: 5.4 and 5.9 ms carried, 6.0 ms not). Only that
   phase: double tap and zoomed pan keep their dispatch. UI-700-pull-release-100 headless 2.0 → 0.02 px. Web
   pointer/wheel coordinates now keep Chrome's fractional `clientX/Y` (web-sys binds them as `i32`).

### Changes in the page-geometry / input-timing pass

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
| morph | MOR-open-click-0 | 0.50 → 0.50 ±0.00 | 0.03 → 0.03 ±0.00 | ✗/✗ (0/3) | 0.50 → 0.50 | 0.03 | ✗/✗ | 0.20 / 0.00 / 16.70 |
| morph | MOR-open-tap-narrow | 0.38 → 0.37 ±0.01 | 0.03 → 0.03 ±0.00 | ✗/✗ (0/3) | 0.25 → 0.25 | 0.03 | ✗/✗ | 0.26 / 0.00 / 33.40 |
| morph | MOR-close-escape-0 | 0.50 → 0.50 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.50 → 0.50 | 0.00 | ✓/✓ | 0.11 / 0.00 / 0.10 |
| morph | FID-escape-narrow | 0.39 → 0.39 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.19 → 0.19 | 0.00 | ✓/✓ | 0.31 / 0.00 / 0.10 |
| morph | FID-close-button-desk | 0.52 → 0.52 ±0.02 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.52 → 0.52 | 0.00 | ✓/✓ | 0.30 / 0.00 / 0.10 |
| morph | EMU-006-close-far | 1.80 → 1.72 ±0.08 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.75 → 1.75 | 0.00 | ✓/✓ | 416 / 0.14 / 33.40 |
| morph | OPN-reduced-motion-open | 0.00 → 0.00 ±0.00 | 0.26 → 0.26 ±0.00 | ✗/✗ (0/3) | 0.00 → 0.00 | 0.26 | ✗/✗ | 0.00 / 0.00 / 66.60 |
| morph | CLS-003-reduced-motion-close | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.10 |
| navigation | UI-006-arrow-right | 0.37 → 0.37 ±0.00 | 0.01 → 0.01 ±0.01 | ✓/✓ (2/3) | 0.37 → 0.37 | 0.00 | ✓/✓ | 0.12 / 0.01 / 0.20 |
| navigation | FID-thumb-click-desk | 1.07 → 1.07 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.09 → 1.09 | 0.00 | ✓/✓ | 0.10 / 0.00 / 0.10 |
| navigation | UI-110-key-repeat | 108 → 14.27 ±27.98 | 0.26 → 0.27 ±0.02 | ✗/✗ (0/3) | 12.75 → 12.75 | 0.25 | ✗/✗ | 185 / 0.01 / 33.40 |
| wheel | GES-156-wheel-notch-40 | 0.46 → 0.46 ±0.05 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.43 → 0.43 | 0.00 | ✓/✓ | 0.07 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-100 | 1.39 → 1.39 ±0.01 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.40 → 1.40 | 0.00 | ✓/✓ | 0.08 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-100-back | 0.70 → 0.63 ±0.10 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.66 → 0.66 | 0.00 | ✓/✓ | 0.15 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-250 | 1.59 → 1.59 ±1.62 | 0.00 → 0.00 ±0.00 | ✗/✗ (1/3) | 1.59 → 1.59 | 0.00 | ✓/✓ | 2.37 / 0.00 / 0.10 |
| wheel | GES-156-wheel-notch-600 | 3.29 → 3.43 ±0.00 | 0.14 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.31 → 3.43 | 0.00 | ✓/✓ | 4.13 / 0.00 / 16.70 |
| wheel | GES-156-wheel-3notches | 2.58 → 4.15 ±1.56 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.45 → 3.45 | 0.00 | ✓/✓ | 0.58 / 0.00 / 0.10 |
| wheel | UI-711-wheel-1000 | 2.33 → 3.62 ±0.44 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 2.33 → 2.33 | 0.00 | ✓/✓ | 0.10 / 0.00 / 16.70 |
| wheel | GES-154-trackpad-stream | 5.01 → 5.86 ±0.09 | 0.01 → 0.00 ±0.00 | ✓/✓ (2/3) | 4.99 → 5.86 | 0.00 | ✗/✗ | 2.33 / 0.01 / 0.20 |
| wheel | GES-154-trackpad-stream-small | 3.19 → 2.25 ±0.16 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 2.26 → 2.26 | 0.00 | ✓/✓ | 1.00 / 0.00 / 0.00 |
| wheel | GES-154-trackpad-long | 36.15 → 4.27 ±1.70 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 4.25 → 4.25 | 0.00 | ✓/✓ | 2.60 / 0.01 / 16.70 |
| wheel | FID-trackpad-back-desk | 7.02 → 4.76 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 4.81 → 4.81 | 0.00 | ✓/✓ | 2.33 / 0.00 / 16.60 |
| wheel | FID-wheel-edge-start-desk | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| wheel | FID-wheel-edge-end-desk | 0.34 → 0.34 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.34 → 0.34 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| wheel | GES-154-synth-mouse-gesture | 50.09 → 59.74 ±29.82 | 0.27 → 0.28 ±0.02 | ✗/✗ (0/3) | 403 → 403 | 0.00 | ✗/✗ | 6.25 / 0.03 / 15.60 |
| touch | GES-V1-swipe | 4.34 → 4.34 ±0.07 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 4.31 → 4.31 | 0.00 | ✓/✓ | 1.14 / 0.00 / 16.70 |
| touch | GES-V4b-flick-300-pixel | 3.99 → 4.07 ±0.14 | 0.00 → 0.00 ±0.01 | ✓/✓ (2/3) | 3.16 → 3.16 | 0.00 | ✓/✓ | 3.11 / 0.00 / 33.30 |
| touch | GES-V4b-flick-800-pixel | 2.98 → 8.54 ±5.72 | 0.00 → 0.02 ±0.03 | ✗/✗ (0/3) | 3.28 → 3.28 | 0.00 | ✓/✓ | 0.28 / 0.00 / 0.10 |
| touch | GES-V4b-flick-2000-pixel | 7.77 → 9.23 ±6.37 | 0.00 → 0.00 ±0.01 | ✗/✗ (0/3) | 7.58 → 7.58 | 0.00 | ✓/✓ | 6.82 / 0.00 / 16.70 |
| touch | GES-V4b-flick-4000-pixel | 15.46 → 14.43 ±0.48 | 0.00 → 0.00 ±0.00 | ✗/✓ (0/3) | 15.16 → 15.16 | 0.00 | ✗/✓ | 18.32 / 0.00 / 16.70 |
| touch | GES-V4b-flick-800-desk | 10.84 → 10.64 ±0.22 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 10.73 → 10.73 | 0.00 | ✗/✗ | 1.00 / 0.00 / 0.10 |
| touch | GES-V4a-drag-0.4-pixel | 3.95 → 3.53 ±0.12 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.01 → 3.01 | 0.00 | ✓/✓ | 12.76 / 0.00 / 0.00 |
| touch | GES-V4a-drag-0.6-pixel | 3.78 → 3.43 ±0.09 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.35 → 3.35 | 0.00 | ✓/✓ | 3.04 / 0.00 / 0.20 |
| touch | GES-V4c-reverse-pixel | 431 → 431 ±0.00 | 0.00 → 0.00 ±0.00 | ✗/✓ (0/3) | 432 → 432 | 0.00 | ✗/✓ | 432 / 0.00 / 16.80 |
| touch | GES-152-edge-pixel | 0.26 → 0.26 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.01 → 0.01 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| touch | GES-155-interrupt-pixel | 7.73 → 7.65 ±0.12 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 7.54 → 7.54 | 0.00 | ✓/✓ | 3.27 / 0.00 / 16.70 |
| zoom | GES-V8-double-click-desk | 0.08 → 0.05 ±0.29 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.06 → 0.06 | 0.00 | ✓/✓ | 0.32 / 0.00 / 0.00 |
| zoom | FID-dblclick-zoom-out-desk | 0.23 → 0.22 ±0.16 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.09 → 0.09 | 0.00 | ✓/✓ | 0.14 / 0.01 / 0.00 |
| zoom | GES-V8-double-tap-pixel | 0.69 → 0.69 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.34 → 0.34 | 0.00 | ✓/✓ | 0.23 / 0.00 / 0.00 |
| zoom | GES-V8-ctrl-wheel-pinch | 12.17 → 1.59 ±4.48 | 0.00 → 0.00 ±0.00 | ✓/✓ (2/3) | 132 → 0.76 | 0.00 | ✓/✓ | 11.09 / 0.00 / 0.20 |
| zoom | FID-pan-coast-desk | 0.13 → 0.13 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.12 → 0.12 | 0.00 | ✓/✓ | 0.42 / 0.00 / 0.00 |
| zoom | FID-pan-coast-pixel | 1.28 → 0.97 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 6.10 → 6.10 | 0.00 | ✓/✓ | 0.27 / 0.00 / 0.00 |
| zoom | GES-V8-plus-keys | 1.95 → 1.66 ±0.67 | 0.10 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.21 → 0.21 | 0.00 | ✓/✓ | 2.32 / 0.00 / 17.10 |
| zoom | FID-zoom-buttons-desk | 0.35 → 0.36 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.18 → 0.18 | 0.00 | ✓/✓ | 0.36 / 0.00 / 0.10 |
| zoom | AT-F09-zoom-in-disable-focus | 1.44 → 1.55 ±0.58 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.21 → 0.21 | 0.00 | ✓/✓ | 0.73 / 0.00 / 0.10 |
| pull | GES-V6-pull-90 | 2.92 → 1.99 ±0.00 | 0.02 → 0.01 ±0.00 | ✗/✓ (0/3) | 1.83 → 1.83 | 0.01 | ✗/✓ | 1.84 / 0.01 / 0.00 |
| pull | GES-V6-pull-110-narrow | 1.44 → 1.91 ±0.02 | 0.02 → 0.02 ±0.00 | ✗/✗ (0/3) | 2.10 → 2.10 | 0.01 | ✗/✗ | 2.06 / 0.01 / 16.70 |
| pull | GES-V6-flick-30-narrow | 0.95 → 0.95 ±0.00 | 0.00 → 0.00 ±0.01 | ✓/✓ (3/3) | 0.25 → 0.25 | 0.00 | ✓/✓ | 6.81 / 0.05 / 16.70 |
| pull | UI-700-pull-release-100 | 2.61 → 2.19 ±0.03 | 0.02 → 0.02 ±0.00 | ✗/✗ (0/3) | 2.00 → 0.02 | 0.00 | ✓/✓ | 1.01 / 0.01 / 0.00 |
| pull | UI-700-pull-reverse-midflight | 1.48 → 1.30 ±0.04 | 0.01 → 0.01 ±0.00 | ✓/✓ (3/3) | 1.12 → 1.12 | 0.01 | ✓/✓ | 1.11 / 0.01 / 0.00 |
| pull | GES-850-wheel-pull | 0.43 → 0.43 ±0.01 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.43 → 0.43 | 0.00 | ✓/✓ | 0.14 / 0.00 / 0.00 |
| pull | GES-850-wheel-pull-dismiss | 0.43 → 0.43 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.43 → 0.43 | 0.00 | ✓/✓ | 0.15 / 0.00 / 0.10 |
| keys | UI-202-tab-order | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.10 |
| keys | UI-208-escape-ring | 0.50 → 0.50 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.50 → 0.50 | 0.00 | ✓/✓ | 0.13 / 0.00 / 0.10 |
| keys | UI-710-layout-toggle | 0.00 → 0.00 ±0.00 | 0.03 → 0.03 ±0.00 | ✗/✗ (0/3) | 0.00 → 0.00 | 0.03 | ✗/✗ | 0.00 / 0.00 / 0.00 |

Reading the table:

- **Morph**: flights compared raw (endpoints included) within 0.25–0.52 px; closes pass on both lanes. The open rows
  fail on 0.03 opacity (the strip's slower fade-in: live 0.06 / 0.15 / 0.28 where the port follows the chrome's
  200 ms fade) and MOR-open-click-0 web on a 16.8 ms discrete pair (one frame of 16.7 + rounding); the morph start
  is now at ramka.dev's modal frame.
- **Wheel**: every wheel row passes on both lanes except GES-154-trackpad-stream headless (index a frame early),
  GES-156-wheel-notch-250 web (trigger fade start + jitter) and the CDP synthesized gesture.
- **Touch**: flings 3–8 px headless; on web flick-800/2000-pixel vary 3–14 px between runs; flick-4000 inside live's
  own 18 px; flick-800-desk 10.7 px; reverse-pixel is bimodal on ramka.dev.
- **Zoom**: every zoom row passes on both lanes (Ctrl+wheel pinch 2.2 px web, 0.76 headless).
- **Pull**: positions within 0.02–2.2 px; GES-V6-pull-90 / -110-narrow fail on `pull_progress` 0.014–0.015 (at
  live's own spread), UI-700-pull-release-100 on web only (0.016).

## Pixel gates

Re-run 2026-12-05 after the input-queue pass: every region within 0.001 SSIM of the previous run (values below).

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

See docs/DEVIATIONS.md for the full list with spec ids. Scenarios failing the strict gate on the median run: web 15,
headless 12. Per row: measured error / tolerance; live = ramka.dev's own worst repeat against the reference
(`live-spread.json`); px = ±1f position error, op = ±1f opacity error, disc = worst discrete offset.

| scenario | lanes | measured / tolerance | live spread | reason |
|---|---|---|---|---|
| MOR-open-click-0 | both | op 0.033 / 0.01 (web also 1 discrete mismatch) | 0.20 px, op 0.001, 16.7 ms | the strip's slower fade-in at open (live 0.06/0.15/0.28 where the port follows the chrome's 200 ms fade); web: one focus change a frame off |
| MOR-open-tap-narrow | both | op 0.034 / 0.01, disc 33.4 / 16.8 ms | 0.26 px, op 0.001, 33.4 ms | same strip fade; the open start is emulated at live's modal frame count (live itself spans 33 ms) |
| OPN-reduced-motion-open | both | op 0.26 / 0.01 | op 0.002, 66.6 ms | ramka.dev's first frames after the click are 25–50 ms long (React render on the main thread); the port's content fade starts on time |
| UI-110-key-repeat | both | px 14.3 web / 12.8 headless / 8.05; 6–8 discrete mismatches | 185 px, 33.4 ms | key repeat steps the carousel while React renders between steps (one frame without a hidden tile per step, DEVIATIONS UI-110 trigger); both lanes now sit far inside live's 185 px spread but miss the strict 8 px |
| GES-156-wheel-notch-250 | web | disc 16.8 / 16.8 ms (1/3 runs pass) | 0.1 ms | trigger fade start: ramka.dev starts it at the commit frame for single notches, the port a frame later (start frame varies with Chrome's pipeline: commit frame / +1 / +2, DEVIATIONS TRG-020); 0.2 ms of web frame jitter on top of one frame |
| GES-154-trackpad-stream | headless | disc 16.8 / 16.8 ms (px 5.86 / 8.05) | 2.33 px, 0.2 ms | index one frame early: live loses ~4.5 px over the stream's first five frames around the snap interruption (not modelled); its wheel merge cut-off (33.0–33.7 ms) differs from trackpad-long's (31–31.7 ms) by session drift |
| GES-154-synth-mouse-gesture | both | px 59.7 web / 403 headless / 8.05 | 6.25 px | CDP `synthesizeScrollGesture`: phased input + Chrome's fling; the page sees phase-less DOM wheels (web), headless has no equivalent (skipped steps) |
| GES-V4b-flick-800-pixel | web | px 8.54 / 8.64, disc 18.2 / 16.8 ms (0/3; runs 3.1–8.9 px) | 0.28 px | web-only run-to-run variation of the fling start (headless 3.28 passes) |
| GES-V4b-flick-2000-pixel | web | px 9.23 / 8.64 (0/3; runs 7.7–14.0) | 6.82 px | same (headless 7.58 passes) |
| GES-V4b-flick-4000-pixel | both | px 14.4 web / 15.2 headless / 8.64 | 18.3 px | inside ramka.dev's own spread (passes the spread gate) |
| GES-V4b-flick-800-desk | both | px 10.6 / 8.05 | 1.00 px | fling start on a release during ramka.dev's re-render (not modelled) |
| GES-V4c-reverse-pixel | both | px 431 / 8.64, 3 mismatches | 432 px | bimodal on ramka.dev (passes the spread gate) |
| GES-V6-pull-90 | both | op 0.014 / 0.01 (px 1.8–2.0) | op 0.014 | one frame carries one move too few/many: two moves sit 5.9 / 6.0 ms past their vsyncs, and live's 16.658 ms frame interval drifts 0.1 ms against the replay grid; at live's own spread (passes the spread gate) |
| GES-V6-pull-110-narrow | both | op 0.015 / 0.01 | op 0.015 | one move ahead from the pull's first frame (the moves before touch-action resolution; not modelled) |
| UI-700-pull-release-100 | web | op 0.016 / 0.01 (headless 0.000, passes) | op 0.008 | web: the port page's coalesced pointer moves reach Rune's poll after its rAF, so the pull dispatch window cannot take them |
| UI-710-layout-toggle | both | op 0.033 / 0.01 | op 0.001 | strip re-fade curve after the toggle's View Transition (timing matches, curve does not) |

Not done in this pass: the acceptance harness still runs with the Chrome input-queue emulations off (item 6 of the
brief); the modes were not unified.
