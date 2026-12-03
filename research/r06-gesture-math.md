# `gesture-math.ts` — Exact Behavioral Specification

Scope: `reference/ramka/packages/ramka/src/lightbox/gesture-math.ts` (1199 lines, all read) plus its only import, `gesture-shared.ts`. Every fact below cites `file:line` (bare numbers = `gesture-math.ts`).

All quantities are IEEE-754 doubles. Conventions used throughout:

- `zoom` = scalar scale factor (unitless, > 0).
- `offsetX/offsetY` = translation in **pre-zoom / content px** ("offset space"). Transform is `scale(zoom) translate(offsetX, offsetY)` with origin at the stage center, so **screen displacement = offset × zoom**.
- Projection identity: `content = screen / zoom − offset` (:322).
- Focal points are **px from the stage center**, in screen space.
- Time: seconds inside physics, milliseconds in samples/durations.

---

## 0. Shared primitives (`gesture-shared.ts`)

```
type GestureAxis = 'none' | 'vertical' | 'horizontal'          // :7
distance(ax,ay,bx,by) = hypot(ax-bx, ay-by)                     // :10-12
clamp(v,min,max)      = min( max(v,min), max )                  // :15-17
round(v,d)            = round_half_up_toward_+inf(v * 10^d) / 10^d   // :20-22
```

`clamp` returns `max` when `min > max` (outer `min` wins). JS `Math.round` rounds `.5` toward `+∞`; `Math.round(-0.5) === -0`. `distance`/`round`/`clamp` are re-exported (:18).

JS `Math.sign`: `1`, `-1`, `0`, `-0`; `Math.sign(NaN) = NaN`. `Math.hypot` must be ported as `f64::hypot` (not `sqrt(x²+y²)`) to keep bit-identical results where equality comparisons are made.

---

## 1. Constants (all exact)

| Name | Value | Line | Meaning |
|---|---|---|---|
| `ELASTIC_FACTOR` | `0.2` | :25 | linear resistance factor for elastic clamps |
| `RUBBER_BAND_CONSTANT` | `0.28` | :34 | UIScrollView `c` |
| `RUBBER_BAND_DIMENSION_FACTOR` | `0.16` | :41 | touch pan asymptote = 16 % of viewport |
| `RUBBER_BAND_DIMENSION_FACTOR_MOUSE` | `0.09` | :47 | mouse pan asymptote = 9 % |
| `ZOOM_SNAPBACK_HAPTIC_MIN_OVERSHOOT` | `0.01` | :136 | 1 % of violated bound |
| `PINCH_ENGAGE_SPREAD` | `10` px | :396 | decisive-pinch slop |
| `PINCH_ENGAGE_SPREAD_PAN` | `28` px | :399 | pan-mode zoom slop (floor) |
| `PINCH_ENGAGE_SPREAD_PAN_RATIO` | `0.14` | :402 | pan-mode slop = 14 % of initial span |
| `PINCH_PAN_ALIGNMENT` | `0.6` | :405 | cosine → fingers travel together |
| `PINCH_ALIGNMENT_MIN_TRAVEL` | `10` px | :408 | per-finger travel before cosine trusted |
| `PINCH_PAN_TRAVEL` | `14` px | :411 | centroid travel for pan-dominance |
| `PINCH_PAN_DOMINANCE` | `1.35` | :414 | pan must exceed spread × this |
| `PAN_PHYSICS_FRICTION` | `3.2` s⁻¹ | :566 | coast λ |
| `KEYBOARD_PAN_FRICTION` | `5` s⁻¹ | :579 | keyboard coast λ |
| `PAN_PHYSICS_SPRING_MOUSE` | `{480, 44}` | :590 | k, c (critical = 43.818) |
| `PAN_PHYSICS_SPRING_TOUCH` | `{210, 30}` | :596 | k, c (critical = 28.983) |
| `ZOOM_SNAP_SPRING` | `{600, 49}` | :615 | k, c (critical = 48.990) |
| `ZOOM_SNAP_STOP_SPEED` | `0.08` zoom/s | :635 | zoom-settle speed gate |
| `ZOOM_SNAP_STOP_DISTANCE` | `0.001` zoom | :637 | zoom-settle distance gate |
| `SETTLE_BAKE_DT` | `1/60` s | :655 | fixed integration step |
| `SETTLE_BAKE_MAX_FRAMES` *(private)* | `720` | :657 | 12.0 s hard cap |
| `SETTLE_BAKE_MAX_KEYFRAMES` *(private)* | `64` | :668 | export keyframe budget |
| `DISCRETE_ZOOM_EASE` | `{x1:0.42,y1:0,x2:0.58,y2:1}` | :897 | CSS ease-in-out |
| `DISCRETE_ZOOM_BAKE_SAMPLES` | `32` | :899 | samples per curve |
| `DISCRETE_ZOOM_MAX_CARRY_TANGENT` | `4` | :904 | tangent cap (±) |
| `DISCRETE_ZOOM_MIN_CARRY_TANGENT` *(private)* | `0.02` | :906 | below → treat as rest |
| `PAN_PHYSICS_STIFFNESS` *(deprecated)* | `480` | :1010 | = mouse k |
| `PAN_PHYSICS_DAMPING` *(deprecated)* | `44` | :1012 | = mouse c |
| `PAN_PHYSICS_STOP_SPEED` | `12` offset-px/s | :1014 | pan settle speed gate |
| `PAN_PHYSICS_STOP_DISTANCE` | `0.08` offset-px | :1020 | pan settle distance gate |

Damping ratios: mouse ζ = 44/43.818 = 1.0042 (slightly over-damped); touch ζ = 30/28.983 = 1.0351; zoom ζ = 49/48.990 = 1.00021 (≈ critical). Nominal ω: mouse 21.909 rad/s, touch 14.491, zoom 24.495.

---

## 2. Elastic / rubber-band

### `rubberBandPanDimension(viewportPx, zoom, factor = 0.16) -> f64` (:53)
```
if viewportPx <= 0 or zoom <= 0: return 0
return (viewportPx * factor) / zoom
```
Units: offset px (same as `x` for `rubberBandDistance`). "Screen-space feel is zoom-invariant": `rubberBandDistance(finger/zoom, viewport·f/zoom)·zoom` is constant across zooms (test :382-393).

### `rubberBandDistance(overscroll, dimension, constant = 0.28) -> f64` (:69)
```
if overscroll <= 0 or dimension <= 0 or constant <= 0: return 0
return (overscroll * dimension * constant) / (dimension + constant * overscroll)
```
Apple UIScrollView formula `f(x,d,c) = x·d·c / (d + c·x)`. Monotone, asymptote `d` never reached; slope at 0 = `c` (0.28). `x = 1e9, d = 400 → ~399.x` (test :353).

### `rubberBandClamp(value, min, max, dimension, constant = 0.28) -> f64` (:83)
```
if value < min: return min - rubberBandDistance(min - value, dimension, constant)
if value > max: return max + rubberBandDistance(value - max, dimension, constant)
return value
```
Strict comparisons. `dimension <= 0` ⇒ past-bound value is pinned exactly to the bound (distance returns 0). In-range values untouched.

### `elasticClamp(value, min, max, factor = 0.2) -> f64` (:100)
```
if value < min: return min - (min - value) * factor
if value > max: return max + (value - max) * factor
return value
```
Linear resistance; `factor` is **not validated** (≤0 pins to bound; >1 amplifies). Used for pinch-zoom overshoot only (:97-99), normally inside `round(elasticClamp(z,min,max), 5)` at call site (`zoom-session.ts:387`).

### `invertElasticClamp(displayed, min, max, factor = 0.2) -> f64` (:111)
```
if factor <= 0: return (displayed < min ? min : displayed > max ? max : displayed)
if displayed < min: return min - (min - displayed) / factor
if displayed > max: return max + (displayed - max) / factor
return displayed
```
Exact inverse of `elasticClamp` for `factor > 0` (round-trip test :297-300; `elasticClamp(8,1,4)=5`? no: `4+4·0.2=4.8`, inverse `4+(4.8-4)/0.2=8`). Purpose: seed a new pinch from a compressed snap-back pose instead of re-clamping and yanking (:106-110; call site `use-zoom-gestures.ts:857-862`).

### `isPerceptibleZoomSnapback(zoom, minZoom, maxZoom) -> bool` (:144)
```
bound = clamp(zoom, minZoom, maxZoom)
return |zoom - bound| > bound * 0.01
```
Strict `>`. Threshold scales with the **violated bound value**, so the same absolute overshoot is perceptible against `min=1` (0.02 > 0.01) but not against `max=4` (0.02 < 0.04) (test :331-335). Sub-threshold overshoots must settle silently (:123-135). Haptics gate only on this, never on the `1e-6` snap-animation epsilon (:141-143).

### `elasticClampSymmetric(value, max, factor = 0.2) -> f64` (:157)
```
abs = |value|
if abs <= max: return value
return (max + (abs - max) * factor) * sign(value)
```
`sign(0)=0`; no in-tree call sites (exported API only).

---

## 3. Pan bounds / geometry

### `maxPanOffset(contentSize, containerSize, zoom) -> f64` (:168)
```
return max( (contentSize*zoom - containerSize) / 2 / zoom , 0 )
```
Zero when content does not overflow. `zoom = 0` → division by zero (`±Infinity` → `Infinity`); callers never pass 0.

### `panOffsetRange(contentSize, zoom, viewportStart, viewportEnd, stageCenter, minZoom = 1) -> {min, max, overflows}` (:189)
```
if zoom <= 0 or contentSize <= 0: return {0, 0, false}

viewportSize   = viewportEnd - viewportStart
viewportCenter = (viewportStart + viewportEnd) / 2
alignStart = (viewportStart - stageCenter)/zoom + contentSize/2   // max
alignEnd   = (viewportEnd   - stageCenter)/zoom - contentSize/2   // min

if contentSize*zoom <= viewportSize + 0.5:                        // FITS (half-px epsilon)
    zoomFit = viewportSize / contentSize
    if not (zoomFit > minZoom + 1e-6) or zoom <= minZoom + 1e-6:
        return {0, 0, false}
    t    = min(1, max(0, (zoom - minZoom) / (zoomFit - minZoom)))
    home = t * ((viewportCenter - stageCenter) / zoomFit)
    return {min: home, max: home, overflows: false}

return {min: alignEnd, max: alignStart, overflows: true}
```
Semantics: `alignStart` = offset that puts the content's **left/top** edge on `viewportStart`; `alignEnd` = offset that puts the content's **right/bottom** edge on `viewportEnd` (derivation: screen edge = `stageCenter + (offset ∓ contentSize/2)·zoom`). Since `min` uses `alignEnd` and `max` uses `alignStart`, `min < max` iff overflowing.

Asymmetry matters: when the stage center ≠ viewport center (uneven chrome), the range is asymmetric so both edges are reachable (:172-188).

Home lerp: at `zoom = minZoom`, home = 0; at `zoom = zoomFit`, home = δ = `(viewportCenter − stageCenter)/zoomFit`; linear in between on `[minZoom, zoomFit]` (:182-184, test :458-482). Fit is inclusive at the `+0.5` px epsilon (exactly at `zoomFit` → still fits, home = δ), so the range is continuous to within the cover width at the crossing (test :473-481).

Degenerate: `viewportSize <= 0` → `zoomFit <= 0` → fit branch normally returns `{0,0,false}` because `zoomFit > minZoom+1e-6` fails.

### `clampOffset(offsetX, offsetY, contentW, contentH, containerW, containerH, zoom) -> {x,y}` (:220)
Centered-stage hard clamp:
```
maxX = maxPanOffset(contentW, containerW, zoom)
maxY = maxPanOffset(contentH, containerH, zoom)
x = min(|offsetX|, maxX) * sign(offsetX)
y = min(|offsetY|, maxY) * sign(offsetY)
```
No rubber band. `sign(-0) = -0`.

### `clampOffsetToViewport(offsetX, offsetY, contentW, contentH, zoom, viewport: RectLike, stage: RectLike, minZoom = 1) -> {x,y,overflowsX,overflowsY}` (:247)
```
xRange = panOffsetRange(contentW, zoom, viewport.left, viewport.right, stage.left + stage.width/2, minZoom)
yRange = panOffsetRange(contentH, zoom, viewport.top,  viewport.bottom, stage.top + stage.height/2, minZoom)
return { x: clamp(offsetX, xRange.min, xRange.max),
         y: clamp(offsetY, yRange.min, yRange.max),
         overflowsX: xRange.overflows, overflowsY: yRange.overflows }
```
`RectLike` = `{left, top, right, bottom, width, height}` (only `left/right/top/bottom/width/height` read; `right/bottom` must be precomputed). This is the `restOffsetsAt` callback for the settle bake (`zoom-session.ts:479-480`).

---

## 4. Wheel zoom, max zoom, focal projection

### `scaleZoom(value, delta, factor) -> f64` (:286)
```
return value * min(1 + |delta / factor|, 2) ^ sign(delta)
```
Multiplicative step, capped at ×2 / ×0.5 per event. `delta = 0` → exponent 0 → factor 1 (no-op). `factor = 0` → `|delta/0| = Infinity` → cap 2. Capping makes `scaleZoom(1, 100000, 100) = 2` and `scaleZoom(4, -100000, 100) = 2` (test :527-534). Call sites negate `deltaY`: `scaleZoom(z, -event.deltaY, wheelSensitivity)` (`use-zoom-gestures.ts:860, 876`).

### `isTrackpadPinchWheel(ctrlKey, physicalCtrlHeld) -> bool` (:295)
```
return ctrlKey and not physicalCtrlHeld
```
True only for the browser-synthesized `ctrlKey` that Chrome/Firefox attach to trackpad-pinch wheel events (no physical Control keydown). A real Ctrl+wheel (physical key tracked via keydown/keyup) returns false and is treated as a hard-clamped zoom (:290-297).

### `computeMaxZoom(imageW, imageH, containerW, containerH, minZoom, fallback) -> f64` (:304)
```
if containerW == 0 or containerH == 0: return fallback
natural = max(imageW / containerW, imageH / containerH)
return max(natural, minZoom + 1)
```
"100 % zoom shows the image pixel-for-pixel". `fallback` is used **only** for an unmeasured container (no upper clamp). Small images are floored at `minZoom + 1` (e.g. 210×210 in 200×200 → natural 1.05 → 2).

### `pinchPanOffset(originOffset, originFocal, originZoom, currentFocal, currentZoom) -> f64` (:326)
```
if not (originZoom > 0) or not (currentZoom > 0): return originOffset
return originOffset + currentFocal/currentZoom - originFocal/originZoom
```
Derivation from `content = screen/zoom − offset`: keep `content` fixed ⇒ `offset' = offset + currentFocal/currentZoom − originFocal/originZoom`. The guard form `!(z > 0)` also catches `NaN`.

### `focalOffset(currentOffset, focal, fromZoom, toZoom) -> f64` (:341)
```
return pinchPanOffset(currentOffset, focal, fromZoom, focal, toZoom)
     = currentOffset + focal * (1/toZoom - 1/fromZoom)
```
Zoom in 1→2 at focal 100 ⇒ `−50`; zoom out 2→1 ⇒ `+50` (:604-610). Un-guarded (delegates guard).

### `projectFocalZoom(currentZoom, currentOffsetX, currentOffsetY, targetZoom, focalX, focalY, rangeX, rangeY) -> {zoom, offsetX, offsetY}` (:353)
```
if not (targetZoom > 0) or not (currentZoom > 0):
    return {currentZoom, currentOffsetX, currentOffsetY}
return {
  zoom: targetZoom,                                  // target ALWAYS honored
  offsetX: clamp(focalOffset(currentOffsetX, focalX, currentZoom, targetZoom), rangeX.min, rangeX.max),
  offsetY: clamp(focalOffset(currentOffsetY, focalY, currentZoom, targetZoom), rangeY.min, rangeY.max)
}
```
Scale never stalls at an edge; the cursor may slip off the focal (:345-352, test :622-628).

### `pinchZoom(initialZoom, initialDistance, currentDistance) -> f64` (:382)
```
return (initialZoom / initialDistance) * currentDistance
```
No guard: zero distance ⇒ Infinity/NaN. Callers guarantee `initialDistance > 0`.

### `doubleTapTargetZoom(zoom, minZoom, maxZoom, zoomStep) -> f64` (:545)
```
return zoom > minZoom ? minZoom : min(zoomStep, maxZoom)
```
Strict `>`; exactly at `minZoom` it zooms **in** to `min(zoomStep, maxZoom)`. No clamp of `zoomStep` against `minZoom`.

---

## 5. Two-finger intent

### `pinchFingerAlignment(a0x,a0y,a1x,a1y, b0x,b0y,b1x,b1y, minTravel = 10) -> f64|null` (:417)
```
dax=a1x-a0x; day=a1y-a0y; dbx=b1x-b0x; dby=b1y-b0y
la=hypot(dax,day); lb=hypot(dbx,dby)
if la < minTravel or lb < minTravel: return null      // strict <; == passes
return (dax*dbx + day*dby) / (la*lb)                  // cosine, NOT clamped to [-1,1]
```

### `pinchMotionComponents(a0..b1) -> {spread, pan}` (:443)
```
axisX=b0x-a0x; axisY=b0y-a0y; L=hypot(axisX,axisY) or 1; ux=axisX/L; uy=axisY/L
dax=a1x-a0x; day=a1y-a0y; dbx=b1x-b0x; dby=b1y-b0y
spread = |(dbx*ux + dby*uy) - (dax*ux + day*uy)|
pan    = hypot((dax+dbx)/2, (day+dby)/2)
```
`spread` = absolute difference of the two fingers' displacements projected on the **original** pair axis (signed spread before `abs`; separation and closing both count). `pan` = magnitude of the mean (centroid) displacement. Planted-finger pinch 0→160 on an 80 px axis ⇒ spread 80, pan 40 (test :663-667); both fingers translating +50 ⇒ spread ≈ 0, pan 50.

### `isTwoFingerPanIntent(spreadDelta, panTravel, alignment) -> bool` (:467)
```
if alignment != null and alignment >= 0.6: return true
return panTravel >= 14 and panTravel > spreadDelta * 1.35
```
Note `spreadDelta` here is the **absolute** `|currentSpan − initialSpan|` passed by the caller (`resolvePinchZoom:515`).

### `pinchEngageSpread(initialDistance, panIntent) -> f64` (:477)
```
if panIntent: return max(28, initialDistance * 0.14)
return 10
```

### `resolvePinchZoom(input) -> {zoom, engaged, baselineDistance}` (:509)
Input: `{initialZoom, initialDistance, currentDistance, engaged, alignment, panTravel}`.
```
if not (initialDistance > 0):
    return { zoom: initialZoom, engaged: engaged, baselineDistance: max(initialDistance, 1) }

spreadDelta = |currentDistance - initialDistance|
panIntent   = isTwoFingerPanIntent(spreadDelta, panTravel, alignment)
gate        = pinchEngageSpread(initialDistance, panIntent)

if not engaged:
    if spreadDelta <= gate:                                   // frozen: no zoom yet
        return { zoom: initialZoom, engaged: false, baselineDistance: initialDistance }
    signed   = currentDistance - initialDistance
    baseline = panIntent ? initialDistance + sign(signed or 1) * gate : initialDistance
    return { zoom: (initialZoom/baseline)*currentDistance, engaged: true, baselineDistance: baseline }

return { zoom: (initialZoom/initialDistance)*currentDistance, engaged: true,
         baselineDistance: initialDistance }
```
Behavior: zoom is pinned at `initialZoom` until spread exceeds the gate; a two-finger slide uses the larger gate (28 px floor, 14 % of span) so span jitter never scales; when a slide *becomes* a pinch, the slop is eaten (baseline shifted by `±gate`) so scale starts at 1 with no pop; a decisive pinch (`panIntent == false`) keeps the contact baseline so a fast spread is not discarded (:500-539, tests :682-726).

Contract detail: on the engaged branch the caller must overwrite its stored `initialDistance` with `baselineDistance` (`use-zoom-gestures.ts:565-569`), so `initialDistance` thereafter *is* the slop-adjusted baseline; zoom then scales from the engage point.

---

## 6. Momentum / velocity

`MomentumSample = {x, y, t}` — screen coords, `t` in **ms** (:553-557). Caller (`use-zoom-gestures.ts:191-195, 582-590`) prunes samples older than `VELOCITY_WINDOW = 100` ms and uses `MOMENTUM_THRESHOLD = 50` screen px/s; it also requires the newest sample to be ≤100 ms old at release (`:739-743`).

### `computeMomentumVelocity(samples, zoom, threshold) -> {vx, vy} | null` (:1027)
```
if samples.length < 2 or zoom <= 0: return null
first = samples[0]; last = samples[n-1]
dt = last.t - first.t                                    // ms
if dt <= 0: return null
vxScreen = ((last.x - first.x) / dt) * 1000              // px/s
vyScreen = ((last.y - first.y) / dt) * 1000
if hypot(vxScreen, vyScreen) <= threshold: return null   // strict > required
return { vx: vxScreen/zoom, vy: vyScreen/zoom }          // offset-space px/s
```
Two-point finite difference only (no regression, no averaging). Speed gate is on the **screen** magnitude; the returned velocity is divided by zoom.

### `computeMomentumTarget(samples, currentX, currentY, zoom, multiplier, threshold) -> {targetX, targetY} | null` (:1049) — deprecated
```
vel = computeMomentumVelocity(samples, zoom, threshold); if null: return null
factor = multiplier / 1000
return { targetX: currentX + vel.vx*factor, targetY: currentY + vel.vy*factor }
```
`multiplier` is the historical projection time in ms (tests use 300 ⇒ 0.3 s). Velocity is already offset-space (:1060).

---

## 7. Core integrator

### `stepPanPhysicsAxis(axis, dt, friction = 3.2, stiffness = 480, damping = 44, stopSpeed = 12, stopDistance = 0.08) -> {position, velocity, settled}` (:1086)

Semi-implicit (symplectic) Euler. Units: position offset px, velocity offset px/s (zoom units for the zoom axis).

```
x = axis.position; v = axis.velocity; min, max, canCoast = axis
if dt <= 0: return {x, v, settled: true}                       // unchanged

out = (x < min) or (x > max)

if out:
    target = (x < min) ? min : max
    a = (target - x)*stiffness - v*damping                     // spring + damper
    v += a*dt
    x += v*dt
    if x >= min and x <= max:                                  // crossed back inside THIS step
        if not canCoast: return {clamp(x,min,max), 0, true}
        if |v| < stopSpeed: return {clamp(x,min,max), 0, true}
        return {clamp(x,min,max), v, false}                    // hand off to coast
    dist = |x - target|
    if |v| < stopSpeed and dist < stopDistance:
        return {x, 0, true}                                    // keep stepped pose (no teleport)
    return {x, v, false}

if not canCoast: return {x, 0, true}

v *= exp(-friction*dt)
x += v*dt
if x < min or x > max: return {x, v, false}                    // leave overshoot for next spring step
if |v| < stopSpeed: return {x, 0, true}
return {x, v, false}
```

Exact branch order matters (:1101-1142). Notes:

- Spring step uses the *whole* `stiffness`/`damping`; `friction` is only used in the in-bounds coast branch.
- Crossing detection is `/inclusive/` (`>= min && <= max`) and only for the spring branch; on crossing, position is snapped to the hard bound (this is the only hard snap in the integrator, and it happens only when a spring step lands exactly on/inside the bound).
- The settle inside the spring branch requires **both** `|v| < stopSpeed` **and** `dist < stopDistance`, and preserves the stepped pose (:1118-1124) — the "no last-pixel teleport" rule (rationale :1015-1020, :1120-1122).
- Coast branch does **not** clamp on overshoot: it returns the out-of-bounds position, so the next call enters the spring branch ("wall bounce", :1135-1138).

Derived behavior (useful sanity checks):
- Zoom snap (`k=600, c=49`, seeded `v0 = −ω·x0`, `ω=24.495`): exponential decay `x(t)=x0·e^(−ωt)`; settle requires `|x| < 0.001` → `t ≈ ln(|x0|/0.001)/24.495`; for `x0 = 2` (6× → 4×) `t ≈ 0.31 s ≈ 19` frames (test asserts `< 40`, :1006); motion always monotone toward the bound, never overshoots (:998-1004).
- Pan coast (`λ=3.2`, `stop=12`): per-frame factor `e^(−3.2/60) = 0.94790`; distance from `v0` to stop ≈ `(v0 − 12)/3.2` px; for `v0 = 800` ⇒ ~246 px, ~1.31 s.

### `stepPanPhysics2D(state, xRange, yRange, canCoastX, canCoastY, dt, spring = {480,44}, friction = 3.2) -> {x,y,vx,vy,settled}` (:1156)
```
xs = stepPanPhysicsAxis({state.x, state.vx, xRange.min, xRange.max, canCoastX},
                        dt, friction, spring.stiffness, spring.damping)
ys = stepPanPhysicsAxis({state.y, state.vy, yRange.min, yRange.max, canCoastY},
                        dt, friction, spring.stiffness, spring.damping)
return {x: xs.position, y: ys.position, vx: xs.velocity, vy: ys.velocity,
        settled: xs.settled and ys.settled}
```
Axes are fully independent; `settled` is the AND. `stopSpeed`/`stopDistance` are never forwarded, so the 2D path always uses `12` / `0.08` even when the caller customizes friction/spring. `canCoast=false` axes still spring home if past their bound (only the in-bounds coast is suppressed, :1152-1155).

---

## 8. Zoom snap seed

### `zoomSnapSeedVelocity(from, target) -> f64` (:626)
```
return (target - from) * sqrt(600)        // sqrt(600) = 24.494897427831781
```
In zoom units/s. With `x0 = from − target`, this is exactly `v0 = −ω·x0`, which cancels the `t·e^(−ωt)` term of the critically damped solution, leaving pure `x0·e^(−ωt)` (:606-613). Applied by the live rAF snap (`zoom-session.ts:626`).

---

## 9. Release-settle bake

### `bakeSettlePath(input: BakeSettleInput) -> BakedSettle | null` (:736)

Inputs (:682-711): `{zoom, minZoom, maxZoom, vz?, offsetX, offsetY, vx, vy, panSpring, panFriction?, geometryAt(zoom)->{x,y}|null, restOffsetsAt(zoom,x,y)->{x,y}, focalX?, focalY?}`. `SettleAxisGeometry = {min, max, overflows}`.

Output (:713-727): `{path: SettlePose[], offsets: number[], durationMs, zoom, offsetX, offsetY}`. `path` excludes the final rest pose; `offsets[i]` is the fractional keyframe time (0..1, exclusive) of `path[i]`; the rest pose is the **extra final keyframe** supplied by the caller.

```
// --- initialize zoom axis -------------------------------------------------
z = input.zoom
bound = clamp(z, minZoom, maxZoom)
zoomActive = |z - bound| > 1e-6
vz = input.vz ?? (zoomActive ? zoomSnapSeedVelocity(z, bound) : 0)
if not zoomActive: vz = 0                        // carried velocity discarded in-bounds

// --- initialize pan axes --------------------------------------------------
x = input.offsetX; y = input.offsetY; vx = input.vx; vy = input.vy
geo = geometryAt(z)                              // ranges at the *initial* (unclamped) zoom
if geo == null: return null
outX = x < geo.x.min or x > geo.x.max
outY = y < geo.y.min or y > geo.y.max
if not geo.x.overflows and not outX: vx = 0      // locked axis: kill coast
if not geo.y.overflows and not outY: vy = 0
panActive = outX or outY or hypot(vx,vy) >= 12   // PAN_PHYSICS_STOP_SPEED, inclusive
if not zoomActive and not panActive: return null

// --- focal glue eligibility (evaluated at the REST zoom) ------------------
gBound = geometryAt(bound)
glueX = (input.focalX != null) and (gBound?.x.overflows == true)
glueY = (input.focalY != null) and (gBound?.y.overflows == true)

path = []; frames = 0
while (zoomActive or panActive) and frames < 720:
    frames += 1
    zPrev = z

    // (1) ZOOM SPRING  (always critically damped, min == max == bound)
    if zoomActive:
        step = stepPanPhysicsAxis({position:z, velocity:vz, min:bound, max:bound,
                                   canCoast:false},
                                  dt = 1/60, friction = 3.2,
                                  stiffness = 600, damping = 49,
                                  stopSpeed = 0.08, stopDistance = 0.001)
        vz = step.velocity
        z  = step.position                       // never teleport to bound
        if step.settled: zoomActive = false; vz = 0

    // (2) FOCAL GLUE  (only on axes pannable at rest; once per zoom change)
    if zPrev != z and (glueX or glueY):
        if glueX: x = focalOffset(x, input.focalX, zPrev, z)
        if glueY: y = focalOffset(y, input.focalY, zPrev, z)

    // (3a) LIVE-STYLE PAN STEP, ranges re-derived at the animating zoom
    if panActive:
        g = geometryAt(z)
        if g == null: break                      // abort trajectory mid-flight
        next = stepPanPhysics2D({x,y,vx,vy}, g.x, g.y, g.x.overflows, g.y.overflows,
                                dt = 1/60, spring = panSpring, friction = input.panFriction)
        x,y,vx,vy = next
        if next.settled: panActive = false       // keep last integrated pose
    // (3b) NO PAN OF ITS OWN: glide offsets to rest in step with the zoom
    else if zPrev != z:
        rest = restOffsetsAt(bound, x, y)
        if rest.x != x or rest.y != y:
            denom = zPrev - bound
            f = (denom != 0) ? min(1, max(0, (zPrev - z)/denom)) : 1
            x += (rest.x - x) * f
            y += (rest.y - y) * f

    path.push({zoom:z, offsetX:x, offsetY:y})

// --- finalize -------------------------------------------------------------
if z != bound and (glueX or glueY):              // land exactly on the bound
    if glueX: x = focalOffset(x, input.focalX, z, bound)
    if glueY: y = focalOffset(y, input.focalY, z, bound)
rest = restOffsetsAt(bound, x, y)

total = path.length + 1                          // rest frame adds one interval
durationMs = total * (1/60) * 1000

if path.length > 64:
    stride = ceil(path.length / 64)
    kept = []; offsets = []
    for i = stride-1; i < path.length-1; i += stride:
        kept.push(path[i]); offsets.push((i+1)/total)
    kept.push(path[path.length-1]); offsets.push(path.length/total)
else:
    kept = path; offsets = [ (i+1)/total for i in 0..path.length-1 ]

return { path: kept, offsets, durationMs, zoom: bound, offsetX: rest.x, offsetY: rest.y }
```

Ordering / composition rules (all load-bearing):

1. Zoom is integrated **before** the offsets in each frame; the pan step then reads `geometryAt(z)` at the *new* zoom (:805), exactly like the live per-tick re-measure (:802-804).
2. Focal glue runs between them, comparing exact doubles (`zPrev !== z`) and using `focalOffset` per axis — only axes that will be pannable at rest (`gBound.…overflows === true`) are glued (:763-768). Otherwise an under-min / letterboxed snap scales about home and the rest-glide would drag offsets back (visible x/y drift, :763-766; test :1042-1066).
3. When pan is inactive but zoom is moving, offsets follow their rest target by the **same fraction of remaining zoom distance** travelled this frame (`f` above), so zoom and offsets settle as one motion (:827-838). `denom < 0` when `z < bound`; numerator also negative ⇒ `f ≥ 0`.
4. `panActive` is sticky: once false it never re-arms, but zoom may re-arm nothing else. The loop exits when both are false.
5. `if !geo: break` leaves a possibly empty `path`; `total = 1`, `durationMs = 16.667`, `offsets = []` — a degenerate but non-null result.
6. Hard cap 720 frames (12.0 s): a very long coast is truncated; the committed rest pose is still exact, so the visible behavior is a fast cut to rest at 12 s.
7. Decimation keeps every `stride`-th simulated frame starting at index `stride-1`, always appends the final simulated frame, and stores each kept frame's **true** time `(i+1)/total` — playback timing is unchanged; only intermediate samples are dropped (:856-871). Hence `kept.length ≤ 64 + 1` and the last offset is `path.length/total = 1 − (1/60 s)/durationMs` (test :1124-1127).
8. Pan settle thresholds inside the bake are the universal `12` px/s and `0.08` px (:1113-1124), *not* the zoom thresholds.
9. `vz` is only honored when the zoom starts out of bounds; if in bounds it is forced to 0 (:742-743). An injected near-zero `vz` must ease in from that state rather than re-seed (test :1099-1105).
10. Null return conditions: no geometry at entry; already at rest with no motion (`!zoomActive && !panActive`). A letterboxed axis with velocity is zeroed before the arming test, so a pure vertical flick on a y-locked image returns `null` (test :1107-1110).

Consumer wiring (for exactness of the callbacks): `geometryAt = panOffsetRange(...)`, `restOffsetsAt = clampOffsetToViewport(...)` (`zoom-session.ts:476-480`); `panSpring` = mouse `{480,44}` for mouse/touch release? — mouse `{480,44}`, touch `{210,30}` (`zoom-session.ts:577`), keyboard `{480,44}` with `panFriction = 5` (`zoom-session.ts:604`); default duration for discrete zoom `300` ms (`lightbox-zoom-runtime.tsx:37`).

---

## 10. Discrete zoom bake

### `lerpSettlePoseMatrix(a, b, t) -> SettlePose` (private, :934)
Mirrors CSS matrix interpolation of `scale(z) translate(x,y)`, where the matrix translation entries are `z·x`, `z·y`:
```
z = a.zoom + (b.zoom - a.zoom)*t
if not (z > 0): return copy(b)                     // all fields from b
e = a.zoom*a.offsetX + (b.zoom*b.offsetX - a.zoom*a.offsetX)*t
f = a.zoom*a.offsetY + (b.zoom*b.offsetY - a.zoom*a.offsetY)*t
return { zoom: z, offsetX: e/z, offsetY: f/z }
```
Extrapolates for `t ∉ [0,1]` (overshoot). Invariant (test :1249-1261): with `from = (1, 0)`, `to = (2, −50)`, `x(t) = (−100·t)/z` where `t = (z − z_a)/(z_b − z_a)`.

### `bakeDiscreteZoomPath({from, to, vZoom?, durationMs}) -> BakedDiscreteZoom | null` (:959)
```
if not (from.zoom > 0) or not (to.zoom > 0) or not (durationMs > 0): return null
zoomDelta = to.zoom - from.zoom
if |zoomDelta| < 1e-9: return null                  // pure-offset move → caller uses 2-keyframe tween

rawTangent = ((vZoom ?? 0) * (durationMs/1000)) / zoomDelta    // ds/dτ
m0 = clamp(rawTangent, -4, +4)

n = 32
path = []; offsets = []

if |m0| < 0.02:                                     // FROM REST: exact CSS ease-in-out, parametric
    (x1,y1,x2,y2) = (0.42, 0, 0.58, 1)
    for i = 1 .. n-1:                               // 31 samples, t = 1/32 .. 31/32
        t = i/n; omt = 1 - t
        b1 = 3*omt^2*t; b2 = 3*omt*t^2; t3 = t^3
        bx = b1*x1 + b2*x2 + t3                     // bezier X = time
        by = b1*y1 + b2*y2 + t3                     // bezier Y = progress  (y1=0, y2=1)
        offsets.push(bx)
        path.push(lerpSettlePoseMatrix(from, to, by))

else:                                               // CARRIED VELOCITY: cubic Hermite
    for i = 1 .. n-1:
        t = i/n; t2 = t*t; t3 = t2*t
        s = m0*(t3 - 2*t2 + t) + (3*t2 - 2*t3)      // s(0)=0, s'(0)=m0, s(1)=1, s'(1)=0
        offsets.push(t)                             // uniform time
        path.push(lerpSettlePoseMatrix(from, to, s))

return { path, offsets, durationMs }                // duration unchanged
```
Properties:

- Rest branch is a *parametric* bake of `cubic-bezier(0.42, 0, 0.58, 1)`: keyframe offset = curve **x** (time), keyframe value parameter = curve **y** (progress). No root solving is needed because `x(t)` is monotonic (:977-992). First sample at `t=1/32` has `y ≈ 0.0009` of the delta ("slow-in", test :1208); `t = 0.5` lands exactly at `(x=0.5, y=0.5)`, i.e. half zoom at half time (test :1202-1206). Only 31 intermediate keyframes are emitted; the target is the caller's final keyframe.
- Hermite branch: `s(τ)` is cubic with zero end slope. The carried-tangent term `τ(1−τ)²` peaks at `τ = 1/3` with value `4/27 ≈ 0.14815`, so max mid-curve overshoot ≈ `0.14815·m0` of the delta: with `m0` capped at 4 that is ≤ 59.3 % of the zoom step (test: 1.8→2 with `vZoom 8`, D 0.3 ⇒ raw 12 → m0 4 ⇒ max ≈ 2.0296 < 2.2, :1233-1247).
- `m0` is a **normalized progress slope**: `v · D / Δz`, so it is dimensionless; the cap ±4 bounds Hermite overshoot.
- Degenerate cases: `vZoom` inside bounds but `zoomDelta = 0` still returns `null` (test :1172-1185); non-positive duration returns `null`.
- Downstream expectation: keyframe `offsets` are linear-interpolated by the animation engine, so the baked curve is a 32-segment piecewise-linear approximation of the bezier/Hermite (:883-889).

---

## 11. Native-port checklist (observable equivalences)

- **No DOM, no CSS scroll-snap, no View Transitions, no pinch events in this file.** Everything is arithmetic; the only browser coupling is (a) CSS `transform: scale() translate()` composition order, reproduced by `lerpSettlePoseMatrix` and by the `screen = (content + offset)·zoom` convention; (b) the CSS `ease-in-out` cubic-bezier being reproduced as sampled keyframes; (c) WAAPI consuming `path` + explicit `offsets` with linear interpolation between keyframes.
- **Exact float semantics to preserve**: `Math.sign` (`0` and `-0` distinct), `Math.round` half-toward-`+∞`, `Math.hypot`, `**` with exponent `sign(delta)`, `x ?? y` nullish semantics for `vz`/`vZoom`/`focalX`/`focalY` (`undefined` vs `0` matters: `focalX: 0` **is** a focal point and enables glue; `null`/absent disables).
- **Exact-equality comparisons** used as control flow: `zPrev !== z` (:797, :827), `rest.x !== x` (:832), `gBound?.x.overflows === true` (:767). Keep the same arithmetic order (`focalOffset` evaluated left-to-right, same associativity) or these can flip.
- **No reduced-motion logic here.** Callers branch before calling (`zoom-session.ts:528-543` hard-set rest pose; `use-pull-to-dismiss.ts:307` duration 0). Reduced motion in this module's terms = "apply `bound`/`rest` instantly".
- **No RTL / direction dependence**: all axes are signed Cartesian values from `focal`/`offset`; nothing flips. Direction is handled by offset signs.
- **No first/last-slide logic**; pan clamping is image-vs-viewport only.
- Spring integrator is fixed-step, so behavior must be reproduced with the same `dt` and the same step order (`v += a·dt` then `x += v·dt`, and `v *= exp(−λ·dt)` before `x += v·dt`), not with a closed-form solution, to match the exact sampled path that tests pin (e.g. `baked.path.length < 40` for the 6→4 snap, `pos ≈ 100` within 0.5 for the 30 px overscroll settle over ≤180 frames, :865-885).

---

## 12. Test-pinned invariants (regression contract)

- `rubberBandDistance(1e9, 400) ∈ (399, 400)` (:352-355); in-range `rubberBandClamp`/`elasticClamp` are identity (:365-370, :269-274).
- `elasticClamp`/`invertElasticClamp` round-trip exactly for `factor = 0.2` (:297-300).
- `isPerceptibleZoomSnapback(4.00001,1,4) = false`; `isPerceptibleZoomSnapback(1−0.02,1,4) = true`; `(4+0.02,1,4) = false` (:310-335).
- `panOffsetRange`: symmetric stage ⇒ `±maxPanOffset` (:436-443); fit ⇒ `{0,0,false}` at `minZoom` (:445-447); asymmetric stage widens toward the short-chrome side (:449-456); home lerp equals `((z−minZoom)/(zoomFit−minZoom))·δ` (:458-466); at transition the range midpoint equals δ (:473-481).
- `clampOffset` pins to `±maxPanOffset` and to `0` when no overflow (:495-511); `clampOffsetToViewport` equals `clampOffset` for concentric rects (:485-493).
- `scaleZoom` caps at ×2/÷2 (:527-534); `computeMaxZoom` floors at `minZoom+1` and falls back only when unmeasured (:556-569).
- `resolvePinchZoom` frozen under pan-mode slop (2, 80→92, alignment .95 ⇒ zoom 2) (:682-694); decisive pinch 80→160 at zoom 2 ⇒ 4 with baseline 80 (:696-708); slide→pinch at 80→109 ⇒ baseline 108, zoom `pinchZoom(2,108,109)` (:710-725).
- `stepPanPhysicsAxis`: coast keeps direction and decays (:835-844); outward velocity overshoots the bound then reverses (:846-863); overscrolled rest settles onto the bound with `v = 0` within 180 frames (:865-885); locked at-rest axis is a no-op (:887-895).
- `bakeSettlePath` returns `null` at rest (:989-991); zoom return is strictly decreasing, ≥ bound, `< 40` frames, last frame within `0.002` of the bound with a smooth penultimate gap `< 0.05` (:993-1014); focal glue exact to 3 dp at every pose (:1016-1040); letterboxed under-min snap produces all-zero offsets (:1042-1066); held overscroll glides to `rest` (600→400) (:1068-1076); last offset frame within `0.1` px of rest (:1078-1086); flick deltas shrink monotonically (:1088-1097); letterboxed axis never coasts (`null`) (:1107-1110); offsets strictly increasing, all `< 1` (:1112-1128); long coast decimated to ≤64 keyframes with speed-per-unit-time still decreasing (:1130-1165).
- `bakeDiscreteZoomPath`: zero delta ⇒ `null` even with velocity (:1172-1185); rest branch monotone, `≤` target, midpoint `(0.5, 0.5)`, first sample `< 1 %` of the delta (:1187-1209); zoom-out mirrored (:1211-1223); carried velocity makes the first sample faster than cold start (:1225-1231); overshoot bounded `< 2.2` for 1.8→2 at `vZoom 8` (:1233-1247); matrix-lerp line exact to 6 dp (:1249-1261); offsets strictly increasing `< 1` in both branches (:1263-1279).