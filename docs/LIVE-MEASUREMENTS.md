# LIVE-MEASUREMENTS

Owner: **L-LIVE**. Fitted, frozen [BROWSER-EMULATED] parameters measured on https://ramka.dev with the Playwright
recorder in `tools/live` (`record.mjs`, `sampler.js`, `scenarios/*.json`). Every number below cites the
recording(s) in `tools/live/recordings/` it came from; `node tools/live/record.mjs --fit` regenerates
`recordings/fit.json` (all per-recording fits). Reference engine = Chrome desktop (DECISIONS.md), so this file
freezes the **Chromium profile**; the WebKit profile keeps the spec's best-known values (not measurable here).

## 0. Provenance

| item | value |
|---|---|
| Site | https://ramka.dev (Vercel, `etag "f0dde3636cc622686238b030f3b20a0a"`, `age` 520 304 s on 2026-12-03 ⇒ deployed ≈ 2026-11-27 15:30 UTC) |
| Pinned source | `reference/ramka` @ `de54cacf` (2026-11-27 14:58 UTC). Deploy is ≈ 30 min after the commit; the bundle contains `lightbox-morph`, `data-ramka-vt-isolate`, preset `.44,.58,0,1`, `ramka-docs-slides-layout`, `awaitImageDecode`, `scrollTriggerIntoView`. **No behavioural difference to the pinned source was found** (all ramka-computed values below match the TS: 46 morph keyframes, 360 ms, 270 ms pull snap with a 40-stop `linear()`, zoom steps 2/4/6, 50 px pan …). |
| Browser | Chromium 159.0.8154.6 (Playwright 1.65.2, `channel: "chromium"` = new headless), macOS arm64, 60 Hz rAF (median frame 16.67 ms) |
| Devices | desktop 1280×720 DPR 2 (mouse, or `hasTouch` for touch scenarios); "Pixel 7" 412×839 DPR 2.625 `isMobile` touch. Wheel scenarios at **DPR 1** (see §1.7 note). |
| Input | CDP `Input.dispatchTouchEvent/MouseEvent/KeyEvent`, `synthesizeScrollGesture`, `synthesizePinchGesture`; pipelined with planned timestamps (README) |
| Sampling | one record per rAF: `scrollLeft`, `data-active-index`, zoom matrix, opacities (backdrop, Content, chrome wrappers), `::view-transition-*` computed styles, `getAnimations()` + keyframes, focus + `:focus-visible`, tooltip state; capture-phase event log with `event.timeStamp` |
| Recordings | 114 scenarios (121 recordings incl. repeats) (`node record.mjs --list`), raw `<id>.json` + PLAN §7.4 trace `<id>.jsonl`; `t = 0` = first input event seen by the page |
| Element count (EMU-019) | `document.getElementsByTagName('*').length` = **381** (< 2500) ⇒ **no heavy-document frame yields** |
| Chromium source cross-check | `cc/input/snap_fling_curve.cc`, `snap_fling_controller.cc`, `input_handler.cc`, `snap_selection_strategy.cc`, `cc/animation/scroll_offset_animation_curve(.cc,_factory.cc)`, `cc/base/features.cc`, `ui/events/gestures/fling_curve.cc`, `ui/base/ui_base_features.cc` (Chromium main, Dec 2026). Formulas below are those sources; the recordings confirm them with the stated errors. |

Fit-error convention: RMS / max absolute error in px (or opacity units) over every sampled frame of the motion,
model evaluated at the rAF timestamp, free start offset ≤ 2 frames unless stated.

## 1. Carousel scroller — Chromium profile (C-SCROLLER, `slides/profile.rs`)

### 1.1 Frozen parameters (summary)

| ProfileParams field | Chromium value (frozen) | evidence |
|---|---|---|
| `touch_slop` | **15 px**, subtracted (no jump): `p = p_claim − (x − x0 ∓ 15)` | §1.2 |
| `rubber_band` | **false** (hard clamp at 0 / pmax) | §1.3 |
| `fling_threshold` | any non-zero release velocity flings; **150 px/s flings**, a release after a ≥ 200 ms hold (v = 0) does not | §1.5 |
| `projection` / `stop_rule` | target = **first snap strictly beyond `p_release + v·0.055 s`** in the direction of `v` (never backwards, at most the next stop beyond that point) | §1.5 |
| `snap_curve` (fling) | `cc::SnapFlingCurve`: ρ = **0.92** per **16 ms**, `n = ceil(−ln(1 − D(1 − 1/ρ))/ln ρ)`, first delta `D(1−ρ)/(1−ρⁿ)`, `dist(t) = min(first·(1 − ρ^(t/16+1))/(1−ρ), D)`, ends at `t ≥ min(16n, 5000)` ms or within 1 px | §1.5 |
| native fling phase before the snap curve | Aura `FlingCurve` (α = −5707.62, β = 172, γ = 3.7) progressed **once per vsync** (the update generated at the previous frame's time is shown in the next frame, none before touchend), curve time 0 at **`t_last − 0.6·Δ`** (last touchmove, Δ = its interval to the one before); the **4th update** is replaced by the snap curve (the **2nd** when the first update spans > 24 ms of curve time), which starts from the position reached, toward the first snap beyond it, its time origin the replaced update's | §1.5 (refit 2026-12-04) |
| release velocity | `ui::VelocityTracker` **LSQ2** (degree-2 least squares over the samples within 100 ms of the newest; 40 ms move gap / 80 ms lift gap clear it) | §1.5 |
| `release_curve` (no fling, and wheel/trackpad scroll end) | ease-in-out **cubic-bezier(0.42, 0, 0.58, 1)**, duration **`clamp(14 − |Δ|/60, 6, 12)/60 s`** (Chromium `kInverseDelta`: 200 ms for \|Δ\| ≤ 120 px, 100 ms for ≥ 480 px), target = **nearest snap** (no snap-stop) | §1.4, §1.7 |
| `trackpad_snap_max_ms` | Chromium: same `release_curve` (≤ 200 ms); real trackpad momentum not synthesisable | §1.7 |
| `line_px` | **not measurable** (CDP wheels are always `deltaMode 0`); keep 40 (GES-161) | §1.8 |
| programmatic smooth scroll (STI-011) | **cubic-bezier(0.4, 0, 0, 1)** over **`min(√|Δ|, 90)/60 s`** (≤ 1.5 s) | §1.9 |

These need enum shapes `profile.rs` does not have yet → ICR in `docs/icr/L-LIVE.md`. With the frozen enums the
closest encodings are `ChromiumFling { scalar, frame_ms: 16 }` (unused by the measured rule),
`StopRule::FirstBeyondRelease` (with the 55 ms look-ahead), `SnapCurve::ChromiumFling { rho: 0.92, frame_ms: 16,
max_ms: 5000 }`, `ReleaseCurve::EaseInOutSqrt` is **wrong** for touch/wheel snaps (that is the programmatic curve
of an older Chrome); see ICR.

### 1.2 Touch slop and drag (GES-151, GES-V3)

Recordings: `GES-V3-slop-{desk,pixel}` (1 px / 8 ms), all `GES-V4a-*`, `GES-V4b-*`, `GES-V4s-*`.

- Chromium suppresses `touchmove` events to the page until the finger has travelled **15 px** from touchstart
  (first delivered move at 15–16 px travel in every slow recording; 16/16 recordings, e.g. GES-V3-slop-pixel first
  move at x = 284 from 300). **Consequence for ramka logic:** pull's 6 px lock (GES-803) and the 10 px speculative
  lock (GES-123) see their first move at ≥ 15 px on Chrome-with-touch; the port's input adapter must not invent
  earlier moves on the web target if it wants parity (native targets have no such suppression — flag for I-INPUT).
- The `pointercancel` (carousel claim, GES-202) arrives with/just after the first delivered move (≈ 1 frame).
- Scroll travel = finger travel − **15 px** at every drag frame (steady offset 15 ± 0.5 px, desk and Pixel), i.e. the
  slop is subtracted, no jump. Rendered position lags the finger by one frame.
- 1:1 along x; y ignored. No acceleration.

### 1.3 Edges (GES-152)

`GES-152-edge-{desk,pixel}`: dragging 200 px toward −inline at index 0 keeps `scrollLeft = 0` on every frame and
nothing moves on release (settle 16 ms). **Hard clamp, no rubber-band** in the Chromium profile. (Any
compositor-only overscroll stretch is invisible to the sampler; screenshots were not compared.)

### 1.4 Release without fling (GES-153 step 4, GES-154 Chromium "release without fling")

Recordings: `GES-V4a-drag-{0.4,0.6,1.4,1.6,1.9}-{desk,pixel}` (hold 250 ms before lift), `GES-V3-slop-*`,
`UI-619-strip-touch-pixel`, `GES-155-interrupt-*`.

- Target = **nearest snap to the release position** (`EndPosition` strategy). snap-stop:always does **not** limit a
  slow drag: a 1.9-width drag lands two slides away (desk 5→7, Pixel 5→7), a 1.4-width drag lands on the nearer slide.
  12/12 slow drags match "nearest".
- Curve: `p(t) = p_rel + Δ·E((t − t0)/T)`, E = cubic-bezier(0.42, 0, 0.58, 1), T = `clamp(14 − |Δ|/60, 6, 12)/60 s`.
  Fit with T fixed to the model: RMS **0.21–0.71 px**, max ≤ 1.41 px (12 recordings); free-T fit gives
  158–201 ms vs model 158–200 ms. Animation starts ≈ 1 frame after touchend (t0 = −17…−34 ms before the first
  moving frame).
- `scrollend` fires 17–33 ms after the last moving frame (e.g. V3-slop-pixel: settle 188 ms, scrollend 238 ms).

### 1.5 Fling (GES-153, GES-154, GES-V1, GES-V4)

Recordings: `GES-V4b-flick-{300,800,2000,4000}-*`, `GES-V4s-sweep-{150…8000}-*` (120 px at constant speed),
`GES-V4p-pos-{40…360}-pixel` (release position sweep at 2000 px/s), `GES-V4c-{forward,reverse}-*`,
`GES-V4p-late-flick-pixel`, `GES-V1-swipe`, repeats `GES-V4b-flick-4000-desk.{0,1,2}`, `GES-V4p-pos-360-pixel.{0,1,2}`.

1. **Threshold.** Every release with non-zero finger velocity flung (lowest tested 150 px/s → next slide). A
   release after a hold (Chrome's velocity tracker → 0) never flings. Chromium's own minimum fling velocity is below
   150 px/s; freeze `fling_threshold = 0` + "hold ⇒ v = 0" (velocity over the last 100 ms of moves, GES-V4a).
2. **Direction only forward in v's direction.** A fling never returns to the slide it left: 150 px/s with the release
   at 24 % of the step still advances (`GES-V4s-sweep-150-pixel`), the reverse flick after a 0.6 drag goes back
   past the start slide (`GES-V4c-reverse-*`: 5 → 4).
3. **Target.** `k = first snap strictly beyond p_rel + v · 0.055 s` in the direction of v. Hits **43/48** fling
   recordings; misses: the two `synthesizeScrollGesture` 5000 px/s runs (synthetic gesture, no touch slop, the
   release-position estimate is off), `sweep-8000` (only two touchmoves, Chrome's velocity is lower than the page's),
   and 2 of 4 `pos-360` repeats (release 87 px before the next snap at 2000 px/s: Chromium itself is
   nondeterministic there, 2× → 7, 2× → 6). Look-ahead 0.050 s: 42/48; 0.045 s: 38/48; 0.060 s: 41/48.
   Source: `kSnapFlingDecayPrediction` (enabled) predicts only after the native fling has decayed for a few frames,
   then picks the snap with `CreateForDisplacement` from the *current* (already advanced) offset honouring
   snap-stop:always — hence "first beyond the position a few frames after release", which can be **two slides from
   the start** when the release is close to the next snap (`GES-V4b-flick-4000-desk` 4/4: 5 → 7;
   `GES-V4c-forward-*`: 5 → 7). This contradicts GES-153's "first snap beyond p_release" (see §7).
4. **Motion.** Two phases: native Aura `FlingCurve` `p(t) = α·e^(−γt) − β·t − α` (α = −5707.62, β = 172,
   γ = 3.7, start velocity min(v, 20 946 px/s), offset from the curve time where velocity = v) from
   `touchend + 15 ms` for **50 ms**, then `cc::SnapFlingCurve` (table 1.1) from the reached position to the target.
   End-to-end error over 44 touch flings: median RMS **3.8 px**, mean 4.9, p90 10.9 px (max error is in the first
   2–4 frames where Chromium's fling start is jittery). The SnapFlingCurve tail itself fits to RMS **0.17–0.33 px**,
   max ≤ 0.8 px (free ratio fit = 0.918–0.922) once its start frame is fitted.
   Total settle after release: 330–830 ms (e.g. 2000 px/s Pixel: 580 ms; 4000 px/s desk two slides: 822 ms).

   **Refit of the fling start (2026-12-04, `tools/live/fit/fling-fit.mjs`, 26 new `FIT-fling-*` recordings: 600 /
   2000 / 3500 px/s × moves every 8 / 16 ms × touchend 0 / 8 / 16 / 24 ms after the last move, plus eased
   swipes).** The first 2–4 frames after release are not jitter but the per-frame pipeline: the frame right after
   touchend still shows the drag; then each frame shows the Aura curve at the *previous* frame's time measured from
   `t_last − 0.6·Δ` (8 ms moves: 4.8 ms before the last move; 16 ms: 9.6 ms); the snap curve replaces the 4th
   update (3 native frames shown) unless the first update already spans > 24 ms of curve time (a touchend ≥ 16 ms
   after the last move), then the 2nd; it starts from the position the native updates reached, targets the first
   snap beyond it (this is what the 55 ms look-ahead approximated) and, its time origin being the replaced
   update's generation time, its first shown frame already carries two frames of distance. Fling frames only
   (frames from the first native update on), Pixel + FIT recordings: median RMS **1.3 px** (40 / 58 below 3 px;
   was 3.8 px end-to-end). Remaining misfits: releases while ramka's index change re-renders (main-thread jank in
   the sampled frame, e.g. `GES-V4b-flick-4000-pixel`: 2 native frames), very fast 2–4-move sweeps (5000–8000
   px/s, +11…22 px), touchend 24 ms after the last 8 ms move (bimodal), `pos-360` (Chromium nondeterministic).
   Chromium source cross-check: `components/input/fling_controller.cc` (`start_time = last_seen_scroll_update_`,
   updates generated at begin-frame times), `cc/input/snap_fling_controller.cc` (curve origin = the update's
   event time, `Animate(event_time)` then the frame's own animate), `ui/events/velocity_tracker` (LSQ2 default).
   The exact update count (the code's 0.96 decay test would hand over on the 3rd) is the recordings' value.
5. **GES-V1 pass bar.** Per-frame tolerance "2 % of the slide step" (8.6 px at 432 px) is met by the median fling but
   not by the p90; L-COMPARE should compare against the recordings with the two-phase model and report residuals.

### 1.6 Interruption (GES-155)

`GES-155-interrupt-{desk,pixel}`: a second, stationary touch 76 ms after a 2000 px/s release (the snap curve
is already running) does **not** stop it: the snap-fling curve runs to its end under the finger (both recordings,
frame by frame), the lift does nothing (corrected 2026-12-04; the earlier "frozen" reading was wrong). Chromium:
the touch's `GestureFlingCancel` only cancels the browser-side fling; `cc::SnapFlingController` filters the
resulting scroll end while its curve is active, and only a new scroll begin (the touch passing the slop) clears it.
A touch during the native phase (not recorded) cancels the fling, whose scroll end snaps to the nearest snap.

### 1.7 Wheel and trackpad (GES-156, GES-160, UI-711, GES-V5)

Recordings (DPR 1): `GES-156-wheel-notch-{40,100,100-back,250,600}`, `GES-156-wheel-3notches`,
`UI-711-wheel-1000`, `GES-156-shift-wheel`, `GES-154-trackpad-{stream,stream-small,long}` (pixel streams),
`GES-154-synth-mouse-gesture{,-small,-long}` (`synthesizeScrollGesture` mouse = precise wheel with phases),
`UI-619-wheel-over-strip`.

- **Chrome macOS applies pixel wheel deltas immediately** (no smooth-scroll animation): `scrollLeft` moves by
  ΣdeltaX in the next frame (40 → 39, 100 → 99, 600 → 597, 1000 → 998 px; integer rounding of the offset).
- At scroll end the scroller snaps to the **nearest** snap of the resting position with the §1.4 curve (ease-in-out,
  inverse-delta duration). snap-stop:always is **not** applied to wheel scrolling: a single 1000 px wheel from index
  2 passes index 3's stop and snaps back to 3 because it is nearest; a 1200 px trackpad stream crosses three slides
  (4 → 7). Fits (model duration): notch-40 0.35/0.76, notch-100 0.32/0.69, notch-100-back 0.40/0.89, notch-600
  1.23/2.75, 1000 0.86/1.62, 3 notches 0.93/2.37, synth-small 0.62/1.29 px RMS/max.
  Exceptions: `notch-250` and the synthesized gestures with a long tail (RMS 15–24 px with the model duration, free
  fit 146–153 ms): the snap starts while the last delta is still being applied (curve retargeting,
  `EaseInOutBoundedSegmentDuration` velocity bound) — not modelled; flagged for L-COMPARE.
- Snap starts on the frame after the last wheel-driven frame; `scrollend` 205–245 ms after the last wheel event.
- **Wheel latency and snap origin (refit 2026-12-04).** What the earlier fit read as "retargeting" in notch-250/600/
  1000 is latency: a wheel at `t` first shows in the page **two frames after the first frame ≥ t** (every single
  notch: 40, 100, 250, 600, 1000; trackpad streams for their first two events). ramka's `wheel` listener is
  non-passive, so Chrome dispatches the wheel to the main thread rAF-aligned before the compositor scrolls.
  The scroll-end snap's ease-in-out has its time origin **one frame before** the frame that shows the delta (the
  compositor frame that applied it): the first frame after the delta frame already shows two frames of the curve.
  With both, notch-250 / 600 / 1000 fit to 1.6 / 3.3 / 1.0 px (±1 frame; were 252 / 399 / 924). Not modelled:
  once the carousel is moving, later wheels of a gesture slip one more frame on ramka.dev (3notches' 2nd/3rd notch,
  the trackpad streams from the 3rd event: main-thread work of ramka's scroll handling; the browser's wheel queue
  then coalesces two events into one frame).
- **Momentum (GES-160, model only; not synthesisable).** Chromium feeds momentum-phase wheels to
  `cc::SnapFlingController` as inertial updates: they scroll until one decays below 0.96 of the previous (or below 1
  after three decaying ones), which is replaced by the snap-fling curve from the current position toward the first
  snap beyond it, its time origin the event's; later momentum events are swallowed. The port follows the source
  (`snap_fling_controller.cc`, `snap_fling_curve.cc`); unverified against hardware.
- **Direction snapping for imprecise wheels.** Chromium uses `CreateForDirection` (next snap in the wheel's direction)
  only for wheels whose deltas are *not* precise pixels (`input_handler.cc CreateSnapStrategy`). CDP wheels are
  precise, so a 100 px notch snaps **back** (`GES-156-wheel-notch-100`: 5 → 5). A real mouse wheel on Chrome macOS
  (non-precise notches) is therefore expected to step one slide per notch, but this **cannot be synthesised**; GES-156's
  "notch animates then snaps directionally" stays the spec value for real mouse notches, "nearest" for precise
  (trackpad / pixel) deltas.
- **Shift + vertical wheel**: no horizontal scroll on Chrome macOS via CDP (`GES-156-shift-wheel`: no movement).
  macOS converts shift+wheel to horizontal in the OS, before Chrome; nothing to emulate in the port beyond the OS
  event.
- Over the docked strip (UI-619): a horizontal stream at y = 663 scrolls the **slides** (5 → 6, identical to the
  stream over the media). Touch drag starting on the strip (Pixel): the slides follow 1:1 after the 15 px slop and
  snap back (UI-619 [VERIFY-LIVE] → confirmed).
- Wheel note: at DPR 2 a CDP `mouseWheel` delta reaches the page halved (`event.deltaX = CDP/DPR`) while the scroll
  still moves by the CDP value — a CDP artefact, hence all wheel scenarios run at DPR 1.
- Trackpad momentum (GES-160) and wheel phases cannot be produced through CDP: not measurable headless.

### 1.8 Line wheels (GES-161)

Not measurable: CDP only emits `deltaMode = 0`. Keep **40 px per line** (spec best-known). Note for I-INPUT: with
precise deltas Chrome snaps to nearest (§1.7); line-based (non-precise) deltas select the directional strategy.

### 1.9 Programmatic smooth scroll (STI-011, EMU-007)

`STI-011-smooth-scroll-{100,400,1600,5000}` (`window.scrollTo({behavior:'smooth'})`, closed lightbox, the 5000
request is clamped to the 3484 px page range), `STI-011-scrollIntoView-smooth` (182 px, block nearest).

- Chromium desktop: `kProgrammaticScrollAnimationOverride` (enabled) ⇒ **cubic-bezier(0.4, 0, 0, 1)**, duration
  **`min(√|Δ|, 1.5·60)/60 s`** (Android keeps (0.42, 0, 0.58, 1) and 0.7·60).
- Fit (model duration): Δ 100: 0.55/1.23 px, 182: 0.33/0.69, 400: 0.96/2.28, 1600: 0.99/3.18, 3484: 3.9/22.7 (that run
  dropped frames). The spec's ease-in-out over `min(√Δ, 42)/60` gives 14.7–343 px RMS ⇒ **STI-011 is wrong for
  desktop Chrome** (§7). The homepage only uses `instant`, so this matters only for consumers' `smooth` options.
- Animation starts ≈ 1 frame after the call (t0 = −17…−19 ms before the first moved frame).

## 2. Lifecycle and morph (SPEC-lifecycle-morph)

Recordings: `MOR-open-click-0`, `MOR-close-escape-0`, `MOR-open-plus2-11`, `MOR-open-tap-pixel`,
`OPN-reduced-motion-open`, `CLS-003-reduced-motion-close`, `EMU-006-close-far`, `EMU-018-click-during-morph`,
`UI-710-layout-toggle`.

- **OPN-026 latency** [VERIFY-LIVE]: click (pointerup/click at 60 ms) → the frame at 99.6 ms shows
  `data-ramka-view-transition="opening"` with the old state (capture frame, one long frame) → first morph frame
  (all VT animations at currentTime 0, p = 0) at **120.6 ms** = the **frame after** the capture frame; Content is
  focused (focusin) 106 ms. Pixel tap: tap end 40 ms → mounted 86.8 ms → "opening" + p = 0 at 200 ms (decode/first
  paint of the mobile tile took longer). Port rule "p = 0 on the frame after the activation frame (±1 frame)" holds
  for desktop; a long first frame is Chromium's capture cost, not to be emulated.
- **Morph tracks** (MOR-001/005/006): group, radius, old, new animations: 360 ms, `linear`, fill both, **46
  keyframes** (N = 45) — matches the TS. Per-frame computed `::view-transition-group(lightbox-morph)` transform equals
  linear interpolation of those keyframes at `currentTime` within **0.05 px** (23 frames). First keyframe = tile rect
  (`translate(152px, 202px) scale(0.6144, 0.3072)` on a 382.5×510 box ⇒ 235×156.7 at (152, 202)), last =
  `translate(449px, 72px) scale(1, 1)` (media rect, UI-630). Radius track `22.7872px / 45.5776px` → `10px`.
- **MOR-010 transform-origin** [VERIFY-LIVE]: during the composited morph the group's computed `transform-origin` is
  **`0px 0px`** (ramka sets `transform-origin: 0 0 !important`, CM:336) and all keyframes are top-left based
  (MOR-020/021 hold). The UA-default 50 % only enters ramka's endpoint decomposition of *transformed* endpoints
  (close while pulled/zoomed), which the homepage open path does not exercise: not observable here, keep MOR-010.
- **Root crossfade / MOR-051**: `::view-transition-{old,new}(root)` fade 360 ms, keyframe easing
  cubic-bezier(0.16, 1, 0.3, 1), plus-lighter; the measured `root-new` opacity equals the bezier at currentTime
  exactly (max error 0.0000). Backdrop and Content run their own 360 ms cubic-bezier(0.16, 1, 0.3, 1) CSS transitions
  started in the same frame with identical values (max diff 0.0000) ⇒ effective overlay alpha on open = **r(t)²**
  (MOR-051 confirmed). `::view-transition-group(root)` keeps the UA 250 ms `ease` size animation (no visual effect).
- Chrome hideables fade in over 200 ms `ease` on open (UI-621/701 @starting-style), zoom-in segment 150 ms
  cubic-bezier(0, 0, 0.2, 1) (from 0.3 → 1 because of the disabled→enabled style at mount), one 200 ms ease-out (strip).
- Trigger hide: the opening tile is opacity 0 from the first morph frame (TRG-021). During navigation the newly hidden
  tile fades 1 → 0 over **200 ms cubic-bezier(0.16, 1, 0.3, 1)** (first frame 0.5707, TRG-020/023) while the previous
  one snaps back to 1 in the same frame (TRG-022) — `EMU-006-close-far`, `UI-006-arrow-right`.
- **"+2" tile** (`MOR-open-plus2-11`): crossfade: `::view-transition-{old,new}(lightbox-morph)` fade animations
  **172.8 ms = 0.48·360** with easing cubic-bezier(0.44, 0.58, 0, 1) + plus-lighter, group/radius 46-keyframe tracks
  as above (MOR-034 confirmed).
- **Close morph** (`MOR-close-escape-0`): Escape at 0 → "closing" + morph animations from the next frame (3.2 ms
  sample, animations created at 19.5 ms), Content unmounted from the live tree at 19.4 ms (overlay only in the frozen
  old root), focus lands on the tile at **387 ms** (≈ D + 1 frame) with `:focus-visible` (UI-207).
- **CLS-003** [VERIFY-LIVE] (reduced motion, Escape): the overlay is gone on the **first frame after the key**
  (7 ms), no exit fade, no animations at all; focus on the tile at 7.2 ms (same frame) ⇒ CLS-003 confirmed.
- **Reduced-motion open** (`OPN-reduced-motion-open`, OPN-012): no VT; Backdrop jumps to 1 in the first frame (no
  transition observed on Backdrop), Content fades 0 → 1 over 360 ms cubic-bezier(0.16, 1, 0.3, 1), the opening tile
  fades out over 200 ms cubic-bezier(0.16, 1, 0.3, 1) (TRG-020, no morph running).
- **EMU-018 / OPN-040**: at 10 % animation rate a click on another tile mid-morph hits the root (`pointerdown` target
  `html`), nothing opens, index stays 0.
- **EMU-006 / UI-627 / STI-012**: open tile 9, ArrowRight ×2: the page scrolls **instantly** 120–135 ms after each
  index change (scrollY 428 → 487 at +133 ms after index 10, → 661 at +132 ms after index 11; 120 ms debounce + next
  frame). Escape: close morph lands on tile 11; focus on trigger-11 at +390 ms.
- **UI-710 layout toggle**: plain VT, root old/new fades **250 ms `ease`** plus-lighter (UA default) confirmed;
  the strip track restarts (1 ms translate animation). Input during the 250 ms: not exercised (not recorded).
- **EMU-019**: 381 elements ⇒ no extra frame yields.

## 3. Focus (UI-200…208, EMU-008, AT-F09)

| behaviour | measured | recording |
|---|---|---|
| Initial focus | Content focused at reveal (106 ms after click), `:focus-visible` false after a pointer open | MOR-open-click-0 |
| Tab order (UI-202/204) | Content → layout toggle → **Zoom in** (disabled Zoom out skipped) → Close → thumb-0 (roving) → after-sentinel → wraps to layout toggle; ring on every Tab stop | UI-202-tab-order |
| Escape close (UI-207/208) | focus on tile 0 at +395 ms, **`:focus-visible` true** | UI-208-escape-ring |
| Close clicked with mouse | pointerdown focuses Close (Chromium focuses buttons on mousedown, no ring); tile focused at +457 ms, **ring false** | UI-208-close-click-ring |
| Close via keyboard Enter | activation on keydown (click at 0 ms), tile ring **true** | UI-207-close-key-ring |
| UI-206 / AT-F09 [VERIFY-LIVE] | Enter ×3 on Zoom in (2, 4, 6 ×): when Zoom in becomes `disabled` (frame 1029 ms) Chromium blurs it (`focusout` 1030.0) and ramka focuses **Content in the same task** (`focusin content` 1030.2, ring true) ⇒ focus is back on Content within **1 frame**; ArrowLeft then pans (zoom matrix e: 0 → 24.1 → … at 6×) | AT-F09-zoom-in-disable-focus |
| UI-111 Space | keydown does nothing, keyup activates (zoom starts next frame, 314 ms after keydown at 0 / keyup at 300.7) | UI-111-space-press |
| UI-111 Enter | activates on keydown | UI-207-close-key-ring, AT-F09 |
| Tooltip on focus | keyboard focus **opens** the tooltip (Zoom in, Close) | UI-617-tooltip-focus |

## 4. Chrome: tooltips, press, transitions (UI-613, UI-617, UI-700, UI-704, AT-H08, AT-H10)

- **Tooltip open delay** [VERIFY-LIVE]: hover at 0 → popup appears at **620–623 ms** (600 ms delay + frame alignment),
  CSS animation `enter` **150 ms, keyframe easing `ease`**: opacity 0 → 1, transform `translate(0, −8px)
  scale(0.95)` → none. Measured opacities equal `ease(t/150)` within 0.0007. Fully in at 773 ms.
- **Exit**: `exit` animation 150 ms `ease`: opacity 1 → 0, `scale(0.95)`, **no translate**; starts ≤ 10 ms after
  leaving (1210 → 1223 first changed frame).
- **Warm window** [VERIFY-LIVE]: moving Close → Zoom in after the Close tooltip was open: the Zoom-in popup's `enter`
  starts in the **same frame** as Close's `exit` (910 ms, no delay); leave then re-hover after 300 ms → instant
  (1905.7 ms); after 800 ms → full 600 ms delay again (4120 ms). Warm window ∈ (300, 800) ms; Base UI default
  400 ms consistent (not pinned further).
- **Geometry**: Close tooltip rect x 1219–1275.2, y 52–80 (56.2 × 28), i.e. **4 px below** the 36 px button (y 48) and
  centred on x 1250 (UI-617 confirmed).
- **Press** (`UI-613-press-close`) [VERIFY-LIVE]: hover overlay rgba(0,0,0,0.05) appears in the first frame after the
  mouse arrives (instant); on `pointerdown` the next frame shows **`scale: 0.96` and overlay 0.09 instantly** (no
  transition on `scale`) ⇒ UI-613 / AT-H08 "press scale snaps" confirmed. Dragging outside while held keeps
  `:active` (scale 0.96 + 0.09 overlay) until release (UI-704 [VERIFY-LIVE] confirmed); release outside fires
  `click` on the common ancestor (Content) which does **not** close (UI-404).
- **Focus ring** (`UI-613-focus-ring-anim`): Tab onto Close matches `:focus-visible` in the first frame (3.5 ms);
  the sampler truncates `box-shadow`, so the ring's 150 ms transition (glass token list) is **not** frozen here.
- **UI-700 reversing shortening** (`UI-700-pull-reverse-midflight`): chrome hide starts at pull start (56 ms,
  200 ms `ease`, opacity 1 → 0 + `visibility` step); released at 120 ms with opacity 0.2949 ⇒ the reverse
  transition runs **141.017 ms** = 200 × 0.70508 (reversing shortening factor = progress reached) with `ease`, from
  0.2949 → 1 — CSS Transitions semantics confirmed exactly. `UI-700-pull-release-100` (release after the hide
  completed): plain 200 ms `ease` 0 → 1.

## 5. Pull and zoom observations (ramka-computed; for L-COMPARE)

- **GES-V6** (Pixel): 90 px slow pull → snap back; Backdrop = 1 − 0.6·progress during the pull (0.5028 at progress
  0.8286); snap-back uses the 270 ms `linear(…)` spring easing (40 stops). 110 px slow pull → dismiss; 30 px in 48 ms
  → dismiss (velocity). `--lightbox-pull-progress` follows the finger once the 6 px lock passes (first delivered move
  is at 15 px, §1.2).
- **Wheel pull** (`GES-850-wheel-pull`, DPR 1): 10 × 30 px vertical: progress 0.06 per event, snap starts 100 ms after
  the last event (90 ms idle end + frame); page `scrollY` unchanged (EMU-015 confirmed). 15 × 20 px → dismiss.
- **GES-V8**: `+` ×3 → 2, 4, 6 (each a 300 ms `linear` WAAPI animation with **33 keyframes** = the 31 baked samples of B.8 + both endpoints), Zoom in disables at 6; ArrowLeft at 6× pans
  with coast (matrix e 24.04, 46.27, 66.59, 85.52 … → 288.8). Double tap (Pixel, 40 ms taps 110 ms apart) → 2× about
  the tap point (final matrix (2, 146, 166.5)) starting 44 ms after the second tap; desktop double click → 2× (e 0,
  f 183). Synthetic pinch ×3 (Pixel) → 3.72.
- **Ctrl+wheel (Chrome trackpad-pinch emulation)**: 60 × deltaY −25 (ctrl) drove the visual scale to **1.3·10⁵**
  before snapping back to 6 over ≈ 1.4 s (`GES-V8-ctrl-wheel-pinch`). This is ramka's own trackpad branch
  (use-zoom-gestures.ts:842-876) on an unrealistically large synthetic stream, not a browser behaviour; the spec's
  "elastic overshoot 20 %" (GES-V8) does **not** bound it. Flag for C-ZGEST/L-COMPARE: replay this exact stream.
- **GES-V7, GES-V9**: not recorded (Safari `GestureEvent` is WebKit-only; GES-V9 needs a docs demo without
  `maxZoom` — out of the homepage scope).

## 6. Keyboard navigation (UI-006, UI-110)

- ArrowRight: index changes on the first frame after keydown (14.8 ms), slides jump instantly (no scroll animation;
  `scrollend` at 7 ms), strip track animates 0 → −82 over ≈ 460 ms (strip scrub).
- Auto-repeat (`UI-110-key-repeat`, 10 keydowns 33 ms apart, `repeat: true` after the first): **10 index changes**,
  one per keydown, each committed on the next frame; the strip scrub restarts from its live position each time
  (track_x −13.3, −37.6, −71.2, … → −819 → −820 at rest).

## 7. Live site vs specs — contradictions and corrections

| spec id | spec says | measured on ramka.dev (Chrome 159 desktop) |
|---|---|---|
| GES-151 (Chromium) | slop 8 dp (Android) / 15 px (Aura) | **15 px**, subtracted; touchmoves inside the slop are not delivered to the page |
| GES-153 step 3 (Chromium) | limited to the first snap beyond `p_release` | first snap beyond **`p_release + 0.055·v`** (can be 2 slides from the start); slow drags: nearest snap, no snap-stop limit |
| GES-153 step 1 (Chromium) | `D = 25 × first inertial delta` | that estimator is behind `kSnapFlingDecayPrediction` (enabled): displacement = delta/(1 − decay) after decay < 0.96; only the direction/look-ahead is observable for always-stop slides |
| GES-154 (Chromium fling) | geometric ρ 0.92 per 16 ms | confirmed (RMS ≤ 0.33 px for the tail) + 50 ms native fling phase first |
| GES-154 (release without fling) | ease-in-out over `min(√|Δ|, 42)/60` s | ease-in-out over **`clamp(14 − |Δ|/60, 6, 12)/60` s** (inverse-delta: 200 ms for small Δ) |
| GES-156 | discrete wheel notch animates over 6–12 frames then snaps directionally | precise (pixel) wheel deltas jump instantly and snap to the **nearest** snap; directional snapping only for non-precise wheels (not synthesisable) |
| UI-711 | wheel "inverse delta" 100–200 ms; programmatic √Δ, 0.7·60 | inverse-delta applies to the **snap** after a wheel (the wheel itself is instant on macOS); programmatic smooth = (0.4, 0, 0, 1), cap 1.5 s |
| STI-011 | cubic-bezier(0.42, 0, 0.58, 1), `min(√Δ, 42)/60` | **cubic-bezier(0.4, 0, 0, 1), `min(√Δ, 90)/60`** (desktop; Android keeps the old curve) |
| GES-V8 | trackpad pinch overshoot bounded by 20 % elastic | a large synthetic ctrl+wheel stream overshoots to 1.3·10⁵ (ramka logic; see §5) |
| MOR-010 / EMU-004 | group transform-origin 50 % | computed `0px 0px` during the composited morph (by design, CM:336); 50 % unobservable on the homepage |
| UI-617 | focus-triggered display [VERIFY-LIVE] | keyboard focus opens tooltips |
| OPN-012 / UI-607 (reduced motion) | Backdrop transitions 0 → 1 | Backdrop at 1 on the first frame; only Content fades (360 ms) |

## 8. [VERIFY-LIVE] checklist

| id | status |
|---|---|
| OPN-026 | measured: p = 0 on the frame after the capture frame (§2) |
| CLS-003 | confirmed: no exit fade on the plain path (§2) |
| MOR-010 (fx = fy = 0.5) | not measurable on the homepage (origin overridden to 0 0 during the morph; transformed endpoints not exercised) |
| STI-011 | measured: contradicts spec (§1.9) |
| UI-206 / AT-F09 | confirmed: blur on disable, Content refocused within 1 frame (§3) |
| UI-613 / AT-H08 press scale | confirmed: instant (§4) |
| UI-617 delays/animations/warm/focus | measured (§4) |
| UI-619 touch-drag on strip | confirmed: scrolls slides (§1.7) |
| UI-704 :active while captured outside | confirmed (§4) |
| UI-710 input during crossfade | not measured (only the 250 ms ease crossfade was recorded) |
| AT-H10 | confirmed: 599 ms no tooltip / 600 ms enter / 750 ms fully in / warm instant / exit 150 ms |
| A7 (UI appendix) | confirmed instant |
| EMU-019 | 381 elements ⇒ omit yields |

## 9. Not measurable headless (and why)

GES-V3 on real iOS/Android hardware; GES-V5 real mouse notches, trackpad phases and momentum (CDP has neither
`deltaMode 1` nor phases); GES-160 momentum tail timing; GES-V7 Safari `GestureEvent`; WebKit profile (rubber-band,
UIScrollView deceleration) — use the manual procedure in `tools/live/README.md`; OS key-repeat rate (UI-110: repeats
injected); backdrop-filter / pixel similarity (UI-706, AT-H) — screencast frames can be captured with
`--screencast` for L-COMPARE but no pixel metric is frozen here.
