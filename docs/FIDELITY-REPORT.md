# FIDELITY-REPORT

Owner: F-SIGNOFF. How close the port is to ramka.dev on desktop Chrome, measured on 2026-12-04 with the L-COMPARE
tooling (`tools/live/README.md`). Every number below comes from these runs; the raw data is in
`tools/live/report/summary.json` (latest), `tools/live/report/baseline-summary.json` (first comparator run),
`tools/live/report/index.html` (per-scenario plots) and `tools/live/report/pixels/` (screenshots, scores).

## Summary

Re-run 2026-12-05 after the timing-model pass (commits 0707f86…), both lanes, two full web runs of 3 repeats per
scenario (the second is in `report/summary.json`; the first, 36 / 55 strict, shows how much the web lane moves
between runs). Previous report: `report/prev-summary.json` (commit 59a286b).

- **Gates**: web **39 / 55** strict (was 40; first run of this pass 36), 45 / 55 spread gate (was 43); headless
  **46 / 55** strict (was 43), 49 / 55 spread gate (was 46). Tolerances unchanged; nothing skipped.
- **Newly passing**: MOR-open-click-0 (headless), OPN-reduced-motion-open (headless), UI-710-layout-toggle (both
  lanes); web GES-V4b-flick-800-pixel (2/3) and -2000-pixel (3/3), GES-156-wheel-notch-250 (2/3).
  **Newly failing (web only)**: UI-006-arrow-right (trigger opacity 0.031, 0/3 in both web runs; headless 0.000),
  GES-V8-plus-keys (placard/strip 0.011, 1/3), GES-156-wheel-3notches (1/3), GES-V4b-flick-300-pixel (1/3); in the
  first web run GES-156-wheel-notch-600, UI-711-wheel-1000 and GES-V8-ctrl-wheel-pinch failed instead and these passed.
- **Acceptance**: 139 passed, 1 ignored, now with the shipped input-queue emulations (item 1 below).
- **Pixel gates**: re-run; every region within 0.0013 SSIM of the previous run (largest: zoomed 412 light caption
  0.8725 → 0.8712); values below are the previous run's to ±0.001.

### Changes in the timing-model pass

1. **Acceptance harness on the shipped timing** (0707f86): the harness ran with the open stall (1, 1), touch
   double-tap delay 0 and the pull touch cadence off. It now runs the binding's defaults and the `LightboxState`
   setters that turned them off are removed. Seven tests failed with them on and were changed to wait the way
   ramka's Playwright helpers do, expected values unchanged: `touchDrag` awaits every `Input.dispatchTouchEvent`
   (Chrome acks a touch event once the page handled it), so the touch helpers run frames while input is held for the
   pull's paired dispatch (`H::await_touch_ack`: AT-E26, AT-E27, AT-G07); AT-G01 waits for the double tap's commit
   like an auto-retrying `expect` (≤ 100 ms); AT-L01 / AT-L15 time the 360 ms morph from its first animated frame
   (the opening phase also spans the capture and the 3-frame stall, asserted separately), AT-L13 waits for the reveal
   with the lock still deferred. After item 3, AT-H07 samples the fades from the frame that starts them and AT-L02
   asserts the 2-frame hold before the 360 ms Content fade.
2. **Strip fade** (55c4f08). Root cause, two parts: the port painted a strip inserted already positioned at 1, and
   used Tailwind's `ease-out` (0, 0, 0.2, 1) for the strip's `transition: opacity 200ms ease-out`, which is the CSS
   keyword (0, 0, 0.58, 1). ramka's strip layout effect measures the thumbs (`refresh` → `measureThumbs`: a forced
   style while `data-positioned` is absent, opacity 0) and only then sets `positioned`, so every inserted strip
   transitions 0 → 1, starting in the same style recalc as the dock's `@starting-style` fade. ramka.dev's strip chain
   opacity is `ease(p) · ease-out(p)` frame for frame on open (click and tap), on the layout toggle's remount and on
   the plain open. Opacity ±1f: MOR-open-click-0 0.033 → 0.000 (both lanes), MOR-open-tap-narrow 0.034 → 0.001,
   UI-710-layout-toggle 0.033 → 0.001 web / 0.000 headless.
3. **Plain (reduced-motion) open start** (a614771). ramka.dev renders the overlay in the click task; the overlay
   frame's rAF runs ~33 ms after its vsync (sampler: `t − raf` = 33 ms), its commit reaches the compositor after the
   vsync two frames on and the CSS transitions start there: the overlay frame shows the starting styles, the next
   produced frame (two vsyncs later) is still at 0, progress starts in the frame after (reference and 3/3 repeats
   identical). The port holds the transitions a plain open's commit creates — Content/Backdrop, chrome and strip
   insertion fades, the trigger hide — until two frames after the overlay's first frame
   (`Root::set_plain_open_start_frames(2)`, `SkinView::transitions_held`). OPN-reduced-motion-open opacity 0.26 →
   0.0004 headless (passes), 0.26 → 0.000 web (fails on a zoom-in-disabled change, item 5).
4. **Envelope report** (8892fba): `compare.mjs` compares every row against each live repeat and against the repeats'
   per-frame min–max band; `report-table.mjs` prints it (table above).

### Investigated, not changed (item 4)

- **GES-V4b-flick-800-desk** (10.6 px web / 10.7 headless, live spread 1.0). Found: every desk (1280 × 720) touch
  drag recording (13, and 7/7 runs of this one identical frame for frame) scrolls every other frame from the first
  scrolled frame, the frame after each update starting 6.2–6.4 ms late; at 412 every frame. Each update carries the
  moves up to 9.6–11.0 ms past the previous vsync (12.3 ms is not carried) and the held touchend keeps its own time
  for the fling. Modelled as a paired carousel dispatch (from the claim, ≥ 768 px, 11.7 ms window, lift time kept):
  flick-800-desk 10.73 → 3.85 px (passes; fling tail within 0.6 px), but GES-V4b-flick-2000-desk 7.66 → 16.59,
  GES-V4a-drag-1.4-desk 3.35 → 8.59, GES-V4c-forward-desk 10.8 → 24.4: the alternation ends at a point not yet
  determined (drag-1.4-desk: ~300 ms in while the finger still moves; afterwards live lags the per-frame model by
  ~8 ms). Reverted (not committed) rather than fitted to one row.
- **GES-V6-pull-110-narrow** (op 0.015). Found: Chrome coalesced the pre-touch-action pointermoves at 24 → 32 and
  40 → 48 ms (the page saw moves at 8, 16, 32, 47.9, 56, 64 …), so ramka's 6 px lock lands on the 47.9 ms event
  (y 308.8) where the port, fed every CDP move, locks on the 40 ms move (307.33): one move ahead from the first pull
  frame. Which pre-resolution moves coalesce is not established (56/64 were not); not modelled.
- **GES-154-trackpad-stream headless** (index 16.8 ms early, px 5.9). Found: after the second wheel ramka.dev starts
  a snap back (81 ms: 3424 → 3421) and the next two frames show 1.2 and 3 px less than the wheel deltas they apply
  (97.7: +29 for 30.2, 114.4: +47 for 50.0): the snap animation keeps running for two frames under the wheel
  updates; the port cancels it at the first wheel. Not modelled.

### Web vs headless (item 5) — not resolved

Rows that pass headless and fail web in this run, with what the traces show:

- MOR-open-click-0, OPN-reduced-motion-open: the web port's first overlay frame publishes Zoom in disabled and focus
  still on the trigger, one frame later both settle (an extra `zoom_in_disabled` change; the web mount's
  measurements reach the core a frame later than in the headless runtime). On the plain open the held fades also
  start one frame later than headless (web content 0 at 122.1 ms, live and headless start at 105.4).
- UI-700-pull-release-100: unchanged at op 0.016 web (headless 0.000); the paired-dispatch window does not take the
  web port's coalesced moves.
- UI-006-arrow-right (trigger opacity 0.031), GES-V8-plus-keys (0.011), GES-156-wheel-3notches, GES-V4b-flick-300-pixel:
  fail in 2–3 of 3 web runs; GES-V4b-flick-800-pixel / -2000-pixel now pass on web (2/3, 3/3; the previous report's
  0/3 did not reproduce, fractional coordinates kept). Between the two web runs of this pass five rows changed
  verdict with no code change.
- GES-156-wheel-notch-250 passes 2/3 web.

### Live variation (item 6)

- Rows inside live's spread: GES-V4b-flick-4000-pixel (port 14.8–16.0 px against each repeat; repeats against the
  reference up to 18.3; outside the repeats' band ≤ 3.2 px), GES-V6-pull-90 (port 1.2–2.0 px / op 0.014; repeats up
  to 1.84 px; outside the band 1.2 px headless, 2.0 px / op 0.014 web), UI-110-key-repeat (port 12.8–245 px
  headless / 47.9–252 web against the repeats; repeats up to 185; outside the band 5.0 px headless, 47.9 web).
- **GES-V4c-reverse-pixel is bimodal**: the reference and repeats .0/.2 land on index 5 (snap back), repeat .1 on
  index 4; the port lands on 4 (8.0 px against .1, 432 px against the others). The inputs and the frame phase are
  identical in all runs (phase 3.8–4.1 ms), so the input phase does not decide it. The traces are identical up to
  604 ms and diverge at the first native fling update (620 ms: 2224 vs 2221); the decision is whether the third
  native update passes slide 5's snap (2160): mode 5 reaches 2167, mode 4 reaches 2148. The page-visible touchmove
  coalescing differs (in .1 the 528 ms move is merged into 536), but replaying each run's page-visible move set
  through the port gives index 4 for all three, so the deciding input is not in the page's view (Chrome's
  browser-side gesture velocity from the acked touch events). Not modelled; the port sits in the 1-of-4 mode.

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
| morph | MOR-open-click-0 | 0.50 → 0.50 ±0.00 | 0.03 → 0.00 ±0.00 | ✗/✗ (0/3) | 0.50 → 0.50 | 0.00 | ✓/✓ | 0.20 / 0.00 / 16.70 |
| morph | MOR-open-tap-narrow | 0.37 → 0.37 ±0.01 | 0.03 → 0.00 ±0.00 | ✗/✓ (0/3) | 0.25 → 0.25 | 0.00 | ✗/✗ | 0.26 / 0.00 / 33.40 |
| morph | MOR-close-escape-0 | 0.50 → 0.50 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.50 → 0.50 | 0.00 | ✓/✓ | 0.11 / 0.00 / 0.10 |
| morph | FID-escape-narrow | 0.39 → 0.39 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.19 → 0.19 | 0.00 | ✓/✓ | 0.31 / 0.00 / 0.10 |
| morph | FID-close-button-desk | 0.52 → 0.52 ±0.02 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.52 → 0.52 | 0.00 | ✓/✓ | 0.30 / 0.00 / 0.10 |
| morph | EMU-006-close-far | 1.72 → 1.72 ±0.07 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.75 → 1.75 | 0.00 | ✓/✓ | 416 / 0.14 / 33.40 |
| morph | OPN-reduced-motion-open | 0.00 → 0.00 ±0.00 | 0.26 → 0.00 ±0.00 | ✗/✓ (0/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 66.60 |
| morph | CLS-003-reduced-motion-close | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.10 |
| navigation | UI-006-arrow-right | 0.37 → 0.88 ±0.29 | 0.01 → 0.03 ±0.01 | ✗/✗ (0/3) | 0.37 → 0.37 | 0.00 | ✓/✓ | 0.12 / 0.01 / 0.20 |
| navigation | FID-thumb-click-desk | 1.07 → 1.07 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.09 → 1.09 | 0.00 | ✓/✓ | 0.10 / 0.00 / 0.10 |
| navigation | UI-110-key-repeat | 14.27 → 47.89 ±12.17 | 0.27 → 0.28 ±0.01 | ✗/✗ (0/3) | 12.75 → 12.75 | 0.25 | ✗/✗ | 185 / 0.01 / 33.40 |
| wheel | GES-156-wheel-notch-40 | 0.46 → 0.46 ±0.07 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.43 → 0.43 | 0.00 | ✓/✓ | 0.07 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-100 | 1.39 → 1.41 ±0.01 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.40 → 1.40 | 0.00 | ✓/✓ | 0.08 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-100-back | 0.59 → 0.63 ±0.12 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.66 → 0.66 | 0.00 | ✓/✓ | 0.15 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-250 | 1.59 → 3.93 ±0.86 | 0.00 → 0.00 ±0.00 | ✓/✓ (2/3) | 1.59 → 1.59 | 0.00 | ✓/✓ | 2.37 / 0.00 / 0.10 |
| wheel | GES-156-wheel-notch-600 | 3.43 → 3.37 ±0.59 | 0.00 → 0.00 ±0.14 | ✓/✓ (1/3) | 3.43 → 3.43 | 0.00 | ✓/✓ | 4.13 / 0.00 / 16.70 |
| wheel | GES-156-wheel-3notches | 4.17 → 2.41 ±0.51 | 0.00 → 0.00 ±0.00 | ✗/✗ (1/3) | 3.45 → 3.45 | 0.00 | ✓/✓ | 0.58 / 0.00 / 0.10 |
| wheel | UI-711-wheel-1000 | 3.69 → 3.65 ±0.07 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 2.33 → 2.33 | 0.00 | ✓/✓ | 0.10 / 0.00 / 16.70 |
| wheel | GES-154-trackpad-stream | 5.86 → 5.85 ±0.01 | 0.00 → 0.00 ±0.00 | ✗/✗ (1/3) | 5.86 → 5.86 | 0.00 | ✗/✗ | 2.33 / 0.01 / 0.20 |
| wheel | GES-154-trackpad-stream-small | 2.25 → 2.19 ±0.10 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 2.26 → 2.26 | 0.00 | ✓/✓ | 1.00 / 0.00 / 0.00 |
| wheel | GES-154-trackpad-long | 4.27 → 4.24 ±1.64 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 4.25 → 4.25 | 0.00 | ✓/✓ | 2.60 / 0.01 / 16.70 |
| wheel | FID-trackpad-back-desk | 4.76 → 7.08 ±2.32 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 4.81 → 4.81 | 0.00 | ✓/✓ | 2.33 / 0.00 / 16.60 |
| wheel | FID-wheel-edge-start-desk | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| wheel | FID-wheel-edge-end-desk | 0.34 → 0.34 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.34 → 0.34 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| wheel | GES-154-synth-mouse-gesture | 59.74 → 64.41 ±44.15 | 0.28 → 0.27 ±0.13 | ✗/✗ (0/3) | 403 → 403 | 0.00 | ✗/✗ | 6.25 / 0.03 / 15.60 |
| touch | GES-V1-swipe | 4.34 → 4.37 ±0.08 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 4.31 → 4.31 | 0.00 | ✓/✓ | 1.14 / 0.00 / 16.70 |
| touch | GES-V4b-flick-300-pixel | 4.07 → 3.95 ±0.20 | 0.00 → 0.00 ±0.00 | ✗/✓ (1/3) | 3.16 → 3.16 | 0.00 | ✓/✓ | 3.11 / 0.00 / 33.30 |
| touch | GES-V4b-flick-800-pixel | 8.54 → 3.14 ±0.13 | 0.03 → 0.00 ±0.00 | ✓/✓ (2/3) | 3.28 → 3.28 | 0.00 | ✓/✓ | 0.28 / 0.00 / 0.10 |
| touch | GES-V4b-flick-2000-pixel | 9.23 → 7.69 ±0.18 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 7.58 → 7.58 | 0.00 | ✓/✓ | 6.82 / 0.00 / 16.70 |
| touch | GES-V4b-flick-4000-pixel | 14.43 → 15.46 ±0.00 | 0.00 → 0.00 ±0.00 | ✗/✓ (0/3) | 15.16 → 15.16 | 0.00 | ✗/✓ | 18.32 / 0.00 / 16.70 |
| touch | GES-V4b-flick-800-desk | 10.64 → 10.63 ±0.25 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 10.73 → 10.73 | 0.00 | ✗/✗ | 1.00 / 0.00 / 0.10 |
| touch | GES-V4a-drag-0.4-pixel | 3.53 → 3.53 ±0.06 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.01 → 3.01 | 0.00 | ✓/✓ | 12.76 / 0.00 / 0.00 |
| touch | GES-V4a-drag-0.6-pixel | 3.45 → 3.37 ±0.07 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.35 → 3.35 | 0.00 | ✓/✓ | 3.04 / 0.00 / 0.20 |
| touch | GES-V4c-reverse-pixel | 431 → 431 ±0.00 | 0.00 → 0.00 ±0.00 | ✗/✓ (0/3) | 432 → 432 | 0.00 | ✗/✓ | 432 / 0.00 / 16.80 |
| touch | GES-152-edge-pixel | 0.26 → 0.26 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.01 → 0.01 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| touch | GES-155-interrupt-pixel | 7.65 → 7.68 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 7.54 → 7.54 | 0.00 | ✓/✓ | 3.27 / 0.00 / 16.70 |
| zoom | GES-V8-double-click-desk | 0.05 → 0.24 ±0.28 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.06 → 0.06 | 0.00 | ✓/✓ | 0.32 / 0.00 / 0.00 |
| zoom | FID-dblclick-zoom-out-desk | 0.22 → 0.23 ±0.02 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.09 → 0.09 | 0.00 | ✓/✓ | 0.14 / 0.01 / 0.00 |
| zoom | GES-V8-double-tap-pixel | 0.68 → 0.66 ±0.03 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.34 → 0.34 | 0.00 | ✓/✓ | 0.23 / 0.00 / 0.00 |
| zoom | GES-V8-ctrl-wheel-pinch | 1.59 → 2.19 ±3.38 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.76 → 0.76 | 0.00 | ✓/✓ | 11.09 / 0.00 / 0.20 |
| zoom | FID-pan-coast-desk | 0.13 → 0.42 ±0.29 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.12 → 0.12 | 0.00 | ✓/✓ | 0.42 / 0.00 / 0.00 |
| zoom | FID-pan-coast-pixel | 0.97 → 0.97 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 6.10 → 6.10 | 0.00 | ✓/✓ | 0.27 / 0.00 / 0.00 |
| zoom | GES-V8-plus-keys | 1.08 → 5.25 ±1.74 | 0.00 → 0.01 ±0.00 | ✗/✗ (1/3) | 0.21 → 0.21 | 0.00 | ✓/✓ | 2.32 / 0.00 / 17.10 |
| zoom | FID-zoom-buttons-desk | 0.35 → 0.35 ±0.46 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.18 → 0.18 | 0.00 | ✓/✓ | 0.36 / 0.00 / 0.10 |
| zoom | AT-F09-zoom-in-disable-focus | 1.55 → 4.35 ±0.70 | 0.00 → 0.01 ±0.00 | ✓/✓ (3/3) | 0.21 → 0.21 | 0.00 | ✓/✓ | 0.73 / 0.00 / 0.10 |
| pull | GES-V6-pull-90 | 1.99 → 2.02 ±0.00 | 0.01 → 0.01 ±0.00 | ✗/✓ (0/3) | 1.83 → 1.83 | 0.01 | ✗/✓ | 1.84 / 0.01 / 0.00 |
| pull | GES-V6-pull-110-narrow | 1.91 → 1.88 ±0.02 | 0.02 → 0.02 ±0.00 | ✗/✗ (0/3) | 2.10 → 2.10 | 0.01 | ✗/✗ | 2.06 / 0.01 / 16.70 |
| pull | GES-V6-flick-30-narrow | 0.95 → 0.95 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.25 → 0.25 | 0.00 | ✓/✓ | 6.81 / 0.05 / 16.70 |
| pull | UI-700-pull-release-100 | 2.19 → 2.19 ±0.00 | 0.02 → 0.02 ±0.00 | ✗/✗ (0/3) | 0.02 → 0.02 | 0.00 | ✓/✓ | 1.01 / 0.01 / 0.00 |
| pull | UI-700-pull-reverse-midflight | 1.30 → 1.32 ±0.36 | 0.01 → 0.01 ±0.01 | ✓/✓ (3/3) | 1.12 → 1.12 | 0.01 | ✓/✓ | 1.11 / 0.01 / 0.00 |
| pull | GES-850-wheel-pull | 0.43 → 0.43 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.43 → 0.43 | 0.00 | ✓/✓ | 0.14 / 0.00 / 0.00 |
| pull | GES-850-wheel-pull-dismiss | 0.43 → 0.43 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.43 → 0.43 | 0.00 | ✓/✓ | 0.15 / 0.00 / 0.10 |
| keys | UI-202-tab-order | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.10 |
| keys | UI-208-escape-ring | 0.50 → 0.53 ±0.03 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.50 → 0.50 | 0.00 | ✓/✓ | 0.13 / 0.00 / 0.10 |
| keys | UI-710-layout-toggle | 0.00 → 0.00 ±0.00 | 0.03 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |

Against ramka.dev's own variation (`compare.mjs` envelope, new in this pass): the port's ±1f error against each
of the 3 live repeats, the repeats' own error against the reference, and how far the port lies outside the repeats'
per-frame min–max band (one-frame shift allowed; item_rect only while both sides show the same index).

| scenario | lane | port vs each live run px ±1f (min–max) | live repeats vs reference px ±1f (min–max) | outside live band px / opacity |
|---|---|---|---|---|
| MOR-open-click-0 | web | 0.50–0.50 | 0.00–0.20 | 0.00 / 0.00 |
| MOR-open-click-0 | headless | 0.50–0.50 | 0.00–0.20 | 0.00 / 0.00 |
| MOR-open-tap-narrow | web | 0.37–0.55 | 0.00–0.26 | 0.26 / 0.00 |
| MOR-open-tap-narrow | headless | 0.17–0.44 | 0.00–0.26 | 0.01 / 0.00 |
| MOR-close-escape-0 | web | 0.50–0.50 | 0.00–0.11 | 0.00 / 0.00 |
| MOR-close-escape-0 | headless | 0.50–0.50 | 0.00–0.11 | 0.00 / 0.00 |
| FID-escape-narrow | web | 0.37–0.48 | 0.00–0.31 | 0.26 / 0.00 |
| FID-escape-narrow | headless | 0.17–0.40 | 0.00–0.31 | 0.01 / 0.00 |
| FID-close-button-desk | web | 0.52–0.52 | 0.00–0.30 | 0.34 / 0.00 |
| FID-close-button-desk | headless | 0.50–0.52 | 0.00–0.30 | 0.34 / 0.00 |
| EMU-006-close-far | web | 1.26–1.72 | 0.00–416 | 0.43 / 0.00 |
| EMU-006-close-far | headless | 1.50–2.01 | 0.00–416 | 0.43 / 0.00 |
| OPN-reduced-motion-open | web | 0.00–0.00 | 0.00–0.00 | 0.00 / 0.00 |
| OPN-reduced-motion-open | headless | 0.00–0.00 | 0.00–0.00 | 0.00 / 0.00 |
| CLS-003-reduced-motion-close | web | 0.00–0.00 | 0.00–0.00 | 0.00 / 0.00 |
| CLS-003-reduced-motion-close | headless | 0.00–0.00 | 0.00–0.00 | 0.00 / 0.00 |
| UI-006-arrow-right | web | 0.77–0.94 | 0.00–0.12 | 0.77 / 0.00 |
| UI-006-arrow-right | headless | 0.37–0.37 | 0.00–0.12 | 0.37 / 0.00 |
| FID-thumb-click-desk | web | 1.07–1.07 | 0.00–0.10 | 1.09 / 0.00 |
| FID-thumb-click-desk | headless | 1.09–1.09 | 0.00–0.10 | 1.09 / 0.00 |
| UI-110-key-repeat | web | 47.89–252 | 0.00–185 | 47.89 / 0.00 |
| UI-110-key-repeat | headless | 12.75–245 | 0.00–185 | 5.04 / 0.00 |
| GES-156-wheel-notch-40 | web | 0.46–0.50 | 0.00–0.07 | 0.46 / 0.00 |
| GES-156-wheel-notch-40 | headless | 0.43–0.46 | 0.00–0.07 | 0.43 / 0.00 |
| GES-156-wheel-notch-100 | web | 0.86–1.41 | 0.00–0.08 | 1.38 / 0.00 |
| GES-156-wheel-notch-100 | headless | 1.01–1.40 | 0.00–0.08 | 1.38 / 0.00 |
| GES-156-wheel-notch-100-back | web | 0.43–0.64 | 0.00–0.15 | 0.59 / 0.00 |
| GES-156-wheel-notch-100-back | headless | 0.53–0.66 | 0.00–0.15 | 0.57 / 0.00 |
| GES-156-wheel-notch-250 | web | 1.59–3.95 | 0.00–2.37 | 1.58 / 0.00 |
| GES-156-wheel-notch-250 | headless | 1.59–3.09 | 0.00–2.37 | 1.57 / 0.00 |
| GES-156-wheel-notch-600 | web | 3.43–104 | 0.00–4.13 | 0.43 / 0.00 |
| GES-156-wheel-notch-600 | headless | 3.43–104 | 0.00–4.13 | 0.43 / 0.00 |
| GES-156-wheel-3notches | web | 2.41–2.97 | 0.00–0.58 | 2.41 / 0.00 |
| GES-156-wheel-3notches | headless | 3.45–3.45 | 0.00–0.58 | 3.45 / 0.00 |
| UI-711-wheel-1000 | web | 3.65–3.65 | 0.00–0.10 | 3.65 / 0.00 |
| UI-711-wheel-1000 | headless | 2.33–3.64 | 0.00–0.10 | 2.33 / 0.00 |
| GES-154-trackpad-stream | web | 5.80–5.88 | 0.00–2.33 | 5.79 / 0.00 |
| GES-154-trackpad-stream | headless | 5.82–5.89 | 0.00–2.33 | 5.81 / 0.00 |
| GES-154-trackpad-stream-small | web | 1.93–2.19 | 0.00–1.00 | 1.14 / 0.00 |
| GES-154-trackpad-stream-small | headless | 1.94–2.26 | 0.00–1.00 | 1.20 / 0.00 |
| GES-154-trackpad-long | web | 4.20–6.17 | 0.00–2.60 | 4.04 / 0.00 |
| GES-154-trackpad-long | headless | 4.25–5.51 | 0.00–2.60 | 4.09 / 0.00 |
| FID-trackpad-back-desk | web | 7.08–10.94 | 0.00–2.33 | 6.93 / 0.00 |
| FID-trackpad-back-desk | headless | 4.81–8.73 | 0.00–2.33 | 4.65 / 0.00 |
| FID-wheel-edge-start-desk | web | 0.00–0.00 | 0.00–0.00 | 0.00 / 0.00 |
| FID-wheel-edge-start-desk | headless | 0.00–0.00 | 0.00–0.00 | 0.00 / 0.00 |
| FID-wheel-edge-end-desk | web | 0.34–0.34 | 0.00–0.00 | 0.34 / 0.00 |
| FID-wheel-edge-end-desk | headless | 0.34–0.34 | 0.00–0.00 | 0.34 / 0.00 |
| GES-154-synth-mouse-gesture | web | 55.43–64.41 | 0.00–6.25 | 56.63 / 0.00 |
| GES-154-synth-mouse-gesture | headless | 403–403 | 0.00–6.25 | 403 / 0.00 |
| GES-V1-swipe | web | 4.43–4.54 | 0.00–1.14 | 4.43 / 0.00 |
| GES-V1-swipe | headless | 4.31–4.42 | 0.00–1.14 | 4.31 / 0.00 |
| GES-V4b-flick-300-pixel | web | 2.66–3.90 | 0.00–3.11 | 1.17 / 0.00 |
| GES-V4b-flick-300-pixel | headless | 1.19–3.16 | 0.00–3.11 | 1.18 / 0.00 |
| GES-V4b-flick-800-pixel | web | 3.27–5.05 | 0.00–0.28 | 3.19 / 0.00 |
| GES-V4b-flick-800-pixel | headless | 3.28–5.79 | 0.00–0.28 | 3.20 / 0.00 |
| GES-V4b-flick-2000-pixel | web | 7.43–7.88 | 0.00–6.82 | 7.51 / 0.00 |
| GES-V4b-flick-2000-pixel | headless | 7.40–7.83 | 0.00–6.82 | 7.40 / 0.00 |
| GES-V4b-flick-4000-pixel | web | 15.32–16.04 | 0.00–18.32 | 3.21 / 0.00 |
| GES-V4b-flick-4000-pixel | headless | 14.84–15.34 | 0.00–18.32 | 1.89 / 0.00 |
| GES-V4b-flick-800-desk | web | 10.37–10.63 | 0.00–1.00 | 10.57 / 0.00 |
| GES-V4b-flick-800-desk | headless | 10.47–10.73 | 0.00–1.00 | 10.66 / 0.00 |
| GES-V4a-drag-0.4-pixel | web | 2.94–10.41 | 0.00–12.76 | 2.38 / 0.00 |
| GES-V4a-drag-0.4-pixel | headless | 2.94–9.52 | 0.00–12.76 | 2.44 / 0.00 |
| GES-V4a-drag-0.6-pixel | web | 3.29–3.37 | 0.00–3.04 | 3.29 / 0.00 |
| GES-V4a-drag-0.6-pixel | headless | 3.29–3.37 | 0.00–3.04 | 3.29 / 0.00 |
| GES-V4c-reverse-pixel | web | 8.01–431 | 0.00–432 | 7.66 / 0.00 |
| GES-V4c-reverse-pixel | headless | 8.00–432 | 0.00–432 | 7.80 / 0.00 |
| GES-152-edge-pixel | web | 0.26–0.26 | 0.00–0.00 | 0.26 / 0.00 |
| GES-152-edge-pixel | headless | 0.01–0.01 | 0.00–0.00 | 0.01 / 0.00 |
| GES-155-interrupt-pixel | web | 7.65–7.68 | 0.00–3.27 | 7.50 / 0.00 |
| GES-155-interrupt-pixel | headless | 7.54–7.69 | 0.00–3.27 | 7.51 / 0.00 |
| GES-V8-double-click-desk | web | 0.07–0.27 | 0.00–0.32 | 0.03 / 0.00 |
| GES-V8-double-click-desk | headless | 0.06–0.28 | 0.00–0.32 | 0.00 / 0.00 |
| FID-dblclick-zoom-out-desk | web | 0.13–0.36 | 0.00–0.14 | 0.00 / 0.00 |
| FID-dblclick-zoom-out-desk | headless | 0.09–0.22 | 0.00–0.14 | 0.00 / 0.00 |
| GES-V8-double-tap-pixel | web | 0.66–0.66 | 0.00–0.23 | 0.66 / 0.00 |
| GES-V8-double-tap-pixel | headless | 0.34–0.35 | 0.00–0.23 | 0.34 / 0.00 |
| GES-V8-ctrl-wheel-pinch | web | 2.19–12.90 | 0.00–11.09 | 2.75 / 0.00 |
| GES-V8-ctrl-wheel-pinch | headless | 0.76–14.95 | 0.00–11.09 | 52150 / 0.00 |
| FID-pan-coast-desk | web | 0.13–0.47 | 0.00–0.42 | 0.10 / 0.00 |
| FID-pan-coast-desk | headless | 0.05–0.50 | 0.00–0.42 | 0.03 / 0.00 |
| FID-pan-coast-pixel | web | 0.97–0.97 | 0.00–0.27 | 0.97 / 0.00 |
| FID-pan-coast-pixel | headless | 5.88–6.10 | 0.00–0.27 | 5.95 / 0.00 |
| GES-V8-plus-keys | web | 3.75–8.06 | 0.00–2.32 | 3.75 / 0.00 |
| GES-V8-plus-keys | headless | 0.21–2.53 | 0.00–2.32 | 0.00 / 0.00 |
| FID-zoom-buttons-desk | web | 0.15–0.45 | 0.00–0.36 | 0.02 / 0.00 |
| FID-zoom-buttons-desk | headless | 0.10–0.54 | 0.00–0.36 | 0.10 / 0.00 |
| AT-F09-zoom-in-disable-focus | web | 3.75–4.64 | 0.00–0.73 | 3.75 / 0.01 |
| AT-F09-zoom-in-disable-focus | headless | 0.21–0.65 | 0.00–0.73 | 0.00 / 0.00 |
| GES-V6-pull-90 | web | 1.96–2.02 | 0.00–1.84 | 1.96 / 0.01 |
| GES-V6-pull-90 | headless | 1.23–1.83 | 0.00–1.84 | 1.22 / 0.00 |
| GES-V6-pull-110-narrow | web | 1.88–4.61 | 0.00–2.06 | 0.95 / 0.00 |
| GES-V6-pull-110-narrow | headless | 0.32–4.97 | 0.00–2.06 | 0.06 / 0.00 |
| GES-V6-flick-30-narrow | web | 0.95–6.70 | 0.00–6.81 | 0.95 / 0.00 |
| GES-V6-flick-30-narrow | headless | 0.25–6.56 | 0.00–6.81 | 0.01 / 0.00 |
| UI-700-pull-release-100 | web | 2.16–2.19 | 0.00–1.01 | 2.13 / 0.02 |
| UI-700-pull-release-100 | headless | 0.02–1.06 | 0.00–1.01 | 0.01 / 0.00 |
| UI-700-pull-reverse-midflight | web | 0.95–0.95 | 0.00–1.11 | 0.95 / 0.00 |
| UI-700-pull-reverse-midflight | headless | 0.02–1.12 | 0.00–1.11 | 0.02 / 0.00 |
| GES-850-wheel-pull | web | 0.43–0.43 | 0.00–0.14 | 0.43 / 0.00 |
| GES-850-wheel-pull | headless | 0.43–7.67 | 0.00–0.14 | 0.43 / 0.00 |
| GES-850-wheel-pull-dismiss | web | 0.43–0.43 | 0.00–0.15 | 0.43 / 0.00 |
| GES-850-wheel-pull-dismiss | headless | 0.43–0.45 | 0.00–0.15 | 0.43 / 0.00 |
| UI-202-tab-order | web | 0.00–0.00 | 0.00–0.00 | 0.00 / 0.00 |
| UI-202-tab-order | headless | 0.00–0.00 | 0.00–0.00 | 0.00 / 0.00 |
| UI-208-escape-ring | web | 0.53–0.53 | 0.00–0.13 | 0.00 / 0.00 |
| UI-208-escape-ring | headless | 0.50–0.50 | 0.00–0.13 | 0.00 / 0.00 |
| UI-710-layout-toggle | web | 0.00–0.00 | 0.00–0.00 | 0.00 / 0.00 |
| UI-710-layout-toggle | headless | 0.00–0.00 | 0.00–0.00 | 0.00 / 0.00 |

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

See docs/DEVIATIONS.md for the full list with spec ids. Scenarios failing the strict gate on the median run: web 16,
headless 9. Per row: measured error / tolerance; live = ramka.dev's own worst repeat against the reference
(`live-spread.json`); px = ±1f position error, op = ±1f opacity error, disc = worst discrete offset.

| scenario | lanes | measured / tolerance | live spread | reason |
|---|---|---|---|---|
| MOR-open-click-0 | web | 1 discrete mismatch (zoom_in_disabled), op 0.000 | 0.20 px, 16.7 ms | web mount: the first overlay frame publishes Zoom in disabled and the old focus (item 5); headless passes |
| MOR-open-tap-narrow | both | disc 33.4 / 16.8 ms (zoom_in_disabled), op 0.001 | 0.26 px, 33.4 ms | ramka.dev shows Zoom in disabled on the prepare frame in 4 of 6 recorded runs (cleared at the reveal or 1–2 frames later; the 412 image is a fresh request), the port never; live variation |
| OPN-reduced-motion-open | web | 1 discrete mismatch, op 0.000 | op 0.002, 66.6 ms | web mount as above; the held fades start one frame later than headless (item 5); headless passes |
| UI-006-arrow-right | web | op 0.031 / 0.01 (trigger opacity), 0/3 | op 0.01 | web only, both web runs of this pass; headless 0.000; not investigated |
| UI-110-key-repeat | both | px 47.9 web / 12.8 headless / 8.05; 8 discrete mismatches | 185 px, 33.4 ms | key repeat steps while React renders between steps (DEVIATIONS UI-110 trigger); inside live's 185 px spread (port vs each repeat 12.8–245 px headless) |
| GES-156-wheel-3notches | web | disc 16.8 / 16.8 ms (1/3) | 0.1 ms | trigger fade start + web frame jitter (DEVIATIONS TRG-020); headless passes |
| GES-154-trackpad-stream | both | disc 16.8 / 16.8 ms (px 5.9 / 8.05) | 2.33 px, 0.2 ms | index one frame early: ramka.dev's snap back keeps running two frames under the next wheel updates (4.2 px), the port cancels it at the first wheel (not modelled) |
| GES-154-synth-mouse-gesture | both | px 64.4 web / 403 headless / 8.05 | 6.25 px | CDP `synthesizeScrollGesture` (phased input + Chrome's fling; headless has no equivalent) |
| GES-V4b-flick-300-pixel | web | disc 30.8 ms aligned (1/3) | 33.3 ms | web run-to-run (headless passes) |
| GES-V4b-flick-4000-pixel | both | px 15.5 web / 15.2 headless / 8.64 | 18.3 px | inside live's spread (port vs each repeat 14.8–16.0 px; passes the spread gate) |
| GES-V4b-flick-800-desk | both | px 10.6 / 8.05 | 1.00 px | desk touch drags scroll every other frame on ramka.dev; the model that fixes this row breaks other desk recordings (see "Investigated, not changed") |
| GES-V4c-reverse-pixel | both | px 431 / 8.64, 3 mismatches | 432 px | bimodal on ramka.dev, decided outside the page's view; the port takes the 1-of-4 mode (8.0 px against it) |
| GES-V8-plus-keys | web | op 0.011 / 0.01 (placard/strip, 1/3) | 2.32 px | web chrome-fade timing; headless passes |
| GES-V6-pull-90 | both | op 0.014 / 0.01 (px 1.8–2.0) | op 0.014 | one frame carries one move too few/many (moves 5.9 / 6.0 ms past their vsyncs); at live's own spread (passes the spread gate) |
| GES-V6-pull-110-narrow | both | op 0.015 / 0.01 | op 0.015 | Chrome coalesced two pre-touch-action pointermoves, so ramka's lock lands one move later than the port's (not modelled) |
| UI-700-pull-release-100 | web | op 0.016 / 0.01 (headless 0.000) | op 0.008 | the web port's coalesced moves miss the paired-dispatch window (item 5) |

The acceptance harness runs the shipped binding's Chrome input-queue emulations (no off switch; DEVIATIONS
"acceptance harness timing").
