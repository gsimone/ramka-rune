## Test inventory (all `*.test.ts(x)` under `packages/ramka`)

| Lines | File |
|---|---|
| 8604 | `src/lightbox/lightbox.test.tsx` |
| 1910 | `src/lightbox/lightbox-slides.test.tsx` |
| 1396 | `src/lightbox/keyed-triggers.test.tsx` |
| 1280 | `src/lightbox/gesture-math.test.ts` |
| 947 | `src/lightbox/vt-composited-morph.test.ts` |
| 928 | `src/lightbox/lightbox-thumbnail-strip.test.tsx` |
| 770 | `src/lightbox/lightbox-placeholder.test.tsx` |
| 388 | `src/lightbox/pose-controller.test.ts` |
| 391 | `src/render/use-render.test.tsx` |
| 350 | `src/lightbox/zoom-session.test.ts` |
| 343 | `src/lightbox/lightbox-virtual-slides.test.tsx` |
| 287 | `src/lightbox/vt-input-guard.test.ts` |
| 272 | `src/lightbox/zoom-engine-swap.test.tsx` |
| 266 | `src/lightbox/engine-warm-up.test.tsx` |
| 243 | `src/lightbox/identity-api.test.tsx` |
| 223 | `src/lightbox/use-accessible-name-warning.test.tsx` |
| 209 | `src/lightbox/morph-border-radius.test.ts` |
| 206 | `src/render/merge-props.test.ts` |
| 180 | `src/lightbox/lightbox-slides-geometry.test.ts` |
| 179 | `src/lightbox/firefox-full-bleed-capture.test.ts` |
| 169 | `src/lightbox/lazy-runtime-failure.test.tsx` |
| 156 | `src/lightbox/lightbox-trigger-ssr.test.tsx` |
| 147 | `src/lightbox/morph-target.test.ts` |
| 131 | `src/lightbox/lightbox-csp.test.tsx` |
| 127 | `src/render/use-merged-refs.test.tsx` |
| 117 | `src/lightbox/lightbox-state-attributes.test.tsx` |
| 112 | `src/lightbox/lightbox-slides-ssr.test.tsx` |
| 106 | `src/lightbox/lightbox-csp.client.test.tsx` |
| 92 | `src/lightbox/vt-morph-radius.test.ts` |
| 88 | `src/lightbox/lightbox-part-identity.test.tsx` |
| 85 | `src/lightbox/vt-name-isolation.test.ts` |
| 84 | `src/lightbox/lightbox-style-sheets.test.ts` |
| 83 | `src/lightbox/is-android-blink.test.ts` |
| 78 | `src/lightbox/vt-structural-styles.test.tsx` |
| 75 | `src/lightbox/vt-timing.test.ts` |
| 69 | `src/lightbox/lightbox-media.test.tsx` |
| 66 | `src/react-compat.test.tsx` |
| 61 | `src/lightbox/vt-capture-yield.test.ts` |
| 60 | `src/lightbox/identity-api-ssr.test.tsx` |
| 54 | `src/lightbox/is-firefox.test.ts` |
| 45 | `src/lightbox/scroll-trigger.test.ts` |
| 25 | `src/lightbox/crossfade.test.ts` |

**No dedicated test file exists for `pull-math.ts` or `lightbox-thumbnail-strip-geometry.ts`.** Their vectors live in `gesture-math.test.ts` (imports `pull-math` at 44-53) and `lightbox-thumbnail-strip.test.tsx` (indirect). There is no `slides-geometry`-for-thumbnails module; slide geometry is `lightbox-slides-geometry.ts`.

---

## 1. Shared primitives (`gesture-shared.ts`)

```
distance(ax, ay, bx, by) = hypot(ax-bx, ay-by)                  // :10
clamp(v, min, max) = min(max(v, min), max)                      // :15
round(v, d) = Math.round(v * 10^d) / 10^d                       // :20
```
Vectors (test 66-108): `distance(5,5,5,5)=0`; `distance(0,0,3,4)=5`; `distance(1,2,4,6)==distance(4,6,1,2)`; `clamp(5,0,10)=5`, `clamp(-3,0,10)=0`, `clamp(42,0,10)=10`; `round(1.23456,2)=1.23`, `round(1.23556,3)=1.236`, `round(0.1+0.2,5)=0.3`, `round(2.7,0)=3`.
**Native flag:** JS `Math.round` rounds −0.5 → −0; Rust `f64::round` → −1. Reimplement JS semantics (`(x.fract() >= 0.5) ? ceil : floor` style) or `round` outputs at bound edges can differ by 1 ulp-of-decimals.

---

## 2. Gesture math (`gesture-math.ts`) — constants

| Const | Value | Src |
|---|---|---|
| `ELASTIC_FACTOR` | 0.2 | gesture-math.ts:25 |
| `RUBBER_BAND_CONSTANT` | 0.28 | :34 |
| `RUBBER_BAND_DIMENSION_FACTOR` (touch) | 0.16 | :41 |
| `RUBBER_BAND_DIMENSION_FACTOR_MOUSE` | 0.09 | :47 |
| `ZOOM_SNAPBACK_HAPTIC_MIN_OVERSHOOT` | 0.01 | :136 |
| `PINCH_ENGAGE_SPREAD` | 10 | :396 |
| `PINCH_ENGAGE_SPREAD_PAN` | 28 | :399 |
| `PINCH_ENGAGE_SPREAD_PAN_RATIO` | 0.14 | :402 |
| `PINCH_PAN_ALIGNMENT` | 0.6 | :405 |
| `PINCH_ALIGNMENT_MIN_TRAVEL` | 10 | :408 |
| `PINCH_PAN_TRAVEL` | 14 | :411 |
| `PINCH_PAN_DOMINANCE` | 1.35 | :414 |
| `PAN_PHYSICS_FRICTION` | 3.2 | :566 |
| `KEYBOARD_PAN_FRICTION` | 5 | :579 |
| `PAN_PHYSICS_SPRING_MOUSE` | k=480, c=44 | :590 |
| `PAN_PHYSICS_SPRING_TOUCH` | k=210, c=30 | :596 |
| `ZOOM_SNAP_SPRING` | k=600, c=49 | :615 |
| `ZOOM_SNAP_STOP_SPEED` | 0.08 (zoom/s) | :635 |
| `ZOOM_SNAP_STOP_DISTANCE` | 0.001 (zoom) | :637 |
| `SETTLE_BAKE_DT` | 1/60 s | :655 |
| `SETTLE_BAKE_MAX_FRAMES` | 720 | :657 |
| `SETTLE_BAKE_MAX_KEYFRAMES` | 64 | :668 |
| `DISCRETE_ZOOM_EASE` | 0.42, 0, 0.58, 1 | :897 |
| `DISCRETE_ZOOM_BAKE_SAMPLES` | 32 | :899 |
| `DISCRETE_ZOOM_MAX_CARRY_TANGENT` | 4 | :904 |
| `DISCRETE_ZOOM_MIN_CARRY_TANGENT` | 0.02 | :906 |
| `PAN_PHYSICS_STOP_SPEED` | 12 px/s | :1014 |
| `PAN_PHYSICS_STOP_DISTANCE` | 0.08 px | :1020 |

### 2.1 Clamping / rubber-band (test 269-512)

`elasticClamp(v,min,max,f=0.2)`: in-range → `v`; `v<min → min-(min-v)*f`; `v>max → max+(v-max)*f`.
Vectors: `elasticClamp(3,1,4)=3`; `(1,1,4)=1`; `(4,1,4)=4`; `(5,1,4)=4.2` (`4+1*0.2`); `(0,1,4)=0.8`; `(5,1,4,0.5)=4.5`.

`invertElasticClamp(d,min,max,f=0.2)`: identity in range; `d<min → min-(min-d)/f`; `d>max → max+(d-max)/f`; `f<=0` → hard clamp. Round-trip: `invertElasticClamp(elasticClamp(8,1,4),1,4)≈8`; `(elasticClamp(0.5,1,4))≈0.5`.

`isPerceptibleZoomSnapback(z,min,max) = |z - clamp(z,min,max)| > clampedBound * 0.01`.
Vectors: `(2,1,4)=false`; `(1,1,4)=false`; `(4,1,4)=false`; `(4.00001,1,4)=false`; `(4+4*0.01*0.99,1,4)=false`; `(0.999,1,4)=false`; `(elasticClamp(5,1,4)=4.2,1,4)=true`; `(elasticClamp(0.5,1,4)=0.9,1,4)=true`; `(1-0.02,1,4)=true` (0.02 > 0.0098); `(4+0.02,1,4)=false` (0.02 < 0.04).

`rubberBandDistance(x,d,c=0.28)`: 0 if `x<=0 || d<=0 || c<=0`; else `(x*d*c)/(d+c*x)`.
Vectors: `(0,400)=0`; `(-10,400)=0`; `(50,0)=0`; `(100,400,c)` must equal formula; `(1e9,400)` ∈ (399,400) = 399.9994286; `(20,400)=5.52268` (0 < · < 20).

`rubberBandClamp(v,min,max,dim,c=0.28)`: `v<min → min-rb(min-v)`; `v>max → max+rb(v-max)`.
Vectors: `(3,1,4,400)=3`; `(1,1,4,400)=1`; `(4,1,4,400)=4`; `(104,1,4,400)=4+rb(100,400)=30.1682`; `(1-100,1,4,400)=1-rb(100,400)=-25.1682`.

`rubberBandPanDimension(vp,z,f=0.16) = (vp*f)/z`, 0 if `vp<=0 || z<=0`.
Vector: `(400,2)=(400*0.16)/2=32`. Zoom-invariance test (382-393): `rb(80/z, dim(vp,z))*z` equal for z=1.5 and z=3 at vp=400 → both `16.59259259`.

`elasticClampSymmetric(v,max,f=0.2)`: `|v|<=max → v`; else `(max+(|v|-max)*f)*sign(v)`.
Vectors: `(10,20)=10`; `(-20,20)=-20`; `(30,20)=22`; `(-30,20)=-22`.

`maxPanOffset(c,cont,z) = max((c*z-cont)/2/z, 0)`.
Vectors: `(100,200,1)=0`; `(200,200,2)=50`.

`clampOffset(ox,oy,cw,ch,contw,conth,z) = { min(|ox|,maxX)*sign(ox), min(|oy|,maxY)*sign(oy) }`.
Vectors: `(1000,-1000,200,200,200,200,2)={50,-50}`; `(10,-20,…same)= {10,-20}`; `(30,30,100,100,200,200,1)={0,0}`.

`panOffsetRange(c,z,vs,ve,stageCenter,minZoom=1)` (src :189-217):
```
if (z<=0 || c<=0) → {0,0,false}
vp=ve-vs; vc=(vs+ve)/2
alignStart=(vs-sc)/z + c/2 ; alignEnd=(ve-sc)/z - c/2
if (c*z <= vp+0.5):                  // fits (0.5px epsilon)
    zoomFit = vp/c
    if zoomFit <= minZoom+1e-6 || z <= minZoom+1e-6 → {0,0,false}
    t = clamp((z-minZoom)/(zoomFit-minZoom),0,1)
    home = t * ((vc-sc)/zoomFit)
    → {min:home,max:home,overflows:false}
else → {min:alignEnd,max:alignStart,overflows:true}
```
Vectors (test 436-483, values computed from the formula):
- `(200,2,0,200,100)` → `{-50,50,true}`.
- `(100,1,0,200,100)` → `{0,0,false}`.
- `(300,2,0,400,180)` → `{-40,60,true}`; `(300,2,0,400,200)` → `{-50,50,true}` (asymmetric min **and** max strictly greater than symmetric).
- lerp-home: `(200,1.5,0,400,180,1)` → `{5,5,false}`; expected `((1.5-1)/(2-1)) * ((200-180)/2) = 5`. `(200,2,0,400,180,1)` → `{10,10,false}` (at fit, `≤`, home = δ = 10).
- just over: `z = (400+0.5)/200 + 0.01 = 2.0125` → overflows; `(min+max)/2 ≈ (200-180)/2.0125 = 9.93789`; `min ≤ 9.93789+1e-9`, `max ≥ 9.93789-1e-9`.

`clampOffsetToViewport(...)` must equal `clampOffset` when viewport and stage share a center (test 485-493): both yield `{50,-50}` for `(1000,-1000,200,200,2)`.

### 2.2 Zoom step / focal / pinch (test 518-740)

`scaleZoom(v, delta, factor) = v * min(1+|delta/factor|, 2)^sign(delta)`.
Vectors with factor 100: `(1,100)→2`; `(2,-100)→1`; `(1,100000)→2` (cap 2); `(4,-100000)→2` (4/2); `(3,0,100)=3` (`sign(0)=0`, exponent 0).

`isTrackpadPinchWheel(ctrlKey, physicalCtrl) = ctrlKey && !physicalCtrl`.
Vectors: `(true,false)=true`; `(true,true)=false`; `(false,false)=false`; `(false,true)=false`.

`computeMaxZoom(iw,ih,cw,ch,minZoom,fallback)`: if `cw===0||ch===0` → fallback; else `max(max(iw/cw, ih/ch), minZoom+1)`.
Vectors: `(4000,3000,0,0,1,4)=4`; `(800,400,200,200,1,4)=4` (`max(4,2)=4`); `(210,210,200,200,1,4)=2` (`max(1.05,2)`).

`pinchPanOffset(oOff,oFocal,oZoom,cFocal,cZoom)`: if `!(oZoom>0) || !(cZoom>0)` → `oOff`; else `oOff + cFocal/cZoom - oFocal/oZoom`.
Vectors: `(10,50,2,50,3)=focalOffset(10,50,2,3)=10+50/3-25 = 1.66667`; `(10,40,2,40,2)=10`; `(0,20,2,80,2)=30` (`80/2-20/2`); `(0,0,1,40,2)=20`; `(7,10,0,20,2)=7`; `(7,10,2,20,0)=7`.

`focalOffset(cur,f,from,to) = cur + f/to - f/from`.
Vectors: `(10,50,2,2)=10`; `(0,100,1,2)=-50`; `(0,100,2,1)=+50`.

`projectFocalZoom(cz,ox,oy,tz,fx,fy,rx,ry)`: `!(tz>0)||!(cz>0)` → unchanged; else `zoom=tz`, `offset = clamp(focalOffset(...), range)` per axis.
Vectors: `(2,0,0,1.5,80,0,{-100,100},{-100,100})` → `zoom 1.5`, `offsetX = focalOffset(0,80,2,1.5) = 80/1.5-80/2 = 13.3333`, `offsetY 0`. `(3,40,0,1.2,200,0,{-20,20},{0,0})` → `zoom 1.2`, `offsetX = 20` (unclamped `40+200/1.2-200/3 = 140 > 20`), `offsetY 0`.

`pinchZoom(initZ, d0, d1) = (initZ/d0)*d1`. Vectors: `(1,100,200)=2`; `(2,200,100)=1`.

`pinchFingerAlignment(a0,a1,b0,b1,minTravel=10)`: `null` if `hypot(da)<10` or `hypot(db)<10`; else cosine `(da·db)/(|da||db|)`.
Vectors: `(0,0,40,0, 80,0,120,0)=1`; `(40,0,0,0, 80,0,120,0)=-1`; `(0,0,2,0, 80,0,140,0)=null`.

`pinchMotionComponents`: unit axis `u=(b0-a0)/|b0-a0|` (`||1` guard); `spread=|db·u − da·u|`; `pan=hypot((da+db)/2)`.
Vectors: `(0,0,50,0,80,0,130,0)` → `pan=50`, `spread≈0 (<1)`; `(0,0,0,0,80,0,160,0)` → `spread=80`, `pan=40`.

`isTwoFingerPanIntent(spreadDelta,panTravel,alignment)`: `alignment!=null && alignment>=0.6` → true; else `panTravel>=14 && panTravel > spreadDelta*1.35`.
Vectors: `(8,40,0.95)=true`; `(40,10,-0.9)=false`.
`pinchEngageSpread(d0,panIntent)`: panIntent → `max(28, d0*0.14)`; else `10`. Vectors: `(80,true)=28`; `(80,false)=10`.

`resolvePinchZoom({...})` (src :509-539; test 682-726):
```
if !(initialDistance>0) → {zoom:initialZoom, engaged, baselineDistance:max(d0,1)}
spreadDelta = |d - d0|
panIntent = isTwoFingerPanIntent(spreadDelta, panTravel, alignment)
gate = pinchEngageSpread(d0, panIntent)
if !engaged:
   spreadDelta <= gate → {initialZoom, false, d0}
   signed = d - d0
   baseline = panIntent ? d0 + sign(signed||1)*gate : d0
   → {pinchZoom(initZ, baseline, d), true, baseline}
else → {pinchZoom(initZ, d0, d), true, d0}
```
Vectors: `{initZ 2, d0 80, d 92, engaged false, align 0.95, pan 50}` → `{engaged false, zoom 2}` (spread 12 ≤ gate 28). `{2,80,160,false,-1,0}` → `{engaged true, zoom 4, baseline 80}`. `{2,80,80+28+1=109,false,0.95,40}` → `{engaged true, baseline 108, zoom = 2*(109/108) = 2.018518}`.

`doubleTapTargetZoom(z,min,max,step)`: `z>min → min`; else `min(step,max)`. Vectors: `(2.5,1,4,2)=1`; `(1,1,4,2)=2`; `(1,1,1.5,2)=1.5`.

### 2.3 Momentum / physics (test 746-913)

`computeMomentumVelocity(samples, zoom, threshold)` (src :1027): `<2 samples` or `zoom<=0` → null; `dt<=0` → null; screen v = `((last-first)/dt)*1000`; `hypot(vx,vy) <= threshold` → null; else `{vx/zoom, vy/zoom}`. → **`<=`** is non-strict.
Vectors: `([{0,0,0},{100,0,100}],2,50)` → `{vx:500, vy:0}`.

`computeMomentumTarget(samples,cx,cy,zoom,mult,thresh)` (deprecated): null from above; `factor=mult/1000`; `target = current + v*factor`.
Vectors: multiplier 300, threshold 50: `([],…)=null`; one sample → null; `dt=0` → null; `[{0,0,0},{1,0,1000}]` (1 px/s) → null; `[{0,0,0},{100,0,100}]` zoom 2 → `targetX = 0 + (1000*0.3)/2 = 150`, `targetY=0`; `[{0,0,0},{0,100,100}]` zoom 1, current (10,20) → `targetY = 20+300 = 320`, `targetX=10`.

`stepPanPhysicsAxis(axis, dt, friction=3.2, k=480, c=44, stopSpeed=12, stopDistance=0.08)` (src :1086-1143):
```
dt<=0 → unchanged, settled
out = x<min || x>max
if out:
   target = x<min ? min : max
   a = (target-x)*k - v*c ; v += a*dt ; x += v*dt
   if x within [min,max]:                       // crossed back
       !canCoast → {clamp(x), 0, settled}
       |v|<stopSpeed → {clamp(x), 0, settled}
       else → {clamp(x), v, not settled}        // velocity handed to coast
   if |v|<stopSpeed && |x-target|<stopDistance → {x (NOT snapped), 0, settled}
   else → {x, v, not settled}
if !canCoast → {x, 0, settled}
v *= exp(-friction*dt) ; x += v*dt
if x out of bounds → {x, v, not settled}        // overshoot left for next spring step
if |v| < stopSpeed → {x, 0, settled}
else → {x, v, not settled}
```
Exact 1/60 steps (computed):
- `{pos 0, v 400, ±100, coast}` → `{6.320426, 379.225575, not settled}`.
- `{pos 0, v 300, ±100}` → `{4.740320, 284.419182}` (test 898-913 asserts `y` stays 0, `vy=0`, `settled=false` with y-range `{0,0}` non-coasting).
- `{pos 0, v 500, min 0, max 0, canCoast false}` → `{0,0,settled}`.
- `{pos 100, v 600, ±100}`: 12 steps → `{101.396043, −20.936631}`, peak `110.744725` (test: peak>100, v<600).
- `{pos 130, v 0}` settles in **28** frames at `{100.066318, 0}` (test: settled within 180, pos≈100±0.5, v=0).

### 2.4 Release bake (`bakeSettlePath`, src :736-874; test 969-1166)

Loop: fixed `dt=1/60`, max 720 frames, records every frame; `durationMs = (pathLen+1)*1000/60`; decimate only if `pathLen>64` (`stride=ceil(len/64)`, keep indices `stride-1, 2*stride-1, …` plus last; offsets `(i+1)/total`, last `pathLen/total`).

Zoom seeding: `bound=clamp(z,min,max)`; `zoomActive = |z-bound|>1e-6`; `vz = input.vz ?? (bound-z)*sqrt(600)`; if not active `vz=0`. Zoom step uses `stepPanPhysicsAxis({position:z, velocity:vz, min:bound, max:bound, canCoast:false}, 1/60, 3.2, 600, 49, 0.08, 0.001)`.
Pan arming: `vx=0` if `!geo.x.overflows && !outX` (same for y); `panActive = outX||outY||hypot(vx,vy) >= 12`.
Focal glue only if `focalX!=null && geometryAt(bound).x.overflows` (ditto y); applied per step as `focalOffset(x, fx, zPrev, z)`, plus a final glue from last z to bound.
Offsets with no pan: glide by `f = clamp((zPrev-z)/(zPrev-bound),0,1)`, `x += (restX-x)*f`.

Exact vectors for the test's `base` geometry (`x ±100*zoom overflows`, `y {0,0}`) and `panSpring {480,44}`:
- rest at `{zoom 2, offsetX 50}` → `null`.
- `{zoom 6}` → `bound 4`; 31 raw path frames → `durationMs = 32*16.667 = 533.3333`; `offsets[k]=(k+1)/32`; last offset `0.96875`; first zooms `5.516976, 5.175592, 4.917073, 4.716832`; last zoom `4.000948` (`|last−4|<0.002`); penultimate→last zoom delta `<0.05`; length `<40>`.
- `{zoom 6, vz:-1}` first zoom `5.663611`, greater than the un-seeded `5.516976`.
- `{zoom 2, offsetX 280}` (past +max 200): 32 frames, `durationMs 550`, last `offsetX 200.072437`, rest `200` (test: `|last−rest|<0.1`).
- `{zoom 2, vx 800}`: 50 frames, `durationMs 850`, first offsets `12.640853, 24.625189, 35.987106`; lands `200.068586` (≤200 asserted on `baked.offsetX`, rest=200); first delta > mid delta.
- focal glue `{zoom 4.8, offsetX startX = focalOffset(0,80,4,4.8) = -3.333333}` → rest `offsetX = 0`; every path pose `offsetX ≈ focalOffset(startX,80,4.8,pose.zoom)` (tol 1e-3).
- under-min `{zoom 0.8, letterbox}` → `{zoom 1, offsetX 0, offsetY 0}`, every pose offsets 0.
- `{zoom 6, offsetX 600}` → rest `400`.
- letterboxed axis `vy 900` → `null` (y never out of `{0,0}`, vy zeroed).
- wide geometry `±5000z`, `vx 4000` → 109 raw frames, `stride 2`, kept **55** keyframes, `durationMs 1833.333`, `offsets[0]=0.018182`, `offsets[1]=0.036364`, last `0.990909`, last `offsetX 1213.327327` == rest (tol 0.15), speed/dt decreasing.

### 2.5 Discrete zoom bake (`bakeDiscreteZoomPath`, src :959-1007; test 1168-1280)

```
null if from.zoom<=0 || to.zoom<=0 || durationMs<=0 || |Δz|<1e-9
rawTangent = vZoom*(durationMs/1000)/Δz ; m0 = clamp(rawTangent, ±4)
n = 32
if |m0| < 0.02:  for i=1..n-1, t=i/n
    x = 3(1-t)²t*x1 + 3(1-t)t²*x2 + t³      (x1=.42, x2=.58)
    y = 3(1-t)²t*y1 + 3(1-t)t²*y2 + t³      (y1=0,  y2=1)
    offset = x ; pose = lerpSettlePoseMatrix(from,to,y)
else:  s = m0(t³-2t²+t) + (3t²-2t³) ; offset = t ; pose = lerpPoseMatrix(from,to,s)
pose: z = a.z+(b.z-a.z)*q ; e = a.z*a.x+(b.z*b.x-a.z*a.x)*q ; x = e/z
```
From-rest 1→2 (300 ms) offsets (n=32, exact-ish): `0.038629, 0.075830, 0.111698, 0.146328, 0.179816, 0.212256, 0.243744, 0.274375, 0.304244, 0.333447, 0.362079, 0.390234, 0.418009, 0.445498, 0.472797, 0.500000, 0.527203, … 0.924170, 0.961371`. `offsets[15]` is **exactly 0.5** (bezier is symmetric: x(0.5)=0.5) and `path[15].zoom = 1.5`. First three zooms `1.002869, 1.011230, 1.024719` (first move < 0.01). Zoom-out 2→1 is the mirror (strictly decreasing).
- `from (1,0) → to (2,-50)`: for every pose `offsetX = (-100*t)/z` with `t=(z-1)/(2-1)`; at `t=0.5`: `zoom 1.5`, `offsetX = -33.333333`.
- `vZoom 8`, `1.8→2`, 300 ms: `m0 = 8*0.3/0.2 = 12 → 4`; max zoom `2.007407` (<2.2); last `2.000183`.
- `vZoom 3`, `1→4`: offset = t (linear time), first s `0.011667`, offsets `0.03125, 0.0625, 0.09375, 0.125, …`.
- degenerate `Δz=0` → null even with `vZoom` (pure-offset moves use the 2-keyframe tween).

---

## 3. Pull-to-dismiss (`pull-math.ts`; all vectors in `gesture-math.test.ts` 114-263, 915-967)

`PULL_DAMP_TRAVEL_RATIO = 1.2` (:12), `PULL_DAMP_X_TRAVEL_RATIO = 0.5` (:21).

```
absY=|dy|; maxT=D*1.2; dAbsY=maxT*(1-exp(-absY/maxT)); y=sign(dy)*dAbsY
dampFactor = absY>0 ? dAbsY/absY : 1
maxX=D*0.5; x=sign(dx)*maxX*(1-exp(-(|dx|*dampFactor)/maxX))
progress=min(absY/D,1); scale=1-progress*(1-minScale)
```
Vectors with `D=100, minScale=0.85`:
- `(0,0)` → `{0,0,1,0}`.
- `(0,5)` → `y=4.897265` (∈(4.5,5)), `progress 0.05`, `scale 0.9925`.
- `(0,50)` → `y=40.891124`, `scale 0.925`, `progress 0.5`; `scale = 1-0.5*0.15`.
- `(0,100)` → `y=67.848215`, `progress 1`, `scale 0.85`; `(0,300)` → same progress/scale, `y=118.139538`.
- `(0,500)` → `y=118.139538 < 120`; `(0,100000)` → `y=120` ceiling exactly (`≤`, `>0.99*120`).
- sign preserved: `(0,40)>0`, `(0,-40)<0`.
- `(30,60)` → `y=47.216321`, `dampFactor=0.786939`, `x=18.817414` = `50*(1-exp(-(30*df)/50))`; and `x < 30*df=23.608`, `x > 0.75*23.608`.
- `(100000,60)` → `x=50` (leash, `≥0.99*50`); `(-100000,60)` → `x<0`.

`computePullVelocity(samples)`: `<2` → 0; `dt===0` → 0; `((last.y-first.y)/dt)*1000`.
Vectors: `[] → 0`; `[{10,5}] → 0`; `[{0,100},{50,100}] → 0`; `[{0,0},{20,50},{100,200}] → 500`; `[{100,0},{0,100}] → -1000`.

`resolveDragAxis(dx,dy,lock)`: `hypot(dx,dy) < lock → 'none'`; else `|dy| >= |dx| ? 'vertical' : 'horizontal'`.
Vectors lock 6: `(3,3)=none`; `(2,40)=vertical`; `(40,2)=horizontal`; `(30,30)=vertical` (tie).

`shouldDismissPull(dy,v,D,V)`: `|dy| >= D || (|v| >= V && sameDirection)` where `sameDirection = (dy>0&&v>0)||(dy<0&&v<0)`.
Vectors D=100,V=400: `(120,0)=true`; `(-120,0)=true`; `(30,100)=false`; `(30,600)=true`; `(-30,-600)=true`; `(30,-600)=false`.

`wheelAxis(dx,dy)`: `(0,0)='none'`; `|dx|>|dy| ? 'horizontal' : 'vertical'`.
Vectors: `(10,3)=horizontal`; `(3,10)=vertical`; `(7,7)=vertical`.

`springEasingLinear(v0=0, damping=1, settle=6, samples=40)` (src :141-187):
```
zeta=clamp(damping,0.05,4); omega=settle/zeta
zeta<1: omegaD=omega*sqrt(1-zeta²); c=(v0+zeta*omega)/omegaD
        s(p)=e^(-zeta*omega*p)*(cos(omegaD p)+c*sin(omegaD p))
zeta=1: s(p)=e^(-omega p)*(1+(v0+omega)*p)
zeta>1: rate=omega*sqrt(zeta²-1); r1=-zeta*omega+rate; r2=-zeta*omega-rate
        a=(v0-r2)/(r1-r2); b=1-a; s(p)=a e^(r1 p)+b e^(r2 p)
stops: p=i/(samples-1) for i<last → min(round(1-s(p),4),1); last stop = "1" verbatim
string: `linear(a, b, …)`
```
`springEasingLinear(0)` stops (40): `0, 0.0107, 0.0387, 0.0788, 0.1270, 0.1802, 0.2360, 0.2925, 0.3485, 0.4028, 0.4550, 0.5044, 0.5508, 0.5940, 0.6340, 0.6709, 0.7047, 0.7356, 0.7636, 0.7891, 0.8121, 0.8328, 0.8514, 0.8681, 0.8831, 0.8965, 0.9084, 0.9191, 0.9285, 0.9369, 0.9444, 0.9510, 0.9569, 0.9621, 0.9667, 0.9707, 0.9743, 0.9774, 0.9802, 1`.
`springEasingLinear(1.2)` first stops: `0, -0.0157, -0.0066, 0.0206, 0.0605, 0.1089, …`, last `1` (min<0, max ≤1).
`springEasingLinear(-1)` first stops: `0, 0.0327, 0.0764, 0.1273, …` (min ≥ 0).
`springEasingLinear(0, 0.4)` → `0, 0.0661, 0.2322, 0.4509, 0.6807, 0.8898, 1, 1, 1, …` (clamped at 1 even under-damped).
`springEasingLinear(0,1,6,24)` has 24 stops: `0, 0.0286, 0.0969, 0.1850, 0.2802, 0.3747, 0.4638, 0.5449, 0.6170, 0.6800, 0.7343, 0.7805, 0.8195, 0.8522, 0.8793, 0.9018, 0.9204, 0.9356, 0.9480, 0.9581, 0.9663, 0.9729, 0.9783, 1`.
String must match `/^linear\([-\d., ]+\)$/`.

---

## 4. `PoseController` (`pose-controller.ts`; test 1-388)

Phases `idle | tracking | settling | discrete` (:11). Transform strings:
`poseTransform = scale(${z}) translate(${x}px, ${y}px)` (:64);
`poseMatrix = matrix(${z}, 0, 0, ${z}, ${z*x}, ${z*y})` (:74).

`lerpPoseMatrix(a,b,t)` (:80): `z=a.z+(b.z-a.z)t`; if `!(z>0)` → `{...b}`; `e=a.z*a.x+(b.z*b.x-a.z*a.x)t`; `offsetX=e/z` (same for y). Vector (test 374-386): `a(1,0)→b(2,-50)` at `t=0.5` → `zoom 1.5`, `offsetX = -50/1.5 = -33.3333` (not component-lerp `-25`).

`livePoseOnPath(info, ct)` (:92-120): `p=clamp(ct/duration,0,1)`; with offsets: advance `i` while `offsets[i+1] < p` (strict), `f=clamp((p-t0)/(t1-t0),0,1)` (`1` if `t1<=t0`); without offsets `seg=p*(n-1)`, `i=min(n-2, floor(seg))`, `f=seg-i`; `matrixInterp` → `lerpPoseMatrix`, else component lerp. `n===1 || duration<=0` → last pose.
Vectors: poses `(0,100,200)` with offsets `[0,0.25,1]`, duration 100, ct 25 → `offsetX 100` (p=0.25 lands on stop 0.25, strict `<`). Poses `[1, 1.5]` offsets `[0,0.5]`, duration 100, ct 25 → `zoom 1.25` (p=0.25, f=0.5).

`getLiveZoomVelocity` (:232-242): `dt=min(8, currentTime)`; `dt<=0 → 0`; `((zoom(ct)-zoom(ct-dt))/dt)*1000`. Null when no anim. Vector (test 315-326): path `[1→1.5]` over 50 ms, at ct 25 → `10` zoom units/s (zoom(25)=1.25, zoom(17)=1.17).

Behavioral asserts (ordering matters):
- `setPose` pan-only: DOM transform + **visual** notify, **no** commit (31-44); zoom change → 1 commit, snapshot zoom updated (46-55).
- `settle`: rejects `!el`; catches in-flight; `from === to && path.length===0` → commit `to`, notify, `onFinish`, return **false** (327-335); reduced motion → same jump, return **true** (337-345); keyframes `[{transform:from,offset:0}, …path(with pathOffsets), {transform:to,offset:1}]`, WAAPI `{duration:max(0,durationMs), fill:'forwards'}`; style write only if `el.style.transform !== from`; phase → `settling`; **no commit** until finish; finish → `commitStyles()` (fallback write), `cancel()`, land, `pose=to`, phase `idle`, visual then commit, `onFinish` (377-400). Test 110-157: after `endTracking({commit:false})` + settle, commits length stays 0, then exactly 1 on finish `{zoom 2, offsetX 80, phase 'idle'}`.
- `catch`: analytic mid-settle pose, phase → `tracking`, writes transform (179-210). Vector: settle `0 → path[100]@0.5 → 200`, duration 100, anim.currentTime 50 → caught `offsetX 100`.
- `discrete`: target committed **immediately** (`pose` and snapshot = `to`), phase `discrete`; matrix keyframes; with `path`: `[from, ...path, to]` matrix, **no `easing` on keyframe 0** (249-293); without path: 2 keyframes, `easing = spec.easing ?? 'ease-in-out'` (473). Duration `= reducedMotion ? 0 : (spec.duration ?? 300)`; `reducedMotion || duration===0` → instant commit, return true, **no WAAPI** (447-455). Finish: phase `idle`, pose = `to`, `isDiscreteAnimating()` false.
- `beginTracking` while settling → catch + phase `tracking`; while discrete → no-op returning `getPose()` (:249-255).
- `endTracking` default **no commit**; only `opts.commit` commits (:262-266). Test 159-177: after pan-only tracking, `endTracking()` leaves snapshot offsetX at 0; `commitSnapshot()` flips it to 30 with 1 commit.

---

## 5. `zoom-session` (`zoom-session.ts`; test 1-350)

Test deps (55-76): `minZoom 1, maxZoom 8, zoomStep 2, controller defaultDiscreteDuration 300`. `zoomIn` target `z*2` (snapped to 1 when `z<1 && target>1`) (:427-432); `zoomOut` `z/2` (:434-439).

Vectors:
- `zoomIn()` from 1 → `phase 'discrete'`, pose zoom 2, keyframes count `>3` (baked: 32 path + 2 = 34), `matrixZoom(kf[0])=1`, `matrixZoom(last)=2` (78-88).
- retarget at `currentTime = duration/4` (75 ms): live zoom ∈(1,2); second `zoomIn()` → pose zoom **4** (compounds from committed target 2), 2 animations, `kf[0]` ≈ live zoom, and warm first-step fraction `(kf1-kf0)/(4-live)` **>** cold fraction `(coldKf1-coldKf0)/(2-1)` (90-124).
- waiters survive a mid-flight cancel; flushed exactly once on the final `onfinish` (126-141).
- `zoomOut()` mid-flight: pose zoom 1, `kf[0]` ≈ live, last ≈1 (143-157).
- reduced motion: pose 2, phase `idle`, `discrete` called, **zero** WAAPI animations (159-168).

Pinch-pan (geometry 400×400, overflow `z>1` with `±100`, `clampOffsets` = identity, `reducedMotion`):
- `applyPinchPan(2, {zoom 2, off 0, cx 0}, {x 60, y 0}, true)` → `{zoom 2, offsetX 30, offsetY 0}` (`0+60/2-0`) (216-227).
- `applyPinchPan(4, …{x 40})` → `{zoom 4, offsetX 10}` (`0+40/4-0/2`) (229-239).
- letterboxed (all ranges `{0,0,false}`): `applyPinchPan(1, …, {x 80,y 40}, true)` → offsets `{0,0}` (241-252).

Cover-threshold continuity (`asymmetricGeo`: viewport 0..400, stage 360 tall → stage center y 180, content 200, `panOffsetRange(200,z,0,400,180,1)`; x centered 200):
- `applyPinchPan(1.5)` then `(2)` → `offsetY = 10` (home at fit; `2*200=400 ≤ 400+0.5` and `zoomFit=2`, t=1 → home `(200-180)/2 = 10`); at `(2.5)` (overflow now true) offsetY **stays 10** (318) — rebase from home, not raw 0.
- off-center `cy=40`, centroid y=40: at `(2)` → 10; at `(2.5)` → `10 + 40/2.5 − 40/2 = 6` (raw origin math would be `40/2.5−40 = −24`) (321-332).
- `setDragging(true)` clears the rebase; then `replacePose({zoom 2.5, offsets 0})` + `applyPinchPan(2.5, origin {zoom 2.5, off 0}, {0,0}, true)` → offsetY `0` (334-349).

Relevant policy math (src): `applyPinchPan` → `nextZoom = round(elasticClamp(target,min,max),5)`; `dim = rubberBandPanDimension(viewport.w, z, overflowAxesOnly ? 0.16 : 0.09)`; letterboxed axis → displayed `range.min` (**not** 0) and rebase `{offset:displayed, focal:centroid, zoom:nextZoom}`; otherwise `rubberBandClamp(pinchPanOffset(base.offset, base.focal, base.zoom, centroid, nextZoom), min, max, dim)` (:342-425). `changeOffsets` overscroll accumulates into raw offsets and applies the same `rubberBandClamp` (:185-240). `panStep` seeds velocity `-(d*5 + sign(d)*12)` (:592-605).

---

## 6. Slides geometry (`lightbox-slides-geometry.ts`; test 1-180)

Model: for each `[data-ramka-slide]`, `width = offsetWidth || clientWidth`; physical left via `slideOffsetLeftInViewport` (:26-39) — `offsetParent===viewport → offsetLeft`; else shared `offsetParent` → `offsetLeft - viewport.offsetLeft`; else rect fallback `+ scrollLeft`. Inline: `rtl ? referenceWidth-(left+width) : left`, `referenceWidth = rtl ? clientWidth : 0` (:74, direction.ts:54). Snap offset = `left + width/2 - clientWidth/2`. `base=offsets[0]`, `rawStep=offsets[1]-offsets[0]`, `step = rawStep>0 ? rawStep : clientWidth`.

Vectors:
- LTR & RTL, viewport 1000, slides 1000×3 → offsets `[0,1000,2000]`, base 0, step 1000, uniform true. (RTL fixture: offsetLeft `0,-1000,-2000`; inline `0,1000,2000`.)
- variable 400/600/300 + gap 20, viewport 1000 → offsets `[-300, 220, 690]` (e.g. `420+300-500`), uniform **false**, `slideInlinePositionForIndex(1)=220`, `slideIndexFromInlinePosition(220)=1`, `(300)=1`, `(700)=2`.
- inset case: viewport clientWidth 468, slides at 476/944/1412 (width 468), `viewport.offsetLeft 476`, shared parent → offsets `[0,468,936]`, base 0, step 468; index at 0→0, 200→0, 468→1, 936→2.
- default direction is `'ltr'`.

`slidesGeometryEqual`: strict equality on `base`, `step`, `count`, `offsets.length`, and every offset.
`slidesGeometryIsUniform`: true if `count<2` or `offsets.length!==count`; else every `|offset-(base+i*step)| < 1`.
`slideIndexFromInlinePosition(inline, g)`: `count<=1 → 0`; fast path when `(offsets.length===0 || uniform) && step>0` → `clamp(round((inline-base)/step), 0, count-1)`; else nearest index by `|inline-offset|`, **first wins on ties** (strict `<`).
`slidesScrollProgressAt(inline,g)`: `count<=1 → 0`; if `offsets.length===count`: `inline<=offsets[0] → 0`, `inline>=offsets[last] → 1`, else find first `i` with `inline<=offsets[i+1]`, `t=(inline-a)/((b-a)||1)`, return `(i+t)/(count-1)`. Legacy: `clamp((inline-base)/((count-1)*step),0,1)`.
Vectors with `{offsets:[0,100,400],base 0,step 100,count 3}`: `0→0`, `50→0.25`, `100→0.5` (first segment, t=1), `400→1`, `-50→0`, `500→1`.

---

## 7. Thumbnail-strip geometry (`lightbox-thumbnail-strip-geometry.ts`; vectors from `lightbox-thumbnail-strip.test.tsx`)

`measureThumbTravels` (:26-65): `sign = rtl ? -1 : 1`; layout path when some width>0 and (count<2 or some `i>0` center ≠ center[0]): `travels[i] = (offsetLeft + offsetWidth/2 - origin)*sign`, `origin` = thumb 0's center; else rect fallback.
`thumbTravelAtProgress(travels,p)`: `max=travels.length-1`; `max<=0 → travels[0] ?? 0`; `f=clamp(p,0,1)*max`; `i0=min(max,floor(f))`, `i1=min(max,i0+1)`; `a+(b-a)*(f-i0)`.
`thumbTravelsAreUniform`: `<2 → true`; `step=travels[1]`; `step<=0 → true`; every `|travel - i*step| < 1`.
`thumbTravelsEqual`: length equal and every `|a-b| <= 0.5`.
`trackTransform(travel,dir) = translate3d(${-travel*sign}px, 0, 0)` (direction.ts:97).
`trackTransformKeyframes`: `max===0` → one frame `translate3d(0px, 0, 0)`; uniform → 2 frames (`0` → end travel); else one stop per index with `offset = i/max`.

Vectors (fixture: strip 320 px wide, THUMB 40, gap 8, `THUMB_STEP=48`, count 5, track width 232):
- active index → translateX `-i*48` (LTR); RTL sign flips to `+i*48`; index 0 → 0.
- `--lightbox-thumbnail-strip-travel` = `sign*4*48 = ±192px`.
- padding both ends `(320-40)/2 = 140px` (for width 80 thumbs, `(320-80)/2 = 120px`).
- variable widths `[80,40,80]`, gap 8 → layout lefts `0, 88, 136`, centers `40, 108, 176`, travels `0, 68, 136` → translateX `0, -68, -136`.
- ScrollTimeline link: `timeline.source = slides`, `axis: 'inline'`, `duration: 1`, `fill: 'both'`, keyframes `translate3d(0px,0,0)` → `translate3d(sign*192px,0,0)`; click-to-select scrub animates from current position to `sign*3*48 = ±144px` for thumb 3.
- While zoomed (`data-zoomed` on dialog) the ScrollTimeline link is cancelled and the JS mirror pins translate at `-2*48 = -96`; on unzoom a fresh link is armed.

---

## 8. VT timing (`vt-timing.ts`; test 1-75)

Preset table (:151-167) — these exact numbers are the contract:

| preset | duration | cssEasing | ease(0.25) | ease(0.5) | ease(0.75) |
|---|---|---|---|---|---|
| `default` | 360 | `cubic-bezier(0.44, 0.58, 0, 1)` | 0.58673989 | 0.93237144 | 0.98864300 |
| `snappy` | 340 | `cubic-bezier(0.38, 0.66, 0, 1)` | 0.70503974 | 0.94531323 | 0.99076657 |
| `relaxed` | 400 | `cubic-bezier(0.48, 0.5, 0, 1)` | 0.48000416 | 0.91951718 | 0.98652415 |
| `spring` | 450 | `cubic-bezier(0.22, 1, 0.36, 1)` | 0.14102831 | 0.86262639 | 0.98876120 |

All presets: `ease(0)=0`, `ease(1)=1`, `0 < ease(0.5) < 1.2`, `duration>0`, `cssEasing` starts `cubic-bezier(`, `cssCrossfadeCloseEasing === 'cubic-bezier(0.22, 0, 0.35, 1)'` (:42). `cssRootEasing = 'cubic-bezier(0.16, 1, 0.3, 1)'` (:114).

Bezier evaluator (:18-36): polynomial `x(t)=((1-3p2+3p1)t³)+((3p2-6p1)t²)+(3p1 t)`; clamp `x<=0→0`, `x>=1→1`; otherwise **32 bisection iterations** from `lo=0, hi=1, t=x`, break when `|x(t)-x| < 1e-6`, halve the bracket, return `y(t)`.

`protectedSpring(zeta=1, a=0.22, q=0.08)` (:58-85): `z=clamp(zeta,0.2,1)`; `vSeg=((2q)/a)(1-a)=0.5672727`; `v=vSeg/(1-q)=0.6166008`; if `z>=1`: `A=9.2`, `C=A-v=8.5833992`, `f(u)=e^(-Au)(1+Cu)`, `end=1-f(1)=0.9990317`, `seg(u)=(1-f(u))/end`; else `alpha=6.9`, `omega=alpha/z`, `wd=omega*sqrt(1-z²)`, `B=(alpha-v)/wd`. Outer: `p<=0→0`, `p>=1→1`, `p<a → q*(p/a)²`, else `q+(1-q)*seg((p-a)/(1-a))`.

`resolveViewTransitionTiming(v)`: `true`, `undefined`, unknown strings, `null` → `default`; `'default'|'snappy'|'relaxed'|'spring'` → that preset (:177-183). `isViewTransitionPreset`: `typeof v==='string' && v in VIEW_TRANSITION_PRESETS` (so `true`, `'bounce'`, `null` are false).
`morphTiming()` (:191-200): reads `documentElement` attribute `data-ramka-vt-preset` (unknown value ignored → default); returns `{duration, ease}` of that preset.

---

## 9. Morph radius (`vt-morph-radius.ts`; test 1-92)

`parseMorphRadiusList(css)` (:25-33): split on whitespace, `parseFloat`, drop non-finite/negative, default `[a, a, a, a]`, missing values `c=a`, `d=b`.
Vectors: `'28px'` → `[28,28,28,28]`; `'16px 16px 160px 160px'` → `[16,16,160,160]`.

`compensatedMorphRadiusAt(rFrom,rTo,q,{w0,h0,w,h,w1,h1})` (:43-63):
```
min0=min(w0,h0); min1=min(w1,h1); minQ=min(w,h); divW=w>0?w:1; divH=h>0?h:1
rUa[c] = lerp(rFrom[c]/min0, rTo[c]/min1, q) * minQ
rH[c]  = fmt(rUa[c]*w1/divW)       // fmt = Number(n.toFixed(4))
rV[c]  = fmt(rUa[c]*h1/divH)
return `${rH px …} / ${rV px …}`
```
Exact outputs for the stories-close case `w0=400, h0=711, w1=h1=56`, uniform 28:
- `q=0`, box 400×711 → `3.92px 3.92px 3.92px 3.92px / 2.2053px 2.2053px 2.2053px 2.2053px` → on-screen radius `3.92*400/56 = 28` both axes.
- `q=1`, box 56×56 → `28px 28px 28px 28px / 28px 28px 28px 28px`.
- `q=0.5`, box 228×383.5 → `15.96px … / 9.4886px …`; on-screen `= ((28/400)+(28/56))/2 * min(228,383.5) = 0.285*228 = 64.98` (> 50, i.e. mid-close is much rounder than px-lerp's 28).
- pill 64×64 both ends, r 32, `q=0.5` → `32px … / 32px …` (on-screen 32).

---

## 10. Browser-specific behaviors needing native equivalents

1. **WAAPI settle/discrete** (`pose-controller.ts:363,476`): `Element.animate(keyframes,{duration,fill:'forwards'})`, `commitStyles()`, `cancel()`, `onfinish/oncancel`, `currentTime`. Settle keyframes use component `scale() translate()` (linear interpolation of each component); discrete uses `matrix(...)` so WAAPI **matrix-interpolates** (`poseMatrix`). Native must reproduce both interpolations, `currentTime` sampling (`getPose`/`getLiveAnimatedZoom`/`getLiveZoomVelocity` read it) and cancellation landing at the analytic live pose.
2. **`getComputedStyle(el).transform` + `DOMMatrixReadOnly`** fallback in `cancelAnimation` (:576) — only for non-path animations; native reads its own transform state.
3. **rAF zoom snap** (`zoom-session.ts:643-702`): dt from timestamps, **`dt > 0.048 → 1/60`**, first frame `1/60`; per-frame `stepPanPhysicsAxis` with `(3.2, 600, 49, 0.08, 0.001)`; offsets glided by `f=clamp((z-nextZ)/(z-bound),0,1)`; on settle with finger still down, zoom micro-lands exactly on `bound`.
4. **Haptics**: `triggerHaptic('snap')` only when `isPerceptibleZoomSnapback` and the snap is fresh (no in-flight `vz`) — zoom-session.ts:514-515, 551, 631.
5. **Scroll-snap / ScrollTimeline**: slide geometry is measured from layout boxes (`offsetLeft/offsetWidth/offsetParent`), *not* transformed rects; snap positions are index-linear inline offsets. Thumbnail strip's ScrollTimeline (`axis:'inline'`, `duration:1`, `fill:'both'`) maps whole-scroller progress `0..1` to track travel; it must be dropped and replaced by a pinned mirror at the measured snap travel while zoomed (test 371-418) because zoom overflow inflates `scrollWidth`.
6. **RTL**: `scrollLeft` is `0` at inline-start and negative inward (:direction.ts:11-14); physical `translateX` is `-travel` in LTR, `+travel` in RTL; slide inline offset mirrors around `clientWidth` (never `scrollWidth`).
7. **`prefers-reduced-motion`**: settle → instant jump to rest pose, `onFinish` synchronous, return `true`; discrete → duration 0, instant commit, **no animation created**; zoom snap → `replacePose` at bound (zoom-session.ts:517-531, 633-639).
8. **`toFixed(4)` rounding** in `compensatedMorphRadiusAt` and `round(…,5)` on displayed zoom (`zoom-session.ts:298,386`) are observable in string/number outputs — port JS number formatting semantics (half-away-from-zero for `toFixed` on ties is actually round-half-up in binary; replicate exactly).