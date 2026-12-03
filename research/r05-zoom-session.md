# Zoom session / state — behavioral spec (ramka)

## 0. File ownership / data flow

- `Lightbox.Zoom` (`lightbox-zoom.tsx`) owns DOM: host element (`data-ramka-zoom`), inner transform wrapper (`width/height:100%`, flex centered, `transformOrigin:center center`), and the consumer children. It renders the wrapper for the component's whole life; the lazy engine (`lightbox-zoom-runtime.tsx`) renders `null` and only wires behaviour to the host/wrapper refs and publishes pose through a store (`lightbox-zoom.tsx:359-380`, `:406-419`).
- Engine is created on mount (or earlier prefetch). Until the engine publishes, the component assumes resting pose: `zoom=minZoom`, offsets 0, `maxZoom = maxZoomProp ?? 4`, `canZoomIn = zoom<maxZoom`, `canZoomOut = zoom>minZoom` (`lightbox-zoom.tsx:280-289`, fallback `:114`, `:36` in runtime).
- Pose is authoritative in `PoseController`; it is the only writer of `style.transform` while attached (`pose-controller.ts:4-9`, `:584-587`). React reads a commit snapshot via `useSyncExternalStore` (`lightbox-zoom-runtime.tsx:73-78`).
- Transform string: `scale(z) translate(x px, y px)`, origin = wrapper center (`pose-controller.ts:64-66`). Discrete animations use matrix form `matrix(z,0,0,z, z*x, z*y)` so WAAPI matrix-lerps instead of per-component lerp (`pose-controller.ts:68-77`).
- Offsets are **pre-zoom content px**; screen displacement = `z * offset`.

## 1. Config resolution

Defaults (`lightbox-zoom.tsx:113-118`): `minZoom=1`, `maxZoom` auto, `zoomStep=2`, `wheelSensitivity=100`, `keyboardPanDistance=50`, `doubleClickDelay=300`, `scrollToZoom=false`, `maxZoom` fallback `4`. Discrete duration `300 ms` (`lightbox-zoom-runtime.tsx:37,68`).

### maxZoom (auto)
Computed only when `maxZoom` prop is `undefined` (`lightbox-zoom-runtime.tsx:108-139`):
```
containerSize = host (Zoom element) rect, measured now + on ResizeObserver
imageDimensions = first <img> inside wrapper with naturalWidth>0 (detect on mount,
                  MutationObserver childList/subtree, and img 'load'; re-detect on activeIndex)
maxZoom = if containerW==0 || containerH==0 -> 4
          else max(natural, minZoom + 1),
               natural = max(imgW/containerW, imgH/containerH)
```
(`gesture-math.ts:304-315`). So max zoom is **relative to natural image pixels vs the Zoom host box** (100 % = ~1 source px per CSS px), floored at `minZoom+1`; it is a float, not quantised. Measured against the Zoom host, not `Lightbox.Media` fit box. Changing container size / a new image **recomputes maxZoom but never re-clamps the current zoom**; clamping only happens on the next zoom step / release snap.

### Content size for pan math
`resolveContentSize`: `[data-ramka-media]` offsetWidth/Height if >0 → else inner `<img>` offsetWidth/Height if >0 → else host rect (`lightbox-zoom-runtime.tsx:172-188`).

## 2. Pose + phase state machine

`PosePhase = 'idle' | 'tracking' | 'settling' | 'discrete'` (`pose-controller.ts:11`). `PoseSnapshot = {zoom, offsetX, offsetY, phase, animatesZoom}` (`:19-23`).

| event | from | to | side effects |
|---|---|---|---|
| `beginTracking()` | idle/settling/tracking | tracking | catching a settle freezes at live pose (`livePoseOnPath`) then commit notify; **no-op if discrete** (returns committed target) (`:249-255`) |
| `endTracking({commit:false})` | tracking | idle | commit only if `commit` (`:262-266`) |
| `setPose(p,{commit})` | settling | (catch → tracking) | writes DOM, visual notify; commit if `commit` **or zoom changed**; never promotes idle→tracking (`:279-298`) |
| `setPose` | discrete | tracking | cancels WAAPI at live pose first (`:281-285`) |
| `replacePose(p)` | any | idle | cancel anim, write, visual+commit (`:303-311`) |
| `settle(spec)` | idle/tracking | settling | WAAPI path, commits only on finish/catch (`:317-419`) |
| `discrete(spec)` | idle/tracking | discrete | pose set to **target immediately**, `notifyCommit` then `notifyVisual` (`:426-534`) |
| `catch()`/`cancel()` | any anim | tracking | freeze at live path pose, commit notify (`:541-561`) |
| onfinish (settle/discrete) | — | idle | `commitStyles()` fallback inline write, `pose=spec.to`, visual+commit, `onFinish()` (`:377-400`, `:497-516`) |

Discrete blocks tracking; `getPose()` returns the **committed target** during `discrete`, the **live analytic pose** during `settling` (`:174-180`). Live zoom velocity = finite difference over the last `min(8 ms, currentTime)` of the path, in zoom units/s (`:232-242`).

## 3. Geometry and clamping

`panOffsetRange(contentSize, zoom, viewportStart, viewportEnd, stageCenter, minZoom)` (`gesture-math.ts:189-217`):
```
if zoom<=0 or contentSize<=0 -> {min:0,max:0,overflows:false}
viewportSize   = end-start;  viewportCenter=(start+end)/2
alignStart = (viewportStart - stageCenter)/zoom + contentSize/2
alignEnd   = (viewportEnd   - stageCenter)/zoom - contentSize/2
if contentSize*zoom <= viewportSize + 0.5:        // fits (0.5px tolerance)
    zoomFit = viewportSize/contentSize
    if zoomFit <= minZoom+1e-6 or zoom <= minZoom+1e-6 -> {0,0,false}
    t = clamp((zoom-minZoom)/(zoomFit-minZoom), 0, 1)
    home = t * (viewportCenter - stageCenter)/zoomFit
    -> {min:home,max:home,overflows:false}
else -> {min:alignEnd, max:alignStart, overflows:true}
```
`stageCenter` = center of the **Zoom host** rect; `viewport` = `Lightbox.Stage` rect if present, else `Lightbox.Content` (dialog) rect, else host rect (`lightbox-zoom-runtime.tsx:190-207,218-235`). Layout is cached for one rAF frame and busted on `window resize` and on drag start (`:91-97,199-216`, `zoom-session.ts:167-176`).

`clampOffsets(x,y,z)` → `clampOffsetToViewport` per axis: `clamp(offset, range.min, range.max)` (`lightbox-zoom-runtime.tsx:237-253`, `gesture-math.ts:247-279`). If geometry is unavailable it returns `{x:0,y:0}` (`lightbox-zoom-runtime.tsx:240`), which teleports to centre — an edge case to preserve.

Elastic (pinch overshoot) clamp: `elasticClamp(v,min,max,0.2)` = `min-(min-v)*0.2` below, `max+(v-max)*0.2` above; inverse `min-(min-v)/0.2` (`gesture-math.ts:25,100-121`).
Rubber-band pan: `rubberBandDistance(x,d,c=0.28) = x*d*c/(d+c*x)`; dimension in offset units `d = viewportPx*factor/zoom`, factor **0.16 touch** / **0.09 mouse** (`gesture-math.ts:34-93`).

## 4. Discrete zoom (buttons, keys, double-tap, reset)

`zoomIn()`: `z=currentCommittedZoom; t=z*zoomStep; if (z<1 && t>1) t=1; changeZoom(t,false)` (`zoom-session.ts:427-432`).
`zoomOut()`: `t=z/zoomStep; if (z>1 && t<1) t=1; changeZoom(t,false)` (`:434-439`).
So stepping is **multiplicative and compounding from the committed target** (1→2→4→8), and a sub-1× (elastic) pose steps to exactly 1×, not 2×.

`changeZoom(target, rapid, dx?, dy?, overscroll?)` (`zoom-session.ts:288-340`):
```
stopZoomSnap(); isElasticDrag=false
nextZoom = round(overscroll ? elasticClamp(target,min,max) : clamp(target,min,max), 5)
if dx,dy given: lastFocal = (dx,dy)                      // px from stage center
   geo = measurePanGeometry(nextZoom)
   if geo: projected = projectFocalZoom(cur.zoom,cur.x,cur.y,nextZoom,dx,dy,geo.x,geo.y)
      to = projected  // zoom = nextZoom; offsets = clamp(focalOffset(...), range)
   else: to = {nextZoom, clampOffsets(cur.x,cur.y,nextZoom)}
else: to = {nextZoom, clampOffsets(cur.x,cur.y,nextZoom)}
if rapid: cancel settle/discrete; write pose directly (no animation); return
startDiscreteZoom(to)
```
`focalOffset(o,f,from,to) = o + f/to - f/from` (`gesture-math.ts:326-343`). So button/key zoom keeps existing offsets, clamped to the target zoom's range (no focal anchoring; scale happens about stage centre).

`startDiscreteZoom(to)` (`zoom-session.ts:250-286`):
1. If phase is `discrete` or `settling`: `vZoom = controller.getLiveZoomVelocity() ?? 0`; `controller.cancel()` (freezes at live pose, commit).
2. `from = controller.getPose()` (live pose after cancel).
3. If not reduced motion: `bakeDiscreteZoomPath({from,to,vZoom,durationMs:300})`, else `null`.
4. `controller.discrete({to, path, pathOffsets, duration, onFinish: flush waiters})`.

Bake (`gesture-math.ts:959-1007`): `Δz = to.zoom-from.zoom`; `|Δz|<1e-9` or non-positive duration/zoom → `null` (caller falls back to the 2-keyframe tween).
```
rawTangent = vZoom * (duration/1000) / Δz
m0 = clamp(rawTangent, -4, 4)          // DISCRETE_ZOOM_MAX_CARRY_TANGENT
if |m0| < 0.02:                        // from rest
   for i in 1..31 (32 samples):       // DISCRETE_ZOOM_BAKE_SAMPLES
      t=i/32; x = bezierX(t;0.42,0,0.58,1) = 3(1-t)²t·0.42 + 3(1-t)t²·0.58 + t³
              y = bezierY(...) = 3(1-t)t² + t³
      keyframe offset = x, pose = matrixLerp(from,to,y)
else:
   for i in 1..31: t=i/32
      s = m0*(t³-2t²+t) + (3t²-2t³)     // cubic Hermite, s'(1)=0
      offset = t, pose = matrixLerp(from,to,s)
```
`matrixLerp` = CSS matrix interpolation of `scale()·translate()`: `z=lerp(za,zb,t)`, `x=(za*xa + (zb*xb - za*xa)t)/z`, same for y (`gesture-math.ts:934-940`). Easing therefore = **cubic-bezier(0.42,0,0.58,1) over 300 ms** for a cold press; interrupts carry velocity (continuous motion, possible slight overshoot). Keyframes play with linear easing (`pose-controller.ts:462-475`); the 2-keyframe fallback uses `ease-in-out` (`:473`).

Result: press at maxZoom → `to == from` → `discrete()` returns false, phase `idle`, `onFinish` fires immediately, no animation (`pose-controller.ts:439-443`). `Math.round` to 5 dp on every target (`zoom-session.ts:298`).

`reset(rapid=false)`: `stopZoomSnap(); to={minZoom,0,0}`; rapid → `replacePose` (instant, commits, no animation); else `startDiscreteZoom` (300 ms eased) (`zoom-session.ts:441-452`).

`whenZoomAnimationSettled(cb)`: fires immediately if not discrete-animating; else replaces the waiter list (`discreteWaiters=[cb]` — a single slot, last wins) and is flushed only in the discrete `onFinish` (`:150-157,280-283`). `cancelZoomAnimation()` **clears** pending waiters (`:139-148`).

## 5. Rapid zoom path (wheel / pinch API)

Wheel and native pinch call `changeZoom(...)` with `rapid=true`: cancels any settle/discrete and writes the pose in one turn (no animation), `overscroll=true` for trackpad pinch to allow elastic zoom (`use-zoom-gestures.ts:865,876,1064`). `applyPinchPan(targetZoom, origin, centroid, overflowAxesOnly?)` (`zoom-session.ts:367-425`): catches a settle, **returns if discrete animating**, then
```
nextZoom = round(elasticClamp(target,min,max),5); lastFocal = centroid
geo = measurePanGeometry(nextZoom)
per axis: if letterboxed (!allow) -> displayed = range.min, store rebase {offset,focal,zoom}
          else base = rebase ?? origin; offset = rubberBandClamp(
             base.offset + centroid/baseZoom - base.focal/base.zoom, min, max, dim)
```
(`resolvePinchAxis` `:342-365`; `pinchPanOffset` `gesture-math.ts:326-335`). The rebase fixes the ~δ jump when an axis unlocks over the cover threshold (`zoom-session.ts:96-110,351-357`).

Pan deltas (`changeOffsets`, same sign convention as keyboard/wheel): `dx>0` moves content left/up. If a settle is in flight it is caught; **returns while discrete** (`:185-240`). With `overscroll`: rubber-band against the raw accumulator, mouse factor 0.09 / touch 0.16; otherwise hard clamp, skipping axes that don't overflow.

## 6. Zoom-bound snap-back (release)

`startPanPhysics(vx, vy, spring=mouse, friction=3.2)` (`zoom-session.ts:454-562`):
1. Measure layout; no layout → `false`.
2. Early-out: if no rAF zoom-snap is live, zoom within `[min,max]`, offsets within range, and `hypot(effective vx,vy) < 12 px/s` → `false`.
3. If a rAF snap is live, take its velocity and stop it. Cancel settling/discrete.
4. `freshZoomReturn = (vz === undefined) && |z - clamp(z)| > bound*0.01` (haptic only for perceptible rubber-band; `gesture-math.ts:136-151`).
5. Reduced motion: focal-glue offset on overflowing axes, clamp to rest, `replacePose`, return `true` (instant).
6. Else `bakeSettlePath` (below); `null` → `false`; haptic `'snap'` (Vibration API 10 ms) if `freshZoomReturn`; `controller.settle({..., zoomChanges: vz!==undefined || |z-bound|>1e-6})`.

Baked settle (`gesture-math.ts:736-874`): 60 Hz fixed step (`SETTLE_BAKE_DT=1/60`), max 720 frames, ≤64 keyframes (decimated with explicit offsets), rest pose is the final keyframe.
- Zoom axis: `stepPanPhysicsAxis({position:z, velocity:vz, min:max:bound, canCoast:false}, 1/60, 3.2, 600, 49, 0.08, 0.001)`; seed `vz = (bound-z)*sqrt(600) ≈ 24.4949·(bound-z)` (`zoomSnapSeedVelocity` `:626-628`), i.e. pure exponential decay `x0·e^(-ωt)` — ease-out, no overshoot.
- Pan axes: friction coast `v *= exp(-λ dt)` inside bounds; outside bounds spring `a = (target-x)*k - v*damping` with `k=480, damping=44` mouse / `k=210, damping=30` touch, stop speed `12 px/s`, stop distance `0.08 px` (`gesture-math.ts:566-599,1014-1020,1086-1143`).
- When pan is inactive but zoom steps, offsets glide toward rest by `f = (zPrev - z)/(zPrev - bound)` (`:827-838`); focal glue keeps the last cursor point pinned only on axes that overflow at rest (`:762-768`).
- `durationMs = (path.length+1) * (1000/60)`.

Keyboard pan (`panStep`, `zoom-session.ts:592-605`): ignored while discrete; reduced motion → instant `changeOffsets`; else impulse `d==0 ? 0 : -(d*5 + sign(d)*12)` (λ = `KEYBOARD_PAN_FRICTION=5`, stop 12), fed to `startPanPhysics` with mouse spring + friction 5.

Concurrent 2→1 pinch snap (`startZoomSnap`, `:614-703`): only when `|clamp(z)-z|>1e-6`. If no finger is dragging → delegate to baked `startPanPhysics(0,0)`. If dragging: rAF spring on zoom value only; `dt = (ts-prev)/1000` (`1/60` on first frame, clamped to `1/60` if `dt>0.048`); `min=max=bound`, `canCoast=false`, friction 3.2, spring 600/49, stop speed 0.08 / distance 0.001; while not dragging, offsets lerp toward `clampOffsets` by `f=(z-nextZ)/(z-bound)`; when settled, if dragging ended → `snapOffsetsToBounds()`, else micro-land zoom to `bound` if `|nextZ-bound|>1e-6`. Haptic on start only for perceptible overshoot.

`snapToBounds()`: if rAF snap live and dragging → return; if no snap and zoom in range → return; else `startPanPhysics(0,0)` (`:566-574`).

## 7. Lifecycle / reset

- Slide change (or `minZoom` change): `session.dispose()` (stops rAF snap), `controller.replacePose({zoom:minZoom, offsetX:0, offsetY:0})` (instant, phase idle, commits), `setImageDimensions(null)` (`lightbox-zoom-runtime.tsx:285-289`). Runs on mount as well.
- Unmount: `session.dispose()` (`:282`).
- Engine never animates a reset on slide change — it is a hard cut.
- There is **no reset on close** in this area. Reopen behaviour depends on whether the slide's `Lightbox.Zoom` unmounted (items outside the preload window unmount; preloaded ones keep their controller and stay zoomed). The only close-time reset is the Firefox view-transition workaround: if active zoom > 1, `reset(true)` before snapshot capture (`use-view-transition-morph.ts:1105-1115`).
- Layout cache is per frame; drag start forces a re-measure; `window resize` invalidates (`lightbox-zoom-runtime.tsx:209-216`, `zoom-session.ts:175`).

## 8. Chrome while zoomed (`zoom-chrome.ts`)

- Bound to the **dialog element** (`Lightbox.Content`), only when the slide is active (`:43-45`); rebound on every zoom commit and on `minZoom/maxZoom/isActive` changes (`lightbox-zoom-runtime.tsx:298-308`).
- `zoomProgressFromScale(s,min,max) = clamp01((s-min) / max(0.01, min(max, min+1) - min))` → 1 at `min+1` for the default range (`zoom-chrome.ts:24-27`).
- `publish(scale, phaseAnimatingZoom)`:
```
progress          = f(scale)
committedProgress = f(controller.getSnapshot().zoom)
if progress>0 || committedProgress>0: holdZoomed=true; zoomed=true; value=String(progress)
else if phaseAnimatingZoom && holdZoomed: zoomed=true; value='0'
else: holdZoomed=false; zoomed=false; value=null
write data-zoomed on dialog iff changed; write --lightbox-zoom-progress only if the
DOM value differs from desired; null -> removeProperty
```
(`zoom-chrome.ts:53-98`)
- Sampling: on each visual notification, cancel rAF; if `(phase==='settling'||'discrete') && animatesZoom` start a rAF loop sampling the **live visual** zoom (`controller.getLiveAnimatedZoom()`, fallback `DOMMatrixReadOnly(getComputedStyle(wrapper).transform)` → `hypot(a,b)`), else publish committed pose (`:100-137`).
- Observable results: `data-zoomed` appears as soon as progress > 0 (zoom strictly above min) and **stays through the whole zoom-out animation** until the finish frame; it never appears for under-min elastic states or their snap-back (`lightbox.test.tsx:7419-7508`); `--lightbox-zoom-progress` follows the animation frame-by-frame (0→1 over +1×), holding `"0"` during the tail of a zoom-out, and is removed at rest (`lightbox.test.tsx:4591-4725`). Content re-renders preserve this inline var (`lightbox-content.tsx:17-35`).
- Consumers are expected to hide/dim chrome via `[data-zoomed]` / `--lightbox-zoom-progress` (e.g. dim/blur), and the thumbnail strip observes `data-zoomed` (`lightbox-data-attributes.ts:64-67`).

## 9. Exposed state / attributes / API

Zoom host (`lightbox-zoom.tsx:382-404`, mapping `:83-92`):
- `data-ramka-zoom` always; `data-zoom` when `zoom > 1` (**hardcoded 1, not minZoom**); `data-dragging` while dragging.
- Style: `position:relative; width/height:100%; containerType:size; userSelect:none`; `touchAction: zoom>minZoom ? 'none' : 'pan-x pan-y'`; `cursor: dragging?'grabbing' : zoom>1?'grab' : undefined`.
- Wrapper: `willChange:'transform'` when active slide OR `zoom>1` OR `animating` (`:375`).
- Render-prop / children-as-function state: `{zoom, maxZoom, offsetX, offsetY, canZoomIn, canZoomOut, dragging}` (`:21-30,291-294,357`).
- Imperative ref: getters `zoom/offsetX/offsetY` read `controls.getPose()` (live), plus `maxZoom` (React value), `zoomIn/zoomOut/zoomTo/reset`; no-ops before the engine loads (`:296-315`).
- Engine-published pose adds `animating = phase !== 'idle'` (`lightbox-zoom-runtime.tsx:363-387`); `onZoomChange(zoom)` is invoked on every commit **including mount** (`:291-293`).
- Context (`lightbox-zoom-context.tsx:9-33`): local `ZoomContext` per Zoom; global bridge publishes the **active** slide's `{canZoomIn, canZoomOut, zoomIn, zoomOut, reset, panBy, keyboardPanDistance, getZoom}` to Root, cleared only if the previously published object is still current (`lightbox-zoom-runtime.tsx:403-423`).
- Content-level: `data-zoomed` (`data-zooming` during gestures, cleared 350 ms after the gesture ends: `use-zoom-gestures.ts:260-280`).

## 10. ZoomIn / ZoomOut buttons (`lightbox-zoom-in.tsx`, `lightbox-zoom-out.tsx`)

- Context resolution: nested `ZoomContext` wins, else the active-slide bridge; **no context at all → disabled** (`zoom-in:33-36`).
- `disabled = !canZoomIn` / `!canZoomOut` where `canZoomIn = zoom < maxZoom`, `canZoomOut = zoom > minZoom`, using the **committed** zoom (so disabled state flips at the start of a discrete zoom, not at its end) (`lightbox-zoom.tsx:288-289`, `lightbox-zoom-runtime.tsx:400-401`).
- Sets native `disabled`, `data-disabled`, `type="button"`, `data-ramka-zoom-in` / `data-ramka-zoom-out`; click is dropped if `navigationLockedRef` (a Slides swipe/fling in flight) (`zoom-in:18-20,36-61`). No `aria-label` shipped (accessible-name dev warning only).

## 11. Keyboard

Handled by `Lightbox.Content`, not the Zoom surface (`use-content-keyboard.ts:103-123`):
- `+` or `=` → zoomIn; `-` or `_` → zoomOut; `0` → reset. `preventDefault()` **always**; then abort if a Slides scroll is in flight; only act if the active-zoom controls exist and focus is inside the Stage (or Content when Stage missing).
- Ignored entirely if `metaKey/ctrlKey/altKey` (browser page zoom must survive), if focus is in an input/textarea/select/contenteditable, if the event is already `defaultPrevented`, if focus is outside the Content subtree, or if the content is parked/unmounted.
- Arrow keys pan instead of navigating when `getZoom() > 1` (strict): step = `keyboardPanDistance` content px (default 50), physical direction (not RTL-mirrored), via `panBy` → `panStep`.
- RTL affects only gallery arrow navigation; zoom/pan is physical and direction-agnostic.

## 12. Edge cases to reproduce

- Sub-1× (elastic) pose: zoomIn → 1; zoomOut → clamped to min; release snaps back with no `data-zoomed`; haptic only if overshoot > 1 % of bound.
- Repeated presses compound 1→2→4→8… and retarget from the *live* pose carrying zoom velocity (Hermite), never restarting the easing from zero.
- Press at bound (or `zoomTo` same value): no animation, phase `idle`, waiters flush immediately.
- `maxZoom` shrinking below current zoom leaves the pose out of range until the next step/release; `canZoomIn` then reads false.
- `zoomStep <= 1` is not validated (zoomIn decreases).
- `data-zoom` is `zoom > 1`, independent of `minZoom` (with `minZoom=0.5` the host gets `data-zoom` for any `zoom>1`, and canZoomOut stays true down to 0.5).
- Wheel/hand gestures are swallowed while a discrete animation owns the transform; programmatic `zoomTo/changeZoom` may take over (cancels at live pose).
- If layout is unavailable, clamping resets offsets to (0,0) and focal projection falls back to plain clamping.
- `whenZoomAnimationSettled` keeps only the most recent callback; cancelling an animation drops pending callbacks.
- Multiple slides: one controller per `Lightbox.Zoom`; only the active slide's controls/`data-zoomed` are live; inactive slides' gestures are disabled (`lightbox-zoom-runtime.tsx:336,417-423`).

## 13. Browser-specific → native equivalents

- **WAAPI** (`el.animate(keyframes,{duration,fill:'forwards'})`, explicit `offset`, `commitStyles`, `onfinish/oncancel`, reading `anim.currentTime`) is the animation substrate for discrete zoom and release settle, including analytic live-pose/velocity sampling (`pose-controller.ts:347-419,461-523`). Native equivalent: a driven keyframe track on the GPU with exact keyframe times, sampled interpolated values per frame, and cancel-at-live-time.
- **`DOMMatrixReadOnly`/`getComputedStyle`** are only used as fallbacks for mid-flight scale when the analytic path is unknown (`zoom-chrome.ts:10-18`, `pose-controller.ts:122-132`). Native: read the composed transform directly.
- **`requestAnimationFrame`** is used only for (a) the 2→1 pinch zoom-value spring and (b) chrome progress sampling; both must be frame-stepped with the same dt clamp (`>0.048 s → 1/60`).
- **`ResizeObserver` / `MutationObserver` / `img.load`** drive maxZoom and content-size discovery; native: view-size change events + image-decode notifications.
- **`matchMedia('(prefers-reduced-motion: reduce)')`** is sampled **once at engine construction** (not live-updated): reduces all discrete zooms, settles, zoom snaps and keyboard pans to instant clamped jumps (`lightbox-zoom-runtime.tsx:62-69`, `zoom-session.ts:265-272,517-531,596-599,633-639`).
- **Vibration API 10 ms** on perceptible rubber-band return; no-op on iOS/desktop (`haptics.ts:17-39`).
- No CSS scroll-snap/View-Transitions involvement in this area (VT only for the Firefox close reset).