# Zoom Gesture Recognition — Behavioural Spec

All paths under `packages/ramka/src/lightbox/`. Constants are exported from `gesture-math.ts` unless noted.

---

## 1. Constants & config

| Name | Value | Source |
|---|---|---|
| `minZoom` default | 1 | lightbox-zoom.tsx:113 |
| `maxZoom` auto | `max(naturalW/containerW, naturalH/containerH)`, floored at `minZoom+1`; fallback 4 if unmeasured | gesture-math.ts:304-315, lightbox-zoom-runtime.tsx:128-139 |
| `zoomStep` default | 2 | lightbox-zoom.tsx:115 |
| `wheelSensitivity` default | 100 | lightbox-zoom.tsx:116 |
| `doubleClickDelay` default | 300 ms | lightbox-zoom.tsx:118 |
| `WHEEL_PINCH_END_MS` | 120 ms | use-zoom-gestures.ts:25 |
| `TAP_MOVE_THRESHOLD` | 10 px | use-zoom-gestures.ts:160 |
| `DOUBLE_TAP_DISTANCE` | 50 px | use-zoom-gestures.ts:161 |
| `VELOCITY_WINDOW` | 100 ms | use-zoom-gestures.ts:193 |
| `MOMENTUM_THRESHOLD` | 50 screen px/s | use-zoom-gestures.ts:195 |
| stale-pointer age | 500 ms | use-zoom-gestures.ts:369 |
| `data-zooming` clear delay | 350 ms | use-zoom-gestures.ts:276 |
| `ELASTIC_FACTOR` | 0.2 | gesture-math.ts:25 |
| `RUBBER_BAND_CONSTANT` | 0.28 | gesture-math.ts:34 |
| rubber dimension (touch) | 0.16 × viewport | gesture-math.ts:41 |
| rubber dimension (mouse) | 0.09 × viewport | gesture-math.ts:47 |
| `PAN_PHYSICS_FRICTION` | 3.2 | gesture-math.ts:566 |
| mouse pan spring | k=480, d=44 | gesture-math.ts:590-593 |
| touch pan spring | k=210, d=30 | gesture-math.ts:596-599 |
| zoom-snap spring | k=600, d=49 (ω≈24.4949) | gesture-math.ts:615-618 |
| zoom-snap stop | 0.08 zoom/s, 0.001 zoom units | gesture-math.ts:635-637 |
| pan stop | 12 px/s, 0.08 offset px | gesture-math.ts:1014,1020 |
| discrete zoom | 300 ms, `cubic-bezier(0.42,0,0.58,1)` | lightbox-zoom-runtime.tsx:37, gesture-math.ts:897 |
| pinch gates | 10 px; pan-mode 28 px or 0.14·span; alignment 0.6; min travel 10 px; pan travel 14 px; dominance 1.35 | gesture-math.ts:396-414 |

---

## 2. Listener wiring

- Pointer listeners (`pointerdown/move/up/cancel`) are **bubble-phase, on the Zoom host element only** (`containerRef`); no pointer capture is taken (use-zoom-gestures.ts:938-941). Consequence: mouse drags leaving the host stop panning; touch is implicitly captured by the browser, so touch pans continue outside.
- `pointerup/pointercancel` are additionally listened on `document` in **capture** phase, filtered to pointers already tracked — this finalizes gestures when pull-to-dismiss (which calls `setPointerCapture` on an ancestor) swallowed the element-level up (use-zoom-gestures.ts:946-951).
- `wheel` attaches to `stageElementRef ?? contentElementRef ?? containerRef`, `capture: true`, `passive: !needsNonPassiveWheel` (use-zoom-gestures.ts:977-997). `needsNonPassiveWheel = hasGestureEvent ? (currentZoom > 1 || scrollToZoom) : true` (973-975).
- Safari `gesturestart/change/end` attach to the same host, only when `'GestureEvent' in window && navigator.maxTouchPoints === 0` (1007-1016).
- Physical Ctrl tracking: window `keydown/keyup` in capture phase set `physicalCtrlRef`; `blur` resets it (898-918).
- All gestures are disabled when `disabled` (`!isActive` slide) (934, 978, 1013).

`isScrollingRef` here is `navigationLockedRef` from Slides (lightbox-zoom-runtime.tsx:339). While true, every gesture-start path aborts (see §11).

---

## 3. Pointer state machine (refs)

`activePointers: PointerEvent[]`, `pinchState | undefined`, `hadPinch`, `rebasePanAfterPinch`, `tapCandidate`, `tapStartPos`, `lastWasTap`, `lastTapPos`, `pendingDoubleTap`, `doubleTapFocal`, `lastPointerDown`, `velocityTracker[]`, `wheelPinchRef`, `wheelPinchSnapTimer` (use-zoom-gestures.ts:149-195, 790-793).

### pointerdown (319-473), in order
1. If scrolling → `abortZoomInteraction()`; return (323-326).
2. Ignore if `pointerType==='mouse' && button!==0`, or target not inside `wrapperRef` (332-337).
3. If content has `data-pulling` → abort; return (343-346).
4. If a **primary touch** lands while pointers exist → clear all pointers + pinch state (stale ghost from pull-to-dismiss) (356-361).
5. If the newest tracked pointer is >500 ms old → clear all pointers + pinch state (367-375).
6. If `pointers.length > 0 && zoom <= 1 && !tapCandidate` → return (a second finger mid-swipe never arms zoom) (380-382).
7. If `zoom > 1`: `stopPropagation()`, `catchSettle()`, `setDragging(true)`, `setZooming(true)` (384-392).
8. Arm double-tap:
   `pendingDoubleTap = pointers.length===0 && lastWasTap && (now − lastPointerDown) < doubleClickDelay && tapDist < 50`,
   where `tapDist = hypot(clientX − lastTapPos.x, clientY − lastTapPos.y)` (0 if no previous tap).
   `doubleTapFocal = pendingDoubleTap ? [clientX−rect.left−rect.w/2, clientY−rect.top−rect.h/2] : null` (405-413).
9. `lastPointerDown = now`. If `pointers.length===0` → `tapCandidate=true`, `tapStartPos=down pos`; else `tapCandidate=false` (415-424).
10. Push pointer. If now exactly 2 pointers: if scrolling → abort/return; invalidate taps (`lastPointerDown=0`); if `isZoomAnimating()` → queue `whenZoomAnimationSettled(...)` to arm the pinch later; return. Otherwise `cancelZoomAnimation()`, `stopZoomSnap()`, `setDragging(true)`, `setZooming(true)`, `pinchState = capturePinchOrigin(pointers)`, `hadPinch=true`, `rebasePanAfterPinch=false`, clear velocity tracker (428-472).

`capturePinchOrigin` (217-240): `initialDistance = max(distance(p0,p1), 1)`, `initialZoom = current`, centroid `((x0+x1)/2,(y0+y1)/2)` in **container-center coordinates** (`client − rect.left/top − rect.w/h/2`), origin offsets = current offsets, ids + positions of both pointers, `zoomEngaged=false`.

### pointermove (486-640)
Order: scrolling/pulling → abort/return (489-496). Find `existing` pointer.
Tap invalidation: if `tapCandidate` and `hypot(dx,dy) > 10` → `tapCandidate=false`; and if `zoom<=1 && pointers.length<=1 && !hadPinch && !pinchState` → drop pointers and return (504-519).
Then either two-finger pinch (§4) or single-pointer pan (§6).

### pointerup / pointercancel (642-763)
0. If pointer not in `activePointers` → return (dedupe with document capture) (646).
1. `leavingPinch = pointers.length >= 2` (653-654) → clear `pinchState` (keep centroid velocity samples) (655-660).
2. Clear pointer. If leaving pinch and 1 remains: `startZoomSnap()`, `rebasePanAfterPinch=true` (662-666).
3. If none remain: run release sequence (§8) (668-760).

---

## 4. Two-finger pinch (pointer events)

Each move (524-592):
```
currentDist = distance(p0,p1)
alignment   = cos(Δa, Δb), null if |Δa|<10 or |Δb|<10
{spread, pan} = pinchMotionComponents(origin, now)
             spread = |Δb·û − Δa·û|,  û = unit(origin b − origin a)
             pan    = |(Δa + Δb)/2|
resolved = resolvePinchZoom(...)
```
`resolvePinchZoom` (gesture-math.ts:509-539):
```
spreadDelta = |currentDist − initialDistance|
panIntent   = alignment ≥ 0.6 || (panTravel ≥ 14 && panTravel > spreadDelta·1.35)
gate        = panIntent ? max(28, initialDistance·0.14) : 10
if !engaged:
   if spreadDelta <= gate → { zoom: initialZoom, engaged:false }
   baseline = panIntent ? initialDistance + sign(currentDist−initialDistance||1)·gate
                        : initialDistance
   → { zoom: initialZoom·currentDist/baseline, engaged:true, baseline }
else: zoom = initialZoom·currentDist/initialDistance
```
On first `engaged`, the hook sets `origin.zoomEngaged=true` and **overwrites `origin.initialDistance = baseline`** so all later frames use the frozen baseline (562-565). A decisive pinch (no pan intent) keeps the contact baseline, so the first 10 px of spread lands at once; a pan-intent pinch eats the gate so scale starts at exactly 1 at engage (no pop).

Pan is applied every frame regardless of engagement via `applyPinchPan(resolved.zoom, originPose, centroid, pointerType==='touch')` (566-577).

### applyPinchPan (zoom-session.ts:367-425)
```
stopZoomSnap(); isElasticDrag=false
if settling → catch() at live pose;  if discrete → return
nextZoom = round(elasticClamp(targetZoom, minZoom, maxZoom), 5)   // 20 % linear overshoot
geo = panRange(content, nextZoom, viewport, stageCenter, minZoom)
allowAxis = !overflowAxesOnly || geo.axis.overflows       // touch locks letterboxed axes
dim       = (overflowAxesOnly ? 0.16 : 0.09) · viewportSize / nextZoom
offset_axis = allow ? rubberBandClamp(
                 pinchPanOffset(base.offset, base.focal, base.zoom, centroid, nextZoom),
                 range.min, range.max, dim)
              : range.min          // home/cover offset; rebase saved
pinchPanOffset(o,of,z,c,z2) = o + c/z2 − of/z
```
`base` is the saved `pinchRebaseX/Y` if the axis was previously locked, else the pinch origin (342-365). While locked the rebase stores `{offset: range.min, focal: centroid, zoom: nextZoom}` so the first overflowing frame continues from home instead of the raw origin. `rubberBandClamp(x,min,max,dim) = min − f(min−x)` / `max + f(x−max)`, `f(x) = x·d·0.28/(d+0.28x)` (gesture-math.ts:69-93).

Consequences: at zoom < minZoom both ranges collapse to `{min:0,max:0,overflows:false}` (gesture-math.ts:197-217), so a touch pinch under 1× pins offsets to 0; the image scales about the stage center with only 20 % resistance.

Centroid velocity is pushed to `velocityTracker` (mean screen position, `timeStamp`), trimmed to 100 ms (579-590).

---

## 5. Touch vs mouse pinch differences

- Only pointer events produce the pinch above; `overflowAxesOnly = pointerType === 'touch'` (576). Mouse/trackpad never produce ≥2 pointers.
- Touch: `touch-action` is `none` while `zoom > minZoom`, else `pan-x pan-y` (lightbox-zoom.tsx:395). Letterboxed axes do not pan at all; overflowing axes rubber-band with the 0.16 leash.
- Mouse "pinch" is not possible; desktop zoom is wheel/GestureEvent only.

---

## 6. Single-pointer pan

Branch requires `zoom > 1 && existing` (597):
- `stopPropagation()`; if `pointers.length === 1`:
  - If `isZoomAnimating()` → only refresh the stored pointer, no movement (604-607).
  - If `rebasePanAfterPinch` → clear rebase, `hadPinch=false`, clear velocity tracker, refresh pointer, return (no delta applied) (608-618).
  - Else `changeOffsets((prevX−x)/zoom, (prevY−y)/zoom, overscroll=true, overflowAxesOnly = pointerType==='touch')` (621-626), push sample `{x,y,t}` trimmed to 100 ms (628-634).
- Refresh stored pointer (636).

`changeOffsets` (zoom-session.ts:185-240):
```
if settling → catch();  else if discrete → return
if !overscroll:  hard clamp (used by wheel/keyboard)
if overscroll:
   allowX/Y = !overflowAxesOnly || axis.overflows
   if (!allowX && !allowY) return                       // touch drag on fitting content: nothing
   if first move of this drag: rawOffset = live offsets
   rawOffset -= delta on allowed axes
   next = rubberBandClamp(rawOffset, range.min, range.max, dim)
```
So offset increases as the pointer moves right/down: content follows the finger (`offset += Δpointer/zoom`). Raw (unresisted) movement accumulates across the drag; only the *displayed* value is compressed. Mouse (`overflowAxesOnly=false`) always allows both axes, so a letterboxed axis rubber-bands at 0.09·viewport/zoom.

---

## 7. Double-tap / double-click

No `click`/`dblclick` handler exists; toggling is pointer-based, **committed on the second pointerup**, never on pointerdown (398-404).

Guards at 2nd down: zero existing pointers, `lastWasTap` (previous interaction was a stationary single-finger tap), `now − lastPointerDown < 300 ms`, `tapDist < 50 px` (408-412). On up, commit only if `tapCandidate` survived (moved ≤10 px) and `!hadPinch` and no `data-pulling`/`data-pull-dismissing` (673-684).

Target (gesture-math.ts:545-547):
```
target = zoom > minZoom ? minZoom : min(zoomStep, maxZoom)
```
i.e. a single-level toggle (2×→1×→2×), never cycling through 2/4/8.

Commit (684-712): clear all tap state, `setDragging(false)`, `setZooming(true)`, then `whenZoomAnimationSettled(runDoubleTap)`; `runDoubleTap` calls `changeZoom(target, rapid=false, focalX, focalY)` and `setZooming(false)`. If a discrete zoom is already playing the tap is **queued** until it finishes (never cancels it).

With focal: `projectFocalZoom` keeps the tapped point fixed — `offset' = clamp(offset + focal/targetZoom − focal/fromZoom, range)` (gesture-math.ts:341-379). Zooming out to 1× the range is `{0,0}`, so it lands centred. Without focal the offsets are simply clamped at the target zoom (zoom-session.ts:328-331).

Animation: 300 ms, sampled `cubic-bezier(0.42,0,0.58,1)` (32 samples, keyframe offsets carry the bezier x) (gesture-math.ts:959-1007); interrupted steps carry live zoom velocity as a cubic-Hermite initial tangent, capped at ±4 (970-971).

After a committed double-tap, `lastWasTap=false`, `lastPointerDown=0`, so a third tap starts a fresh pair.

---

## 8. Release: inertia, edge bounce, snap-back

When the last pointer lifts (668-760):
```
wasTap = tapCandidate && !pullActive
wasPinch = hadPinch
hadPinch = false
releaseZoom = getZoom(); oob = releaseZoom<minZoom || releaseZoom>maxZoom
coasting = false
if (releaseZoom > 1 || oob):
   touch = pointerType==='touch'
   fresh = last sample exists && (now − last.t) <= 100
   vel   = fresh ? computeMomentumVelocity(tracker, releaseZoom, 50) : null
   coasting = momentumPan(vel?.vx ?? 0, vel?.vy ?? 0, touch)
if (!coasting && (wasPinch || oob)):
   snapToBounds(); coasting = isSettling()
setDragging(false)
if (!coasting && !isSettling()) commitPose()
tracker = []; setZooming(false)
```
`computeMomentumVelocity` (gesture-math.ts:1027-1043): needs ≥2 samples and `dt>0`; `vScreen = (last−first)/dt·1000`; if `hypot(vScreen) <= 50` → null; returns `vScreen / zoom` (offset-space px/s).

`momentumPan` → `startPanPhysics(vx,vy, touch ? touchSpring : mouseSpring)` (zoom-session.ts:576-577, 454-562):
- Rejects (returns false) when not already snapping, zoom in range, both axes in bounds, and `hypot(vx|0 for non-overflowing axes, vy|0) < 12 px/s` (480-493).
- Cancels any in-flight settle/discrete; carries `vz` if an rAF zoom snap is live.
- Fires `triggerHaptic('snap')` (`navigator.vibrate(10)`) only for a **fresh perceptible** zoom return: `|zoom − clamp(zoom)| > 0.01·bound` (gesture-math.ts:136-151; zoom-session.ts:514-515,551).
- Bakes the whole trajectory offline at 1/60 s (max 720 frames = 12 s, decimated to ≤64 keyframes) and plays it via WAAPI (gesture-math.ts:736-874):
  - zoom: spring k600/d49 seeded `vz = (bound − from)·√600` → pure exponential decay, stop at 0.08 zoom/s and 0.001 zoom.
  - pan: `v *= exp(−3.2·dt); x += v·dt` inside bounds; outside `a = (target−x)·k − v·d; v += a·dt; x += v·dt`; stop at 12 px/s and 0.08 px.
  - letterboxed axes get zero coast velocity (756-757).
  - the last pinch/wheel focal (`lastFocal`) is glued while zoom settles, but only on axes that overflow at rest (767-768, 797-800).
- Reduced motion → instantaneous `replacePose` to the rest pose (517-531).

`snapToBounds` (566-574): no-op while an rAF snap is live *and* a finger is dragging; no-op when zoom already in range and no rAF snap; otherwise `startPanPhysics(0,0)`.

`tracker` is the centroid tracker during a pinch: a 2→0 lift can coast; after a 2→1 lift the first pan sample clears it so pinch spread can never seed a one-finger flick (608-618, 657-659).

---

## 9. Wheel / trackpad

Handler (806-894), in order:
1. `isScrollingRef` → return (passive: native scroll continues) (810).
2. `isZoomAnimating()` (discrete only) → drop wheel-pinch session, `preventDefault` iff `!hasGestureEvent || zoom>1 || scrollToZoom`, `stopPropagation`, return (822-830).
3. `shouldZoom = (ctrlKey && !gestureActive) || scrollToZoom` (834-835).
4. If `shouldZoom && |deltaY| > |deltaX|`:
   - `preventDefault` + `stopPropagation`; `focal = container-center coords`.
   - Trackpad pinch (`ctrlKey && !physicalCtrlHeld`, gesture-math.ts:295-297):
     ```
     if no session: catchSettle(); unconstrained = invertElasticClamp(displayedZoom)
     unconstrained = scaleZoom(unconstrained, −deltaY, wheelSensitivity)
     changeZoom(unconstrained, rapid=true, fx, fy, overscroll=true)
     restart 120 ms idle timer → drop session; if !isZoomAnimating() snapToBounds()
     ```
     `scaleZoom(v,δ,f) = v · min(1+|δ/f|, 2)^sign(δ)` (gesture-math.ts:286-288); `invertElasticClamp` undoes the 0.2 linear compression (111-121).
   - Physical Ctrl+scroll (or ctrlKey during a Safari gesture window): `dropWheelPinchSession(); changeZoom(scaleZoom(zoom,−deltaY,sens), rapid=true, fx, fy)` — **hard clamp, no rubber band, no snap-back** (874-877).
   - Raw `deltaY` is used with no `deltaMode` normalisation (line-mode mouse wheels therefore step 1× sensitivity units).
   - `rapid:true` writes the pose immediately, cancelling any settle/discrete animation (zoom-session.ts:333-337, 296).
5. If `zoom > 1` (not consumed above): `preventDefault` + `stopPropagation`; if `!scrollToZoom` → `changeOffsets(deltaX/zoom, deltaY/zoom)` **without** overscroll → plain hard clamp, 1:1 screen-space pan, no inertia, no rubber band (882-891). With `scrollToZoom` the wheel is swallowed and does nothing else.
6. At `zoom <= 1` with `scrollToZoom=false` the handler falls through untouched (slides/native scroll keep the event).

Zoom rubber-band display value = `round(elasticClamp(target, min, max), 5)`; out-of-range magnitude is `0.2 × overshoot`.

---

## 10. Safari GestureEvent (desktop trackpad pinch)

`gesturestart` (1024-1040): always `preventDefault` (kills native page zoom); if scrolling → return without activating; `gestureActive=true`; if a discrete zoom is playing → `deferredForAnimation=true`, `initialZoom = getZoom()`; else `catchSettle()` and `initialZoom = invertElasticClamp(zoom)`.

`gesturechange` (1042-1065): `preventDefault`; if inactive or scrolling → `gestureActive=false`, return; if `scale` not a number → return; if deferred: ignore while still animating, otherwise rebase `initialZoom = invertElasticClamp(zoom)/max(scale, 1e-6)`; then `changeZoom(initialZoom·scale, rapid=true, cx, cy, overscroll=true)` — zoom elastic, offsets clamped per frame.

`gestureend` (1067-1078): `preventDefault`; if inactive → return; `gestureActive=false`; if deferred → clear and return (never sample the WAAPI mid-flight); else `snapToBounds()`.

While `gestureActive`, ctrl+wheel is not treated as zoom (except `scrollToZoom`).

---

## 11. Interruption, abort, and gating

`abortZoomInteraction` (283-317) — called on pointerdown/move when `navigationLockedRef` (Slide swipe/fling in flight) or `data-pulling`:
```
needsSnap = pinchState || hadPinch || zoom out of range
hadZoomGesture = needsSnap || activePointers.length > 0
clear pointers, pinchState, hadPinch, rebase, taps, pendingDoubleTap, focal,
      lastWasTap, lastTapPos, lastPointerDown, velocityTracker
if hadZoomGesture: setDragging(false); setZooming(false)   // BEFORE snap
if needsSnap: snapToBounds()
```
Clearing dragging first is deliberate so `snapToBounds` upgrades a live rAF snap to a baked settle instead of being skipped (307-316).

Interrupted animations:
- Finger lands on a **baked settle** at zoom > 1 → `catchSettle()` freezes at the live pose (389-390; zoom-session.ts:159-165).
- New pinch: `cancelZoomAnimation()` + `stopZoomSnap()`; `initialZoom` anchors to the current, possibly mid-snap, zoom (464-468).
- Pinch while **discrete** zoom plays: queued via `whenZoomAnimationSettled`, re-checking `pts.length===2 && !pinchState && !scrolling` (447-459).
- Pan move while discrete: samples absorbed, no movement; resumes when it settles (604-607).
- `setPose` during a settle catches it; during discrete it cancels and enters tracking (pose-controller.ts:279-298).

`data-zooming` is set on the dialog element on pinch arm / pan at zoom>1 / double-tap; cleared 350 ms after the last `setZooming(false)` so pull-to-dismiss stays blocked through the 300 ms WAAPI (260-280). Pull-to-dismiss bails when `getZoom() > 1` or `data-zooming` is present (use-pull-to-dismiss.ts:472-473, 493).

Reduced motion: `matchMedia('(prefers-reduced-motion: reduce)')` read once at mount; settles, discrete zooms, zoom snap-back and keyboard pan become instant pose writes (lightbox-zoom-runtime.tsx:62-63; pose-controller.ts:337-345,445-455; zoom-session.ts:517-531). Recognition thresholds are unchanged.

---

## 12. Cursor / touch-action / attributes

- Host element style: `touchAction: zoom > minZoom ? 'none' : 'pan-x pan-y'`; `cursor: dragging ? 'grabbing' : zoom > 1 ? 'grab' : undefined`; `userSelect: none` (lightbox-zoom.tsx:395-397).
- `data-dragging` on the host when `dragging` (84-85) — set true on pan/pinch start, false on release.
- `data-zoom` when `zoom > 1` (84).
- `data-zooming` on Content/dialog (see §11).

---

## 13. Pan → slide-swipe handoff

There is **no edge handoff while zoomed**. At `zoom > 1` the Zoom surface sets `touch-action: none`, stops propagation of `pointerdown`/`pointermove`, and consumes all motion into offsets with rubber-banding; the scroll container therefore never sees the gesture. Dragging past the cover edge stretches (0.16 touch / 0.09 mouse leash) and springs back on release — it never pages.

Handoff occurs only once zoom is back at rest:
- Slides' own touch pre-lock arms only when `getZoom() <= 1 + 1e-6` (lightbox-slides.tsx:666, 704), and its scroll listener locks on the first real `scroll` (639-651).
- Pull-to-dismiss requires `getZoom() <= 1` and no `data-zooming` (use-pull-to-dismiss.ts:472-473).
- At `zoom == minZoom` the Zoom surface no longer consumes pointer events, `touch-action` is `pan-x pan-y`, so the next touch becomes a native scroll-snap swipe (horizontal) or pull (vertical).

A pinch/double-tap that returns to 1× ends with the finger lifting; the *next* gesture pages. In-flight zoom snap-backs do not transfer to the scroller.

---

## 14. Native pinch guard (`use-native-pinch-guard.ts`)

Mounted for the whole time the lightbox is mounted, **on `document`** (29-31) so it also covers the `visibility:hidden` open transition (8-18).

- `touchmove` (non-passive): `preventDefault()` if `event.touches.length > 1` **or** `pinchGestureActive` (34-41). `pinchGestureActive` becomes true on any `touchstart` with >1 touches and clears only when `touchend/touchcancel` reports 0 touches (42-47). This kills native page pinch and the leftover-finger gallery scroll after a pinch.
- If `'GestureEvent' in window`: `preventDefault` on document `gesturestart` and `gesturechange` only (58-61).
- Else: non-passive document `wheel` that `preventDefault`s only when `ctrlKey` (63-66) — i.e. block browser ctrl+wheel zoom but leave ordinary wheel scrolling intact.
- Everything is removed on unmount (69-81).

Note the intentional division: the guard only cancels browser defaults; per-Zoom handlers still perform the zoom.

---

## 15. Browser-specific parts needing native equivalents

| Web mechanism | Observable behaviour to reproduce |
|---|---|
| `touch-action: none` at zoom>1 (lightbox-zoom.tsx:395) | The scroll/pager must not receive any touch while zoomed; all single-finger motion goes to pan. At rest, horizontal drags page and vertical drags pull. |
| Native scroll-snap in `Lightbox.Slides` + `scrollend`/idle-fallback lock (lightbox-slides.tsx:532-769) | Swipe advances ≤1 slide, navigation gated while the fling is in flight; zoom gesture starts are dropped while locked. A native port needs an explicit "pager busy" flag fed into zoom gesture gating. |
| Safari `GestureEvent` (1024-1078) | Trackpad pinch = multiplicative unconstrained scale (`initialZoom·scale`) with 20 % elastic overshoot and snap-back on lift. |
| Synth `ctrlKey` wheel with no Control keydown (295-297) | Distinguish trackpad pinch (rubber-band + 120 ms idle snap) from physical Ctrl+scroll (hard clamp, no snap). Native equivalent: track modifier-key state separately from the scroll event's modifier flag. |
| WAAPI keyframe playback of baked physics (pose-controller.ts:317-419,426-534) | Release motion must be a single compositor-owned, time-parameterised curve; live pose must be analytically recoverable at any interrupt point for velocity carry-over. |
| Implicit touch pointer capture vs. no mouse capture | Touch pan continues outside the surface; mouse pan stops when leaving it. |
| `navigator.vibrate(10)` haptics (haptics.ts:17-20) | 10 ms tick on a perceptible zoom snap-back only (>1 % of the bound). |

---

## 16. Edge cases checklist

- Second finger landing after a 1× finger has moved >10 px: ignored entirely (380-382, 504-519).
- Two-finger slides never scale until the 28 px/0.14·span pan gate is exceeded; until then zoom stays exactly `initialZoom` while pan follows the centroid.
- Touch pinch/drag at 1× on fitting content: no offset change at all (`allowX/Y` both false → early return, zoom-session.ts:204-207).
- Mouse drag is impossible at exactly `zoom == 1` (branch requires `zoom > 1`).
- Zoom out below 1× during touch pinch: offsets pinned to 0; on release, snap-back + haptic if overshoot is perceptible.
- A quick swipe beginning within 50 px/300 ms of a tap does not zoom (commit requires a stationary second tap).
- A tap during a discrete zoom still counts as tap 1; the second tap queues.
- Wheel input during a discrete zoom is fully swallowed (and `preventDefault`ed when the listener is non-passive).
- Wheel pan never coasts and never rubber-bands; pinch/wheel-zoom and flick releases do.
- Stale-tracked pointers (>500 ms) or a new primary touch reset pinch state so a ghost finger cannot form a phantom pinch.
- `pointercancel` is treated exactly as `pointerup`.
- A pointerup arriving via document capture for an already-cleared pointer is a no-op (no double release).
- On 2→1, the surviving finger's first move only rebases (zero motion) then pans; its velocity history starts empty.
- `data-zooming` persists 350 ms after the gesture so pull-to-dismiss cannot fire into a running zoom animation.
- Zoom state changes commit to React immediately (`setPose` notifies on zoom change) but pan-only frames do not (pose-controller.ts:279-298) — cursor/`data-dragging` change only at gesture start/end.