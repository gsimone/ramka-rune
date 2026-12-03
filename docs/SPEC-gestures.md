# SPEC-gestures — Slides, zoom, pan, pull-to-dismiss and gesture physics

Status: **normative**. Audience: implementers of the ramka-rune lightbox crate (any language; Rust is the target).
Scope: the slide carousel (`Lightbox.Slides` / `Lightbox.Slide`), zoom gesture recognition (`use-zoom-gestures.ts`), the zoom session (`zoom-session.ts`, `lightbox-zoom-runtime.tsx`, `lightbox-zoom.tsx`), gesture math and physics (`gesture-math.ts`, `gesture-shared.ts`), the pose controller (`pose-controller.ts`), zoom chrome outputs (`zoom-chrome.ts`), pull-to-dismiss (`use-pull-to-dismiss.ts`, `pull-math.ts`) and the zoom/pan keyboard bindings that interact with them.
Out of scope (covered by other specs): open/close morphs and View Transitions, thumbnail strip scrubbing, focus management, captions, RTL attribute plumbing beyond what gestures need.

Hard requirement from the owner: **every interaction must be identical to ramka**. Where ramka computes something, this spec gives the exact formula and constant. Where ramka gets behaviour for free from the browser, the requirement is tagged **[BROWSER-EMULATED]** and gives the observable behaviour, the best-known engine parameters and a validation procedure against https://ramka.dev.

---

## 0. Conventions

**GES-001 — Keywords.** MUST / MUST NOT / SHOULD / MAY are used in the RFC 2119 sense. "Quirk" marks behaviour that looks accidental in ramka but is still required for parity.

**GES-002 — Citations.** `file:line` citations are relative to `reference/ramka/packages/ramka/src/lightbox/` unless prefixed (`docs/` = `reference/ramka/apps/docs/`). Lines refer to the checked-in reference copy. When this spec and the source disagree, the source wins and this spec is a bug.

**GES-003 — Numeric model.** All arithmetic is IEEE-754 binary64 (`f64`), evaluated in the same operation order as the source. Ports MUST NOT algebraically simplify expressions whose results feed exact comparisons: `zPrev !== z` (gesture-math.ts:797, :827), `rest.x !== x` (:832), `next.zoom !== this.pose.zoom` (pose-controller.ts:289), `fromPose.zoom !== spec.to.zoom` (:485), `slidesGeometryEqual` (lightbox-slides-geometry.ts:90-98), transform-string identity checks (pose-controller.ts:327, :439, which compare the decimal serialisation; a port MUST compare the underlying numbers `z, z·x, z·y` for the matrix form and `z, x, y` for the scale/translate form).
JS built-ins MUST be reproduced with JS semantics:
- `Math.round(x)` = round half toward +∞ (`Math.round(-2.5) = -2`, `Math.round(2.5) = 3`). Implement as `r = floor(x); if x - r >= 0.5 { r + 1 } else { r }`. Rust `f64::round` (half away from zero) is NOT acceptable.
- `Math.sign` returns `+0/-0` for `±0` and NaN for NaN; `x ** 0 = 1`.
- `Math.hypot`, `Math.exp`, `Math.log`, `Math.sqrt` map to the platform libm; results may differ from V8 by ≤1 ulp, so the vectors in Appendix B are asserted with tolerance `1e-9` (relative) except integers, booleans and frame counts, which are exact.
- `??` (nullish) is distinct from `||`: `focalX: 0` is a valid focal point; only "absent" disables it (gesture-math.ts:767).

**GES-004 — Units and clocks.** Lengths are CSS px = Rune logical points (1:1). Event timestamps are monotonic milliseconds (DOM `event.timeStamp`); the port MUST use the platform input timestamp of each event (Rune `Tx::input_time`) and fall back to the frame clock only when none exists. Physics runs in seconds. "Next frame" means the frame callback that runs before the next paint (rAF). Timers are one-shot millisecond timers with `setTimeout` semantics (fire no earlier than the delay, in deadline order; clearing is idempotent).

**GES-005 — Coordinate frames.** Client coordinates are window-relative, y down. **Focal/centroid coordinates** are relative to the centre of the Zoom host rect: `(clientX − rect.left − rect.width/2, clientY − rect.top − rect.height/2)` (use-zoom-gestures.ts:203-214). **Offsets** are pre-zoom content px; the rendered transform is `scale(z) translate(x, y)` about the wrapper centre, so screen displacement = `z·offset` (pose-controller.ts:64-66, lightbox-zoom.tsx:362-376).

**GES-006 — Reference engines for [BROWSER-EMULATED] behaviour.** The ramka behaviour that is delegated to the browser differs per engine. The port MUST implement a **WebKit profile** (reference: iOS Safari for touch, Safari macOS for trackpad/mouse) and SHOULD implement a **Chromium profile** (reference: Chrome Android for touch, Chrome macOS for trackpad/mouse). Default: WebKit profile on native macOS and iOS-class touch; on the web target the default is the WebKit profile unless the owner decides otherwise (Appendix D, open question Q1). Every [BROWSER-EMULATED] requirement states its per-profile parameters.

**GES-007 — Input event model the port MUST provide to the recognisers.** ramka's logic consumes DOM events; the port's input adapter MUST deliver, per event: pointer id, pointer type (`mouse | touch | pen`), `isPrimary`, button, client x/y, timestamp, hit-test target (to answer "is target inside element E"), and for wheel: `deltaX, deltaY` in px with web sign convention (positive deltaY = content scrolls up / "scroll down"), `deltaMode`, `ctrlKey`, `metaKey`, scroll phase (contact vs momentum) when known; for trackpad pinch: begin/change/end with a cumulative `scale` (Safari `GestureEvent.scale` semantics, 1.0 at begin); physical Control key down/up; and the current number of touches for touch start/move/end/cancel. Native platform deltas MUST be converted to this convention (e.g. macOS `scrollingDeltaY` has the opposite sign; line deltas: see GES-161).

---

## 1. Shared primitives (`gesture-shared.ts`)

**GES-010 — distance.** `distance(ax, ay, bx, by) = hypot(ax − bx, ay − by)` (gesture-shared.ts:10-12).

**GES-011 — clamp.** `clamp(v, min, max) = min(max(v, min), max)`; when `min > max` the result is `max` (gesture-shared.ts:15-17). Note: `lightbox-slides.tsx:172-174` has a private clamp `v < min ? min : v > max ? max : v` (returns `min` when `min > max`); use it only for slide jump targets (where `max ≥ 0 = min` always).

**GES-012 — round.** `round(v, d) = jsRound(v · 10^d) / 10^d` (gesture-shared.ts:20-22) with jsRound per GES-003.

---

## 2. Slide carousel

### 2.1 Structure and geometry

**GES-100 — Track structure.** The carousel is a single horizontal scroll track. Every slide box is always laid out (slides are never virtualised in `Lightbox.Slides`); only the *Item content* inside a slide is mounted conditionally (GES-128). Each slide snaps at its centre with "always stop" semantics (lightbox-slide.tsx:52-60: `scroll-snap-align: center; scroll-snap-stop: always`). Slide widths and gaps come from layout (consumer CSS). The homepage demo uses the **snug** layout: on ≥768 px viewports slides are media-width cards with a gap (non-uniform geometry); below 768 px every slide is scrollport-wide (docs/app/_components/lightbox-chrome.tsx:282-290; docs/app/_components/landing-demo.tsx:287-293). The scroller has no scrollbar and is not focusable (lightbox-slides.tsx:810-845).

**GES-101 — Geometry measurement.** Measured from layout boxes (not transformed rects) (lightbox-slides-geometry.ts:63-87):
```
clientWidth = viewport.clientWidth || 1
count       = number of slide boxes
if count == 0: { offsets: [], base: 0, step: clientWidth, count: 0 }
for each slide i:
  width_i  = slide.offsetWidth || clientWidth
  left_i   = physical left edge of slide i relative to the scroll content origin (scrollLeft = 0)
  inline_i = dir == rtl ? clientWidth − (left_i + width_i) : left_i        // lightbox-direction.ts:54-61
  offsets[i] = inline_i + width_i/2 − clientWidth/2                         // inline scroll position that centres slide i
base = offsets[0]
step = count > 1 ? offsets[1] − offsets[0] : clientWidth ; if step <= 0 then step = clientWidth
```
In the port, `left_i` is the slide's laid-out x inside the track (equivalent of `offsetLeft` with the scroller as offsetParent, lightbox-slides-geometry.ts:26-39).

**GES-102 — Geometry equality / uniformity.** `equal(a,b)` = exact equality of base, step, count, offsets length and every offset (lightbox-slides-geometry.ts:90-98). `uniform(g)` = true if `count < 2` or `offsets.length != count`, else every `|offsets[i] − (base + i·step)| < 1` (:101-105).

**GES-103 — Inline scroll position.** All carousel logic uses the *inline* position `p` (distance from the inline-start edge, ≥ 0 at rest). Physical mapping: LTR `scrollLeft = p`; RTL `scrollLeft = −p` (lightbox-direction.ts:27-38). The port SHOULD store `p` directly and render the track at physical translation `−p` (LTR) / `+p` (RTL).

**GES-104 — Scroll range.** `pmax = max(0, scrollWidth − clientWidth)` where scrollWidth is the laid-out track extent (including slide padding/margins). Programmatic targets are clamped to `[0, pmax]` (lightbox-slides.tsx:369-370). Snap offsets outside `[0, pmax]` are reachable only as their clamped value.

**GES-105 — Position for index.** `positionForIndex(i) = count <= 0 ? 0 : offsets[clamp(i, 0, count−1)] ?? base + i·step` (lightbox-slides-geometry.ts:108-113).

**GES-106 — Index from position.** (lightbox-slides-geometry.ts:116-136)
```
if count <= 1: 0
if (offsets empty or uniform(g)) and step > 0: clamp(jsRound((p − base)/step), 0, count−1)
else: argmin_i |p − offsets[i]|, iterating i ascending with strict '<' (ties → lowest index)
```
There is no hysteresis, threshold or velocity term: the derived index flips exactly at the midpoint between two snap offsets (uniform: `p − base = (i + 0.5)·step` rounds up to `i+1`). Positions outside the range clamp (rubber-band positions map to the end slides).

**GES-107 — Scroll progress.** For consumers (thumbnail strip): `count <= 1 → 0`; if `offsets.length == count`: 0 at/below `offsets[0]`, 1 at/above `offsets[count−1]`, otherwise for the first `i` with `p <= offsets[i+1]`: `(i + (p − a)/((b − a) || 1))/(count − 1)`; else `clamp((p − base)/((count−1)·step), 0, 1)` (lightbox-slides-geometry.ts:143-167).

### 2.2 Programmatic navigation (marker → scroll)

**GES-110 — Instant jump on index change.** In the same frame that `activeIndex` commits (before paint), if `indexFromPosition(p) != activeIndex` the carousel jumps (lightbox-slides.tsx:513-525). The jump (`scrollToIndex`, :362-413):
```
target = clamp(positionForIndex(index), 0, pmax)
if |p − target| < 1: return                                  // no write, no programmatic window
programmatic = true; jumpTarget = target; gen = ++jumpGen
p = target                                                   // INSTANT: no animation, no easing
next frame:  if gen stale → return
             if |p − target| >= 1: programmatic = true; jumpTarget = target; p = target
             next frame: if gen current → programmatic = false
```
There is **no smooth scroll** for slide travel anywhere (`scroll-behavior: auto`, :832). A swipe-derived index change (source `scroll`) never triggers a jump because the derived index already equals the new active index. The 120 ms WebKit repaint and the snap-type suppression around the write are browser workarounds (see SKIP list).

**GES-111 — Loop is index-level.** With `loop`, keyboard/buttons wrap the *index* (last → first). The carousel performs an instant jump across the whole track; it never wraps visually (lightbox-slides.tsx test 1859-1909; use-content-keyboard.ts:171-174; lightbox-next.tsx:32-38).

**GES-112 — Parked on jump target.** A position change while `|p − jumpTarget| < 1` is never treated as user scrolling and clears any navigation lock (lightbox-slides.tsx:601, :624-632, :646).

### 2.3 User scrolling (scroll → marker) and the navigation lock

**GES-120 — Scroll observation.** On every carousel position change (each frame the position moves, including momentum, snap animation and rubber-band) the carousel runs `onScroll` (lightbox-slides.tsx:639-651):
```
refitIfResized()                                              // GES-127
if !programmatic && !resizing && !parkedOnJumpTarget: lockUserScroll(); sawScrollSinceLock = true
schedule process() once for the next frame (coalesced)
```
`lockUserScroll()` (:589-599): no-op while `programmatic`; if not already locked set `sawScrollSinceLock = false`; set `navigationLocked = true`; arm the idle fallback (GES-122).
`process()` (:603-638): `refitIfResized()`; if `programmatic || resizing` or parked on jump target → clear lock, `sawScrollSinceLock`, pinch/touch-lift flags and the idle timer, return; if not locked → return; else `derived = indexFromPosition(p)` and if different from `activeIndex` → `setActiveIndex(derived, 'scroll')`.
Observable: during a swipe the active index (counter, captions, thumbnails, `data-active-index`) changes **mid-gesture** the first frame the position crosses a midpoint, and can change back if the user reverses.

**GES-121 — Settle.** When the carousel comes to rest (`scrollend`; in the port: no finger/trackpad contact on the carousel AND no momentum/snap/bounce animation running AND the position has not changed this frame) run `settle()` (lightbox-slides.tsx:543-562): cancel pending `process`; clear idle timer, `sawScrollSinceLock`, pinch-interrupt and touch-lift flags; `navigationLocked = false`; `programmatic = false`; `refitIfResized()`; if `resizing` → return; else adopt `indexFromPosition(p)` with source `scroll` if different.

**GES-122 — Idle fallback [BROWSER-EMULATED].** ramka arms `setTimeout(settle, 140 ms)` (`SCROLL_IDLE_MS`, :156), restarted on every scroll, only where `scrollend` is unreliable (no `onscrollend` in window, or Firefox), after a trackpad pinch interrupted a locked scroll, or after a touch lifted while locked (:572-588). Observable consequence per engine: Chromium releases the lock exactly at scroll end; engines without `scrollend` release it 140 ms after the last position change. The port MUST settle at rest (GES-121). In the WebKit profile it SHOULD additionally delay the lock release by 140 ms after the last position change when emulating a Safari version without `scrollend` (Appendix D, Q2). The port MUST keep a 140 ms watchdog: if locked, no contact, and the position has not changed for 140 ms, run `settle()`.

**GES-123 — Speculative touch lock.** Only at rest zoom (active zoom `getZoom() <= 1 + 1e-6`, :666), on the carousel's touch stream (lightbox-slides.tsx:660-729):
- touchstart with 1 touch: record start, `sawSingleFinger = true`, `singleFingerSlid = false`, `touchLiftedWhileLocked = false`.
- touchstart with >1 touches: `hadMultiTouch = true`; if a single finger had already slid and still at rest zoom → `lockUserScroll()`.
- touchmove with exactly 1 touch, `!hadMultiTouch`, `sawSingleFinger`, not yet slid: if `hypot(dx, dy) < 10` (`TOUCH_LOCK_PX`) ignore; else `singleFingerSlid = true` and lock iff at rest zoom and `|dx| >= |dy|` (vertical drags are pull-to-dismiss and do not lock).
- touchend/touchcancel with 0 remaining touches: reset the three flags; if locked and no scroll was seen since locking → `settle()` immediately; else if locked → `touchLiftedWhileLocked = true` and arm the idle fallback.
Observable: discrete navigation and zoom gesture starts are refused from the moment a finger has slid ≥10 px horizontally-dominant, even before the track moves.

**GES-124 — Discrete navigation gate.** `setActiveIndex(index, source)` DROPS (does not queue) sources `keyboard`, `thumbnail`, `button` while `navigationLocked`; sources `scroll`, `trigger`, `imperative` always pass (lightbox-root.tsx:469-486). ZoomIn/ZoomOut buttons and the `+ = - _ 0` keys are also dropped while locked (lightbox-zoom-in.tsx:42; use-content-keyboard.ts:112-123).

**GES-125 — Direction.** On every committed active-index change, `direction = next > prev ? 'forward' : 'backward'`, published in the same commit (lightbox-root.tsx:455-459). Initial value `forward`.

**GES-126 — Trackpad pinch during a locked scroll.** While locked, a wheel with `ctrlKey || metaKey` or a Safari gesturestart/gesturechange on the carousel sets `pinchInterrupted = true` and arms the 140 ms fallback (lightbox-slides.tsx:735-743). Port: equivalent — a magnify gesture or ctrl/meta-wheel arriving while locked arms the 140 ms watchdog. (Zoom does not start: GES-640.)

**GES-127 — Resize refit.** Any scroll entry point first checks whether `clientWidth/clientHeight` differ from the last measurement and if so refits early (lightbox-slides.tsx:476-483). The carousel also refits on any viewport resize and re-measures on mount and on item-count change (:486-495). `refit()` (:436-466): re-measure; if geometry equals the previous (GES-102) → return; else `gen = ++resizeGen`, `resizing = true`, clear pinch/touch-lift flags, `navigationLocked = false`, clear idle timer, notify listeners, `scrollToIndex(activeIndex)`; after two frames, if `gen` is current, `scrollToIndex(activeIndex)` again and `resizing = false`. While `resizing`, neither `process` nor `settle` adopts a derived index: a resize never changes the active slide.

**GES-128 — Preload gating.** Item content (including its `Lightbox.Zoom`) is mounted iff `distance(index, activeIndex) <= preload` where `distance = loop && itemCount > 0 ? min(|Δ|, itemCount − |Δ|) : |Δ|` (lightbox-item.tsx:156-161). `preload` default 1 (lightbox-slides.tsx:185); the homepage demo uses 3 (docs/app/_components/lightbox-chrome.tsx:270). Unmounting a slide's Zoom destroys its zoom state.

**GES-129 — Pull-to-dismiss scroll lock.** While a *wheel* pull is active the carousel's user scrolling is disabled with its position preserved (`overflow-x: hidden` on the scrollport) and restored afterwards (use-pull-to-dismiss.ts:230-245, timings GES-852). The touch pull does not need this because the vertical lock consumes the touch (GES-203).

**GES-130 — Interaction with zoom.** (a) Zoom gesture listeners are attached only for the *active* slide (`disabled = !isActive`, lightbox-zoom-runtime.tsx:331-341). (b) Every zoom gesture start/move aborts while `navigationLocked` (GES-640). (c) **Every mounted Zoom engine resets instantly to `{zoom: minZoom, offsetX: 0, offsetY: 0}` on every active-index change** (`replacePose`, no animation), and on `minZoom` change and mount (lightbox-zoom-runtime.tsx:285-289). Zoom never survives navigation. (d) While the active slide is zoomed (> minZoom) its host blocks touch panning (GES-201), so swiping is impossible; keyboard arrows pan instead of navigating (GES-902); thumbnails and Prev/Next buttons still navigate (and the jump resets zoom per (c)).

### 2.4 Native scroll physics the port must reproduce [BROWSER-EMULATED]

ramka's carousel motion is entirely the browser's: `scroll-snap-type: x mandatory` on the scrollport, `scroll-snap-align: center` + `scroll-snap-stop: always` on each slide, `overscroll-behavior-x: contain`, native touch panning/fling, trackpad/wheel scrolling (lightbox-slides.tsx:823-845; lightbox-slide.tsx:52-60). No ramka code shapes this motion. The port MUST implement it as a custom scroller (Rune's built-in scroll viewport has no snapping and a fixed decay model; see Appendix D, R1).

**GES-150 — Snap set and resting invariant.** Snap positions are `S_i = clamp(offsets[i], 0, pmax)`. Whenever the carousel is at rest after user input, `p` equals exactly one `S_i` (within 1 px). There is no free-scroll resting state and no half-swiped state.

**GES-151 — Touch drag.** Once the carousel owns a touch (GES-203) the track follows the finger 1:1 along x: `p = p_claim − (x − x_claim)` (LTR) / `+ (x − x_claim)` (RTL); y movement is ignored (`overflow-y: hidden`). The claim point is the first move beyond the UA slop; content MUST NOT jump by the slop distance.
- WebKit profile: slop ≈ 10 pt from touchstart (UIKit pan hysteresis).
- Chromium profile: slop 8 dp (Android `ViewConfiguration`) / 15 px (Aura).
Validation: GES-V3.

**GES-152 — Edge overscroll during drag.** Never chains to anything else (no page scroll, no browser back/forward swipe; `overscroll-behavior-x: contain` on the scrollport, `contain` on Content, root `overscroll-behavior-x: none` while open — lightbox-slides.tsx:827, lightbox-content.tsx:374-376, vt-input-guard.ts:155-172).
- WebKit profile: rubber-band. Raw overshoot `u` beyond `[0, pmax]` is displayed as `sign(u)·(1 − 1/(|u|·0.55/d + 1))·d` with `d = clientWidth` (UIScrollView); on release it springs back to the end snap position (≈ 0.4–0.5 s, critically damped feel).
- Chromium profile: hard clamp at the range ends (Android draws an overscroll glow/stretch effect outside the content; no track displacement).
Rubber-band positions are fed to GES-120 like any other position (index derivation clamps).

**GES-153 — Release target ("one slide per gesture").** On release, choose the target snap index `k`:
1. Projected end `p* = p_release + D(v)`, `v` = inline release velocity (px/s, positive toward higher index).
   - WebKit profile: `D(v) = v · 0.998 / (1 − 0.998) / 1000 = 0.499·v` (UIScrollViewDecelerationRateNormal = 0.998/ms).
   - Chromium profile: `D = 25 × first inertial delta` (desktop) / `40 ×` (Android) (cc/input/snap_fling_curve.cc `kDistanceEstimatorScalar`); the first inertial delta ≈ `v × 16 ms`.
2. Candidate `k* = argmin_i |p* − S_i|`.
3. `scroll-snap-stop: always`: the operation MUST NOT pass a snap position. WebKit profile: `k ∈ [i0 − 1, i0 + 1]` where `i0` is the snap index the carousel rested on (or was animating to) when the touch began; Chromium profile: `k` is limited to the first snap position beyond `p_release` in the direction of travel. Clamp `k` to `[0, count−1]`.
4. Without fling velocity (|v| below the UA fling threshold) `k = argmin_i |p_release − S_i|` (nearest), subject to step 3.
Which reference the stop rule uses (gesture start vs release position) is engine-defined and MUST be confirmed with GES-V4 before release.

**GES-154 — Snap animation.**
- WebKit profile (touch): decelerate from `p_release` to `S_k` with an exponential ease-out whose initial speed matches the release velocity when it points toward the target: `p(t) = S_k − (S_k − p_release)·r^t` (t in ms), `r = exp(−|v| / |S_k − p_release| / 1000)` when that gives `0.990 ≤ r ≤ 0.998`, else `r = 0.995`; finish when `|S_k − p| < 0.5` px, then set `p = S_k`. (Approximation of UIKit's retargeted deceleration; tune with GES-V4.)
- Chromium profile (fling): per 16 ms frame a geometric series with ratio `ρ = 0.92` (desktop) / `0.9` (Android): `n = ceil(−ln(1 − Δ(1 − 1/ρ)) / ln ρ)` frames, first delta `Δ·(1 − ρ)/(1 − ρ^n)`, each next delta ×ρ, end when within 1 px or after 5 s (snap_fling_curve.cc).
- Chromium profile (release without fling): ease-in-out `cubic-bezier(0.42, 0, 0.58, 1)` over `min(√|Δ|, 42)/60` s (cc ScrollOffsetAnimationCurve, delta-based; feature-dependent — validate).
- Trackpad (both profiles): while fingers are down the track follows the wheel deltas 1:1; momentum-phase deltas are not applied directly — the predicted end is snapped per GES-153 and animated (WebKit: AppKit momentum retargeted, ≤ 1 s, `ScrollingMomentumCalculator scrollSnapAnimationDuration = 1 s`; Chromium: the snap-fling curve above with desktop constants).
Index derivation (GES-120) runs on every animation frame, so the marker flips when the animation crosses the midpoint.

**GES-155 — Interrupting motion.** A new touch on the carousel during momentum/snap stops the animation at the current position (the scroll lock stays set; GES-123 runs for the new touch). A new drag starts from there. A programmatic jump cannot happen while locked (GES-124), so jumps never fight momentum.

**GES-156 — Wheel/trackpad horizontal scrolling.** A wheel stream whose `|deltaX| > |deltaY|` (ties → vertical, pull-math.ts:107-110) at rest zoom is not consumed by ramka (pull-to-dismiss latches it horizontal and returns, use-pull-to-dismiss.ts:745-754; zoom ignores it when `zoom <= 1` and not ctrl, use-zoom-gestures.ts:834-891), so it scrolls the carousel natively per GES-154. Vertical wheel deltas never scroll the carousel (no vertical overflow; no vertical→horizontal conversion). Discrete mouse-wheel input with a horizontal component (shift+wheel, tilt wheel) animates one notch (Chromium: ease-in-out over 6–12 frames, `kInverseDelta`) and then snaps directionally to the next slide in that direction. Validation GES-V5.

**GES-157 — No mouse drag, no scrollbar.** There is no grab-to-pan or mouse dragging of the carousel and no visible scrollbar (lightbox-slides.tsx:833; no pointer handlers on the scroller). Mouse users navigate with wheel/trackpad, buttons, keyboard and thumbnails.

**GES-158 — Scroll events.** The port's carousel MUST raise "position changed" (≙ `scroll`) once per frame in which `p` changes for any reason (user, momentum, snap, bounce, programmatic jump) and "scroll end" (≙ `scrollend`) per GES-121. Programmatic jumps also raise "position changed"; GES-110's programmatic window keeps them from locking.

**GES-159 — Zoomed content does not extend the scroll range.** In the browser a scaled slide can enlarge the scrollport's scrollable overflow; ramka never lets the user reach it (zoomed touch is blocked, zoomed wheel is consumed). The port MUST compute `pmax` from unzoomed layout.

**GES-160 — Device momentum is part of the wheel stream.** Browsers deliver trackpad momentum after finger lift as further pixel wheel events. Every ramka wheel consumer (zoomed pan GES-631 step 5, trackpad-pinch session timer, pull accumulation GES-850, carousel lock/latch logic) sees them. The port MUST forward momentum-phase scroll deltas (macOS `NSEvent.momentumPhase`) to those consumers as ordinary wheel events with their real timestamps; only the carousel's own horizontal scrolling replaces them with the snap animation of GES-154.

**GES-161 — Line-based wheels.** Chromium and WebKit expose mouse-wheel notches as pixel deltas (`deltaMode = 0`). The port MUST convert native line deltas to pixels with `deltaMode = 0` at **40 px per line** (Chromium/WebKit on macOS, best-known; validate with GES-V5) before feeding GES-631 and GES-850. Consequently vertical mouse-wheel notches zoom-pan at > 1× and drive the wheel pull at ≤ 1× (GES-853).

### 2.5 Input arbitration between carousel, zoom and pull

ramka relies on DOM event propagation: the Zoom host (bubble listeners) is deeper than Content (pull bubble listeners); zoom stops propagation of `pointerdown`/`pointermove` while zoomed; the zoom wheel listener is a capture listener on Stage (falls back to Content, then the Zoom host); pull's wheel listener is a passive bubble listener on Content; Slides listens to touches in capture phase on the scrollport; a document-level capture listener finalises zoom pointers. Rune has no bubbling for presses (Appendix D, R2), so the port MUST implement a single gesture arbiter that dispatches raw pointer/touch/wheel/magnify events to the recognisers in this order and with these consumption rules.

**GES-200 — Dispatch order.**
- Pointer down/move: (1) zoom recogniser of the active slide (only if the hit target is inside the transform wrapper, GES-207); if it returns "stop propagation" (zoom > 1, or a 2-finger pinch move) the pull recogniser does not see the event; (2) pull recogniser.
- Pointer up/cancel: zoom recogniser receives it even if pull captured the pointer (document capture listener, use-zoom-gestures.ts:946-951), deduplicated by pointer id (:646); pull recogniser.
- Touch start/move/end counts: carousel speculative lock (GES-123), pull's vertical-lock suppression (GES-806), native pinch guard (GES-208).
- Wheel: (1) carousel pinch-interrupt observer (passive, GES-126); (2) zoom wheel handler (capture on Stage; if it calls stopPropagation the event reaches nobody else); (3) pull wheel handler (Content); (4) native carousel scrolling unless (2) called preventDefault or the stream is vertical.
- Magnify (trackpad pinch): carousel observer (GES-126), then zoom (GES-633).

**GES-201 — touch-action emulation.** The Zoom host has `touch-action: none` while `zoom > minZoom` and `pan-x pan-y` otherwise (lightbox-zoom.tsx:395). Port: while the active slide's zoom > minZoom, the carousel MUST NOT claim any touch on that slide's media area (all touch motion goes to the zoom recogniser); otherwise the carousel may claim single-finger horizontal pans; page pinch-zoom is never allowed. Note the asymmetry: this uses `minZoom` while most other gates use the literal `1` (identical with the default `minZoom = 1`). touch-action applies to touches that *start* on the Zoom host: a touch that starts outside it (slide padding, the gap between snug cards, empty Stage area) follows the at-rest rules even while the active slide is zoomed — such a swipe pages the carousel (and the navigation then resets zoom, GES-130(c)); the zoom recogniser never sees it (target outside the wrapper).

**GES-202 — Claim cancels the others.** When the carousel claims a touch (begins native panning) every recogniser tracking that pointer receives **pointercancel**: zoom treats it exactly like pointerup (use-zoom-gestures.ts:941; GES-620), pull runs GES-805 (snap back only if it was pulling).

**GES-203 — Single-touch arbitration at rest zoom.** Pull decides at 6 px Euclidean travel (GES-803). If vertical (|dy| ≥ |dx|), pull owns the touch: from that move on its touchmoves are cancelled (GES-806), so the carousel never claims it. If horizontal, pull abandons the touch and the carousel claims it at the UA slop (GES-151). If pull is not eligible (pull disabled, ignored control, outside Stage, zoom > 1, `data-zooming`, no drag target), the carousel may claim at the slop with any direction that has horizontal motion. The zoom recogniser at 1× drops the pointer when it moves > 10 px (GES-612 step 3) and never stops propagation at 1×.

**GES-204 — Multi-touch.** A second finger that lands before the carousel has claimed starts a zoom pinch (GES-612); the carousel MUST NOT claim while ≥ 2 touches are down or for the rest of a touch sequence that has had ≥ 2 touches (native pinch guard cancels those touchmoves, use-native-pinch-guard.ts:34-47; Slides `hadMultiTouch`, lightbox-slides.tsx:694). A second finger landing after the carousel claimed (locked) does not start a pinch (zoom aborts while locked) and locks per GES-123.

**GES-205 — Mouse and pen.** Pull ignores non-touch pointers (use-pull-to-dismiss.ts:449). The carousel ignores mouse drags (GES-157). Zoom handles mouse primary button only (use-zoom-gestures.ts:332-337) and pens like touch-less pointers (`overflowAxesOnly = pointerType === 'touch'`, so pens use the mouse rubber-band factor).

**GES-206 — Capture semantics.** Touch pointers are implicitly captured: moves keep arriving outside the element. Mouse pointers are **not** captured by zoom: a mouse move is delivered to the zoom recogniser only while the hit target is inside the Zoom host subtree (bubble listener, use-zoom-gestures.ts:938-941); moves over overlays (toolbar, caption) or outside the host are not seen; the stored pointer keeps its last in-host position, so re-entering applies the whole accumulated delta in one move. Mouse up anywhere finalises the gesture (document capture). Pull calls `setPointerCapture` on Content at its first vertical frame (use-pull-to-dismiss.ts:532): from then on that pointer's events are delivered to Content (the zoom host no longer sees its moves).

**GES-207 — Hit-target rules.** Zoom pointerdown requires the target inside the transform wrapper (its *transformed* bounds; at zoom < 1 the margin around the shrunken wrapper is not a target, at zoom > 1 the wrapper's enlarged area is) (use-zoom-gestures.ts:334). Pull pointerdown requires the target inside Stage when a Stage exists and not inside an interactive control (GES-801). Pull wheel requires the target inside Stage (use-pull-to-dismiss.ts:710-712). Zoom wheel is attached to Stage (else Content, else host) and handles every wheel inside it regardless of which slide is under the cursor (use-zoom-gestures.ts:977-997).

**GES-208 — Platform defaults to suppress.** While the lightbox is mounted, browser page zoom from touch pinch, Safari gesture events and ctrl+wheel MUST NOT occur (use-native-pinch-guard.ts:29-83), and horizontal overscroll MUST NOT trigger history navigation. Native targets have no such defaults; on the Rune web target the canvas host MUST prevent them (non-passive `touchmove` with ≥2 touches or after a multi-touch start, `gesturestart/gesturechange`, ctrl+wheel; `overscroll-behavior: none` / `touch-action: none` on the canvas).

**GES-209 — Inactive slides.** Only the active slide's Zoom recogniser is attached; pointer input on a neighbouring (peeking, snug layout) slide reaches only pull and the carousel.

---

## 3. Zoom configuration and geometry

**GES-300 — Props and defaults.** `minZoom = 1`, `maxZoom = auto` (fallback 4), `zoomStep = 2`, `scrollToZoom = false`, `wheelSensitivity = 100`, `keyboardPanDistance = 50` (content px), `doubleClickDelay = 300` ms, `onZoomChange` (lightbox-zoom.tsx:113-118, :219-231). Discrete animation duration 300 ms (lightbox-zoom-runtime.tsx:37). The homepage demo passes `maxZoom = 6` explicitly (docs/app/_components/lightbox-chrome.tsx:271, :532). `zoomStep <= 1` and `minZoom > maxZoom` are not validated (behaviour follows the formulas).

**GES-301 — Auto maxZoom.** Only when `maxZoom` is not given (lightbox-zoom-runtime.tsx:108-139; gesture-math.ts:304-315):
```
containerSize = Zoom host rect size (measured on mount and on every host resize)
image         = first <img>-equivalent inside the wrapper with naturalWidth > 0
                (detected on mount, on DOM child changes in the wrapper subtree, on image load, and when activeIndex changes)
maxZoom = (no image dims or no container size) ? 4
        : containerW == 0 || containerH == 0 ? 4
        : max(max(imgW/containerW, imgH/containerH), minZoom + 1)
```
Changing `maxZoom` never re-clamps the current pose; clamping happens at the next zoom step/release (GES-512).
**Quirk (required for parity):** the slide-change reset (GES-130(c)) runs *after* the image-detection effect in the same commit and sets image dimensions to "unknown" (lightbox-zoom-runtime.tsx:141-169 then :285-289), so after mount and after every active-index change the auto maxZoom is **4** until the next image load or DOM mutation inside that slide's wrapper. Not observable on the homepage (explicit `maxZoom = 6`). Validate with GES-V9 before relying on it.

**GES-302 — Content size.** `contentW/H` = layout size (untransformed) of the media fit box (`[data-ramka-media]`) if its width > 0, else of the first image if its width > 0, else the Zoom host rect size (lightbox-zoom-runtime.tsx:172-188).

**GES-303 — Stage layout.** `stage` = Zoom host rect; `viewport` = `Lightbox.Stage` rect if present, else the Content (dialog) rect, else the host rect (lightbox-zoom-runtime.tsx:190-207). Stage centre `cx = stage.left + stage.width/2`, `cy = stage.top + stage.height/2`. The layout is cached for the current frame (invalidated at the next frame), on window resize, and at every drag start (`setDragging(true)`) (:91-97, :199-216; zoom-session.ts:167-176). Rects are untransformed layout rects in client coordinates.

**GES-304 — Pan range per axis.** `panOffsetRange(contentSize, zoom, viewportStart, viewportEnd, stageCenter, minZoom)` (gesture-math.ts:189-217):
```
if zoom <= 0 or contentSize <= 0: {min: 0, max: 0, overflows: false}
viewportSize   = end − start;  viewportCenter = (start + end)/2
alignStart = (start − stageCenter)/zoom + contentSize/2        // content leading edge on viewport start
alignEnd   = (end   − stageCenter)/zoom − contentSize/2        // content trailing edge on viewport end
if contentSize·zoom <= viewportSize + 0.5:                     // fits (half-px tolerance, inclusive)
    zoomFit = viewportSize/contentSize
    if !(zoomFit > minZoom + 1e-6) or zoom <= minZoom + 1e-6: {0, 0, false}
    t    = min(1, max(0, (zoom − minZoom)/(zoomFit − minZoom)))
    home = t · ((viewportCenter − stageCenter)/zoomFit)
    {min: home, max: home, overflows: false}
else: {min: alignEnd, max: alignStart, overflows: true}
```
x uses `(viewport.left, viewport.right, cx, contentW)`, y uses `(viewport.top, viewport.bottom, cy, contentH)` (lightbox-zoom-runtime.tsx:218-235). When the stage is off-centre in the viewport (uneven chrome) the range is asymmetric and the "home" offset lerps from 0 at `minZoom` to `δ = (viewportCenter − stageCenter)/zoomFit` at the cover zoom.

**GES-305 — Offset clamp.** `clampOffsets(x, y, z)` = per-axis `clamp(offset, range.min, range.max)` (`clampOffsetToViewport`, gesture-math.ts:247-279). **If layout is unavailable the result is `{0, 0}`** (lightbox-zoom-runtime.tsx:240).

**GES-306 — Rubber-band and elastic functions.** (gesture-math.ts:25-121)
```
rubberBandDistance(x, d, c = 0.28) = (x <= 0 || d <= 0 || c <= 0) ? 0 : x·d·c / (d + c·x)
rubberBandClamp(v, min, max, d)    = v < min ? min − rubberBandDistance(min − v, d)
                                   : v > max ? max + rubberBandDistance(v − max, d) : v
rubberBandPanDimension(vp, z, f)   = (vp <= 0 || z <= 0) ? 0 : vp·f / z      // f = 0.16 touch, 0.09 mouse/pen
elasticClamp(v, min, max, k = 0.2) = v < min ? min − (min − v)·k : v > max ? max + (v − max)·k : v
invertElasticClamp(d, min, max, k = 0.2) = k <= 0 ? hard clamp
                                   : d < min ? min − (min − d)/k : d > max ? max + (d − max)/k : d
isPerceptibleZoomSnapback(z, min, max) = |z − clamp(z, min, max)| > clamp(z, min, max)·0.01
```
The rubber-band dimension uses the **viewport** (Stage) width for x and height for y (zoom-session.ts:219-220, :402-403).

---

## 4. Pose controller (`pose-controller.ts`)

**GES-400 — Pose and transform ownership.** A pose is `{zoom, offsetX, offsetY}`. The controller is the only writer of the transform wrapper's transform while attached (pose-controller.ts:1-9, :584-587). Rendered transform: `scale(zoom) translate(offsetX px, offsetY px)` about the wrapper centre (wrapper = 100%×100% of the host, flex-centred, lightbox-zoom.tsx:359-377). The controller never clamps; zoom-session does.

**GES-401 — Phases.** `idle | tracking | settling | discrete` (pose-controller.ts:11). Initial pose `{minZoom, 0, 0}`, phase `idle`, `reducedMotion` = OS reduce-motion preference sampled **once** at engine construction (lightbox-zoom-runtime.tsx:62-70), default discrete duration 300 ms.

**GES-402 — Matrix lerp.** `lerpPoseMatrix(a, b, t)`: `z = a.z + (b.z − a.z)·t`; if `!(z > 0)` return b; `e = a.z·a.x + (b.z·b.x − a.z·a.x)·t`; `f` likewise for y; return `{z, e/z, f/z}`; `t` is not clamped (pose-controller.ts:80-86; identical `lerpSettlePoseMatrix`, gesture-math.ts:934-940). This is CSS matrix interpolation of `matrix(z, 0, 0, z, z·x, z·y)`.

**GES-403 — Path sampling.** `livePoseOnPath(info, t_ms)` (pose-controller.ts:92-120): `n = poses.length`; `n == 0 → none`; `n == 1 || duration <= 0 → last pose`; `p = clamp(t/duration, 0, 1)` (non-numeric time → 0); with offsets: `i = 0; while i < n−2 && offsets[i+1] < p: i++` (strict), `f = t1 > t0 ? clamp((p − t0)/(t1 − t0), 0, 1) : 1`; without offsets: `seg = p·(n−1)`, `i = min(n−2, floor(seg))`, `f = seg − i`; result = `lerpPoseMatrix(a, b, f)` if `matrixInterp` else component-wise lerp.

**GES-404 — getPose.** Returns the **live** sampled pose while `settling`, otherwise the stored pose. During `discrete` the stored pose is the **target** (committed at animation start), so `getPose()` / `getZoom()` report the target, not the visual (pose-controller.ts:174-180, :488). All consumers that ask "current zoom" (pull gate, carousel lock gate, keyboard, zoomIn/zoomOut base) therefore see the committed target during a discrete animation.

**GES-405 — Live zoom velocity.** `getLiveZoomVelocity()`: none if no animation; `t1` = animation time (ms), `dt = min(8, t1)`; `dt <= 0 → 0`; else `(zoom(t1) − zoom(t1 − dt))/dt · 1000` from `livePoseOnPath` (pose-controller.ts:232-242). `getLiveAnimatedZoom()` = `livePoseOnPath(..).zoom` (:222-225).

**GES-406 — Operations.** (pose-controller.ts:249-561)
- `beginTracking()`: if `discrete` → no-op, return getPose; if `settling` → catch (GES-407); phase = `tracking`; commit; return getPose.
- `endTracking({commit})`: only from `tracking` → `idle`; commit only if asked.
- `setPose(next, {commit})`: if `settling` → catch; if `discrete` → cancel animation at the live pose, phase = `tracking`; NO `idle → tracking` promotion; `zoomChanged = next.zoom !== pose.zoom`; store; write transform; visual notify; commit iff `commit || zoomChanged`.
- `replacePose(next)`: cancel any animation; store; phase `idle` (or given); `animatesZoom = false`; write; visual + commit.
- `catch()` / `cancel()` (identical): none if no animation; else sample the live pose at the current animation time **before** cancelling, cancel, write the live pose inline in the same frame, store it, phase `tracking`, `animatesZoom = false`, visual + commit.
"Commit" = publish to the public state (render-prop state, `onZoomChange`, `data-zoom`, `canZoomIn/Out`); "visual" = transform/chrome sampling only.

**GES-407 — settle(spec) — baked release playback.** (pose-controller.ts:317-419)
```
if no element: return false
if an animation runs: catch()
from = pose
if from == spec.to (exact numbers) and spec.path is empty: pose = to; idle; write; visual; commit; onFinish; return false
if reducedMotion: pose = to; idle; write; visual; commit; onFinish; return true
keyframes = [from @0, path[i] @pathOffsets[i] ..., to @1], duration = max(0, durationMs),
            LINEAR interpolation between keyframes, each keyframe COMPONENT-WISE (zoom, x, y lerp independently)
phase = settling; animatesZoom = spec.zoomChanges ?? false; visual notify (NO commit)
on finish: idle; animatesZoom = false; transform = to exactly; pose = to; visual; commit; onFinish
```
Component-wise interpolation is what WAAPI does between `scale() translate()` lists of identical structure; it differs from the matrix lerp (GES-402) and MUST NOT be replaced by it.

**GES-408 — discrete(spec) — zoom-step playback.** (pose-controller.ts:426-534)
```
if no element: return false
if an animation runs: catch()
from = pose; path = spec.path non-empty ? spec.path : none
if matrix(from) == matrix(to) and no path: phase = idle; onFinish; return false      // no write, no notify
duration = reducedMotion ? 0 : (spec.duration ?? 300)
if reducedMotion or duration == 0: pose = to; idle; write; visual; commit; onFinish; return true
with path:    keyframes [from @0, path[i] @offsets[i] ..., to @1], LINEAR between keyframes, MATRIX interpolation
without path: 2 keyframes, easing cubic-bezier(0.42, 0, 0.58, 1) ('ease-in-out') over the whole duration, MATRIX interpolation
phase = discrete; animatesZoom = (from.zoom !== to.zoom); pose = to (target committed immediately)
commit, then visual
on finish: idle; animatesZoom = false; transform = to; pose = to; visual; commit; onFinish
```
**Quirk:** for the 2-keyframe fallback the live sampler (GES-403) assumes *linear* progress while the visual is eased; `getLiveAnimatedZoom`/velocity under-report. This fallback only happens for pure-offset moves (|Δzoom| < 1e-9), where zoom is constant anyway (GES-713).

**GES-409 — Animation clock.** Baked animations run on the frame clock; "animation time" for sampling/catching is the time of the current frame relative to the animation start (WAAPI `currentTime` semantics: sampled at frame start, not wall-clock now). Catching mid-animation MUST land on the sampled pose with no one-frame snap.

---

## 5. Zoom session (`zoom-session.ts`)

Session-private state: `rawOffsetX/Y` (unresisted drag accumulator), `isElasticDrag`, the rAF zoom-snap (`zoomSnapRaf`, `zoomSnapLastTs`, `zoomSnapVel`), `discreteWaiters` (single slot), per-axis pinch rebase (`pinchRebaseX/Y`), `lastFocal` (zoom-session.ts:88-110).

**GES-500 — setDragging(v).** `true`: clear pinch rebase; `controller.beginTracking()`; dragging UI on (host `data-dragging`, cursor `grabbing`); invalidate layout cache. `false`: dragging UI off; if settling or discrete → return; if tracking → `endTracking({commit: false})` (zoom-session.ts:167-183).

**GES-501 — catchSettle / cancelZoomAnimation / whenZoomAnimationSettled.** `catchSettle`: if settling and not discrete → `controller.catch()` (:159-165). `cancelZoomAnimation`: **clears pending waiters**, then if phase is settling/discrete → `controller.cancel()` and `isElasticDrag = false` (:139-148). `whenZoomAnimationSettled(cb)`: if not discrete → run `cb` now; else `waiters = [cb]` (single slot, last wins), flushed only by the discrete animation's `onFinish` (:133-157, :280-283).

**GES-502 — changeOffsets(dx, dy, overscroll?, overflowAxesOnly?).** Positive `dx` moves content toward −x (offset −= dx). (zoom-session.ts:185-240)
```
if settling: catch()   else if discrete: return
live = getPose(); geo = panGeometry(live.zoom); if !geo: return
if overscroll:
    allowX = !overflowAxesOnly || geo.x.overflows ; allowY likewise
    if !allowX && !allowY: return
    if !isElasticDrag: isElasticDrag = true; raw = live offsets
    if allowX: rawX −= dx ; if allowY: rawY −= dy
    f = overflowAxesOnly ? 0.16 : 0.09
    x = allowX ? rubberBandClamp(rawX, geo.x.min, geo.x.max, rubberBandPanDimension(viewport.width,  z, f)) : live.x
    y = allowY ? rubberBandClamp(rawY, geo.y.min, geo.y.max, rubberBandPanDimension(viewport.height, z, f)) : live.y
    setPose({z, x, y})
else:
    isElasticDrag = false
    if neither axis overflows: return
    nx = x.overflows ? live.x − dx : live.x ; ny likewise
    c = clampOffsets(nx, ny, z)
    setPose({z, x.overflows ? c.x : live.x, y.overflows ? c.y : live.y})
```
The raw accumulator persists for the whole drag (resistance is applied to the total overshoot, not per move); it is reset by any `changeZoom`/`applyPinchPan`/`startPanPhysics`/`reset` (they set `isElasticDrag = false`).

**GES-503 — changeZoom(target, rapid, dx?, dy?, overscroll?).** (zoom-session.ts:288-340)
```
stopZoomSnap(); isElasticDrag = false
next = round(overscroll ? elasticClamp(target, min, max) : clamp(target, min, max), 5)
cur = getPose()
if dx and dy given:
    lastFocal = (dx, dy)
    geo = panGeometry(next)
    to = geo ? projectFocalZoom(cur.z, cur.x, cur.y, next, dx, dy, geo.x, geo.y)
             : {next, clampOffsets(cur.x, cur.y, next)}
else: to = {next, clampOffsets(cur.x, cur.y, next)}
if rapid: if settling or discrete: controller.cancel(); setPose(to); return     // immediate, no animation
startDiscreteZoom(to)
```
`projectFocalZoom` (gesture-math.ts:353-379): zoom is always `next`; offsets `clamp(cur.o + f/next − f/cur.z, range)` per axis — scale never stalls at an edge; the focal point may slip.

**GES-504 — startDiscreteZoom(to).** (zoom-session.ts:250-286) If discrete or settling: `vZoom = getLiveZoomVelocity() ?? 0`, `controller.cancel()`. `from = getPose()`. `baked = reducedMotion ? none : bakeDiscreteZoomPath({from, to, vZoom, durationMs: 300})` (GES-713). `controller.discrete({to, path, pathOffsets, duration, onFinish: flush waiters})`.

**GES-505 — zoomIn / zoomOut / zoomTo / reset.** (zoom-session.ts:427-452)
- zoomIn: `z = getPose().zoom` (committed target if discrete); `t = z·zoomStep`; `changeZoom(z < 1 && t > 1 ? 1 : t, rapid = false)` — steps compound from the committed target (1 → 2 → 4 → 8 → max) and retarget mid-flight carrying velocity.
- zoomOut: `t = z/zoomStep`; `changeZoom(z > 1 && t < 1 ? 1 : t, false)`.
- zoomTo(target, {rapid, dx, dy}) (imperative): `changeZoom(target, rapid ?? false, dx, dy)`, never elastic (lightbox-zoom-runtime.tsx:348).
- reset(rapid = false): `stopZoomSnap`, `isElasticDrag = false`, `to = {minZoom, 0, 0}`; rapid → `replacePose(to)`; else `startDiscreteZoom(to)`.

**GES-506 — applyPinchPan(target, origin, centroid, overflowAxesOnly).** (zoom-session.ts:342-425)
```
stopZoomSnap(); isElasticDrag = false
if settling: catch()   else if discrete: return
lastFocal = centroid
next = round(elasticClamp(target, min, max), 5)
geo = panGeometry(next)
if !geo: setPose({next, clampOffsets(pinchPanOffset(o.x, o.cx, o.z, c.x, next), pinchPanOffset(o.y, o.cy, o.z, c.y, next), next)}); return
allowX = !overflowAxesOnly || geo.x.overflows ; allowY likewise
f = overflowAxesOnly ? 0.16 : 0.09 ; dimX = rubberBandPanDimension(viewport.width, next, f) ; dimY with height
per axis (resolvePinchAxis):
    if !allow:  displayed = range.min ; rebase = {offset: displayed, focal: centroid_axis, zoom: next} ; use displayed
    else:       base = rebase ?? {offset: origin offset, focal: origin centroid, zoom: origin zoom}
                use rubberBandClamp(pinchPanOffset(base.offset, base.focal, base.zoom, centroid_axis, next), range.min, range.max, dim)
setPose({next, x, y})
```
`pinchPanOffset(o, of, oz, cf, cz) = !(oz > 0) || !(cz > 0) ? o : o + cf/cz − of/oz` (gesture-math.ts:326-335). The rebase is cleared by `setDragging(true)` (GES-500). Effects: zoom overshoots the bounds with 20 % linear resistance; with touch a letterboxed axis is pinned to its home offset and, when it starts overflowing, continues from home instead of jumping (zoom-session.test.ts:300-332).

**GES-507 — startPanPhysics(vx, vy, spring = mouse{480, 44}, friction = 3.2) → started.** (zoom-session.ts:454-562)
```
layout = stageLayout(); if !layout: return false
geometryAt(z) = {x: panOffsetRange(contentW, z, vp.left, vp.right, cx, minZoom), y: ... top/bottom/cy}
restOffsetsAt(z, x, y) = clampOffsetToViewport(x, y, contentW, contentH, z, vp, stage, minZoom)
snappingLive = rAF zoom snap running
from0 = getPose(); g0 = geometryAt(from0.z)
outX/outY = offset outside g0 range ; zoomAtRest = minZoom <= from0.z <= maxZoom
speed = hypot(g0.x.overflows || outX ? vx : 0, g0.y.overflows || outY ? vy : 0)
if !snappingLive && zoomAtRest && !outX && !outY && speed < 12: return false
vz = snappingLive ? zoomSnapVel : absent ; if snappingLive: stopZoomSnap()
if settling or discrete: controller.cancel()
isElasticDrag = false
from = getPose(); z = from.zoom; bound = clamp(z, minZoom, maxZoom)
freshZoomReturn = vz absent && isPerceptibleZoomSnapback(z, minZoom, maxZoom)
if reducedMotion:
    ox, oy = from offsets; if lastFocal and geometryAt(bound): glue overflowing axes with focalOffset(o, focal, z, bound)
    rest = restOffsetsAt(bound, ox, oy); replacePose({bound, rest}); return true
baked = bakeSettlePath({zoom: z, minZoom, maxZoom, vz, offsetX, offsetY, vx, vy, panSpring: spring, panFriction: friction,
                        geometryAt, restOffsetsAt, focalX: lastFocal?.x, focalY: lastFocal?.y})       // GES-712
if !baked: return false
if freshZoomReturn: haptic 'snap' (GES-760)
return controller.settle({path, pathOffsets, to: {baked.zoom, baked.offsetX, baked.offsetY}, durationMs,
                          zoomChanges: vz present || |z − bound| > 1e-6})
```
**GES-508 — snapToBounds / snapOffsetsToBounds / momentumPan.** `snapToBounds()`: if the rAF snap is live and dragging → return; if no rAF snap and `minZoom <= zoom <= maxZoom` → return; else `startPanPhysics(0, 0)` (:566-574). `snapOffsetsToBounds() = startPanPhysics(0, 0)` (:564). `momentumPan(vx, vy, touch) = startPanPhysics(vx, vy, touch ? {210, 30} : {480, 44})` (:576-577).

**GES-509 — Keyboard pan (panStep).** `panBy(dx, dy)` from arrow keys (GES-902): if discrete → ignore; reduced motion → `changeOffsets(dx, dy)` (hard clamp, instant); else `impulse(d) = d == 0 ? 0 : −(d·5 + sign(d)·12)` and `startPanPhysics(impulse(dx), impulse(dy), mouse{480, 44}, friction 5)` (zoom-session.ts:592-605). With friction 5 the coast travels ≈ `d` (exactly 48.129 px for d = 50 at 2×, Appendix B.7).

**GES-510 — startZoomSnap (2 → 1 finger lift).** (zoom-session.ts:614-703)
```
from = getPose().zoom; target = clamp(from, min, max)
if |target − from| < 1e-6: return false
if !dragging: return startPanPhysics(0, 0)
stopZoomSnap(); cancelZoomAnimation()            // also drops discrete waiters
if isPerceptibleZoomSnapback(from, min, max): haptic 'snap'
if reducedMotion: setPose({target, clampOffsets(live offsets, target)}); return true
zoomSnapVel = (target − from)·√600
each frame (timestamp ts):
    dt = prevTs > 0 ? (ts − prevTs)/1000 : 1/60 ; if dt > 0.048: dt = 1/60
    live = getPose(); z = live.zoom; bound = clamp(z, min, max)
    step = stepPanPhysicsAxis({z, zoomSnapVel, bound, bound, canCoast: false}, dt, 3.2, 600, 49, 0.08, 0.001)
    zoomSnapVel = step.velocity; nz = step.position
    nx, ny = live offsets
    if !dragging:
        rest = clampOffsets(live offsets, bound)
        if rest != live: f = (z − bound) != 0 ? clamp((z − nz)/(z − bound), 0, 1) : 1 ; n* = live + (rest − live)·f
    setPose({nz, nx, ny})
    if step.settled: stop; if !dragging: snapOffsetsToBounds()
                     else if |nz − bound| > 1e-6: setPose({bound, nx, ny})
    else schedule next frame
```
While the remaining finger pans, the zoom springs back live (finger-driven offsets untouched). Lifting the last finger converts the live spring into a baked settle that carries `zoomSnapVel` (GES-507 `vz`).

**GES-511 — commitPose.** `commitPose()` publishes the current pose as committed state (controller.commitSnapshot) (zoom-session.ts:730-734).

**GES-512 — Clamping happens only at these points.** discrete targets (`clamp` then `round(·,5)`), rapid wheel/gesture zoom (elastic or hard per caller), pinch (elastic), release settle (bound), keyboard pan (bake rest), non-overscroll `changeOffsets`. Nothing re-clamps on resize or maxZoom change.

---

## 6. Zoom gesture recognition (`use-zoom-gestures.ts`)

Recogniser state (use-zoom-gestures.ts:149-195): `activePointers` (ordered list of the latest event per pointer id), `lastPointerDown` (ms, 0 = none), `hadPinch`, `rebasePanAfterPinch`, `lastWasTap`, `lastTapPos`, `tapCandidate`, `tapStartPos`, `pendingDoubleTap`, `doubleTapFocal`, `pinchState`, `velocityTracker` (samples `{x, y, t}`), `zooming` timer. Constants: `TAP_MOVE_THRESHOLD = 10` px, `DOUBLE_TAP_DISTANCE = 50` px, `VELOCITY_WINDOW = 100` ms, `MOMENTUM_THRESHOLD = 50` screen px/s, stale pointer age 500 ms, `data-zooming` release delay 350 ms, `WHEEL_PINCH_END_MS = 120` (:25, :160-161, :193-195, :276, :369).
"Locked" below = the carousel's `navigationLocked` (lightbox-zoom-runtime.tsx:339). "Pulling" = Content has `data-pulling`.

**GES-600 — setZooming(active).** `true`: cancel any pending clear, set `data-zooming` on Content (dialog). `false`: (re)start a 350 ms timer that removes it (use-zoom-gestures.ts:260-280). `data-zooming` blocks pull-to-dismiss (GES-801) through the 300 ms discrete animation.

**GES-601 — abortZoomInteraction().** (use-zoom-gestures.ts:283-317)
```
outOfBounds = zoom < minZoom || zoom > maxZoom
needsSnap = pinchState || hadPinch || outOfBounds
hadZoomGesture = needsSnap || activePointers non-empty
clear activePointers, pinchState, hadPinch, rebasePanAfterPinch, tapCandidate, tapStartPos,
      pendingDoubleTap, doubleTapFocal, lastWasTap, lastTapPos, lastPointerDown = 0, velocityTracker
if hadZoomGesture: setDragging(false); setZooming(false)      // BEFORE the snap
if needsSnap: snapToBounds()
```

### 6.1 Pointer down

**GES-610 — pointerdown, in order.** (use-zoom-gestures.ts:319-473)
1. Locked → `abortZoomInteraction()`, return.
2. Mouse with `button != 0`, or target not inside the transform wrapper → return (no abort).
3. Pulling → abort, return.
4. Touch, `isPrimary`, and pointers already tracked → clear pointers, `pinchState`, `hadPinch`, `rebasePanAfterPinch` (ghost pointers whose up was swallowed).
5. Pointers tracked and `event.t − max(tracked t) > 500` → same clear (stale).
6. Pointers tracked, `zoom <= 1` and `!tapCandidate` → return (a second finger mid-swipe never arms zoom).
7. If `zoom > 1`: stop propagation; `catchSettle()`; `setDragging(true)`; `setZooming(true)`.
8. `tapDist = lastTapPos ? hypot(x − lastTapPos.x, y − lastTapPos.y) : 0`; `pendingDoubleTap = pointers empty && lastWasTap && (t − lastPointerDown) < doubleClickDelay && tapDist < 50`; `doubleTapFocal = pendingDoubleTap ? focal coords of this event : none`.
9. `lastPointerDown = t`. If no pointers: `tapCandidate = true`, `tapStartPos = (x, y)`; else `tapCandidate = false`, `tapStartPos = none`.
10. Store the pointer (replace by id, append).
11. If exactly 2 pointers now: if locked → abort, return. `lastPointerDown = 0`; clear tap candidate/start/pending/focal. If a discrete animation runs → `whenZoomAnimationSettled(arm)` where `arm` re-checks `pointers == 2 && !pinchState && !locked` then `stopZoomSnap`, `setDragging(true)`, `setZooming(true)`, capture origin, `hadPinch = true`, `rebase = false`, clear tracker; return. Else `cancelZoomAnimation()`, `stopZoomSnap()`, `setDragging(true)`, `setZooming(true)`, capture origin, `hadPinch = true`, `rebase = false`, clear tracker.

**GES-611 — Pinch origin.** `initialDistance = max(distance(p0, p1), 1)` (client coords), `initialZoom = getZoom()`, origin centroid = mean of the two focal coords, origin offsets = current offsets, the two pointer ids and client positions, `zoomEngaged = false` (use-zoom-gestures.ts:217-240).

### 6.2 Pointer move

**GES-612 — pointermove, in order.** (use-zoom-gestures.ts:486-640)
1. Locked → abort, return. Pulling → abort, return.
2. `existing` = tracked entry for this id (previous position).
3. Tap invalidation: if `tapCandidate` and `hypot(x − tapStart.x, y − tapStart.y) > 10` → `tapCandidate = false`; and if `zoom <= 1 && pointers <= 1 && !hadPinch && !pinchState` → **drop all pointers**, return (a 1× swipe is not a zoom gesture; its later pointerup is ignored).
4. Pinch (exactly 2 pointers and `pinchState`): stop propagation; store pointer; `d = distance(p0, p1)`; centroid = mean focal coords; `a, b` = current pointers matched by origin ids (fallback by order); `alignment = pinchFingerAlignment(origin a → a, origin b → b, minTravel 10)`; `panTravel = pinchMotionComponents(...).pan`; `r = resolvePinchZoom({initialZoom, initialDistance, currentDistance: d, engaged, alignment, panTravel})` (GES-700); on the first engaged frame set `engaged = true` and **overwrite `initialDistance = r.baselineDistance`**; `applyPinchPan(r.zoom, origin pose + origin centroid, centroid, overflowAxesOnly = pointerType == touch)` (applied every frame, engaged or not); push `{mean client x, mean client y, t}` to the tracker and drop samples older than 100 ms; return.
5. Single-pointer pan (requires `zoom > 1` and `existing`): stop propagation. If exactly 1 pointer: if discrete animating → store pointer, return (no motion; deltas are absorbed); if `rebasePanAfterPinch` → clear it, `hadPinch = false`, clear tracker, store pointer, return (first move after 2→1 lift applies no delta); else `changeOffsets((existing.x − x)/zoom, (existing.y − y)/zoom, overscroll = true, overflowAxesOnly = touch)` and push `{x, y, t}`, trim to 100 ms. Then store the pointer.
At `zoom <= 1` a single pointer's stored position is NOT updated by moves (only tap invalidation runs).

Consequence: content follows the finger 1:1 in screen space; past the pan range it stretches with the rubber band (touch leash 0.16 × viewport / zoom, mouse/pen 0.09 × viewport / zoom); with touch, an axis whose content fits (letterboxed) does not move at all; with mouse both axes move (letterboxed axes rubber-band around home).

### 6.3 Pointer up / cancel

**GES-620 — pointerup and pointercancel (identical).** (use-zoom-gestures.ts:642-763)
```
if pointer not tracked: return                                        // dedupe element + document delivery
leavingPinch = tracked >= 2 ; if leavingPinch: pinchState = none (tracker kept)
remove pointer
if leavingPinch and 1 pointer remains: startZoomSnap(); rebasePanAfterPinch = true
if 0 pointers remain:
    rebasePanAfterPinch = false
    pullActive = Content has data-pulling or data-pull-dismissing
    wasTap = tapCandidate && !pullActive ; wasPinch = hadPinch
    if pendingDoubleTap && wasTap && !wasPinch:  → GES-621, return
    pendingDoubleTap = false; doubleTapFocal = none
    lastWasTap = wasTap ; lastTapPos = wasTap ? (up x, up y) : none ; tapCandidate = false ; tapStartPos = none
    hadPinch = false
    z = getZoom(); oob = z < minZoom || z > maxZoom ; coasting = false
    if z > 1 || oob:
        last = newest tracker sample ; fresh = last exists && (t_up − last.t) <= 100
        v = fresh ? computeMomentumVelocity(tracker, z, 50) : none            // GES-705
        coasting = momentumPan(v?.vx ?? 0, v?.vy ?? 0, touch = pointerType == touch)
    if !coasting && (wasPinch || oob): snapToBounds(); coasting = isSettling()
    setDragging(false)
    if !coasting && !isSettling(): commitPose()
    clear tracker; setZooming(false)
```
A 2→0 lift (both fingers within one frame) can coast with the centroid velocity; after 2→1 the tracker is cleared on the first single-finger move, so pinch spread never seeds a one-finger flick.

**GES-621 — Double-tap / double-click.** Committed on the **second pointerup**, never on pointerdown, never via click/dblclick. Preconditions: GES-610 step 8 armed it on the second down (zero other pointers, previous interaction was a tap, < `doubleClickDelay` (300 ms) between the two **downs**, < 50 px between the first tap's **up** position and the second down), the second contact moved ≤ 10 px, no pinch, no pull active. Commit (use-zoom-gestures.ts:684-712):
```
pendingDoubleTap = false; focal = doubleTapFocal; doubleTapFocal = none
lastWasTap = false; lastTapPos = none; lastPointerDown = 0; tapCandidate = false; tapStartPos = none
setDragging(false)
target = doubleTapTargetZoom(getZoom(), minZoom, maxZoom, zoomStep)     // zoom > minZoom ? minZoom : min(zoomStep, maxZoom)
whenZoomAnimationSettled(() => { setZooming(true); changeZoom(target, rapid = false, focal?); setZooming(false) })
return      // no momentum, no commitPose, tracker not cleared
```
The toggle is single-level (1× ↔ `min(zoomStep, maxZoom)`; any zoom > min → min). With a focal point the tapped point stays fixed (projectFocalZoom; zooming out to 1× lands centred because the range is `{0, 0}` or the home offset). The target is computed at tap time; if a discrete animation is running the zoom is queued (single slot) until it finishes. A third tap starts a new pair.

### 6.4 Wheel and trackpad

**GES-630 — Physical Control tracking.** While attached, window-level capture keydown/keyup of `Control` set/clear `physicalCtrl`; window blur clears it; detaching clears it (use-zoom-gestures.ts:898-918).

**GES-631 — Wheel handler.** (use-zoom-gestures.ts:806-894) In order:
1. Locked → return (event continues to the carousel).
2. Discrete animation running → drop the wheel-pinch session; `preventDefault` iff `!hasGestureEvents || zoom > 1 || scrollToZoom`; stop propagation; return (wheel is swallowed during button/double-tap zoom animations).
3. `shouldZoom = (ctrlKey && !gestureActive) || scrollToZoom`.
4. If `shouldZoom && |deltaY| > |deltaX|`: preventDefault, stop propagation, `focal` = focal coords of the event;
   - **Trackpad pinch** (`ctrlKey && !physicalCtrl`, gesture-math.ts:295-297): if no session: `catchSettle()`, `session.u = invertElasticClamp(getZoom(), min, max)`. `session.u = scaleZoom(session.u, −deltaY, wheelSensitivity)`; `changeZoom(session.u, rapid = true, focal, overscroll = true)`; restart a 120 ms timer → drop session, and if not discrete animating `snapToBounds()`.
   - **Physical Ctrl + wheel** (or `scrollToZoom` without ctrl): drop session; `changeZoom(scaleZoom(getZoom(), −deltaY, wheelSensitivity), rapid = true, focal)` — hard clamp, no elastic, no snap-back.
   - return.
5. If `zoom > 1`: preventDefault, stop propagation; if `!scrollToZoom` → `changeOffsets(deltaX/zoom, deltaY/zoom)` (hard clamp, no rubber band, no inertia beyond the device's own momentum events). With `scrollToZoom` the event is swallowed.
6. Otherwise the event is not touched (carousel scrolls / pull may act).
`deltaY` is used raw; no `deltaMode` normalisation. `scaleZoom(v, δ, f) = v · min(1 + |δ/f|, 2) ^ sign(δ)` (gesture-math.ts:286-288): at most ×2 / ÷2 per event.

**GES-632 — Wheel listener passivity.** Where Safari gesture events exist the wheel listener is passive unless `zoom > 1 || scrollToZoom` (so 1× trackpad swipes keep native momentum), elsewhere non-passive (use-zoom-gestures.ts:973-997). Observable only as "did preventDefault take effect"; the port MUST treat every wheel the handler consumes as consumed, except: in the WebKit profile at `zoom <= 1` without `scrollToZoom`, a ctrl+wheel that zoomed does NOT prevent the native scroll of that same event (passive listener) — irrelevant in practice because ctrl+wheel deltas are vertical.

**GES-633 — Trackpad pinch (Safari GestureEvent path).** Active when the platform delivers trackpad magnify gestures and there is no touch screen (`'GestureEvent' in window && maxTouchPoints == 0`, use-zoom-gestures.ts:1007-1010) — i.e. the WebKit profile on macOS. Attached to Stage/Content/host (same as wheel). (use-zoom-gestures.ts:1024-1078)
- begin: always prevent default; if locked → return (gesture stays inactive); `gestureActive = true`; if discrete animating → `deferred = true`, `initialZoom = getZoom()`; else `catchSettle()`, `initialZoom = invertElasticClamp(getZoom(), min, max)`.
- change: prevent default; if inactive or locked → `gestureActive = false`, return; if `scale` missing → return; if deferred: ignore while discrete animating, else `deferred = false`, `initialZoom = invertElasticClamp(getZoom(), min, max)/max(scale, 1e-6)`; `changeZoom(initialZoom·scale, rapid = true, focal of event, overscroll = true)`.
- end: prevent default; if inactive → return; `gestureActive = false`; if deferred → clear, return; else `snapToBounds()`.
While `gestureActive`, ctrl+wheel does not zoom (GES-631 step 3).
Native macOS mapping: NSEvent magnify phases map to begin/change/end; `scale` MUST equal Safari's cumulative `GestureEvent.scale` for the same physical gesture (best-known: `1 + Σ magnification` since begin; validate with GES-V7). The Chromium profile instead synthesises ctrl+wheel events with `deltaY = −100·ln(scale_i / scale_(i−1))` per update (best-known) and uses GES-631's trackpad branch with the 120 ms end timer.

**GES-634 — Smart magnify.** ramka has no handler for the macOS two-finger double-tap "smart magnify"; it MUST do nothing.

### 6.5 Gating summary

**GES-640 — Gates.** Zoom gestures are refused/aborted when: the slide is not active (not attached); the carousel is locked (pointerdown/move abort, second finger abort, wheel ignored, gesture begin ignored, gesture change deactivates); Content has `data-pulling` (pointerdown/move abort). Zoom buttons and `+ = - _ 0` keys are dropped while locked (GES-124).

**GES-641 — Pan → swipe handoff.** There is none while zoomed: at zoom > 1 the zoom recogniser consumes all motion; dragging past an edge only stretches (rubber band) and springs back. Paging becomes possible only with the next gesture after zoom returned to ≤ 1 (carousel touch lock requires zoom ≤ 1 + 1e-6, pull requires zoom ≤ 1 and no `data-zooming`, touch-action requires zoom ≤ minZoom).

---

## 7. Gesture math and physics (`gesture-math.ts`)

### 7.1 Two-finger intent

**GES-700 — resolvePinchZoom.** (gesture-math.ts:396-539)
```
pinchFingerAlignment(a0, a1, b0, b1, minTravel = 10):
    da = a1 − a0; db = b1 − b0; la = hypot(da); lb = hypot(db)
    la < 10 || lb < 10 → none ; else (da·db)/(la·lb)                  // cosine, not clamped
pinchMotionComponents(a0, a1, b0, b1):
    u = (b0 − a0)/(hypot(b0 − a0) || 1)
    spread = |db·u − da·u| ; pan = hypot((da + db)/2)
isTwoFingerPanIntent(spreadDelta, panTravel, alignment) =
    (alignment present && alignment >= 0.6) || (panTravel >= 14 && panTravel > spreadDelta·1.35)
pinchEngageSpread(d0, panIntent) = panIntent ? max(28, d0·0.14) : 10
resolvePinchZoom({z0, d0, d, engaged, alignment, panTravel}):
    if !(d0 > 0): {zoom: z0, engaged, baseline: max(d0, 1)}
    spreadDelta = |d − d0| ; panIntent = isTwoFingerPanIntent(spreadDelta, panTravel, alignment)
    gate = pinchEngageSpread(d0, panIntent)
    if !engaged:
        if spreadDelta <= gate: {zoom: z0, engaged: false, baseline: d0}
        baseline = panIntent ? d0 + sign((d − d0) || 1)·gate : d0
        {zoom: (z0/baseline)·d, engaged: true, baseline}
    else {zoom: (z0/d0)·d, engaged: true, baseline: d0}
```
Behaviour: scale is frozen at `initialZoom` until the span changes by more than the gate; a decisive pinch (no pan intent) engages at > 10 px and keeps the contact baseline (fast spreads are not discarded); a two-finger pan engages only past `max(28, 0.14·span)` and then starts from exactly 1× relative (baseline shifted by the gate, no pop). The recogniser overwrites its stored `initialDistance` with the returned baseline on the engaging frame (GES-612).

**GES-701 — Other zoom helpers.** `pinchZoom(z0, d0, d) = (z0/d0)·d` (:382); `focalOffset(o, f, from, to) = pinchPanOffset(o, f, from, f, to)` (:341-343); `doubleTapTargetZoom(z, min, max, step) = z > min ? min : min(step, max)` (:545-547); `computeMaxZoom` (:304-315, GES-301); `isTrackpadPinchWheel(ctrl, physical) = ctrl && !physical` (:295-297); `maxPanOffset(c, cont, z) = max((c·z − cont)/2/z, 0)` and `clampOffset` (symmetric clamp, :168-235) and `elasticClampSymmetric` (:157-162) are exported but unused by the runtime; port them for API/test parity only.

### 7.2 Velocity

**GES-705 — computeMomentumVelocity(samples, zoom, threshold).** (gesture-math.ts:1027-1043) `< 2` samples or `zoom <= 0` → none; `dt = last.t − first.t` (ms); `dt <= 0` → none; `v = (last − first)/dt·1000` screen px/s; `hypot(v) <= threshold` → none; else `v/zoom` (offset px/s). Two-point difference over the ≤ 100 ms window only. (`computeMomentumTarget`, :1049-1066, is deprecated and unused.)

### 7.3 Integrator

**GES-710 — stepPanPhysicsAxis(axis, dt, friction = 3.2, k = 480, c = 44, stopSpeed = 12, stopDistance = 0.08).** Semi-implicit Euler, branch order is normative (gesture-math.ts:1086-1143):
```
if dt <= 0: {x, v, settled: true}
if x < min or x > max:
    target = x < min ? min : max
    a = (target − x)·k − v·c ; v += a·dt ; x += v·dt
    if min <= x <= max:
        if !canCoast or |v| < stopSpeed: {clamp(x, min, max), 0, settled}
        else {clamp(x, min, max), v, not settled}             // hand off to coast
    if |v| < stopSpeed and |x − target| < stopDistance: {x, 0, settled}     // keep stepped pose, no teleport
    {x, v, not settled}
if !canCoast: {x, 0, settled}
v *= exp(−friction·dt) ; x += v·dt
if x < min or x > max: {x, v, not settled}                 // overshoot; next step springs
if |v| < stopSpeed: {x, 0, settled}
{x, v, not settled}
```
**GES-711 — stepPanPhysics2D.** Independent axes with `canCoastX = geo.x.overflows`, `canCoastY = geo.y.overflows`, the given spring and friction, and always the default stop thresholds 12 / 0.08; `settled = settledX && settledY` (gesture-math.ts:1156-1199). Constants: mouse spring `{480, 44}`, touch spring `{210, 30}`, zoom spring `{600, 49}` with stop 0.08 zoom/s and 0.001 zoom, friction 3.2 (keyboard 5), `zoomSnapSeedVelocity(from, target) = (target − from)·√600` (pure exponential return, no overshoot) (gesture-math.ts:566-637).

### 7.4 Release-settle bake

**GES-712 — bakeSettlePath.** Fixed step `dt = 1/60` s, at most 720 frames, at most 64 exported keyframes (gesture-math.ts:655-668, :736-874):
```
z = input.zoom ; bound = clamp(z, minZoom, maxZoom) ; zoomActive = |z − bound| > 1e-6
vz = input.vz ?? (zoomActive ? (bound − z)·√600 : 0) ; if !zoomActive: vz = 0
x, y, vx, vy = input
geo = geometryAt(z) ; if !geo: return none
outX = x outside geo.x ; outY likewise
if !geo.x.overflows && !outX: vx = 0 ; same for y              // letterboxed axes never coast
panActive = outX || outY || hypot(vx, vy) >= 12
if !zoomActive && !panActive: return none
gBound = geometryAt(bound)
glueX = focalX present && gBound.x.overflows == true ; glueY likewise
path = [] ; frames = 0
while (zoomActive || panActive) && frames < 720:
    frames += 1 ; zPrev = z
    if zoomActive:
        s = stepPanPhysicsAxis({z, vz, bound, bound, canCoast: false}, 1/60, 3.2, 600, 49, 0.08, 0.001)
        vz = s.v ; z = s.x ; if s.settled: zoomActive = false ; vz = 0
    if zPrev !== z and (glueX or glueY): glued axes: o = focalOffset(o, focal, zPrev, z)
    if panActive:
        g = geometryAt(z) ; if !g: break
        n = stepPanPhysics2D({x, y, vx, vy}, g.x, g.y, g.x.overflows, g.y.overflows, 1/60, panSpring, panFriction)
        x, y, vx, vy = n ; if n.settled: panActive = false
    else if zPrev !== z:
        rest = restOffsetsAt(bound, x, y)
        if rest.x !== x || rest.y !== y:
            f = (zPrev − bound) != 0 ? clamp((zPrev − z)/(zPrev − bound), 0, 1) : 1
            x += (rest.x − x)·f ; y += (rest.y − y)·f
    path.push({z, x, y})
if z !== bound and (glueX or glueY): glued axes: o = focalOffset(o, focal, z, bound)
rest = restOffsetsAt(bound, x, y)
total = path.length + 1 ; durationMs = total·(1/60)·1000
if path.length > 64:
    stride = ceil(path.length/64)
    keep i = stride−1, 2·stride−1, … while i < path.length − 1, each with offset (i+1)/total ; then always keep the last frame with offset path.length/total
else offsets[i] = (i+1)/total
return {path (kept), offsets, durationMs, zoom: bound, offsetX: rest.x, offsetY: rest.y}
```
Playback: GES-407 with keyframes `[release pose @0, kept path @offsets, rest @1]`, linear between keyframes, component-wise. The rest pose is reached one 1/60 s interval after the last simulated frame. Truncation at 720 frames (12 s) still ends on the exact rest pose.

### 7.5 Discrete zoom bake

**GES-713 — bakeDiscreteZoomPath({from, to, vZoom = 0, durationMs = 300}).** (gesture-math.ts:897-1007)
```
if !(from.zoom > 0) || !(to.zoom > 0) || !(durationMs > 0): none
Δz = to.zoom − from.zoom ; if |Δz| < 1e-9: none            // caller uses the 2-keyframe ease-in-out tween
m0 = clamp(vZoom·(durationMs/1000)/Δz, −4, 4)
n = 32
if |m0| < 0.02:            // from rest: parametric cubic-bezier(0.42, 0, 0.58, 1)
    for i in 1..31: t = i/32 ; b1 = 3(1−t)²t ; b2 = 3(1−t)t² ; t3 = t³
        offset = 0.42·b1 + 0.58·b2 + t3 ; progress = 0·b1 + 1·b2 + t3
        pose = lerpPoseMatrix(from, to, progress)
else:                      // carried velocity: cubic Hermite, s(0)=0, s'(0)=m0, s(1)=1, s'(1)=0
    for i in 1..31: t = i/32 ; s = m0(t³ − 2t² + t) + (3t² − 2t³) ; offset = t ; pose = lerpPoseMatrix(from, to, s)
return {path (31 poses), offsets (31), durationMs}
```
Playback: GES-408 with matrix interpolation and linear easing between keyframes. A cold step is a 300 ms `cubic-bezier(0.42, 0, 0.58, 1)` zoom with a focal-stable (matrix) offset path; a step started during another discrete or settle animation carries the live zoom velocity (GES-405) and overshoots the target by at most `1/27 ≈ 3.7 %` of Δz (`m0 = 4`, maximum `s = 28/27` at `t = 2/3`); a carried velocity opposite to Δz (`m0 < 0`) first continues backwards, down to `s ≈ −0.41` at `m0 = −4` (`t ≈ 0.22`).

---

## 8. Zoom outputs, attributes and lifecycle

**GES-750 — Host state.** Public Zoom state `{zoom, maxZoom, offsetX, offsetY, canZoomIn, canZoomOut, dragging}` from the last **commit** (lightbox-zoom.tsx:280-294). `canZoomIn = zoom < maxZoom`, `canZoomOut = zoom > minZoom` (committed zoom: they flip at the *start* of a discrete animation). Before the engine is ready: `zoom = minZoom`, offsets 0, `maxZoom = prop ?? 4` (port: the engine is always ready). Imperative getters `zoom/offsetX/offsetY` read `getPose()` live (lightbox-zoom.tsx:296-315). `onZoomChange(zoom)` is invoked after every committed zoom value change, including the initial mount value (lightbox-zoom-runtime.tsx:291-293).
Commits happen on: every `setPose` that changes zoom (pinch/wheel frames, rAF snap frames), `beginTracking`, catch/cancel, `replacePose`, discrete start and finish, settle finish, `commitPose`. Pan-only frames do not commit (render-prop offsets lag during pans; imperative getters do not).

**GES-751 — Host attributes and style.** `data-zoom` present iff committed `zoom > 1` (literal 1, not minZoom); `data-dragging` while dragging; cursor `grabbing` while dragging, else `grab` when `zoom > 1`, else default; `touch-action` per GES-201; text selection disabled (lightbox-zoom.tsx:83-92, :390-398). The wrapper is GPU-promoted when active, zoomed or animating (:375) — visual only.

**GES-752 — Dialog zoom chrome (active slide only).** (zoom-chrome.ts:24-138) `progress(s) = clamp((s − min)/max(0.01, min(max, min + 1) − min), 0, 1)` (1 at `min + 1` with defaults). On each visual notification: if phase is settling/discrete and `animatesZoom`, sample the live animated zoom every frame; else use `getPose().zoom`. `publish(s, animating)`:
```
p = progress(s) ; pc = progress(committed zoom)
if p > 0 || pc > 0: hold = true ; zoomed = true ; value = p
else if animating && hold: zoomed = true ; value = 0
else: hold = false ; zoomed = false ; value = none
set/remove data-zoomed on Content when changed ; set/remove --lightbox-zoom-progress when changed
```
The binding is re-created on every committed zoom change and on min/max/active changes (lightbox-zoom-runtime.tsx:298-308), which resets `hold` — required for parity. Observable: `data-zoomed` appears as soon as zoom > min, persists through a zoom-out animation until it finishes, never appears for sub-min elastic states; the progress variable tracks pinch frames and animation frames.

**GES-753 — Active-zoom bridge.** Only the active slide publishes `{canZoomIn, canZoomOut, zoomIn, zoomOut, reset, panBy, keyboardPanDistance, getZoom}` to the lightbox (for buttons, keys, pull and carousel gates); it unpublishes only if it is still the published one (lightbox-zoom-runtime.tsx:403-423). `getZoom` = `getPose().zoom` (live during settle, target during discrete; GES-404). With no active zoom, consumers use `1` (lightbox-content.tsx:240).

**GES-754 — ZoomIn/ZoomOut buttons.** Nested Zoom context wins, else the active bridge; none → disabled. Disabled = `!canZoomIn` / `!canZoomOut`. Click dropped while locked (lightbox-zoom-in.tsx:33-44).

**GES-755 — Reset on slide change.** See GES-130(c). There is no reset on close (zoom persists if the Zoom stays mounted while closed/reopened); the Firefox close-capture reset is a browser workaround (SKIP).

**GES-760 — Haptics.** `triggerHaptic('snap')` = `navigator.vibrate(10)` when available (haptics.ts:17-39), fired only for a fresh perceptible zoom snap-back (GES-507 `freshZoomReturn`; GES-510 at rAF-snap start). Never fired by pull or carousel. On macOS/iOS browsers `vibrate` does not exist, so parity on those platforms = **no haptic**. Native macOS: MUST NOT emit trackpad haptics; the web target MAY call `navigator.vibrate(10)`.

---

## 9. Pull-to-dismiss (`use-pull-to-dismiss.ts`, `pull-math.ts`)

Enabled by `pullToClose` (default true; homepage: true). Targets: Content (dialog) receives the listeners and attributes; the **drag target** is the Stage's morph element if present, else the active Item element (use-pull-to-dismiss.ts:190-192). Constants (use-pull-to-dismiss.ts:24-41, :597-610; pull-math.ts:12-21): direction lock 6 px, dismiss distance 100 px, dismiss velocity 400 px/s, snap duration 270 ms, damping ζ = 1, settle 7.5, fallback easing `cubic-bezier(0.33, 1, 0.68, 1)`, max normalised velocity 2.5, min scale 0.85, 5 velocity samples, vertical damping travel 1.2 × 100, horizontal 0.5 × 100; wheel: idle end 90 ms, stream gap 50 ms, min 3 events, cross-axis ratio 2, floor 4 px.

### 9.1 Touch pull

**GES-800 — State.** `pointerId` (none = idle), `startX/Y`, `direction ∈ {none, vertical, horizontal}`, `isPulling`, `velocityHistory` (≤ 5 samples `{y, t}`), `dragTarget`, `animation` (snap-back), `lastAppliedY` (last displayed, damped y).

**GES-801 — pointerdown guards, in order.** (use-pull-to-dismiss.ts:447-488) pointer type is touch; no pull pointer active; carousel not locked; target inside Stage (when a Stage exists); target not inside an interactive element (`a[href], button, input, select, textarea, label, summary, [contenteditable]:not([contenteditable="false"]), [role=button|link|menuitem|option|switch|tab|checkbox|radio|slider], [data-ramka-no-pull]`, :49-68 — the port MUST give its interactive widgets an equivalent "no-pull" flag); a drag target exists; `getZoom() <= 1`; Content lacks `data-zooming`. Then: if a snap-back animation is running → cancel it and clear the transform + attributes + vars (GES-809); store pointer id, start = event position, `direction = none`, `history = [{y, t}]`.

**GES-802 — pointermove.** (use-pull-to-dismiss.ts:490-543) Only the tracked pointer. If `getZoom() > 1` or `data-zooming`: if pulling → `isPulling = false`, `snapBack(0)`; cleanup; return. `dx = x − startX`, `dy = y − startY`.

**GES-803 — Direction lock.** While `direction == none`: `axis = hypot(dx, dy) < 6 ? none : |dy| >= |dx| ? vertical : horizontal` (pull-math.ts:84-87). `none` → return. `horizontal` → cleanup, return (the touch belongs to the carousel). `vertical` → **re-anchor** `startX/Y = current position`, `dx = dy = 0` (the ≈ 6 px of activation travel is discarded; the item does not jump).

**GES-804 — Pulling frames.** On the first vertical frame: `isPulling = true`, set `data-pulling` on Content and Backdrop, capture the pointer to Content. Each frame: push `{y, t}`, keep the last 5; `applyTransform(dx, dy)` (GES-807). The lock frame itself renders `translate(0, 0) scale(1)`. No top-edge or scroll-position condition exists; up and down both pull; RTL has no effect.

**GES-805 — Release.** pointerup (:545-570): `deltaY = y − startY` (from the re-anchor), `v = computePullVelocity(history)` (the up position is NOT a sample); cleanup (keeps `dragTarget`); if not pulling → nothing (tap). Dismiss iff `|deltaY| >= 100 || (|v| >= 400 && sign(deltaY) == sign(v) && deltaY != 0 && v != 0)` (pull-math.ts:93-101) → GES-808; else `snapBack(v)`. pointercancel (:572-579): cleanup; if it was pulling → `snapBack(0)`.
`computePullVelocity(s) = s.length < 2 || dt == 0 ? 0 : (last.y − first.y)/(last.t − first.t)·1000` (pull-math.ts:71-78); the window starts with the pointerdown sample until 5 moves have been recorded, so short gestures include pre-lock travel.

**GES-806 — Native scroll suppression.** A touchmove with exactly one touch while the pull pointer is tracked and `direction == vertical` is cancelled (use-pull-to-dismiss.ts:584-590). Port: after the vertical lock the carousel and any scroller MUST NOT receive that touch.

**GES-807 — Transform math.** (pull-math.ts:45-68) with `D = 100`, `minScale = 0.85`:
```
aY = |dy| ; maxY = D·1.2 = 120
dampedAbsY = maxY·(1 − exp(−aY/maxY)) ; y = sign(dy)·dampedAbsY
f = aY > 0 ? dampedAbsY/aY : 1
maxX = D·0.5 = 50 ; x = sign(dx)·maxX·(1 − exp(−(|dx|·f)/maxX))
progress = min(aY/D, 1)                         // RAW distance
scale = 1 − progress·(1 − minScale)
```
Applied to the drag target only as `translate(x px, y px) scale(scale)` about its own centre (translate first, then scale) (use-pull-to-dismiss.ts:256-273); `lastAppliedY = y`; `--lightbox-pull-progress = progress` on Content and Backdrop every frame. ramka publishes only `progress`; the backdrop/sibling fades are consumer CSS (homepage: backdrop `opacity = 1 − 0.6·progress`, snug inactive items `opacity = 1 − 0.85·progress` and `filter: opacity(1 − dim) blur(dim·6px)` with `dim = max(pull progress, zoom progress)` on ≥768 px, chrome hidden (200 ms fade) while `data-pulling`/`data-pull-dismissing`; docs/app/lightbox-demo/pull-progress.css).

**GES-808 — Dismiss handoff.** In order: set `data-pull-dismissing` on Content; remove `data-pulling` from Content and Backdrop; remember the drag target as "dismissed"; clear `dragTarget`; request close (`setOpen(false, {focusVisible: false})`, lightbox-content.tsx:244). The item keeps its pulled transform and the progress variable keeps its last value; the close morph starts from that pose (see the morph spec). There is no separate release animation. All leftovers are cleared only on the next **open** edge (and on mount) (GES-810).

**GES-809 — Snap-back.** `snapBack(v)` (use-pull-to-dismiss.ts:294-394):
```
releaseY = lastAppliedY
duration = reducedMotion (queried now) ? 0 : 270
vn = (duration > 0 && |releaseY| > 1) ? clamp(v·(duration/1000)/releaseY, −2.5, 2.5) : 0
easing = springEasingLinear(vn, damping 1, settle 7.5)          // fallback cubic-bezier(0.33, 1, 0.68, 1) where linear() is unsupported
on Content and Backdrop: --lightbox-pull-snap-duration = "<duration>ms", --lightbox-pull-snap-easing = easing,
    remove data-pulling, add data-pull-snapping, --lightbox-pull-progress = "0"
if no drag target: remove data-pull-snapping; return
animate the drag target from its current transform to translate(0,0) scale(1) over duration with that easing
    (interpolation component-wise: x(t) = x0·(1 − e(t)), y(t) = y0·(1 − e(t)), s(t) = s0 + (1 − s0)·e(t);
     e(t) may be < 0: the item continues outward first)
on finish: clear dragTarget; remove progress/duration/easing vars and data-pull-snapping (Content + Backdrop)
cancel (by a new gesture): no cleanup here
```
**GES-809a — Spring easing.** (pull-math.ts:141-187) `ζ = clamp(damping, 0.05, 4)`, `ω = settle/ζ`; for ζ = 1: `s(p) = e^(−ω p)·(1 + (vn + ω)·p)` (ζ < 1 and ζ > 1 branches per source, unused by pull); 40 stops at `p = i/39` for `i = 0..38`: `min(round(1 − s(p), 4), 1)`; stop 39 is exactly `1`; the curve is piecewise-linear between stops (CSS `linear()`), i.e. `e(t)` for `t ∈ [i/39, (i+1)/39]` is the linear interpolation of the stops. The last segment jumps from ≈0.994 to 1. Exact stops in Appendix B.10.

**GES-810 — Reset on open.** On the open edge and on mount (layout phase, before paint): clear the wheel-dismissed and wheel-tail flags, release the carousel scroll lock, clear the dismissed element's transform, and remove `data-pulling`, `data-pull-snapping`, `data-pull-dismissing` and the three variables from Content and Backdrop (use-pull-to-dismiss.ts:403-445). Unmount: cancel the animation, clear transform and state (:828-842).

### 9.2 Wheel / trackpad pull

**GES-850 — Wheel pull.** Passive listener on Content — it never prevents default (use-pull-to-dismiss.ts:692-826). Per wheel event, in order:
1. `gap = t − lastWheelTime`; `lastWheelTime = t`.
2. If wheel-dismissed → schedule carousel unlock (90 ms), return.
3. `deltaMode != 0` → return.
4. `getZoom() > 1` or `data-zooming` → return; touch pull active → return; `ctrlKey` → return.
5. Stage exists and target outside it → return.
6. Wheel tail active → re-arm the tail (50 ms), return.
7. Carousel locked and `wheelDir != vertical` → `wheelDir = horizontal`, `lockedByScroll = true`, restart idle (90 ms), return.
8. If `lockedByScroll`: if `gap < 50` → restart idle, return; else `lockedByScroll = false`, `wheelDir = none`.
9. If `wheelDir == none`: `axis = (dx == 0 && dy == 0) ? none : |dx| > |dy| ? horizontal : vertical`. none → return. horizontal → `wheelDir = horizontal`, restart idle, return. vertical: no drag target → `wheelDir = horizontal`, restart idle, return; else cancel any snap-back + clear transform/attrs/vars, take the drag target, `wheelDir = vertical`, lock the carousel's user scrolling (GES-129), zero `pullX, pullY, count`, set `data-pulling` on Content and Backdrop, and **continue with this event**.
10. `wheelDir != vertical` → restart idle, return.
11. Cross-axis filter: `|dx| > 2·|dy| && |dx| >= 4` → return (no idle restart, not counted).
12. Restart idle (90 ms → `finishWheel(false)`); `pullX += −dx`; `pullY += −dy`; `count += 1`; `applyTransform(pullX, pullY)` (GES-807).
13. `|pullY| >= 100 && count >= 3` → `finishWheel(true)`.

**GES-851 — finishWheel(dismissNow).** Read `wasVertical`, `pulledY`, `count`; reset wheel state (dir, accumulators, count, `lockedByScroll`, timer); if not vertical → return. Dismiss iff `(dismissNow || |pulledY| >= 100) && count >= 3`: set wheel-dismissed, perform GES-808, schedule carousel unlock (90 ms). Else: arm the wheel tail (50 ms; on expiry clear the tail and unlock the carousel) and `snapBack(0)` — the wheel path never has velocity or follow-through.

**GES-852 — Wheel timing semantics.** One timer slot is shared by idle-end, tail and unlock (each restart cancels the previous). A stream (including device momentum events) continues as one sequence until 90 ms without counted events. After a snap-back, events keep being swallowed until a 50 ms gap. A horizontal latch swallows the rest of that stream (even if it turns vertical) until 90 ms idle. `wheelDismissed` is cleared only by GES-810: if the close is refused, wheel pull stays inert until the next open while touch pull still works.

**GES-853 — Mouse wheels.** ramka skips only `deltaMode != 0` events. Chromium and WebKit report mouse-wheel notches with `deltaMode = 0` (pixels), so on those engines **vertical mouse-wheel notches drive the wheel pull** (3 notches with ≥ 100 px accumulated dismiss). Firefox reports lines and never pulls. Port: GES-161.

### 9.3 Interplay

**GES-860 — Interplay summary.** A new touch or new vertical wheel cancels a running snap-back and starts from rest. Zoom > 1 or `data-zooming` blocks pull entirely (no "pull when panned to the top edge"). Zoom aborts while `data-pulling`; taps are not counted while `data-pulling`/`data-pull-dismissing`. A carousel fling (locked) blocks touch pull activation and latches wheel sessions horizontal. During a button-driven discrete zoom-out (no `data-zooming` is set for buttons/keys) `getZoom()` already reports the target (GES-404), so a pull can start mid-animation once the target is ≤ 1. Reduced motion: snap-back duration 0 and the duration variable is `0ms`. No haptics.

---

## 10. Keyboard and buttons that drive gestures

**GES-900 — Key eligibility.** Handled on Content's key events when mounted, focus inside Content, not already handled, no Meta/Ctrl/Alt, focus not in a text-entry control (use-content-keyboard.ts:52-93). With a Stage, media keys act only when focus is inside the Stage or on Content itself (:99-101, :117, :129-131).

**GES-901 — Zoom keys.** `+` or `=` → zoomIn; `-` or `_` → zoomOut; `0` → reset (animated). The key is always consumed (preventDefault) even when it does nothing; dropped while locked (use-content-keyboard.ts:109-123).

**GES-902 — Arrow keys.** If the active zoom `getZoom() > 1`: ArrowRight/Left/Down/Up → `panBy(±keyboardPanDistance)` on x/y — physical, never RTL-mirrored — consumed, no navigation (GES-509) (:137-162). Otherwise arrows navigate: `ArrowRight = rtl ? −1 : +1`, `ArrowLeft = rtl ? +1 : −1`, `ArrowDown = +1`, `ArrowUp = −1`; `Home → 0`, `End → count − 1`; loop wraps, else clamps; consumed and navigated only when the index changes (:164-188; lightbox-direction.ts:68-81). Navigation is subject to GES-124 and executes via GES-110.

**GES-903 — Prev/Next buttons.** Next disabled iff `!loop && activeIndex >= itemCount − 1`; Previous mirrored; navigate with source `button` (lightbox-next.tsx:32-38).

---

## 11. Explicitly SKIPPED (do not port)

These exist in ramka only to work around browsers, SSR, CSP or React. Where a skipped mechanism has an observable effect, the effect is already specified above.

| Item | Source | Why skipped / what replaces it |
|---|---|---|
| SSR initial-slide stand-in (`ssrSlideShift`, `--lightbox-ssr-*`, `scroll-initial-target`, deferred hydration jump) | lightbox-slides.tsx:300-301, :512-525, :877-885; ssr-initial-slide.ts | No server paint. The initial index is applied by GES-110 before the first paint. |
| Style hoisting, CSP nonce | lightbox-slides.tsx:786-790; lightbox-csp | No CSS/DOM. |
| Lazy runtime chunks (zoom engine, pull runtime) and their load-failure fallbacks | lightbox-zoom.tsx:247-271; lightbox-content.tsx:246-268 | Engines are always present; never run the "engine not loaded yet" state except as initial defaults (GES-750). |
| WebKit tile repaint after jumps (`repaintSlide`, `REPAINT_IDLE_MS = 120`) | lightbox-slides.tsx:338-350, :404-408 | Rendering bug workaround. |
| Snap-type suppression during jumps (`scrollSnapType = 'none'`, depth counter, restore on unmount) | lightbox-slides.tsx:352-361, :379-392, :314-318 | The port's jump writes `p` directly; snapping never intercepts it. |
| `scrollend` capability detection, Firefox detection, pinch-interrupt and touch-lift 140 ms fallbacks as *mechanisms* | lightbox-slides.tsx:572-588, :708-743 | Replaced by GES-121/122 (settle at rest + 140 ms watchdog). |
| `offsetParent`/`getBoundingClientRect` fallbacks in geometry | lightbox-slides-geometry.ts:26-39 | The port knows slide positions from its own layout. |
| Document-level native pinch guard, Safari `gesturestart` default prevention, ctrl+wheel default prevention | use-native-pinch-guard.ts | Native: no page zoom. Web target: GES-208 at the canvas host. |
| Touch scroll containment (iOS URL-bar expansion) | use-touch-scroll-containment.ts; lightbox-content.tsx:278-279 | No browser chrome to expand; GES-152 covers no-chaining. |
| Root `overscroll-behavior-x: none` and other VT input guards | vt-input-guard.ts | GES-152 / GES-208. |
| Passive vs non-passive listener choreography | use-zoom-gestures.ts:963-997 | Only the consumed/not-consumed outcome matters (GES-632). |
| `DOMMatrixReadOnly` / `getComputedStyle` transform recovery | pose-controller.ts:122-132, :576; zoom-chrome.ts:10-18, :110-118 | The port always knows the analytic pose. |
| WAAPI plumbing: `commitStyles`, `fill: forwards`, `oncancel` re-entrancy guards, the `linear()` support test and its `cubic-bezier(0.33, 1, 0.68, 1)` fallback | pose-controller.ts:357-418, :457-533; use-pull-to-dismiss.ts:101-104, :365-370 | Implement playback natively per GES-407/408/809 (always the spring easing). |
| React commit/visual notification counting, `useSyncExternalStore` snapshots, context bridges, ref merging | pose-controller.ts:589-606; lightbox-zoom-runtime.tsx:73-78, :344-397 | Keep only the observable commit points (GES-750). |
| Firefox View-Transition zoom reset before close capture | use-view-transition-morph.ts:1105-1115 | Browser bug workaround; see the morph spec. |
| Dev warnings (direction mismatch, accessible name, virtual slides limits) | use-direction-mismatch-warning.ts; use-accessible-name-warning.ts | Not behaviour. |
| Deprecated / unused exports (`computeMomentumTarget`, `PAN_PHYSICS_STIFFNESS/DAMPING`, `clampOffset`, `maxPanOffset`, `elasticClampSymmetric`) | gesture-math.ts:157-235, :1010-1066 | Port only if the crate re-exports the math module; covered by Appendix B either way. |
| `Lightbox.VirtualSlides` | lightbox-virtual-slides.tsx | Not used by the homepage demo; separate spec if needed. |

---

## 12. Validation against the live site

All checks run on https://ramka.dev (homepage gallery: snug layout, preload 3, maxZoom 6, thumbnails always, solid backdrop) and, for auto-maxZoom and bleed layout, on the docs zoom/slides demo pages. Record in Safari (macOS + iOS via Web Inspector) and Chrome (macOS + Android via remote debugging). Paste the snippets into the console of the page with the lightbox open.

**GES-V1 — Per-frame carousel trace.** Log inline position, active index and lock-related attributes every frame:
```js
const vp = document.querySelector('[data-ramka-slides]'); const out = [];
(function f(t){ out.push([t, vp.scrollLeft, vp.dataset.activeIndex]); requestAnimationFrame(f); })(performance.now());
// swipe, then: copy(JSON.stringify(out))
```
Compare against the port's trace for the same input recording (touch: replay with identical timestamps; see GES-V3). Pass: identical index sequence; position within 1 px at rest and within 2 % of the slide step during motion.

**GES-V2 — Zoom transform trace.** Log the wrapper transform per frame and the baked keyframes on release:
```js
const w = document.querySelector('[data-ramka-zoom] > div'); const log = [];
(function f(t){ const a = w.getAnimations()[0]; log.push([t, w.style.transform, a ? a.currentTime : null]); requestAnimationFrame(f); })(performance.now());
// after a release: w.getAnimations()[0]?.effect.getKeyframes()
```
Pass: keyframes equal the port's bake (GES-712/713) to 1e-6 for the same inputs (feed the logged release pose/velocity into the port's bake function).

**GES-V3 — Touch slop and drag start.** On iOS Safari and Chrome Android, record `touchmove` positions and `scrollLeft`: the first frame with `scrollLeft` change gives the slop distance and whether the slop is subtracted (no jump). Pass: port matches within 1 pt.

**GES-V4 — Release targets and snap curves.** For each profile run: (a) slow drag by 0.4, 0.6, 1.4, 1.6 and 1.9 slide widths, release without velocity; (b) flicks at ≈300, 800, 2000, 4000 px/s from rest; (c) flick in the opposite direction of a 0.6-width drag. Record target index and the position curve. Fit GES-153/154 parameters (projection factor, stop reference, curve ratio/duration) and freeze them in the profile. This is the single largest open item.

**GES-V5 — Wheel deltas.** Log `wheel` events (`deltaX, deltaY, deltaMode, ctrlKey, timeStamp`) for: mouse notches, shift+notches, trackpad two-finger swipes (with momentum), trackpad pinch (Chrome), physical Ctrl+wheel. Pass: the port's adapter produces the same deltas (40 px per line on macOS), sign conventions and momentum tail timing (±8 ms).

**GES-V6 — Pull thresholds.** On iOS: vertical drags of 90/110 px released slowly, and short 30 px flicks: dismiss iff GES-805. Measure snap-back duration (270 ms) via `getAnimations()` on the item; read `--lightbox-pull-snap-easing` from Content and compare to Appendix B.10 for the computed `vn`.

**GES-V7 — Trackpad pinch scale.** In Safari macOS log `gesturechange.scale`; in the native port log the cumulative scale derived from NSEvent magnification for the same physical gesture. Pass: within 1 %.

**GES-V8 — Double-tap, wheel-zoom, keyboard.** Double-tap at a corner at 1× → zoom 2 about that point (homepage maxZoom 6 → target `min(2, 6) = 2`); trackpad pinch beyond 6× → elastic overshoot 20 % and snap-back; `+` three times → 2, 4, 6 (clamped); arrows at > 1× pan by 50 content px with coast.

**GES-V9 — Auto maxZoom quirk.** On a docs demo without explicit `maxZoom`, navigate to an already-loaded slide and wheel-zoom to the limit; confirm the limit is 4 (quirk, GES-301) rather than the natural-size ratio.

---

## Appendix A — Constants

| Constant | Value | Source |
|---|---|---|
| Slides idle fallback `SCROLL_IDLE_MS` | 140 ms | lightbox-slides.tsx:156 |
| Slides repaint debounce (SKIP) | 120 ms | lightbox-slides.tsx:163 |
| Jump / parked epsilon | 1 px | lightbox-slides.tsx:371, :394, :601 |
| Touch speculative lock `TOUCH_LOCK_PX` | 10 px | lightbox-slides.tsx:660 |
| Rest-zoom epsilon for carousel lock | `1 + 1e-6` | lightbox-slides.tsx:666 |
| Slides uniformity tolerance | < 1 px | lightbox-slides-geometry.ts:104 |
| `preload` default / homepage | 1 / 3 | lightbox-slides.tsx:185; docs lightbox-chrome.tsx:270 |
| `minZoom`, `maxZoom` fallback, `zoomStep` | 1, 4, 2 | lightbox-zoom.tsx:113-115 |
| Homepage `maxZoom` | 6 | docs lightbox-chrome.tsx:271 |
| `wheelSensitivity` | 100 | lightbox-zoom.tsx:116 |
| `keyboardPanDistance` | 50 content px | lightbox-zoom.tsx:117 |
| `doubleClickDelay` | 300 ms | lightbox-zoom.tsx:118 |
| Discrete zoom duration | 300 ms | lightbox-zoom-runtime.tsx:37 |
| Discrete ease | cubic-bezier(0.42, 0, 0.58, 1), 32 samples (31 keyframes) | gesture-math.ts:897-899 |
| Carry tangent cap / rest threshold | ±4 / 0.02 | gesture-math.ts:904-906 |
| `WHEEL_PINCH_END_MS` | 120 ms | use-zoom-gestures.ts:25 |
| Tap move threshold / double-tap distance | 10 px / 50 px | use-zoom-gestures.ts:160-161 |
| Velocity window / momentum threshold | 100 ms / 50 screen px/s | use-zoom-gestures.ts:193-195 |
| Stale pointer age | 500 ms | use-zoom-gestures.ts:369 |
| `data-zooming` clear delay | 350 ms | use-zoom-gestures.ts:276 |
| Elastic factor (zoom overshoot) | 0.2 | gesture-math.ts:25 |
| Rubber-band constant | 0.28 | gesture-math.ts:34 |
| Rubber-band dimension touch / mouse | 0.16 / 0.09 × viewport / zoom | gesture-math.ts:41, :47 |
| Haptic perceptibility | > 1 % of bound | gesture-math.ts:136 |
| Pinch gates | 10 px; pan mode max(28, 0.14·span); alignment ≥ 0.6 with ≥ 10 px travel per finger; pan travel ≥ 14 and > 1.35 × spread | gesture-math.ts:396-414 |
| Pan friction / keyboard friction | 3.2 s⁻¹ / 5 s⁻¹ | gesture-math.ts:566, :579 |
| Pan spring mouse / touch | k 480, c 44 / k 210, c 30 | gesture-math.ts:590-599 |
| Zoom spring | k 600, c 49; stop 0.08 zoom/s & 0.001 zoom | gesture-math.ts:615-637 |
| Pan stop | 12 px/s & 0.08 px | gesture-math.ts:1014-1020 |
| Settle bake | dt 1/60 s, ≤ 720 frames, ≤ 64 keyframes | gesture-math.ts:655-668 |
| rAF snap dt clamp | dt > 0.048 s → 1/60 s; first frame 1/60 s | zoom-session.ts:646-647 |
| Haptic pulse | 10 ms vibrate | haptics.ts:19 |
| Zoom chrome progress range | max(0.01, min(max, min + 1) − min) | zoom-chrome.ts:24-27 |
| Pull direction lock | 6 px Euclidean | use-pull-to-dismiss.ts:24 |
| Pull dismiss distance / velocity | 100 px / 400 px/s | use-pull-to-dismiss.ts:25-26 |
| Pull snap duration / easing | 270 ms / spring ζ 1, settle 7.5, 40 stops | use-pull-to-dismiss.ts:27-32; pull-math.ts:141-187 |
| Pull max normalised velocity / min scale / samples | 2.5 / 0.85 / 5 | use-pull-to-dismiss.ts:39-41 |
| Pull damping travel y / x | 1.2 × 100 = 120 px / 0.5 × 100 = 50 px | pull-math.ts:12, :21 |
| Wheel pull idle end / stream gap / min events / cross-axis ratio / floor | 90 ms / 50 ms / 3 / 2 / 4 px | use-pull-to-dismiss.ts:597-610 |
| Line → pixel wheel conversion (port adapter) | 40 px per line [BROWSER-EMULATED] | GES-161 |

## Appendix B — Numeric test vectors

Generated by executing the reference TypeScript (`gesture-math.ts`, `pull-math.ts`, `gesture-shared.ts`, `pose-controller.ts`, `lightbox-slides-geometry.ts`) under Bun; values printed with 10 significant digits. Assert reals with relative tolerance 1e-9 (absolute 1e-9 near 0); assert booleans, nulls, integers, frame counts and path lengths exactly. Vectors marked (T) are also asserted by ramka's own tests (`gesture-math.test.ts`, `pose-controller.test.ts`, `zoom-session.test.ts`, `lightbox-slides-geometry.test.ts`, `lightbox-slides.test.tsx`).

### B.1 Primitives

| call | expected |
|---|---|
| `round(1.23456, 2)` | `1.23` |
| `round(1.23556, 3)` | `1.236` |
| `round(0.3, 5)` | `0.3` |
| `round(2.7, 0)` | `3` |
| `round(2.5, 0)` | `3` |
| `round(-2.5, 0)` | `-2` |
| `round(-0.5, 0)` | `0` |
| `round(1.005, 2)` | `1` |
| `round(4.199999999, 5)` | `4.2` |
| `clamp(5, 0, 10)` | `5` |
| `clamp(-3, 0, 10)` | `0` |
| `clamp(42, 0, 10)` | `10` |
| `clamp(5, 10, 0)` | `0` |
| `distance(0, 0, 3, 4)` | `5` |

Note `round(-2.5, 0) = -2`, `round(-0.5, 0) = -0` (JS semantics) and `round(1.005, 2) = 1` (binary representation of 1.005·100 = 100.49999…).

### B.2 Elastic, rubber band, perceptibility

| call | expected |
|---|---|
| `elasticClamp(3, 1, 4)` | `3` |
| `elasticClamp(1, 1, 4)` | `1` |
| `elasticClamp(4, 1, 4)` | `4` |
| `elasticClamp(5, 1, 4)` | `4.2` |
| `elasticClamp(0, 1, 4)` | `0.8` |
| `elasticClamp(5, 1, 4, 0.5)` | `4.5` |
| `elasticClamp(8, 1, 4)` | `4.8` |
| `elasticClamp(0.5, 1, 4)` | `0.9` |
| `invertElasticClamp(4.2, 1, 4)` | `5` |
| `invertElasticClamp(0.9, 1, 4)` | `0.5` |
| `invertElasticClamp(4.8, 1, 4)` | `8` |
| `invertElasticClamp(2, 1, 4)` | `2` |
| `invertElasticClamp(5, 1, 4, 0)` | `4` |
| `isPerceptibleZoomSnapback(2, 1, 4)` | `false` |
| `isPerceptibleZoomSnapback(1, 1, 4)` | `false` |
| `isPerceptibleZoomSnapback(4, 1, 4)` | `false` |
| `isPerceptibleZoomSnapback(4.00001, 1, 4)` | `false` |
| `isPerceptibleZoomSnapback(4.0396, 1, 4)` | `false` |
| `isPerceptibleZoomSnapback(0.999, 1, 4)` | `false` |
| `isPerceptibleZoomSnapback(4.2, 1, 4)` | `true` |
| `isPerceptibleZoomSnapback(0.9, 1, 4)` | `true` |
| `isPerceptibleZoomSnapback(0.98, 1, 4)` | `true` |
| `isPerceptibleZoomSnapback(4.02, 1, 4)` | `false` |
| `isPerceptibleZoomSnapback(4.05, 1, 4)` | `true` |
| `rubberBandDistance(0, 400)` | `0` |
| `rubberBandDistance(-10, 400)` | `0` |
| `rubberBandDistance(50, 0)` | `0` |
| `rubberBandDistance(100, 400)` | `26.1682243` |
| `rubberBandDistance(1000000000, 400)` | `399.9994286` |
| `rubberBandDistance(20, 400)` | `5.522682446` |
| `rubberBandDistance(10, 64)` | `2.682634731` |
| `rubberBandDistance(50, 64)` | `11.48717949` |
| `rubberBandDistance(100, 32)` | `14.93333333` |
| `rubberBandClamp(3, 1, 4, 400)` | `3` |
| `rubberBandClamp(104, 1, 4, 400)` | `30.1682243` |
| `rubberBandClamp(-99, 1, 4, 400)` | `-25.1682243` |
| `rubberBandClamp(230, -200, 200, 57.6)` | `207.3309091` |
| `rubberBandClamp(-260, -200, 200, 32)` | `-211.0163934` |
| `rubberBandPanDimension(400, 2)` | `32` |
| `rubberBandPanDimension(400, 2, 0.09)` | `18` |
| `rubberBandPanDimension(1000, 1.5, 0.16)` | `106.6666667` |
| `rubberBandPanDimension(0, 2)` | `0` |
| `rubberBandPanDimension(400, 0)` | `0` |
| `rubberBandDistance(80/1.5, rubberBandPanDimension(400, 1.5))·1.5` | `16.59259259` |
| `rubberBandDistance(80/3, rubberBandPanDimension(400, 3))·3` | `16.59259259` |
| `elasticClampSymmetric(10, 20)` | `10` |
| `elasticClampSymmetric(-20, 20)` | `-20` |
| `elasticClampSymmetric(30, 20)` | `22` |
| `elasticClampSymmetric(-30, 20)` | `-22` |

### B.3 Pan geometry

| call | expected |
|---|---|
| `maxPanOffset(100, 200, 1)` | `0` |
| `maxPanOffset(200, 200, 2)` | `50` |
| `maxPanOffset(300, 400, 2)` | `50` |
| `clampOffset(1000, -1000, 200, 200, 200, 200, 2)` | `{x: 50, y: -50}` |
| `clampOffset(10, -20, 200, 200, 200, 200, 2)` | `{x: 10, y: -20}` |
| `clampOffset(30, 30, 100, 100, 200, 200, 1)` | `{x: 0, y: 0}` |
| `panOffsetRange(200, 2, 0, 200, 100)` | `{min: -50, max: 50, overflows: true}` |
| `panOffsetRange(100, 1, 0, 200, 100)` | `{min: 0, max: 0, overflows: false}` |
| `panOffsetRange(300, 2, 0, 400, 180)` | `{min: -40, max: 60, overflows: true}` |
| `panOffsetRange(300, 2, 0, 400, 200)` | `{min: -50, max: 50, overflows: true}` |
| `panOffsetRange(200, 1.5, 0, 400, 180, 1)` | `{min: 5, max: 5, overflows: false}` |
| `panOffsetRange(200, 2, 0, 400, 180, 1)` | `{min: 10, max: 10, overflows: false}` |
| `panOffsetRange(200, 2.0125, 0, 400, 180, 1)` | `{min: 9.316770186, max: 10.55900621, overflows: true}` |
| `panOffsetRange(0, 2, 0, 400, 200)` | `{min: 0, max: 0, overflows: false}` |
| `panOffsetRange(200, 0, 0, 400, 200)` | `{min: 0, max: 0, overflows: false}` |
| `panOffsetRange(200, 2.5, 0, 400, 180, 1)` | `{min: -12, max: 28, overflows: true}` |
| `panOffsetRange(800, 1, 0, 1000, 500, 1)` | `{min: 0, max: 0, overflows: false}` |
| `panOffsetRange(800, 1.25, 0, 1000, 480, 1)` | `{min: 16, max: 16, overflows: false}` |
| `clampOffsetToViewport(1000, -1000, 200, 200, 2, vp=rect(0,0,200,200), stage=rect(0,0,200,200))` | `{x: 50, y: -50, overflowsX: true, overflowsY: true}` |
| `clampOffsetToViewport(50, 30, 200, 200, 2.5, vp=rect(0,0,400,400), stage=rect(0,0,400,360))` | `{x: 20, y: 28, overflowsX: true, overflowsY: true}` |

`rect(l,t,w,h)` = {left l, top t, right l+w, bottom t+h, width w, height h}. Argument order of `panOffsetRange`: (contentSize, zoom, viewportStart, viewportEnd, stageCenter, minZoom = 1).

### B.4 Zoom stepping, focal math, pinch

| call | expected |
|---|---|
| `scaleZoom(1, 100, 100)` | `2` |
| `scaleZoom(2, -100, 100)` | `1` |
| `scaleZoom(1, 100000, 100)` | `2` |
| `scaleZoom(4, -100000, 100)` | `2` |
| `scaleZoom(3, 0, 100)` | `3` |
| `scaleZoom(1, 4, 100)` | `1.04` |
| `scaleZoom(1, -4, 100)` | `0.9615384615` |
| `scaleZoom(2, 10, 100)` | `2.2` |
| `scaleZoom(1, 3, 0)` | `2` |
| `isTrackpadPinchWheel(true, false)` | `true` |
| `isTrackpadPinchWheel(true, true)` | `false` |
| `isTrackpadPinchWheel(false, false)` | `false` |
| `isTrackpadPinchWheel(false, true)` | `false` |
| `computeMaxZoom(4000, 3000, 0, 0, 1, 4)` | `4` |
| `computeMaxZoom(800, 400, 200, 200, 1, 4)` | `4` |
| `computeMaxZoom(210, 210, 200, 200, 1, 4)` | `2` |
| `computeMaxZoom(4000, 3000, 1000, 800, 1, 4)` | `4` |
| `pinchPanOffset(10, 50, 2, 50, 3)` | `1.666666667` |
| `pinchPanOffset(10, 40, 2, 40, 2)` | `10` |
| `pinchPanOffset(0, 20, 2, 80, 2)` | `30` |
| `pinchPanOffset(0, 0, 1, 40, 2)` | `20` |
| `pinchPanOffset(7, 10, 0, 20, 2)` | `7` |
| `pinchPanOffset(7, 10, 2, 20, 0)` | `7` |
| `focalOffset(10, 50, 2, 2)` | `10` |
| `focalOffset(0, 100, 1, 2)` | `-50` |
| `focalOffset(0, 100, 2, 1)` | `50` |
| `focalOffset(0, 80, 4, 4.8)` | `-3.333333333` |
| `projectFocalZoom(2, 0, 0, 1.5, 80, 0, {min: -100, max: 100}, {min: -100, max: 100})` | `{zoom: 1.5, offsetX: 13.33333333, offsetY: 0}` |
| `projectFocalZoom(3, 40, 0, 1.2, 200, 0, {min: -20, max: 20}, {min: 0, max: 0})` | `{zoom: 1.2, offsetX: 20, offsetY: 0}` |
| `projectFocalZoom(1, 0, 0, 2, 100, -50, {min: -250, max: 250}, {min: 0, max: 0})` | `{zoom: 2, offsetX: -50, offsetY: 0}` |
| `pinchZoom(1, 100, 200)` | `2` |
| `pinchZoom(2, 200, 100)` | `1` |
| `doubleTapTargetZoom(2.5, 1, 4, 2)` | `1` |
| `doubleTapTargetZoom(1, 1, 4, 2)` | `2` |
| `doubleTapTargetZoom(1, 1, 1.5, 2)` | `1.5` |
| `doubleTapTargetZoom(1.0000001, 1, 6, 2)` | `1` |
| `doubleTapTargetZoom(6, 1, 6, 2)` | `1` |
| `pinchFingerAlignment(0, 0, 40, 0, 80, 0, 120, 0)` | `1` |
| `pinchFingerAlignment(40, 0, 0, 0, 80, 0, 120, 0)` | `-1` |
| `pinchFingerAlignment(0, 0, 2, 0, 80, 0, 140, 0)` | `null` |
| `pinchFingerAlignment(0, 0, 10, 0, 80, 0, 80, 10)` | `0` |
| `pinchFingerAlignment(0, 0, 10, 0, 80, 0, 90, 0)` | `1` |
| `pinchMotionComponents(0, 0, 50, 0, 80, 0, 130, 0)` | `{spread: 0, pan: 50}` |
| `pinchMotionComponents(0, 0, 0, 0, 80, 0, 160, 0)` | `{spread: 80, pan: 40}` |
| `pinchMotionComponents(0, 0, -20, 0, 80, 0, 100, 0)` | `{spread: 40, pan: 0}` |
| `pinchMotionComponents(0, 0, 0, 0, 0, 0, 0, 0)` | `{spread: 0, pan: 0}` |
| `isTwoFingerPanIntent(8, 40, 0.95)` | `true` |
| `isTwoFingerPanIntent(40, 10, -0.9)` | `false` |
| `isTwoFingerPanIntent(10, 14, null)` | `true` |
| `isTwoFingerPanIntent(10, 13.9, null)` | `false` |
| `isTwoFingerPanIntent(10.38, 14, null)` | `false` |
| `isTwoFingerPanIntent(10.37, 14, null)` | `true` |
| `pinchEngageSpread(80, true)` | `28` |
| `pinchEngageSpread(80, false)` | `10` |
| `pinchEngageSpread(300, true)` | `42` |

Argument order of `pinchFingerAlignment`/`pinchMotionComponents`: (a0x, a0y, a1x, a1y, b0x, b0y, b1x, b1y). `projectFocalZoom`: (currentZoom, offsetX, offsetY, targetZoom, focalX, focalY, rangeX, rangeY).

#### resolvePinchZoom (T: rows 1–3)

| initialZoom | initialDistance | currentDistance | engaged | alignment | panTravel | → zoom | → engaged | → baseline |
|---|---|---|---|---|---|---|---|---|
| 2 | 80 | 92 | false | 0.95 | 50 | `2` | `false` | `80` |
| 2 | 80 | 160 | false | -1 | 0 | `4` | `true` | `80` |
| 2 | 80 | 109 | false | 0.95 | 40 | `2.018518519` | `true` | `108` |
| 1 | 200 | 211 | false | -1 | 5 | `1.055` | `true` | `200` |
| 1 | 200 | 210 | false | -1 | 5 | `1` | `false` | `200` |
| 1 | 200 | 160 | false | 0.9 | 60 | `0.9302325581` | `true` | `172` |
| 1 | 300 | 350 | false | 0.7 | 60 | `1.023391813` | `true` | `342` |
| 1 | 300 | 350 | true | 0.7 | 60 | `1.166666667` | `true` | `300` |
| 1 | 0 | 50 | false | null | 0 | `1` | `false` | `1` |

### B.5 Momentum velocity

| samples {x,y,t} | zoom | threshold | expected |
|---|---|---|---|
| `[{x: 0, y: 0, t: 0}, {x: 100, y: 0, t: 100}]` | 2 | 50 | `{vx: 500, vy: 0}` |
| `[{x: 0, y: 0, t: 0}, {x: 5, y: 0, t: 100}]` | 1 | 50 | `null` |
| `[{x: 0, y: 0, t: 0}, {x: 3, y: 4, t: 100}]` | 1 | 50 | `null` |
| `[{x: 0, y: 0, t: 0}, {x: 3, y: 4.01, t: 100}]` | 1 | 50 | `{vx: 30, vy: 40.1}` |
| `[{x: 0, y: 0, t: 0}, {x: 20, y: 0, t: 16}, {x: 60, y: 10, t: 48}]` | 3 | 50 | `{vx: 416.6666667, vy: 69.44444444}` |
| `[{x: 0, y: 0, t: 10}]` | 1 | 50 | `null` |
| `[{x: 0, y: 0, t: 10}, {x: 10, y: 0, t: 10}]` | 1 | 50 | `null` |

| computeMomentumTarget (deprecated) samples=[{0,0,0},{100,0,100}] / [{0,0,0},{0,100,100}]: (currentX, currentY, zoom, multiplier, threshold) | expected |
|---|---|
| `[0, 0, 2, 300, 50]` | `{targetX: 150, targetY: 0}` |
| `[10, 20, 1, 300, 50]` | `{targetX: 10, targetY: 320}` |

### B.6 Integrator (dt = 1/60)

| stepPanPhysicsAxis(axis, dt, [friction, k, c, stopSpeed, stopDistance]) | expected {position, velocity, settled} |
|---|---|
| `{position: 0, velocity: 400, min: -100, max: 100, canCoast: true}` | `{position: 6.320426257, velocity: 379.2255754, settled: false}` |
| `{position: 0, velocity: 300, min: -100, max: 100, canCoast: true}` | `{position: 4.740319692, velocity: 284.4191815, settled: false}` |
| `{position: 0, velocity: 500, min: 0, max: 0, canCoast: false}` | `{position: 0, velocity: 0, settled: true}` |
| `{position: 130, velocity: 0, min: -100, max: 100, canCoast: true}` | `{position: 126, velocity: -240, settled: false}` |
| `{position: -130, velocity: 0, min: -100, max: 100, canCoast: true}` | `{position: -126, velocity: 240, settled: false}` |
| `{position: 0, velocity: 11.9, min: -100, max: 100, canCoast: true}` | `{position: 0.1880326811, velocity: 0, settled: true}` |
| `{position: 99, velocity: 600, min: -100, max: 100, canCoast: true}` | `{position: 108.4806394, velocity: 568.8383631, settled: false}` |
| `{position: 6, velocity: 0, min: 4, max: 4, canCoast: false} , [3.2, 600, 49, 0.08, 0.001]` | `{position: 5.666666667, velocity: -20, settled: false}` |
| `{position: 0, velocity: 0, min: -1, max: 1, canCoast: true}` | `{position: 0, velocity: 0, settled: true}` |

| sequence (iterate, feeding position/velocity back) | result |
|---|---|
| `{position 100, velocity 600, ±100, coast}`, 12 steps (T) | peak `110.7447246`, after 12: `[101.396043, -20.93663127, false]`; first 3: `[[109.4806394, 568.8383631, false], [110.7447246, 75.84511508, false], [109.6491841, -65.73243307, false]]` |
| `{position 130, velocity 0, ±100, coast}` mouse spring (T) | settles at frame 28: `[100.0663182, 0, true]`; first 3: `[[126, -240, false], [121.4666667, -272, false], [117.3955556, -244.2666667, false]]` |
| same, touch spring {210, 30} | settles at frame 42: `[100.0714363, 0, true]`; first 3: `[[128.25, -105, false], [125.7270833, -151.375, false], [122.9648785, -165.7322917, false]]` |
| `{position 0, velocity 800, ±1000, coast}` | settles at frame 79: `[239.7911187, 0, true]`; first 3: `[[12.64085251, 758.4511508, false], [24.62518893, 719.0601852, false], [35.98710612, 681.7150312, false]]` |
| keyboard impulse d=50 → v=-262, friction 5, ±1000 | settles at frame 38: `[-48.12938606, 0, true]` |
| zoom spring 0.8 → 1, v0 = zoomSnapSeedVelocity(0.8, 1) = 4.898979486, (3.2, 600, 49, 0.08, 0.001) | settles at frame 22: `[0.9991366397, 0, true]`; first 3: `[[0.8483024373, 2.898146239, false], [0.8824408113, 2.048302437, false], [0.9082927113, 1.551114001, false]]` |
| `stepPanPhysicsAxis({5, 3, 0, 1, coast}, 0)` | `{position: 5, velocity: 3, settled: true}` |
| `zoomSnapSeedVelocity(6, 4)` / `(1, 1)` | `-48.98979486` / `0` |

### B.7 bakeSettlePath

Test geometry (T): `geometryAt(z) = {x: {min: -100z, max: 100z, overflows: true}, y: {min: 0, max: 0, overflows: false}}`, `restOffsetsAt = clamp to geometryAt(z)`, `minZoom 1, maxZoom 4, vx = vy = 0, panSpring {480, 44}` unless stated. Poses listed as [zoom, offsetX]; offsetY is 0 in all rows.

| input | expected |
|---|---|
| `zoom 2, offsetX 50` | `null` |
| `zoom 6` (T) | len 31, durationMs `533.3333333`, rest `{zoom: 4, x: 0, y: 0}`, first3 `[[5.516975627, 0], [5.175591887, 0], [4.917072887, 0]]`, last `[4.000947674, 0]`, offsets[0..1] `[0.03125, 0.0625]`, last offset `0.96875` |
| `zoom 6, vz -1` (T) | len 32, durationMs `550`, rest `{zoom: 4, x: 0, y: 0}`, first3 `[[5.663611111, 0], [5.324671296, 0], [5.041753781, 0]]`, last `[4.000845091, 0]`, offsets[0..1] `[0.0303030303, 0.06060606061]`, last offset `0.9696969697` |
| `zoom 2, offsetX 280` (T) | len 32, durationMs `550`, rest `{zoom: 2, x: 200, y: 0}`, first3 `[[2, 269.3333333], [2, 257.2444444], [2, 246.3881481]]`, last `[2, 200.0724372]`, offsets[0..1] `[0.0303030303, 0.06060606061]`, last offset `0.9696969697` |
| `zoom 2, vx 800` (T) | len 50, durationMs `850`, rest `{zoom: 2, x: 200, y: 0}`, first3 `[[2, 12.64085251], [2, 24.62518893], [2, 35.98710612]]`, last `[2, 200.0685862]`, offsets[0..1] `[0.01960784314, 0.03921568627]`, last offset `0.9803921569` |
| `zoom 2, vx 800, panSpring {210, 30}` | len 62, durationMs `1050`, rest `{zoom: 2, x: 200, y: 0}`, first3 `[[2, 12.64085251], [2, 24.62518893], [2, 35.98710612]]`, last `[2, 200.0784567]`, offsets[0..1] `[0.01587301587, 0.03174603175]`, last offset `0.9841269841` |
| `zoom 2, vx 3000, panSpring {210, 30}` | len 52, durationMs `883.3333333`, rest `{zoom: 2, x: 200, y: 0}`, first3 `[[2, 47.40319692], [2, 92.3444585], [2, 134.9516479]]`, last `[2, 200.0750899]`, offsets[0..1] `[0.01886792453, 0.03773584906]`, last offset `0.9811320755` |
| `zoom 2, vx 3000` | len 33, durationMs `566.6666667`, rest `{zoom: 2, x: 200, y: 0}`, first3 `[[2, 47.40319692], [2, 92.3444585], [2, 134.9516479]]`, last `[2, 200.0724872]`, offsets[0..1] `[0.02941176471, 0.05882352941]`, last offset `0.9705882353` |
| `zoom 4.8, offsetX focalOffset(0, 80, 4, 4.8) = -3.333333333, focalX 80, focalY 0` (T) | len 28, durationMs `483.3333333`, rest `{zoom: 4, x: 0, y: 0}`, first3 `[[4.606790251, -2.634329838], [4.470236755, -2.103856152], [4.366829155, -1.680071017]]`, last `[4.000791705, -0.003957740028]`, offsets[0..1] `[0.03448275862, 0.06896551724]`, last offset `0.9655172414` |
| `zoom 6, offsetX 600` (T) | len 31, durationMs `533.3333333`, rest `{zoom: 4, x: 400, y: 0}`, first3 `[[5.516975627, 551.6975627], [5.175591887, 517.5591887], [4.917072887, 491.7072887]]`, last `[4.000947674, 400.0947674]`, offsets[0..1] `[0.03125, 0.0625]`, last offset `0.96875` |
| `zoom 2, vy 900` (T) | `null` |
| `letterbox geometry {0,0,false} both axes, rest (0,0), zoom 0.8, focal (80, 60)` (T) | len 22, durationMs `383.3333333`, rest `{zoom: 1, x: 0, y: 0}`, first3 `[[0.8483024373, 0], [0.8824408113, 0], [0.9082927113, 0]]`, last `[0.9991366397, 0]`, offsets[0..1] `[0.04347826087, 0.08695652174]`, last offset `0.9565217391` |
| `x range ±5000z, zoom 2, vx 4000` (T) | len 55, durationMs `1833.333333`, rest `{zoom: 2, x: 1213.327327, y: 0}`, first3 `[[2, 123.1259447], [2, 233.7946504], [2, 333.2664754]]`, last `[2, 1213.327327]`, offsets[0..1] `[0.01818181818, 0.03636363636]`, last offset `0.9909090909`, offsets[0..2] `[0.01818181818, 0.03636363636, 0.05454545455]` (raw 109 frames, stride 2) |
| `zoom 2, vx -262, panFriction 5` (keyboard pan d = 50) | len 38, durationMs `650`, rest `{zoom: 2, x: -48.12938606, y: 0}`, first3 `[[2, -4.017527277], [2, -7.713830809], [2, -11.11459423]]`, last `[2, -48.12938606]`, offsets[0..1] `[0.02564102564, 0.05128205128]`, last offset `0.9743589744` |

Full zoom path for `zoom 6` (31 poses, offsets k/32):

```
0=5.516975627  1=5.175591887  2=4.917072887  3=4.716832256  4=4.560649431  5=4.438574341
6=4.343098185  7=4.268411192  8=4.209983378  9=4.164274382  10=4.128515336  11=4.100540288
12=4.078654815  13=4.061533342  14=4.048138848  15=4.03766005  16=4.029462262  17=4.023048957
18=4.018031692  19=4.014106578  20=4.011035877  21=4.008633603  22=4.006754252  23=4.005283996
24=4.004133783  25=4.003233946  26=4.002529985  27=4.001979262  28=4.001548419  29=4.001211361
30=4.000947674
```

### B.8 bakeDiscreteZoomPath (durationMs 300)

From rest `{1,0,0} → {2,0,0}` (T): 31 keyframe offsets and zooms:

```
offsets
0=0.03862915039  1=0.07583007813  2=0.111697998  3=0.146328125  4=0.1798156738  5=0.2122558594
6=0.2437438965  7=0.274375  8=0.3042443848  9=0.3334472656  10=0.3620788574  11=0.390234375
12=0.4180090332  13=0.4454980469  14=0.4727966309  15=0.5  16=0.5272033691  17=0.5545019531
18=0.5819909668  19=0.609765625  20=0.6379211426  21=0.6665527344  22=0.6957556152  23=0.725625
24=0.7562561035  25=0.7877441406  26=0.8201843262  27=0.853671875  28=0.888302002  29=0.9241699219
30=0.9613708496
zooms
0=1.002868652  1=1.011230469  2=1.024719238  3=1.04296875  4=1.065612793  5=1.092285156
6=1.122619629  7=1.15625  8=1.192810059  9=1.231933594  10=1.273254395  11=1.31640625
12=1.361022949  13=1.406738281  14=1.453186035  15=1.5  16=1.546813965  17=1.593261719
18=1.638977051  19=1.68359375  20=1.726745605  21=1.768066406  22=1.807189941  23=1.84375
24=1.877380371  25=1.907714844  26=1.934387207  27=1.95703125  28=1.975280762  29=1.988769531
30=1.997131348
```

| input | expected |
|---|---|
| `{1,0,0} → {2,-50,0}` (T) | path[15] `{zoom: 1.5, offsetX: -33.33333333, offsetY: 0}`, path[0] `{zoom: 1.002868652, offsetX: -0.2860446717, offsetY: 0}`, path[30] `{zoom: 1.997131348, offsetX: -49.92818068, offsetY: 0}`; every pose offsetX = −100·t/zoom with t = zoom − 1 |
| `{1.8} → {2}, vZoom 8` (T) | m0 = clamp(12) = 4; max zoom `2.007385254` at path[20], path[0] `1.824035645`, path[30] `2.000183105`, offsets k/32 |
| `{1} → {4}, vZoom 3` | m0 = 0.3 (Hermite); first zooms `[1.03500061, 1.083129883, 1.143453979]`, offsets `[0.03125, 0.0625, 0.09375]` |
| `{1.4} → {4}, vZoom 0.1` | m0 = 0.01153846154 < 0.02 → bezier branch: offsets[0] `0.03862915039`, path[0].zoom `1.407458496` |
| `{2} → {2}`; `{2} → {2, offsetX 10}, vZoom 1`; `durationMs 0` (T) | `null` ×3 |

### B.9 Pose controller

| call | expected |
|---|---|
| `lerpPoseMatrix({1,0,0}, {2,-50,0}, 0.5)` (T) | `{zoom: 1.5, offsetX: -33.33333333, offsetY: 0}` |
| `lerpPoseMatrix({1,0,0}, {-1,5,0}, 1)` (z ≤ 0 → b) | `{zoom: -1, offsetX: 5, offsetY: 0}` |
| `livePoseOnPath(x: 0,100,200; offsets [0,0.25,1]; 100 ms; t 25)` (T) | `{zoom: 1, offsetX: 100, offsetY: 0}` |
| `same, t 62.5` | `{zoom: 1, offsetX: 150, offsetY: 0}` |
| `livePoseOnPath(zoom 1→1.5; offsets [0,0.5]; 100 ms; t 25)` (T, velocity test) | `{zoom: 1.25, offsetX: 0, offsetY: 0}` |
| `livePoseOnPath({1,0,0}→{2,-50,0}; [0,1]; 300 ms; matrixInterp; t 150)` | `{zoom: 1.5, offsetX: -33.33333333, offsetY: 0}` |
| `duration 0` | `{zoom: 2, offsetX: 0, offsetY: 0}` (last pose) |
| `non-numeric time, no offsets` | `{zoom: 1, offsetX: 0, offsetY: 0}` (first pose) |
| `getLiveZoomVelocity, path 1 → 1.5 over 50 ms of a 100 ms animation, t 25` (T) | `10` zoom/s (dt = 8) |
| `poseTransform({2,-12.5,3})` / `poseMatrix` | `scale(2) translate(-12.5px, 3px)` / `matrix(2, 0, 0, 2, -25, 6)` |

### B.10 Pull-to-dismiss

| computePullTransform(dx, dy, 100, 0.85) | expected {x, y, scale, progress} |
|---|---|
| `[0, 0]` | `{x: 0, y: 0, scale: 1, progress: 0}` |
| `[0, 5]` | `{x: 0, y: 4.897265147, scale: 0.9925, progress: 0.05}` |
| `[0, 50]` | `{x: 0, y: 40.89112438, scale: 0.925, progress: 0.5}` |
| `[0, 100]` | `{x: 0, y: 67.84821498, scale: 0.85, progress: 1}` |
| `[0, 300]` | `{x: 0, y: 110.1498002, scale: 0.85, progress: 1}` |
| `[0, 500]` | `{x: 0, y: 118.1395376, scale: 0.85, progress: 1}` |
| `[0, 100000]` | `{x: 0, y: 120, scale: 0.85, progress: 1}` |
| `[0, -40]` | `{x: 0, y: -34.01624273, scale: 0.94, progress: 0.4}` |
| `[30, 60]` | `{x: 18.81741403, y: 47.21632083, scale: 0.91, progress: 0.6}` |
| `[100000, 60]` | `{x: 50, y: 47.21632083, scale: 0.91, progress: 0.6}` |
| `[-100000, 60]` | `{x: -50, y: 47.21632083, scale: 0.91, progress: 0.6}` |
| `[10, -40]` | `{x: 7.820184886, y: -34.01624273, scale: 0.94, progress: 0.4}` |
| `[0, 6]` | `{x: 0, y: 5.85246906, scale: 0.991, progress: 0.06}` |
| `[20, 0]` | `{x: 16.4839977, y: 0, scale: 1, progress: 0}` |
| `[-15, -120]` | `{x: -8.636996841, y: -75.85446706, scale: 0.85, progress: 1}` |

| call | expected |
|---|---|
| `computePullVelocity([])` | `0` |
| `computePullVelocity([{y: 10, t: 5}])` | `0` |
| `computePullVelocity([{y: 0, t: 100}, {y: 50, t: 100}])` | `0` |
| `computePullVelocity([{y: 0, t: 0}, {y: 20, t: 50}, {y: 100, t: 200}])` | `500` |
| `computePullVelocity([{y: 100, t: 0}, {y: 0, t: 100}])` | `-1000` |
| `resolveDragAxis(3, 3, 6)` | `none` |
| `resolveDragAxis(2, 40, 6)` | `vertical` |
| `resolveDragAxis(40, 2, 6)` | `horizontal` |
| `resolveDragAxis(30, 30, 6)` | `vertical` |
| `resolveDragAxis(4.24, 4.24, 6)` | `none` |
| `resolveDragAxis(4.25, 4.25, 6)` | `vertical` |
| `resolveDragAxis(0, 6, 6)` | `vertical` |
| `resolveDragAxis(-6, 0, 6)` | `horizontal` |
| `resolveDragAxis(5.99, 0, 6)` | `none` |
| `shouldDismissPull(120, 0, 100, 400)` | `true` |
| `shouldDismissPull(-120, 0, 100, 400)` | `true` |
| `shouldDismissPull(30, 100, 100, 400)` | `false` |
| `shouldDismissPull(30, 600, 100, 400)` | `true` |
| `shouldDismissPull(-30, -600, 100, 400)` | `true` |
| `shouldDismissPull(30, -600, 100, 400)` | `false` |
| `shouldDismissPull(100, 0, 100, 400)` | `true` |
| `shouldDismissPull(99.9, 399.9, 100, 400)` | `false` |
| `shouldDismissPull(10, 400, 100, 400)` | `true` |
| `shouldDismissPull(0, 1000, 100, 400)` | `false` |
| `wheelAxis(10, 3)` | `horizontal` |
| `wheelAxis(3, 10)` | `vertical` |
| `wheelAxis(7, 7)` | `vertical` |
| `wheelAxis(0, 0)` | `none` |
| `wheelAxis(-5, 4)` | `horizontal` |

Snap-back easing as used by pull, `springEasingLinear(vn, 1, 7.5)` (40 stops, index=value):

```
vn = 0
0=0  1=0.0163  2=0.0575  3=0.1144  4=0.1802  5=0.2501  6=0.3206  7=0.3894
8=0.455  9=0.5162  10=0.5728  11=0.6243  12=0.6709  13=0.7127  14=0.7499  15=0.7829
16=0.8121  17=0.8376  18=0.86  19=0.8795  20=0.8965  21=0.9112  22=0.9239  23=0.9349
24=0.9444  25=0.9526  26=0.9596  27=0.9656  28=0.9707  29=0.9751  30=0.9789  31=0.9821
32=0.9848  33=0.9871  34=0.9891  35=0.9908  36=0.9922  37=0.9934  38=0.9944  39=1
vn = 1.2
0=0  1=-0.0091  2=0.0156  3=0.0625  4=0.1232  5=0.1913  6=0.2624  7=0.3334
8=0.4021  9=0.4672  10=0.5278  11=0.5835  12=0.6342  13=0.6799  14=0.7208  15=0.7572
16=0.7894  17=0.8177  18=0.8426  19=0.8644  20=0.8833  21=0.8998  22=0.9141  23=0.9264
24=0.9371  25=0.9463  26=0.9542  27=0.961  28=0.9668  29=0.9717  30=0.976  31=0.9796
32=0.9827  33=0.9853  34=0.9876  35=0.9895  36=0.9911  37=0.9925  38=0.9936  39=1
vn = 2.5 (max)
0=0  1=-0.0366  2=-0.0298  3=0.0064  4=0.0614  5=0.1276  6=0.1993  7=0.2727
8=0.3449  9=0.414  10=0.4791  11=0.5393  12=0.5944  13=0.6443  14=0.6892  15=0.7292
16=0.7648  17=0.7962  18=0.8238  19=0.848  20=0.8691  21=0.8875  22=0.9034  23=0.9172
24=0.9292  25=0.9395  26=0.9483  27=0.956  28=0.9625  29=0.9681  30=0.9729  31=0.9769
32=0.9804  33=0.9834  34=0.9859  35=0.9881  36=0.9899  37=0.9915  38=0.9928  39=1
vn = -2.5 (min)
0=0  1=0.0692  2=0.1447  3=0.2224  4=0.299  5=0.3726  6=0.4419  7=0.5062
8=0.5651  9=0.6185  10=0.6665  11=0.7094  12=0.7474  13=0.7811  14=0.8107  15=0.8367
16=0.8593  17=0.8791  18=0.8962  19=0.911  20=0.9239  21=0.9349  22=0.9444  23=0.9526
24=0.9596  25=0.9657  26=0.9708  27=0.9752  28=0.9789  29=0.9821  30=0.9849  31=0.9872
32=0.9892  33=0.9908  34=0.9922  35=0.9935  36=0.9945  37=0.9953  38=0.9961  39=1
```

Exact string for vn = 0: `linear(0, 0.0163, 0.0575, 0.1144, 0.1802, 0.2501, 0.3206, 0.3894, 0.455, 0.5162, 0.5728, 0.6243, 0.6709, 0.7127, 0.7499, 0.7829, 0.8121, 0.8376, 0.86, 0.8795, 0.8965, 0.9112, 0.9239, 0.9349, 0.9444, 0.9526, 0.9596, 0.9656, 0.9707, 0.9751, 0.9789, 0.9821, 0.9848, 0.9871, 0.9891, 0.9908, 0.9922, 0.9934, 0.9944, 1)`.

Test-suite vectors with the function's *default* `settle = 6` (T) — not used by pull, but assert the function:

```
springEasingLinear(0)            
0=0  1=0.0107  2=0.0387  3=0.0788  4=0.127  5=0.1802  6=0.236  7=0.2925
8=0.3485  9=0.4028  10=0.455  11=0.5044  12=0.5508  13=0.594  14=0.634  15=0.6709
16=0.7047  17=0.7356  18=0.7636  19=0.7891  20=0.8121  21=0.8328  22=0.8514  23=0.8681
24=0.8831  25=0.8965  26=0.9084  27=0.9191  28=0.9285  29=0.9369  30=0.9444  31=0.951
32=0.9569  33=0.9621  34=0.9667  35=0.9707  36=0.9743  37=0.9774  38=0.9802  39=1
springEasingLinear(1.2) first 6: 0, -0.0157, -0.0066, 0.0206, 0.0605, 0.1089
springEasingLinear(-1) first 4:  0, 0.0327, 0.0764, 0.1273
springEasingLinear(0, 0.4) first 10: 0, 0.0661, 0.2322, 0.4509, 0.6807, 0.8898, 1, 1, 1, 1
springEasingLinear(0, 1, 6, 24) (24 stops)
0=0  1=0.0286  2=0.0969  3=0.185  4=0.2802  5=0.3747  6=0.4638  7=0.5449
8=0.617  9=0.68  10=0.7343  11=0.7805  12=0.8195  13=0.8522  14=0.8793  15=0.9018
16=0.9204  17=0.9356  18=0.948  19=0.9581  20=0.9663  21=0.9729  22=0.9783  23=1
```

Normalised snap velocity example: release `v = 600` px/s at `lastAppliedY = 40` → `vn = clamp(600·0.27/40, ±2.5) = 2.5` (clamped from 4.05).

### B.11 Slides geometry and index

| case | expected |
|---|---|
| uniform {offsets [0,1000,2000], base 0, step 1000, count 3}: indexFromPosition(p) for p = -600, 0, 499, 500, 500.0001, 1400, 1500, 1600, 2600 | `0, 0, 0, 1, 1, 1, 2, 2, 2` |
| variable widths 400/600/300, gap 20, viewport 1000 (T): measured offsets | `[-300, 220, 690]`, uniform `false`, positionForIndex(1) = 220 |
| same: indexFromPosition(p) for p = -300, -40, -39, 220, 300, 455, 456, 700 | `0, 0, 1, 1, 1, 1, 2, 2` (midpoint −40 ties → lower index 0; 455 → 1; 456 → 2) |
| positionForIndex(i) on the variable geometry, i = -1, 0, 1, 2, 5 | `-300, -300, 220, 690, 690` |
| slidesScrollProgressAt(p) on {offsets [0,100,400], count 3} (T), p = 0, 50, 100, 250, 400, -50, 500 | `0, 0.25, 0.5, 0.75, 1, 0, 1` |
| uniform? offsets [0,1000,2000.9] / [0,1000,2001] | `true / false` |
| LTR and RTL viewport 1000, three 1000-wide slides (RTL offsetLeft 0, −1000, −2000) (T) | `offsets [0, 1000, 2000], base 0, step 1000, uniform` |
| inset: viewport 468 wide at offsetLeft 476, slides at 476/944/1412 width 468, shared offsetParent (T) | `offsets [0, 468, 936], step 468; index(0)=0, index(200)=0, index(468)=1, index(936)=2` |
| DOM test (T): uniform track width W, scrollLeft 1.6W / 1.4W | `active index 2 / 1` |

### B.12 Zoom session (T, zoom-session.test.ts; minZoom 1, maxZoom 8, zoomStep 2)

| scenario | expected |
|---|---|
| `zoomIn()` at 1 | phase discrete, committed zoom 2, 33 keyframes (from + 31 + to), first keyframe zoom 1, last 2 |
| second `zoomIn()` at 75 ms of the first | committed zoom 4; first keyframe = live zoom ∈ (1, 2); first-step fraction larger than the cold curve's (carried velocity) |
| waiters across a mid-flight retarget | flushed exactly once, at the final finish |
| `zoomOut()` mid-flight | committed zoom 1; first keyframe ≈ live zoom |
| reduced motion `zoomIn()` | committed zoom 2, phase idle, no animation |
| `applyPinchPan(2, {2, 0, 0, cx 0}, {60, 0}, touch)` (overflowing ±100) | `{2, 30, 0}` |
| `applyPinchPan(4, {2, 0, 0, cx 0}, {40, 0}, touch)` | `{4, 10, 0}` |
| letterboxed both axes, `applyPinchPan(1, …, {80, 40}, touch)` | `offsets {0, 0}` |
| asymmetric y (viewport 0..400, stage centre 180, content 200): pinch 1.5 → 2 → 2.5, centroid y 0 | `offsetY 10, 10` (home at fit) then `10` at 2.5 (rebased, not 0) |
| same with origin and centroid y = 40 | `10 at 2; 10 + 40/2.5 − 40/2 = 6 at 2.5` |
| `setDragging(true)` then replacePose({2.5, 0, 0}) and applyPinchPan(2.5, origin {2.5, 0, 0}, {0, 0}, touch) | `offsetY 0` (rebase cleared) |


---

## Appendix C — Corrections to research

Each claim below was checked against the TypeScript source (and, for numbers, by executing it). The source wins.

| # | Report | Claim | Correction (source) |
|---|---|---|---|
| C1 | r02 §9 | "Navigating away does not explicitly reset zoom; zoom state survives while the slide's content stays mounted (within preload)." | Wrong. Every mounted Zoom engine runs `replacePose({minZoom, 0, 0})` on **every** active-index change because `activeIndex` comes from the lightbox context (lightbox-zoom-runtime.tsx:55, :285-289). Zoom never survives navigation (GES-130(c)). |
| C2 | r05 §1, r04 §1 | Auto maxZoom = natural/container ratio once the image is detected. | Incomplete: the same reset effect runs after the detection effect and sets the image dimensions to unknown, so auto maxZoom is 4 after mount/navigation until the next image load or wrapper DOM mutation (lightbox-zoom-runtime.tsx:141-169, :285-289). Added as a quirk (GES-301); needs live confirmation (GES-V9). |
| C3 | r04 §7 | Double-tap commit: "setDragging(false), setZooming(true), then whenZoomAnimationSettled(runDoubleTap)". | `setZooming(true)` runs *inside* the deferred callback, immediately followed by `setZooming(false)` (use-zoom-gestures.ts:698-711). The double-tap branch also returns before momentum/commit/tracker clearing. |
| C4 | r06 §7 | Zoom snap 6×→4× "t ≈ 0.31 s ≈ 19 frames". | The fixed-step semi-implicit Euler takes **31** frames (durationMs 533.33, last zoom 4.000947674) — the closed-form estimate does not apply to the discrete integrator (Appendix B.7). |
| C5 | r06 §7 | Pan coast from v0 = 800: "≈ 246 px, ≈ 1.31 s". | 239.79 px, 79 frames (1.317 s) in an unbounded range (Appendix B.6). |
| C6 | r06 §10 | Hermite overshoot "≈ 0.14815·m0 of the delta … ≤ 59.3 %"; example 1.8→2 at vZoom 8 "max ≈ 2.0296". | The base term is < 1 where the carry term peaks; the true maximum at m0 = 4 is `s = 28/27` (3.7 % overshoot) at t = 2/3. 1.8→2 at vZoom 8 peaks at **2.007385254** (path[20]). r20's 2.007407 is also slightly off. |
| C7 | r20 §3 | `computePullTransform(0, 300)` y = 118.139538. | y(300) = **110.1498002**; 118.1395376 is y(500). |
| C8 | r20 §3 | Spring stops listed as the pull snap-back easing. | Those are the test vectors for the function's default `settle = 6`. Pull uses `settle = 7.5` (use-pull-to-dismiss.ts:32, :328); its stops are in Appendix B.10. |
| C9 | r20 §5 | `zoomIn()` bake has "32 path + 2 = 34" keyframes. | `bakeDiscreteZoomPath` emits 31 intermediate poses (i = 1..31), so 33 keyframes (gesture-math.ts:982). |
| C10 | r02 §4 | `scrollendReliable = 'onscrollback' in window && !isFirefox()`. | `'onscrollend' in window && !isFirefox()` (lightbox-slides.tsx:572). |
| C11 | r02 §2 | Empty geometry `step: clientWidth`. | `clientWidth \|\| 1` throughout measurement (lightbox-slides-geometry.ts:66). |
| C12 | r02 §6, r08 §8 | "Mouse wheel therefore never pulls" / "classic mouse wheel". | Only true where the engine reports `deltaMode != 0` (Firefox). Chromium and WebKit report mouse notches in pixels (deltaMode 0), so vertical notches do drive the wheel pull there (GES-853). |
| C13 | r02 §7 | "A single flick/fling advances at most one slide" stated as a fixed rule. | That is the `scroll-snap-stop: always` contract, but the reference point (gesture start vs release) and the target choice are engine-defined; ramka has no code for it. Specified as [BROWSER-EMULATED] with validation (GES-153, GES-V4). |
| C14 | r06 §9 | `panSpring` wiring "mouse {480,44} for mouse/touch release? — …". | Mouse/pen release → {480, 44}; touch release → {210, 30}; keyboard → {480, 44} with friction 5; 2→1 lift and snapToBounds → {480, 44} (zoom-session.ts:576-577, :564-574, :604). |
| C15 | r04 §8 / r05 §6 | `snapToBounds` "no-op while an rAF snap is live and a finger is dragging; no-op when zoom already in range and no rAF snap". | Correct, but note it only checks zoom — out-of-range *offsets* with zoom in range are not snapped by it; the release path relies on `momentumPan` (which arms for out-of-range offsets) instead (use-zoom-gestures.ts:737-751). |
| C16 | r05 §9 | Engine pose `animating = phase != idle` drives `will-change`. | Correct; but `tracking` also counts as animating, so the wrapper stays promoted during drags (visual only). |
| C17 | r04 §15, r06 | Haptics "10 ms tick on a perceptible zoom snap-back". | Correct for Android Chrome only; `navigator.vibrate` is absent on macOS/iOS browsers, so the reference platforms produce no haptic (GES-760). |
| C18 | r07 §4.6 | Discrete identity early-out "forces phase idle … silently ends a tracking phase". | Correct and required; additionally it compares the *matrix* form, so two poses with equal `z·x` but different decimal serialisation are equal in the port (GES-003). |

All other spot-checked constants, thresholds and state transitions in r02, r04–r08 and r20 matched the source.

---

## Appendix D — Risks and open questions

**Open questions for the owner**
- **Q1 — Reference engine.** ramka's carousel physics, slop, overscroll, trackpad pinch path and lock-release timing differ between Safari and Chrome. Which engine is "ramka" for the web target? Default in this spec: WebKit profile everywhere (GES-006).
- **Q2 — Lock release timing on WebKit.** Safari versions without `scrollend` release the navigation lock 140 ms after motion stops; newer Safari may release at rest. Emulate which?
- **Q3 — Haptics.** Parity with macOS/iOS browsers means no haptic; a native app could add one. Keep parity (default) or add?

**Top risks**
- **R1 — Carousel physics are not in ramka's source.** Snap target choice, fling projection, snap curves, slop and rubber-band are engine behaviour (GES-150–156). Exact parity requires measurement (GES-V3/V4/V5) and per-profile tuning; Rune's built-in scroll viewport (fixed decay 2.002, no snap) cannot be reused, so a custom scroller is required.
- **R2 — Event-propagation model.** ramka depends on DOM bubbling, capture, stopPropagation, implicit touch capture, missing mouse capture and pointercancel on native-scroll takeover. Rune presses do not bubble and capture one target. The port needs a raw-event gesture arbiter that reproduces GES-200–209 exactly; getting the claim/cancel timing wrong changes tap, double-tap and pull outcomes.
- **R3 — Clock and timestamp fidelity.** Double-tap (300 ms), velocity windows (100 ms), stale pointers (500 ms), wheel gaps (50/90/120 ms) and spring stepping use event timestamps and the frame clock. Using handler-time instead of input timestamps, or coalescing events, changes outcomes. Rune must expose per-event timestamps on every platform (macOS, web) and the momentum phase of scroll events.
- **R4 — Animation sampling semantics.** Catch/retarget logic samples baked paths at the animation's frame time with linear keyframe interpolation (component-wise for settles, matrix for discrete). A GPU-side animation that cannot be sampled analytically from the CPU breaks interruption parity (GES-403–409).
- **R5 — Native trackpad mapping.** Safari `GestureEvent.scale` and Chromium's synthetic ctrl+wheel must be reproduced from NSEvent magnify/scroll events; the cumulative-scale formula is best-known, not verified (GES-633, GES-V7). Line-delta conversion (40 px) affects wheel pull and zoomed pan (GES-161).
- **R6 — Quirk parity.** Several required behaviours look like bugs (auto maxZoom fallback after navigation, render-prop offsets stale during pans, 2-keyframe fallback sampler mismatch, wheel pull inert after a refused close, buttons enabled state flipping at animation start). Implementers must not "fix" them.
- **R7 — Float semantics.** JS rounding, `Math.sign(-0)`, exact-equality control flow and libm differences can flip branches (GES-003); the Appendix B tolerances assume operation order is preserved.
