# Pull-to-dismiss — exact behavioral spec (ramka)

## 0. Wiring

`Lightbox.Content` renders `<PullRuntime>` (lazy chunk) as an invisible sibling when `pullToClose` (default `true`) and mounted; it passes `open`, `contentRef`, `backdropRef` (optional `Lightbox.Backdrop`), `activeItemRef` (active `Lightbox.Item`), `destinationMorphElementRef` (Stage `morphRef`), `stageRef` (`Lightbox.Stage`), `getZoom()` (zoom of the *active* slide, `1` if none), `onClose` = `setOpen(false,{focusVisible:false})`, `isScrollingRef` (`Lightbox.Slides` fling lock), `slidesViewportRef` (`lightbox-content.tsx:240,414-439`). Chunk loads on first mount with the flag on; failure is non-fatal (warn in dev, gesture absent) (`lightbox-pull-loader.ts:12-36`, `lightbox-content.tsx:250-268`). Hook: `use-pull-to-dismiss.ts:161-863`.

## 1. Constants (all exact)

| name | value | cite |
|---|---|---|
| `DIRECTION_LOCK_DISTANCE` | 6 px (Euclidean) | :24 |
| `DISMISS_DISTANCE` | 100 px | :25 |
| `DISMISS_VELOCITY` | 400 px/s | :26 |
| `SNAP_DURATION` | 270 ms | :27 |
| `SNAP_DAMPING` ζ | 1 (critical) | :31 |
| `SNAP_SETTLE` | 7.5 (ω = 7.5 rad/unit p) | :32 |
| `SNAP_EASING_FALLBACK` | `cubic-bezier(0.33, 1, 0.68, 1)` | :36 |
| `MAX_SNAP_VELOCITY` (normalized) | 2.5 | :39 |
| `MIN_SCALE` | 0.85 | :40 |
| `VELOCITY_SAMPLES` | 5 | :41 |
| `PULL_DAMP_TRAVEL_RATIO` | 1.2 | pull-math.ts:12 |
| `PULL_DAMP_X_TRAVEL_RATIO` | 0.5 | pull-math.ts:21 |
| wheel `WHEEL_IDLE_END` | 90 ms | :597 |
| wheel `WHEEL_STREAM_GAP` | 50 ms | :601 |
| `MIN_WHEEL_EVENTS` | 3 | :605 |
| `WHEEL_CROSS_AXIS_RATIO` | 2 | :609 |
| `WHEEL_CROSS_AXIS_FLOOR` | 4 px | :610 |
| spring easing samples | 40, rounded to 4 dp | pull-math.ts:141-186 |

CSS var names (written on Content **and** Backdrop): `--lightbox-pull-progress`, `--lightbox-pull-snap-duration`, `--lightbox-pull-snap-easing` (`lightbox-css-vars.ts:14,22,29,46-56`). Attributes: `data-pulling`, `data-pull-snapping`, `data-pull-dismissing` (`lightbox-data-attributes.ts:54-68,77-80`).

## 2. Touch state machine

Refs: `pointerId` (null = idle), `direction ∈ {none,vertical,horizontal}`, `isPulling`, `velocityHistory[]`, `dragTarget`, `animation` (snap-back WAAPI), `lastAppliedY` (last **damped** y).

**pointerdown** (listener on Content, bubbling) — all guards must pass, in this order (`:447-488`):
1. `pointerType === 'touch'` (mouse/pen ignored, :449).
2. no gesture already active (`pointerId !== null` → ignore, :450).
3. `isScrollingRef.current` false (:452).
4. if `stageRef` set: `stage.contains(target)` (:459-460).
5. target not inside `PULL_IGNORED_TARGET_SELECTOR` (:49-68): `a[href], button, input, select, textarea, label, summary, [contenteditable]:not([contenteditable="false"]), [role=button|link|menuitem|option|switch|tab|checkbox|radio|slider], [data-ramka-no-pull]`. Letterbox / empty Stage / decorative chrome **do** pull.
6. `resolveDragTarget()` non-null: Stage `morphRef` else active item (:190-192).
7. `getZoom() <= 1` (:472) and Content lacks `data-zooming` (:473).
Then: cancel any in-flight snap-back animation + `clearTransform()` (:476-480); set `pointerId`, `startX/startY = clientX/Y`, `direction='none'`, `velocityHistory=[{y:clientY,t:timeStamp}]`.

**pointermove** (same pointer id):
- Abort if `getZoom()>1 || content.hasAttribute('data-zooming')`: if pulling → `snapBack()` (velocity 0) then `cleanup()` (:493-500).
- `dx = clientX - startX`, `dy = clientY - startY`.
- If `direction==='none'`: `axis = resolveDragAxis(dx,dy,6)`. `none` → return (no state change). `horizontal` → `cleanup()`, return (gesture dead; no attributes, no transform). `vertical` → **re-anchor**: `startX=clientX; startY=clientY; dx=dy=0` (:519-522).
- If not vertical → return.
- First vertical frame: `isPulling=true`, set `data-pulling` on Content and Backdrop, `content.setPointerCapture(pointerId)` (:528-533).
- Push `{y:clientY,t:timeStamp}`; if `history.length>5` shift (:536-540).
- `applyTransform(dx,dy)` — note the lock frame writes `translate(0px, 0px) scale(1)`.

**pointerup** (:545-570): `deltaY = clientY - startY` (from the **re-anchor**, so ~6 px activation travel is absorbed), `velocity = computeVelocity()` (over retained history, excluding the up position). `cleanup()` (does not clear `dragTarget`). If `!wasPulling` → nothing (tap). Else dismiss decision (§6): dismiss path or `snapBack(velocity)`.

**pointercancel** (:572-579): if pulling → `snapBack()` with velocity 0.

**touchmove** (`passive:false`, :584-590): `preventDefault()` only when `pointerId !== null && direction==='vertical' && event.touches.length===1`. Pre-lock and horizontal gestures stay native.

**cleanup** (:247-254): `pointerId=null`, `direction='none'`, history=[], `isPulling=false`; leaves `dragTarget` for `snapBack`/`clearTransform`.

No top-edge/scroll-position gate at all; no first/last slide restriction; direction sign free (up or down both dismiss).

## 3. Transform math (`pull-math.ts:45-68`)

Inputs raw `dx,dy` from the anchor (CSS px), `D=100`, `minScale=0.85`.

```
aY   = |dy|
maxY = D * 1.2                      // 120
dampedAbsY = maxY * (1 - exp(-aY / maxY))
y    = sign(dy) * dampedAbsY
f    = aY > 0 ? dampedAbsY / aY : 1 // damp factor, ≤1
maxX = D * 0.5                      // 50
x    = sign(dx) * maxX * (1 - exp(-(|dx| * f) / maxX))
progress = min(aY / D, 1)           // RAW distance, not damped
scale    = 1 - progress * (1 - minScale)   // = 1 - 0.15*progress
```
Applied as inline `transform: translate(${x}px, ${y}px) scale(${scale})` on the drag target only (no transform-origin set → default 50% 50%; translate first, then scale about the element's own centre) (`:263`). Content itself is never transformed.

Reference values: `dy=5 → y=4.90`; `dy=100 → y=67.85`, `scale=0.85`, `progress=1`; `dy→±∞ → y→±120`; `dx=10,dy=−40 → x≈7.82`; `dx→±∞` (any dy) → `x→±50`. Both curves are monotonic, never reverse, never overshoot their ceilings. `progress=1` for all `|dy| ≥ 100` (raw). `(0,0) → (0,0,1,0)`.

`--lightbox-pull-progress` = `String(progress)` on Content and Backdrop on **every** applied frame (`:269-271`). The library defines **no** opacity/scale-of-backdrop curve; it only publishes progress. Presets map it e.g. `opacity: calc(1 - var(--lightbox-pull-progress,0) * 0.6)` (0.75 twitter, 0.85 neighbours) with `transition: none` while `[data-pulling]` (docs CSS, `lightbox-backdrop.tsx:52-57`). Native port: keep the progress contract, not a curve.

## 4. Velocity (`pull-math.ts:71-78`)

`v = ((last.y - first.y) / (last.t - first.t)) * 1000` px/s over the retained ≤5-sample window; `0` if `<2` samples or `dt===0`. Samples use event `timeStamp`. Because the window starts at the pointerdown sample, a gesture with ≤4 moves includes pre-lock travel in `v`.

## 5. Dismiss decision (`pull-math.ts:93-101`)

`sameDirection = (dy>0 && v>0) || (dy<0 && v<0)`; `dismiss = |dy| >= 100 || (|v| >= 400 && sameDirection)`. Fast flick toward the start (opposite sign) never dismisses. Distance uses the raw release `dy` from the lock anchor.

## 6. Dismiss handoff (no release animation)

On dismiss (`:556-566`), in this order: set `data-pull-dismissing` on Content; remove `data-pulling` from Content and Backdrop; `dismissedTargetRef = dragTargetRef`; `dragTargetRef = null`; `onClose()`.

The item **keeps** its inline `translate(...) scale(...)` and the pull-progress var keeps its last value. The close morph names the same element (`destinationMorphElementRef` ?? active item) and captures the live, already-translated/scaled pose as the View-Transition *old* snapshot, then animates to the trigger (`use-view-transition-morph.ts:1075-1145`, default preset 360 ms `cubic-bezier(0.44,0.58,0,1)`, `vt-timing.ts:153`). So: **the item stays exactly where the finger left it and the close morph animates from that pose to the trigger — there is no separate release spring, no distance-based extra travel on dismiss.** `data-pull-dismissing` keeps gesture-hidden chrome hidden through the fade; progress stays stale so the backdrop does not jump back to opaque (`:557-560`, `lightbox-data-attributes.ts:62-63`).

Leftover state is cleared on the **opening edge** only, in a layout effect while `open` (`:433-436` `resetDismissState`): clears `wheelDismissed/wheelTail`, unlocks slides, clears the dismissed element's inline transform, removes `data-pulling|data-pull-snapping|data-pull-dismissing` and the three vars from Content+Backdrop (`:403-421`). Never on the closing edge. Mount also runs it once (`:445`). Effect cleanup cancels any animation and `clearTransform()` (`:828-842`).

## 7. Snap-back (`:294-394`)

Called with `velocity` (0 for pointercancel / zoom-abort / wheel / no-target).

1. `releaseY = lastAppliedY` (damped displayed y, signed).
2. `prefersReducedMotion = matchMedia('(prefers-reduced-motion: reduce)').matches`; `duration = reduced ? 0 : 270` (:305-307).
3. `normalizedVelocity = (duration>0 && |releaseY|>1) ? clamp(v * (duration/1000) / releaseY, -2.5, 2.5) : 0` (:315-318). Sign convention: positive = still moving away from rest → follow-through.
4. `snapEasing = CSS.supports('transition-timing-function','linear(0, 1)') ? springEasingLinear(vn, 1, 7.5) : 'cubic-bezier(0.33,1,0.68,1)'` (feature test once, :101-104, :327-329). "Easing rejects at `animate()`" also falls back (:365-370).
5. Publish on Content+Backdrop: `--lightbox-pull-snap-duration: '${duration}ms'`, `--lightbox-pull-snap-easing: snapEasing`, remove `data-pulling`, add `data-pull-snapping`, set `--lightbox-pull-progress: '0'` (:336-343). If there is no drag target: drop `data-pull-snapping` and return (:345-351).
6. Capture `currentTransform` string; **clear** the inline transform (so the underlying computed style is clean when the animation ends); animate keyframes `[{transform: currentTransform}, {transform: 'translate(0, 0) scale(1)'}]` with `{duration, easing}` (:353-372).
7. On `finished`: cancel, clear `animationRef`/`dragTarget`, remove progress/duration/easing vars and `data-pull-snapping` from both (:374-388). On cancel: no cleanup (a new gesture already did it).

Spring easing (`pull-math.ts:141-186`): `ω = 7.5`, `s(p) = exp(-7.5p) * (1 + (vn + 7.5)p)`, `e(p) = 1 - s(p)`; stops for `i=0..38` at `p = i/39` are `min(round(1-s(p),4), 1)`, final stop literal `1`; output `linear(a, b, …)` with 40 stops. `s'(0) = vn`, so `vn>0` makes `e` dip **below 0** (item continues outward past the release pose, i.e. WAAPI extrapolates the keyframe interpolation) and it never exceeds 1 (no overshoot past rest). `vn=0` → monotone ease-out, no dip. `ln=0` → zero-duration instant reset with `--lightbox-pull-snap-duration: 0ms`.

## 8. Trackpad wheel path (`:592-811`)

Listener: `el.addEventListener('wheel', handleWheel, { passive: true })` on Content — **never** `preventDefault` (:818-826, enforced by option). State: `wheelDir ∈ {none,vertical,horizontal}`, `wheelPullX/Y`, `wheelCount`, one shared idle-timer slot, `wheelDismissed`, `wheelTail`, `wheelLockedByScroll`, `lastWheelTime`, slides-lock `{viewport, overflowX}`.

Per event, in order:
1. `gap = timeStamp - lastWheelTime`, update it.
2. If `wheelDismissed` → `scheduleSlidesUnlock()`, return (:696-699).
3. `deltaMode !== 0` (line/page = classic mouse wheel) → return (:702). Mouse wheel therefore never pulls.
4. `getZoom()>1 || data-zooming` → return; `pointerId !== null` (touch pull active) → return; `ctrlKey` (pinch intent) → return (:704-706).
5. If `stageRef` set and target outside Stage → return (:710-712).
6. If `wheelTail` (previous snap-back's tail): re-arm tail (50 ms) and return (:718-721).
7. If `isScrollingRef.current && wheelDir!=='vertical'`: latch `wheelDir='horizontal'`, `wheelLockedByScroll=true`, refresh idle, return — a mid-swipe vertical turn can never pull (:727-732).
8. If `wheelLockedByScroll` (scrollend fired but stream may still flow): if `gap < 50` refresh idle and return; else clear latch, `wheelDir='none'` (:736-743).
9. If `wheelDir==='none'`: `axis = wheelAxis(dx,dy)` (`none` if both 0; horizontal only if `|dx| > |dy|` strictly, ties vertical, `pull-math.ts:107-110`). `horizontal` → `wheelDir='horizontal'`, refresh idle, return (native scroll keeps working). Vertical → if no drag target, latch horizontal and bail; else cancel any snap-back + `clearTransform()`, take `dragTarget`, `wheelDir='vertical'`, `lockSlidesScroll()` (viewport `overflowX='hidden'` unless it carries the SSR-shift attribute; remembered inline value restored later, :230-245), zero accumulators, set `data-pulling` on Content+Backdrop. **The deciding event is then processed in the same call** (falls through).
10. If `wheelDir!=='vertical'` → refresh idle, return.
11. Cross-axis filter: if `|dx| > 2*|dy| && |dx| >= 4` → return **without** refreshing idle and without counting (:791-796).
12. `scheduleWheelIdle()` (90 ms → `finishWheel(false)`), then `wheelPullX += -dx; wheelPullY += -dy; count += 1; applyTransform(wheelPullX, wheelPullY)` — natural-scroll sign, so fingers-down is +Y; the same damping/scale/progress formulas as touch, driven by accumulated raw deltas (:798-806).
13. If `|wheelPullY| >= 100 && count >= 3` → `finishWheel(true)` immediately (:808-810).

`finishWheel(dismissNow)` (:624-657): read `wasVertical`, `pulledY`, `count`; `resetWheel()` (dir/x/y/count/lockedByScroll/timer); if not vertical → return. `shouldDismiss = (dismissNow || |pulledY| >= 100) && count >= 3`. Dismiss → `wheelDismissed=true`, set `data-pull-dismissing` on Content, remove `data-pulling` (Content+Backdrop), `dismissedTargetRef=dragTarget`, `dragTarget=null`, `onClose()`, `scheduleSlidesUnlock()` (90 ms). Else → `armWheelTail()` (tails ignored until a 50 ms gap; releases the slides lock) then `snapBack()` **with velocity 0** — the wheel path has no velocity component and never a follow-through dip.

Notes: dismiss distance is the raw accumulated 100 px; the 3-event minimum blocks a single large mouse-wheel notch; a pull that reaches 100 px with only 2 events and then idles snaps back (count gate). Wheel works over interactive controls (no ignored-target selector on this path). Wheel state resets per 90 ms idle; only one vertical sequence at a time (a horizontal latch swallows the rest of that stream, incl. the vertical turn, until 90 ms idle). `wheelDismissed` is cleared **only** by `resetDismissState` (open edge/mount) — if the close is refused (controlled `open`), the wheel gesture stays inert until reopen, while touch pull still works.

## 9. Interruptions & interplay

- New touch down or new vertical wheel while a snap-back animation runs: `animation.cancel()`, `clearTransform()` (drops inline transform, all three vars, `data-pulling|data-pull-snapping`) then the new gesture starts from 0 (:476-480, :764-768).
- Zoom mid-pull: abort → snap-back with v=0. Zoom gestures abort while `data-pulling` is present (`use-zoom-gestures.ts:343,493`); taps are not counted as taps while `data-pulling || data-pull-dismissing` (prevents false double-tap; `:671-676`).
- Zoomed-in (`getZoom()>1`) or `data-zooming`: pull is completely blocked, at any pan offset — **no top-edge condition exists**.
- `Lightbox.Slides` fling (`isScrollingRef`, true until `scrollend`): blocks touch activation and latches wheel sessions horizontal. Not set for non-Slides lightboxes.
- Presses on ignored controls: the pull never starts; a separate containment layer cancels those vertical touchmoves so iOS doesn't expand the URL bar (`lightbox-content.tsx:270-279`).
- RTL: no effect on pull; `dx` is raw screen-space X, no `dir` sign flip. No index/loop logic.
- Reduced motion: snap-back duration 0 ms; vars published as `0ms` so consumer fades are instant in lockstep.

## 10. Browser-specific behaviour needing native equivalents

| TS mechanism | Observable behaviour to reproduce |
|---|---|
| WAAPI `element.animate` + `linear()` easing | Same 270 ms spring curve on the transform; native must evaluate the formula in §7 per frame (or bake the 40-stop table with linear interpolation between stops). Keyframe A = exact transform string at release, B = identity; easing may be <0 (overshoot outward) and never >1. |
| `linear()` support test | Pre-2024 Safari uses the static `cubic-bezier(0.33,1,0.68,1)` for both item and published var so they never disagree. Native: always use the spring. |
| `setPointerCapture` on Content | All later moves/up of that finger are delivered to Content even over other elements. |
| `touchmove` `preventDefault` after vertical lock | Native scroll/chrome-pull suppressed only after lock; before lock the browser may still start a scroll. |
| Passive wheel + `overscroll-behavior: contain` on Content (a scroll container with `overflow:hidden`) | Wheel is never cancelled; page-behind protection comes from the browser latching the whole gesture (momentum included) to Content's contained chain. Native port: consume/ignore wheel deltas during a dismiss so residual momentum cannot scroll the page or restart a pull; no delta ever escapes. |
| View-Transition close | Old snapshot = the pulled pose; morph to trigger rect over the preset clock (default 360 ms). Native: close animation starts from the current pulled pose with no reset frame. VT input guard also swallows a wheel tail already flowing at close start (`vt-input-guard.ts:53-61,123-143`). |
| `prefers-reduced-motion` | 0 ms snap-back. |
| `navigator.vibrate` haptics | **Not used by pull** — `triggerHaptic('snap')` (10 ms, `haptics.ts:17-39`) is only called by zoom-session snapbacks (`zoom-session.ts:551,631`). No haptic on pull dismiss or snap-back. |

## 11. Attribute / var lifecycle summary

| moment | Content | Backdrop |
|---|---|---|
| vertical lock (touch) / vertical wheel start | +`data-pulling`, progress each frame | +`data-pulling`, progress each frame |
| releasing under threshold | −`data-pulling`, +`data-pull-snapping`, `--…-snap-duration/easing` set, progress→`0`; all three vars + snapping removed on animation finish | same |
| committed dismiss | +`data-pull-dismissing`, −`data-pulling`, **progress and snap vars kept at their last values**; transform left on the item | −`data-pulling` only (no `data-pull-dismissing`) |
| reopen / remount | all attrs and vars removed, item transform cleared | same |

`Content`'s React style reconciliation re-applies the four imperative chrome vars from the live element so React renders cannot wipe them (`lightbox-content.tsx:17-35,383`).