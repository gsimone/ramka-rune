# FIDELITY-REPORT

Owner: F-SIGNOFF. How close the port is to ramka.dev on desktop Chrome, measured on 2026-12-04 with the L-COMPARE
tooling (`tools/live/README.md`). Every number below comes from these runs; the raw data is in
`tools/live/report/summary.json` (latest), `tools/live/report/baseline-summary.json` (first comparator run),
`tools/live/report/index.html` (per-scenario plots) and `tools/live/report/pixels/` (screenshots, scores).

## Summary

Re-run 2026-12-05 after the web-timing / fidelity pass (commits 7cdac5b…8412757). Raw data:
`tools/live/report/summary.json` (this run; each web row carries `spread` = median and max − min over 3 runs),
`report/prev-summary.json` (previous report), `report/live-spread.json` (ramka.dev's own spread),
`tools/live/recordings/probes/` (new idle ramka.dev recordings whose sampler logs when each input was handled:
`pt` = performance.now() in the handler, `tl` = the document timeline then; git-ignored).

- **Gates**: web **35 / 55** strict (was 10), **36 / 55** spread gate (was 10); headless **34 / 55** strict (was 33),
  35 / 55 spread gate (was 34), each on the median run.
- **Web = headless.** The web lane now runs the core on the browser's frame time and feeds it Chrome's own input
  samples with the headless lane's timing contract: 44 / 55 scenarios agree within 1 px / 0.02 with the same
  strict verdict (was 10); web run-to-run spread median 0.07 px (was 0.88), ≤ 1 px / 0.02 in 48 / 55 rows
  (was 29). The 7 rows above it: GES-V4c-reverse-pixel (bimodal on ramka.dev itself, 432 px live spread),
  GES-154-synth-mouse-gesture (CDP `synthesizeScrollGesture`, web lane only), GES-V8-ctrl-wheel-pinch (8.3 px:
  Rune's own Ctrl+wheel → magnify path, CDP wheel delivery), FID-thumb-click-desk (one run 5.9 px off at the
  scroll start), GES-154-trackpad-long (1.9 px), GES-156-wheel-notch-600 (1.2 px), AT-F09 (1.05 px).
- **Pixel gates** unchanged (every region within 0.001 SSIM of the previous run).

### Changes in this pass

1. **Web frame clock and input** (`crates/ramka/src/raw_web.rs`, `state_web.rs`; draft Rune issues
   `web-frame-time.md`, `web-coalesced-moves.md`): the web lightbox clock is `performance.now()` minus a fixed
   offset; each poll runs the core at `document.timeline.currentTime` (the rAF timestamp inside a frame), and a poll
   inside a discrete input task between frames (Rune's immediate frames for keys and pointer up) runs no core frame.
   Every coalesced DOM pointer sample (`getCoalescedEvents()`, own `timeStamp`) of the pointer Rune routed to
   Content reaches the core, taken at every poll (Rune hands a merged move to `on_drag` a frame after the DOM event).
   Pointer, wheel, part activations and keys are queued and applied after the first core frame whose time their
   timestamp reaches (keys: ≥ t − 3 ms), at that frame's time, never inside a frame whose core frame already ran:
   the headless lane's contract. A key's `preventDefault` answer comes from a dry run on a copy of the core.
2. **Web runner**: under device-metrics emulation at DPR 2 Chromium reports CDP wheel deltas to the DOM halved
   while its compositor scrolls the full delta (ramka.dev: DOM −23.4, carousel −46.8 per event); the runner scales
   non-Ctrl wheels for the port (FID-trackpad-back-desk web 140 → 7.1 px). Records carry the frame time (`raf`)
   and are stamped by it; polls between frames are dropped (they show in the next frame).
3. **CSS transitions start at the next style recalc** (`LightboxState::framed_now`, demo skin): a change an input
   made after the frame (the headless lane's input rounds, the web's discrete tasks) started its transition one
   frame early. Chrome/placard/strip opacity: GES-V6-pull-110-narrow 0.19 → 0.04, UI-700-pull-release-100
   0.19 → 0.05, UI-710-layout-toggle 0.13 → 0.07; UI-700-pull-reverse-midflight now fits with no latency shift.
4. **Close flight from the item as painted** (`LightboxCore::item_visual`, `RootFacts::active_visual`): a View
   Transition captures the old element with its transforms; the port flew a pull dismiss from the un-pulled layout
   box (GES-850-wheel-pull-dismiss 10.8 → 2.2 px, now passes; GES-V6-pull-110-narrow 16.2 → 5.8;
   GES-V6-flick-30-narrow 3.1 → 0.2). Comparator: a flight component whose live and port travels differ in sign
   or by more than 3× (the destination tile sits elsewhere on the port's page) is skipped like a one-sided travel.
5. **Per-slide Zoom props** (GES-750, `parts::Zoom::props`, `LightboxCore::set_zoom_parts`): each Zoom part's own
   min/max zoom, step, wheel sensitivity, pan distance and double-click delay; a mounted Zoom whose engine is not
   ready rests at `zoom = minZoom`, `maxZoom = prop ?? 4` (Zoom in enabled), also for a slide made visible in the
   same commit (FID-thumb-click-desk web 0/3 → 3/3).
6. **Verification debts**: AT-H09 — the magnifier ring (annulus fill) vs a stroked circle, both screenshotted
   against ramka.dev at DPR 1 and 2 (open + zoomed, light + dark): the ring is closer in all 8 cases (SSIM / mean abs
   RGB, ring vs stroke, e.g. DPR 1 open dark 0.976/14.5 vs 0.966/17.6, DPR 2 zoomed light 0.994/2.1 vs 0.992/2.9);
   the ring and the test's lucide reference stay. AT-L17 — checked against `runWithoutViewTransition`
   (lightbox-root.tsx): the stale close settle skips unmount, unlock, focus return and `onOpenChangeComplete(false)`;
   the test now also asserts `onOpenChange(false)` then `(true)`, the open's `onOpenChangeComplete(true)` and no
   focus return (passes; not reproducible on ramka.dev, which exposes no imperative handle).

### Changes in the previous pass (determinism / timing, commits 4616192…78bc169)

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
| morph | MOR-open-click-0 | 0.13 → 0.08 ±0.02 | 0.06 → 0.07 ±0.00 | ✗/✗ (0/3) | 0.06 → 0.06 | 0.08 | ✗/✗ | 0.20 / 0.00 / 16.70 |
| morph | MOR-open-tap-narrow | 3.71 → 0.27 ±0.01 | 0.08 → 0.07 ±0.01 | ✗/✗ (0/3) | 0.24 → 0.24 | 0.07 | ✗/✗ | 0.26 / 0.00 / 33.40 |
| morph | MOR-close-escape-0 | 0.24 → 0.23 ±0.01 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.22 → 0.22 | 0.00 | ✓/✓ | 0.11 / 0.00 / 0.10 |
| morph | FID-escape-narrow | 0.51 → 0.26 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.08 → 0.08 | 0.00 | ✓/✓ | 0.31 / 0.00 / 0.10 |
| morph | FID-close-button-desk | 0.71 → 0.34 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.34 → 0.34 | 0.00 | ✓/✓ | 0.30 / 0.00 / 0.10 |
| morph | EMU-006-close-far | 381 → 1.73 ±0.02 | 0.13 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.71 → 1.71 | 0.00 | ✓/✓ | 416 / 0.14 / 33.40 |
| morph | OPN-reduced-motion-open | 0.00 → 0.00 ±0.00 | 0.40 → 0.23 ±0.00 | ✗/✗ (0/3) | 0.00 → 0.00 | 0.26 | ✗/✗ | 0.00 / 0.00 / 66.60 |
| morph | CLS-003-reduced-motion-close | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✗/✗ | 0.00 / 0.00 / 0.10 |
| navigation | UI-006-arrow-right | 1.59 → 0.37 ±0.00 | 0.05 → 0.01 ±0.01 | ✓/✓ (2/3) | 0.37 → 0.37 | 0.00 | ✓/✓ | 0.12 / 0.01 / 0.20 |
| navigation | FID-thumb-click-desk | 7.24 → 1.07 ±5.89 | 0.05 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.07 → 1.07 | 0.00 | ✓/✓ | 0.10 / 0.00 / 0.10 |
| navigation | UI-110-key-repeat | 136 → 12.31 ±0.06 | 0.29 → 0.26 ±0.01 | ✗/✗ (0/3) | 13.42 → 13.42 | 0.25 | ✗/✗ | 185 / 0.01 / 33.40 |
| wheel | GES-156-wheel-notch-40 | 1.01 → 0.43 ±0.03 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.43 → 0.43 | 0.00 | ✓/✓ | 0.07 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-100 | 1.14 → 1.41 ±0.01 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.40 → 1.40 | 0.00 | ✓/✓ | 0.08 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-100-back | 1.85 → 0.70 ±0.08 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.66 → 0.66 | 0.00 | ✓/✓ | 0.15 / 0.00 / 0.00 |
| wheel | GES-156-wheel-notch-250 | 15.92 → 1.59 ±0.00 | 0.02 → 0.00 ±0.00 | ✓/✓ (3/3) | 1.59 → 1.59 | 0.00 | ✓/✓ | 2.37 / 0.00 / 0.10 |
| wheel | GES-156-wheel-notch-600 | 48.13 → 2.23 ±1.15 | 0.01 → 0.14 ±0.00 | ✗/✗ (0/3) | 3.31 → 3.31 | 0.14 | ✗/✗ | 4.13 / 0.00 / 16.70 |
| wheel | GES-156-wheel-3notches | 7.35 → 2.58 ±0.17 | 0.01 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.45 → 3.45 | 0.00 | ✓/✓ | 0.58 / 0.00 / 0.10 |
| wheel | UI-711-wheel-1000 | 84.09 → 3.65 ±0.44 | 0.02 → 0.00 ±0.00 | ✓/✓ (3/3) | 2.33 → 2.33 | 0.00 | ✓/✓ | 0.10 / 0.00 / 16.70 |
| wheel | GES-154-trackpad-stream | 5.76 → 6.94 ±0.11 | 0.03 → 0.00 ±0.00 | ✗/✗ (0/3) | 6.91 → 6.91 | 0.00 | ✗/✗ | 2.33 / 0.01 / 0.20 |
| wheel | GES-154-trackpad-stream-small | 2.69 → 3.19 ±0.01 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.26 → 3.26 | 0.00 | ✓/✓ | 1.00 / 0.00 / 0.00 |
| wheel | GES-154-trackpad-long | 7.81 → 38.03 ±1.88 | 0.03 → 0.00 ±0.00 | ✗/✗ (0/3) | 36.16 → 36.16 | 0.00 | ✗/✗ | 2.60 / 0.01 / 16.70 |
| wheel | FID-trackpad-back-desk | 140 → 7.10 ±0.09 | 0.00 → 0.00 ±0.00 | ✗/✗ (0/3) | 7.04 → 7.04 | 0.00 | ✗/✗ | 2.33 / 0.00 / 16.60 |
| wheel | FID-wheel-edge-start-desk | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| wheel | FID-wheel-edge-end-desk | 0.34 → 0.34 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.34 → 0.34 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| wheel | GES-154-synth-mouse-gesture | 43.32 → 71.77 ±11.89 | 0.29 → 0.29 ±0.23 | ✗/✗ (0/3) | 403 → 403 | 0.00 | ✗/✗ | 6.25 / 0.03 / 15.60 |
| touch | GES-V1-swipe | 4.39 → 4.34 ±0.11 | 0.04 → 0.00 ±0.00 | ✓/✓ (3/3) | 4.31 → 4.31 | 0.00 | ✓/✓ | 1.14 / 0.00 / 16.70 |
| touch | GES-V4b-flick-300-pixel | 2.75 → 4.01 ±0.17 | 0.02 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.16 → 3.16 | 0.00 | ✓/✓ | 3.11 / 0.00 / 33.30 |
| touch | GES-V4b-flick-800-pixel | 4.00 → 2.99 ±0.07 | 0.04 → 0.00 ±0.00 | ✓/✓ (2/3) | 3.28 → 3.28 | 0.00 | ✓/✓ | 0.28 / 0.00 / 0.10 |
| touch | GES-V4b-flick-2000-pixel | 25.67 → 7.58 ±0.19 | 0.04 → 0.00 ±0.00 | ✓/✓ (3/3) | 7.58 → 7.58 | 0.00 | ✓/✓ | 6.82 / 0.00 / 16.70 |
| touch | GES-V4b-flick-4000-pixel | 91.30 → 15.46 ±0.54 | 0.39 → 0.00 ±0.00 | ✗/✓ (0/3) | 15.16 → 15.16 | 0.00 | ✗/✓ | 18.32 / 0.00 / 16.70 |
| touch | GES-V4b-flick-800-desk | 8.06 → 10.79 ±0.22 | 0.01 → 0.00 ±0.00 | ✗/✗ (0/3) | 10.73 → 10.73 | 0.00 | ✗/✗ | 1.00 / 0.00 / 0.10 |
| touch | GES-V4a-drag-0.4-pixel | 4.09 → 4.01 ±0.06 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 3.01 → 3.01 | 0.00 | ✓/✓ | 12.76 / 0.00 / 0.00 |
| touch | GES-V4a-drag-0.6-pixel | 4.85 → 3.10 ±0.02 | 0.03 → 0.00 ±0.00 | ✗/✗ (0/3) | 3.35 → 3.35 | 0.00 | ✗/✗ | 3.04 / 0.00 / 0.20 |
| touch | GES-V4c-reverse-pixel | 431 → 431 ±423 | 0.04 → 0.00 ±0.00 | ✗/✗ (0/3) | 432 → 432 | 0.00 | ✗/✗ | 432 / 0.00 / 16.80 |
| touch | GES-152-edge-pixel | 0.26 → 0.26 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.01 → 0.01 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.00 |
| touch | GES-155-interrupt-pixel | 10.16 → 7.73 ±0.10 | 0.05 → 0.00 ±0.00 | ✓/✓ (3/3) | 7.54 → 7.54 | 0.00 | ✓/✓ | 3.27 / 0.00 / 16.70 |
| zoom | GES-V8-double-click-desk | 7.69 → 0.06 ±0.29 | 0.06 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.06 → 0.06 | 0.00 | ✓/✓ | 0.32 / 0.00 / 0.00 |
| zoom | FID-dblclick-zoom-out-desk | 2.06 → 0.08 ±0.15 | 0.09 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.09 → 0.09 | 0.00 | ✓/✓ | 0.14 / 0.01 / 0.00 |
| zoom | GES-V8-double-tap-pixel | 48.39 → 52.78 ±0.30 | 0.18 → 0.19 ±0.00 | ✗/✗ (0/3) | 52.29 → 52.29 | 0.19 | ✗/✗ | 0.23 / 0.00 / 0.00 |
| zoom | GES-V8-ctrl-wheel-pinch | 15.54 → 11.49 ±8.25 | 0.03 → 0.00 ±0.00 | ✗/✗ (1/3) | 132 → 132 | 0.00 | ✗/✗ | 11.09 / 0.00 / 0.20 |
| zoom | FID-pan-coast-desk | 1.55 → 0.55 ±0.04 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.52 → 0.52 | 0.00 | ✓/✓ | 0.42 / 0.00 / 0.00 |
| zoom | FID-pan-coast-pixel | 45.88 → 52.43 ±0.30 | 0.18 → 0.19 ±0.00 | ✗/✗ (0/3) | 52.33 → 52.33 | 0.19 | ✗/✗ | 0.27 / 0.00 / 0.00 |
| zoom | GES-V8-plus-keys | 2.65 → 1.39 ±0.58 | 0.09 → 0.10 ±0.00 | ✗/✗ (0/3) | 0.23 → 0.23 | 0.10 | ✗/✗ | 2.32 / 0.00 / 17.10 |
| zoom | FID-zoom-buttons-desk | 10.91 → 0.81 ±0.57 | 0.06 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.18 → 0.18 | 0.00 | ✓/✓ | 0.36 / 0.00 / 0.10 |
| zoom | AT-F09-zoom-in-disable-focus | 13.25 → 2.13 ±1.05 | 0.06 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.21 → 0.21 | 0.00 | ✓/✓ | 0.73 / 0.00 / 0.10 |
| pull | GES-V6-pull-90 | 0.95 → 1.24 ±0.10 | 0.02 → 0.01 ±0.00 | ✓/✓ (2/3) | 1.28 → 1.28 | 0.01 | ✓/✓ | 1.84 / 0.01 / 0.00 |
| pull | GES-V6-pull-110-narrow | 16.37 → 5.39 ±0.06 | 0.02 → 0.05 ±0.00 | ✗/✗ (0/3) | 16.21 → 5.84 | 0.04 | ✗/✗ | 2.06 / 0.01 / 16.70 |
| pull | GES-V6-flick-30-narrow | 13.91 → 0.95 ±0.00 | 0.93 → 0.01 ±0.01 | ✓/✓ (3/3) | 3.07 → 0.20 | 0.00 | ✓/✓ | 6.81 / 0.05 / 16.70 |
| pull | UI-700-pull-release-100 | 14.52 → 14.18 ±0.08 | 0.17 → 0.05 ±0.00 | ✗/✗ (0/3) | 14.57 → 14.57 | 0.05 | ✗/✗ | 1.01 / 0.01 / 0.00 |
| pull | UI-700-pull-reverse-midflight | 1.62 → 1.48 ±0.54 | 0.13 → 0.01 ±0.01 | ✓/✓ (3/3) | 1.12 → 1.12 | 0.01 | ✓/✓ | 1.11 / 0.01 / 0.00 |
| pull | GES-850-wheel-pull | 0.74 → 0.43 ±0.00 | 0.02 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.43 → 0.43 | 0.00 | ✓/✓ | 0.14 / 0.00 / 0.00 |
| pull | GES-850-wheel-pull-dismiss | 46.78 → 2.65 ±0.02 | 0.01 → 0.00 ±0.00 | ✓/✓ (3/3) | 10.77 → 2.19 | 0.00 | ✓/✓ | 0.15 / 0.00 / 0.10 |
| keys | UI-202-tab-order | 0.00 → 0.00 ±0.00 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.00 → 0.00 | 0.00 | ✓/✓ | 0.00 / 0.00 / 0.10 |
| keys | UI-208-escape-ring | 0.49 → 0.17 ±0.02 | 0.00 → 0.00 ±0.00 | ✓/✓ (3/3) | 0.16 → 0.16 | 0.00 | ✓/✓ | 0.13 / 0.00 / 0.10 |
| keys | UI-710-layout-toggle | 0.00 → 0.00 ±0.00 | 0.20 → 0.13 ±0.00 | ✗/✗ (0/3) | 0.00 → 0.00 | 0.07 | ✗/✗ | 0.00 / 0.00 / 0.00 |

Reading the table:

- **Morph**: flight shapes within 0.06–0.34 px on both lanes; closes pass on both. The open rows fail on discrete
  timing only: ramka.dev produces no frame between the capture frame and the end of React's render + capture paint
  (47–62 ms of main-thread time after the input, 8 idle probes), so its p = 0 frame is 2–4 frames after the capture
  depending on the input's phase and the run; the port's is 1 (DEVIATIONS "L-COMPARE latency").
- **Wheel**: single notches and the wheel pull pass on both lanes; trackpad-long 36–38 px is ramka.dev's
  main-thread wheel queue and a merged scroll update at 160 ms; notch-600 3.3 px with a 0.14 trigger-fade offset.
- **Touch**: flings 3–8 px; flick-4000 15 px (within live's own 18 px, spread gate passes) and flick-800-desk
  10.7 px fail; reverse-pixel is bimodal on ramka.dev.
- **Zoom**: desktop zoom rows ≤ 0.8 px; touch double-tap / pan coast 52 px from ramka.dev's touch dispatch
  (DEVIATIONS FID-pan-coast-pixel).
- **Pull**: wheel pull and dismiss pass; touch pull rows 5–14 px from ramka.dev's touch dispatch (pairs of moves every
  other frame during a pull, the release handled 15–30 ms late).

## Pixel gates

Re-run 2026-12-05 after the web-timing pass: every region's SSIM within 0.001 of the table below (largest change
zoomed-412-dark caption 0.873 → 0.871); no rendering changed.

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

See docs/DEVIATIONS.md for the full list with spec ids. Scenarios that fail the strict gate on the median run
(web and headless agree on all of them except CLS-003-reduced-motion-close, which fails headless only on a
focus-return frame the headless replay cannot present):

**(i) Rune limitations** (draft issues in `docs/rune-issues/`, not filed):
- The 412-wide web canvas is 412.19 logical px (`web-canvas-fractional-dpr.md`): ≤ 0.2 px per slide; contributes to
  GES-V4a-drag-0.6-pixel (3.1 px against an 8.6 px tolerance, fails on a discrete index-change mismatch) but decides
  no row alone.
- No raw touches or phases (`raw-touch-points.md`, `wheel-momentum-phase.md`): touch pinch is synthesised and
  trackpad momentum is unverified; GES-154-synth-mouse-gesture (CDP fling, web lane only) is not determinable.
- Rune's Ctrl+wheel path (magnify) under CDP: GES-V8-ctrl-wheel-pinch passes 1/3 web runs (3.8–11.5 px), headless
  has no equivalent of the CDP pinch (132 px).
- No subtree snapshot, circular clip radii, no backdrop saturate, triangle tooltip arrow (pixel gates; UI-613, UI-617,
  MOR-030/040).

**(ii) ramka.dev run-to-run variation / environment** (measured on its own repeats and the idle probes):
- MOR-open-click-0, MOR-open-tap-narrow: React render + capture paint on ramka.dev's main thread (47–62 ms) decides
  the first animated frame; 2–4 frames after the capture, varying with the input's phase and the run.
- OPN-reduced-motion-open (0.23 opacity): Content's fade starts 2 frames later on ramka.dev, whose first frames
  after the click are 25–50 ms long.
- GES-V4c-reverse-pixel: one of ramka.dev's repeats lands a slide further (432 px live spread).
- GES-V4b-flick-4000-pixel: 15 px, inside live's own 18 px (passes the spread gate).

**(iii) Port differences not fixed in this pass:**
- ramka.dev's touch dispatch under CDP (blocking touch listeners: events reach JS at BeginMainFrames, 6–30 ms after
  their timestamps, moves in pairs every other frame during a pull, a release queued behind the in-flight move):
  GES-V8-double-tap-pixel and FID-pan-coast-pixel (52 px: the double tap's touchend is handled 17.7 ms late, then a
  long frame), UI-700-pull-release-100 (14 px, snap-back starts 2 frames later), GES-V6-pull-110-narrow (5.8 px,
  item_rect updates every other frame). The port applies touches at their device time on every path; emulating it
  needs Chrome's touch queue for ramka's JS paths while the compositor paths keep the device time.
- The input timing contract (both lanes apply an input after the first frame its time reaches; Chrome handles it
  before that frame's rendering): instant effects one frame late, inside the ±1f allowance; kept because the
  scroller/fling/VT models were fitted to it.
- Wheel queues: GES-154-trackpad-long (36 px: a merged scroll update at 160 ms, ramka.dev's JS wheel dispatch 28–53 ms
  behind), GES-154-trackpad-stream (6.9 px), FID-trackpad-back-desk (7.0 px), GES-156-wheel-notch-600 (3.3 px,
  trigger fade 0.14).
- Desktop flick GES-V4b-flick-800-desk 10.7 px (fling start on a release during ramka.dev's re-render).
- UI-110-key-repeat 12–13 px (strip scrub restarts; the 3 ms key slack puts some repeats a frame late),
  GES-V8-plus-keys (first key a frame early on both lanes: the key at t = 0 lands 0.8 ms before a vsync and ramka.dev
  handles it after that frame), UI-710-layout-toggle (strip re-fade 0.07–0.13).
- Mini fixture text field and Stage pull view (library fixtures only; homepage unaffected).
