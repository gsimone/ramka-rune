# PoseController — exact behavioral spec

Source: `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/pose-controller.ts` (607 lines, no imports — fully self-contained). Test oracle: `pose-controller.test.ts`. Primary consumer: `zoom-session.ts`, `zoom-chrome.ts`, `lightbox-zoom-runtime.tsx`.

---

## 1. Data model

```ts
type PosePhase = 'idle' | 'tracking' | 'settling' | 'discrete';        // :11

interface ZoomPose { zoom: number; offsetX: number; offsetY: number }   // :13-17
interface PoseSnapshot extends ZoomPose { phase: PosePhase; animatesZoom: boolean } // :19-23

interface SettleSpec {                                                   // :25-33
  path: ZoomPose[]; pathOffsets: number[]; to: ZoomPose;
  durationMs: number;
  zoomChanges?: boolean;   // default false
  onFinish?: () => void;
}
interface DiscreteSpec {                                                 // :35-48
  to: ZoomPose; duration?: number; easing?: string;
  path?: ZoomPose[]; pathOffsets?: number[];
  onFinish?: () => void;
}
interface RunningPathInfo {                                              // :50-60
  poses: ZoomPose[]; offsets?: number[]; duration: number; matrixInterp?: boolean;
}
```

Semantics of a pose: `(zoom, offsetX, offsetY)` is **element-local, unscaled pixels** applied on a transform host with `transform-origin: center center` (`lightbox-zoom.tsx:368`). The host is the 100%×100% flex-centred slide wrapper (`lightbox-zoom.tsx:359-377`, `will-change: transform`). A content point `p` measured from the element centre renders at `centre + zoom·p + zoom·offset`. The controller never clamps/validates `zoom` or offsets (that is `zoom-session`'s job), and is agnostic about RTL — no direction logic anywhere in the file.

### 1.1 Transform serialisation

```
poseTransform(p) = `scale(${p.zoom}) translate(${p.offsetX}px, ${p.offsetY}px)`   // :64-66
poseMatrix(p)    = `matrix(${z}, 0, 0, ${z}, ${z*p.offsetX}, ${z*p.offsetY})`     // :74-77, z=p.zoom
```
`poseMatrix` is the exact matrix of `poseTransform` under the standard CSS mapping `x' = a·x + c·y + e`, `y' = b·x + d·y + f` (translate is applied *before* scale, hence `e = z·ox`). String equality of these outputs is used as an equality test (`:327`, `:439`).

### 1.2 Matrix-space lerp (focal-stable)

```ts
lerpPoseMatrix(a, b, t):                                   // :80-86
  z = a.zoom + (b.zoom - a.zoom)·t
  if (!(z > 0)) return {...b}                // degenerate/negative: snap to b
  e = a.zoom·a.offsetX + (b.zoom·b.offsetX - a.zoom·a.offsetX)·t
  f = a.zoom·a.offsetY + (b.zoom·b.offsetY - a.zoom·a.offsetY)·t
  return { zoom: z, offsetX: e/z, offsetY: f/z }
```
`t` is not clamped here (callers may extrapolate). This reproduces CSS matrix interpolation of two `matrix(z,0,0,z,z·ox,z·oy)` values: translation components `(z·ox, z·oy)` lerp linearly, scale lerps linearly, offsets are re-divided. Test: 1→2 with end offset −50 at t=0.5 gives offset −50/1.5 ≈ −33.33, **not** −25 (`pose-controller.test.ts:374-387`).

### 1.3 Path sampler — `livePoseOnPath(info, currentTime)` → `ZoomPose | null`  (:92-120)

This is the analytic ground truth for every mid-animation query (never `getComputedStyle`).

```
n = info.poses.length
if n == 0                     → null
if n == 1 || info.duration<=0 → poses[n-1]            // last pose
ct = (typeof currentTime === 'number') ? currentTime : 0
p  = clamp(ct / info.duration, 0, 1)

if (info.offsets):
    i = 0
    while (i < n-2 && offsets[i+1] < p) i++           // strict '<' → lands exactly on keyframes
    t0 = offsets[i]; t1 = offsets[i+1]
    f  = (t1 > t0) ? clamp((p - t0)/(t1 - t0), 0, 1) : 1
else:
    seg = p·(n-1); i = min(n-2, floor(seg)); f = seg - i

a = poses[i]; b = poses[i+1]
if (info.matrixInterp) return lerpPoseMatrix(a, b, f)
return { zoom:    a.zoom    + (b.zoom    - a.zoom)·f,
         offsetX: a.offsetX + (b.offsetX - a.offsetX)·f,
         offsetY: a.offsetY + (b.offsetY - a.offsetY)·f }   // component-wise
```
Notes for the port:
- `currentTime` may be a `CSSNumberish` in modern browsers; anything non-`number` is treated as **0** → returns the first pose. Native equivalent: use the animation's elapsed ms; if unavailable, 0.
- `offsets` must be 1:1 aligned with `poses` (constructors guarantee `offsets.length == poses.length`, `:366-368`, `:478-483`). If a caller supplied a shorter array the division yields NaN → NaN pose (no guard).
- Non-monotonic offsets behave as "first index whose successor ≥ p".

### 1.4 Computed-transform recovery (defensive, effectively dead)

`poseFromComputedTransform(transform)` (:122-132): `null` for `''`/`'none'`; else `DOMMatrixReadOnly` → `scale = hypot(m.a, m.b)`; reject `!(scale>0)`; return `{zoom: scale, offsetX: m.e/scale, offsetY: m.f/scale}`; any throw → `null`. Only referenced at `:576` in the branch where an `Animation` exists but `pathInfo` does not — unreachable through the public API (both are always set/cleared together). Native port: stub returning `null` (or parse the host transform), never required.

---

## 2. State machine

Phases and the only writers:

| phase | set by |
|---|---|
| `idle` | ctor, `endTracking` (:264), `replacePose` default (:306), settle/discrete finish (:386,:502), settle/discrete instant+degenerate+throw branches (:329,:339,:412,:440,:449,:527) |
| `tracking` | `beginTracking` (:252), `setPose` taking over a discrete (:284), `catchInternal` (:555) |
| `settling` | `settle` success path (:371) |
| `discrete` | `discrete` success path (:484) |

Legal transitions:
- `idle/tracking → tracking` via `beginTracking` (idempotent).
- `settling → tracking` via `beginTracking` / `setPose` / `catch()` / `cancel()` / `catchInternal` — catches at live pose.
- `discrete → tracking` via `setPose` (:281-285), `catch()`/`cancel()`, or an internal catch from `settle`/`discrete` (:322,:430).
- `tracking → idle` via `endTracking` (may be deferred by callers: `zoom-session.ts:179-182` skips `endTracking` while settling/discrete).
- `idle/tracking → settling` via `settle`; → `discrete` via `discrete`.
- **No transition** `idle → tracking` on `setPose` — deliberate (:286-287): hot zoom-snap writes must not leave a stale `tracking` phase.
- `beginTracking` while `discrete` is a **no-op** returning `getPose()`; callers must gate on `isDiscreteAnimating()` (:250).

Invariants:
- Only one `Animation` (`this.anim`) or none; `this.pathInfo` is non-null iff `anim` is non-null.
- `phase==='settling'` (normal path) ⟹ `anim != null`.
- In `settling`, `this.pose` is frozen at the *release* pose; `getPose()` returns the live path pose (:174-180). The commit snapshot is stale until finish.
- In `discrete`, `this.pose` is the *target* from the moment the animation starts (:488); `getPose()` returns the target; only `getLiveAnimatedZoom()` reveals the visual.
- `animatesZoom` is false whenever no animation runs; it is the chrome sampling gate.

---

## 3. API surface (exact signatures + side effects)

Constructor (:151-159): `new PoseController(initial, {reducedMotion = false, defaultDiscreteDuration = 300})`. Copies `initial` (`{...initial}`). Builds `snapshot` once. `reducedMotion` is sampled **once** — no live `prefers-reduced-motion` updates; the producer reads `matchMedia` at construction (`lightbox-zoom-runtime.tsx:62-69`) and a slide reset remounts nothing. Production value for `defaultDiscreteDuration` is `DEFAULT_ANIMATION_DURATION = 300` (`lightbox-zoom-runtime.tsx:37`).

| member | signature | effect |
|---|---|---|
| `attach` | `(el: HTMLElement \| null) => void` (:162-165) | stores el; if non-null writes `poseTransform(this.pose)` inline. No notify. Detaching mid-animation leaves the animation running (its `land()` becomes a no-op). |
| `getPose` | `() => ZoomPose` (:174-180) | `settling && anim && pathInfo` → `livePoseOnPath(pathInfo, anim.currentTime) ?? this.pose`; else `{...this.pose}`. Always a fresh copy. |
| `getPhase` | `() => PosePhase` | |
| `getDefaultDiscreteDuration` | `() => number` | |
| `getSnapshot` | arrow prop `() => PoseSnapshot` (:192) | stable identity; new object only inside `notifyCommit`. |
| `subscribeCommit` | `(l) => () => void` (:194-199) | `Set` add/delete. |
| `subscribeVisual` | `(l) => () => void` (:201-206) | `Set` add/delete. |
| `isDiscreteAnimating` / `isSettling` | `() => boolean` | phase tests. |
| `getAnimatesZoom` | `() => boolean` | |
| `getLiveAnimatedZoom` | `() => number \| null` (:222-225) | `null` if no anim/pathInfo; else `livePoseOnPath(...)?.zoom ?? null`. |
| `getLiveZoomVelocity` | `() => number \| null` (:232-242) | see §5. |
| `beginTracking` | `() => ZoomPose` (:249-255) | see §4.1. |
| `endTracking` | `(opts?: {commit?: boolean}) => void` (:262-266) | only if `tracking`; sets `idle`; commit notify **only** if `opts.commit`. |
| `commitSnapshot` | `() => void` | `notifyCommit()` only (no write, no visual notify). |
| `setPose` | `(next, opts?: {commit?: boolean}) => void` (:279-298) | see §4.2. |
| `replacePose` | `(next, opts?: {phase?: PosePhase}) => void` (:303-311) | `cancelAnimation(null)`; `pose={...next}`; `phase = opts.phase ?? 'idle'`; `animatesZoom=false`; write; `notifyVisual`; `notifyCommit`. |
| `settle` | `(spec: SettleSpec) => boolean` (:317-419) | true = animation started (also true for reduced-motion instant), false = no-op/instant-throw. |
| `discrete` | `(spec: DiscreteSpec) => boolean` (:426-534) | |
| `catch` | `() => ZoomPose \| null` (:541-544) | `null` if no anim; else `catchInternal()`. |
| `cancel` | same as `catch` (:547-550) | identical body; semantic alias. |
| private `catchInternal` | `() => ZoomPose` (:552-561) | |
| private `cancelAnimation` | `(fallback: ZoomPose \| null) => ZoomPose` (:563-582) | |
| private `writeTransform` | (:584-587) | no-op if `el == null`; else `el.style.transform = poseTransform(this.pose)`. |
| private `makeSnapshot`, `notifyVisual`, `notifyCommit` | (:589-606) | |

Notification contract:
- `notifyVisual()` iterates `visualListeners` only; **does not** rebuild `snapshot`.
- `notifyCommit()` first rebuilds `this.snapshot = makeSnapshot()` (reads `pose`, `phase`, `animatesZoom` *at that instant*), then iterates `commitListeners` synchronously.
- Both iterate a live `Set`; a listener that unsubscribes during iteration is respected (JS Set semantics). A throwing listener aborts remaining listeners and any subsequent statements in the caller (no try/catch) — preserve ordering, don't add isolation if strict parity of failure mode matters.

---

## 4. Method bodies (transcribe literally)

### 4.1 `beginTracking` (:249-255)
```
if phase == 'discrete'            → return getPose()      // hard gate, no notify
if phase == 'settling'            → catchInternal()       // sets tracking, writes, notifies visual+commit
phase = 'tracking'
notifyCommit()
return getPose()
```
Consequence: catching a settle here produces **two** commit notifications (one from `catchInternal`, one from the explicit `notifyCommit`).

### 4.2 `setPose` (:279-298)
```
if phase == 'settling' → catchInternal()                  // phase becomes 'tracking'
if phase == 'discrete':
    cancelAnimation(null)                                 // discards live pose, lands inline at live pose
    phase = 'tracking'
// NO idle → tracking promotion
zoomChanged = (next.zoom !== this.pose.zoom)              // strictly !==, after any catch
this.pose = { zoom: next.zoom, offsetX: next.offsetX, offsetY: next.offsetY }  // fresh object
writeTransform()
notifyVisual()
if (opts?.commit || zoomChanged) notifyCommit()
```
So a pan-only write (zoom unchanged) produces 1 visual notify, 0 commits (test `:31-44`); any zoom change or `commit:true` produces 1 commit (test `:46-55`). Catching a settle inside `setPose` also emits a commit for the *caught* pose before the new write.

### 4.3 private `cancelAnimation(fallback)` (:563-582)
```
anim = this.anim; pathInfo = this.pathInfo
this.anim = null; this.pathInfo = null
if (!anim) return fallback ?? getPose()
anim.onfinish = null; anim.oncancel = null
live = pathInfo
        ? livePoseOnPath(pathInfo, anim.currentTime)
        : (el ? poseFromComputedTransform(getComputedStyle(el).transform) : null)
anim.cancel()                          // no oncancel fired (handlers nulled)
pose = live ?? fallback ?? getPose()
if (el) el.style.transform = poseTransform(pose)      // explicit inline landing
return pose
```
Note: it samples live **before** `cancel()` and writes inline **after**, in the same task (no flicker frame).

### 4.4 private `catchInternal()` (:552-561)
```
live = cancelAnimation(getPose())      // getPose() gives settle live pose as fallback
this.pose = live
phase = 'tracking'
animatesZoom = false
writeTransform()
notifyVisual()
notifyCommit()
return live
```

### 4.5 `settle(spec)` (:317-419) — bake-playback release
```
el = this.el; if (!el) return false
if (this.anim) catchInternal()                    // adopt in-flight live pose (commits it)

fromPose = {...this.pose}
from = poseTransform(fromPose); to = poseTransform(spec.to)

// A. identity early-out
if (from === to && spec.path.length === 0):
    this.pose = {...spec.to}; phase='idle'
    writeTransform(); notifyVisual(); notifyCommit(); spec.onFinish?.(); return false

// B. reduced motion instant
if (this.reducedMotion):
    this.pose = {...spec.to}; phase='idle'
    writeTransform(); notifyVisual(); notifyCommit(); spec.onFinish?.(); return true

duration = max(0, spec.durationMs)

keyframes = [ {transform: from, offset: 0},
              ...spec.path.map((p,i) => ({transform: poseTransform(p), offset: spec.pathOffsets[i]})),
              {transform: to, offset: 1} ]

try:
    if (el.style.transform !== from) el.style.transform = from    // avoid needless layer dirt
    anim = el.animate(keyframes, { duration, fill: 'forwards' })   // NO easing option
    this.anim = anim
    this.pathInfo = { poses: [fromPose, ...spec.path, spec.to],
                      offsets: [0, ...spec.pathOffsets, 1],
                      duration }                                   // matrixInterp absent = false
    phase = 'settling'
    animatesZoom = spec.zoomChanges ?? false
    notifyVisual()                                                 // NO commit here
    land = () => { el.style.transform = to }
    anim.onfinish = () => {
        if (this.anim !== anim) return                              // stale guard
        this.anim = null; this.pathInfo = null; animatesZoom = false
        phase = 'idle'
        anim.onfinish = null; anim.oncancel = null
        try { anim.commitStyles() } catch { land() }
        anim.cancel(); land()
        this.pose = {...spec.to}
        notifyVisual(); notifyCommit(); spec.onFinish?.()
    }
    anim.oncancel = () => {
        if (this.anim !== anim) return
        this.anim = null; this.pathInfo = null; animatesZoom = false
        // phase NOT changed; landing/notify owned by catchInternal/cancelAnimation
    }
    return true
catch:
    this.pose = {...spec.to}; phase='idle'
    writeTransform(); notifyVisual(); notifyCommit(); spec.onFinish?.(); return false
```
Key facts:
- Timing function for the whole bake is WAAPI default = **linear between keyframes** (no `easing` supplied; physics/ease is baked into the samples + offsets). Any easing on individual keyframes would break `livePoseOnPath` (which assumes linear).
- Interpolation form is `scale()+translate()` lists with identical structure → WAAPI lerps **component-wise** (`zoom`, `offsetX`, `offsetY` independently), which is why `pathInfo.matrixInterp` is left undefined and `livePoseOnPath` uses component lerp for settles.
- Path offsets are used verbatim; missing/gap entries → WAAPI auto-spaces, analytic sampler would diverge. `path`/`pathOffsets` producers (`gesture-math.ts bakeSettlePath`) always emit aligned arrays.
- On finish the animation clock is *not* consulted; the terminal pose is `spec.to` by construction.
- `fill:'forwards'` + `commitStyles()` + `cancel()` + explicit string `land()` = final inline value is exactly `poseTransform(spec.to)` (no matrix round-trip artifacts).
- Reduced motion cancels instantly but still returns `true` and still calls `onFinish`.
- No commit between release and landing: the release frame stays free of React renders (test `:110-157`). Chrome is notified via `notifyVisual` only.

### 4.6 `discrete(spec)` (:426-534) — button/double-tap zoom
```
el = this.el; if (!el) return false
if (this.anim) catchInternal()

fromPose = {...this.pose}
from = poseMatrix(fromPose)         // matrix form
to   = poseMatrix(spec.to)
toInline = poseTransform(spec.to)
path = (spec.path && spec.path.length > 0) ? spec.path : null

// A. identity early-out — NOTE: no notify, no write, only phase+onFinish
if (from === to && !path):
    phase = 'idle'; spec.onFinish?.(); return false

duration = this.reducedMotion ? 0 : (spec.duration ?? this.defaultDiscreteDuration)

// B. instant
if (this.reducedMotion || duration === 0):
    this.pose = {...spec.to}; phase='idle'
    writeTransform(); notifyVisual(); notifyCommit(); spec.onFinish?.(); return true

try:
    if (el.style.transform !== from) el.style.transform = from
    pathOffsets = path ? (spec.pathOffsets ?? []) : []
    keyframes = path
      ? [ {transform: from, offset: 0},
          ...path.map((p,i) => ({transform: poseMatrix(p), offset: pathOffsets[i]})),
          {transform: to, offset: 1} ]                             // linear per-keyframe
      : [ {transform: from, easing: spec.easing ?? 'ease-in-out'}, // <-- only eased case
          {transform: to} ]
    anim = el.animate(keyframes, { duration, fill: 'forwards' })
    this.anim = anim
    this.pathInfo = { poses: path ? [fromPose, ...path, spec.to] : [fromPose, spec.to],
                      offsets: path ? [0, ...pathOffsets, 1] : [0, 1],
                      duration, matrixInterp: true }
    phase = 'discrete'
    animatesZoom = (fromPose.zoom !== spec.to.zoom)
    this.pose = {...spec.to}                 // target committed immediately
    notifyCommit()                           // commit BEFORE visual so chrome sees fresh animatesZoom
    notifyVisual()
    land = () => { el.style.transform = toInline }
    anim.onfinish = ... identical to settle's, with land() → toInline ...
    anim.oncancel = ... identical to settle's (phase untouched) ...
    return true
catch:
    this.pose={...spec.to}; phase='idle'; writeTransform(); notifyVisual(); notifyCommit();
    spec.onFinish?.(); return false
```
Key facts:
- Because `matrixInterp` is true, `livePoseOnPath`/`lerpPoseMatrix` model the visual exactly for **baked** paths (all matrix keyframes, linear).
- For the 2-keyframe fallback the first keyframe carries `ease-in-out` (cubic-bezier(0.42, 0, 0.58, 1), the CSS keyword), while `pathInfo.offsets=[0,1]` + `matrixInterp` make the analytic sampler **linear**. That is a deliberate, known mismatch: `getLiveAnimatedZoom()`/`getLiveZoomVelocity()` under-report progress/velocity for the fallback tween. Fallback only occurs when `bakeDiscreteZoomPath` returns `null`: `from.zoom<=0 || to.zoom<=0 || duration<=0 || |Δzoom| < 1e-9` (`gesture-math.ts:959-966`), i.e. pure-offset moves / degenerate steps. If strict parity of *chrome progress* on pure-offset discrete moves matters, mirror the mismatch; if behavioural fidelity of physics matters more, note it as the one place upstream is inconsistent.
- `animatesZoom = fromPose.zoom !== spec.to.zoom` uses `!==` on floats.
- Identity early-out (`from===to && !path`) leaves the old pose untouched and emits **no** notifications (asymmetric with `settle`'s identity branch which writes+notifies twice). It also forces `phase='idle'`, so it silently ends a `tracking` phase without a commit — the public `getPose()` still returns the same values.
- `easing` is never supplied by callers (`zoom-session.ts:273-284` passes only `to/path/pathOffsets/duration/onFinish`), so the 2-keyframe fallback always uses `ease-in-out`.

### 4.7 `getLiveZoomVelocity()` (:232-242)
```
if (!this.anim || !this.pathInfo) return null
t1 = (typeof anim.currentTime === 'number') ? anim.currentTime : 0
dt = min(8, t1)                      // ms
if (dt <= 0) return 0
before = livePoseOnPath(pathInfo, t1 - dt)
now    = livePoseOnPath(pathInfo, t1)
if (!before || !now) return null
return ((now.zoom - before.zoom) / dt) * 1000     // zoom units per second
```
Finite difference over the **last ≤8 ms** of the analytic path, not over real elapsed frames. `dt = min(8, t1)` (not a fixed 8) so early in the animation the window is shortened, avoiding sampling before the path start. Returned `null` only when not animating; `0` when `t1 <= 0`. Test: zoom 1→1.5 over the first 50 ms of a 100 ms path ⇒ 10 zoom-units/s at t=25 (`pose-controller.test.ts:295-327`). Consumed by `zoom-session.ts:250-262` to carry momentum into a retargeted bake (tangent = `v·D/Δz`, clamped to ±4, dropped below |0.02| — `gesture-math.ts:897-906, 968-972`).

---

## 5. Composition / application rules

1. There is exactly one writer of the host's `style.transform`: this controller (`:1-9` header contract). React must never write it while attached; native port must enforce the same single-owner rule.
2. Two serialisations co-exist:
   - **Direct writes + settle** use `scale(z) translate(x,y)px` (`poseTransform`). Interpolation is component-wise.
   - **Discrete** uses `matrix(z,0,0,z,z·x,z·y)` (`poseMatrix`) so interpolation is the decomposed (focal-stable) matrix path. Inline landing is converted back to `scale() translate()`.
3. All animations are WAAPI with `fill:'forwards'`, ms durations, and `element.animate()` per call. No rAF loop, no springs, no decay, no CSS transitions in this file (the only rAFs in the subsystem live in `zoom-session.ts:643-701` for the concurrent 2→1 pinch snap, which writes through `setPose`).
4. Animation clock: `anim.currentTime` (ms, nullable `CSSNumberish`). Every live sample is derived from it analytically; `getComputedStyle` is only the last-resort fallback in `cancelAnimation`.
5. Reduced motion is a constructor flag, not a query: `settle` and `discrete` both short-circuit to an instant pose write (still `true`, still `onFinish`, still full notify sequence).

---

## 6. Native-port checklist (browser-specific → observable behaviour)

| Browser feature | What it must yield natively |
|---|---|
| WAAPI `el.animate(keyframes, {duration, fill:'forwards'})` | A keyframe timeline on the transform host with explicit per-keyframe offsets (fractions 0..1), per-keyframe easing (`linear` everywhere except the 2-keyframe discrete fallback which is `cubic-bezier(0.42,0,0.58,1)` on the first keyframe), sampled at `currentTime` ms. Must support a terminal callback (`onfinish`) with re-entrancy guard (`this.anim === anim`), and a cancel path that does **not** invoke finish logic. |
| `fill:'forwards'` + `commitStyles()` + `cancel()` + inline land | Final state must be exactly the inline string for `spec.to`; the animation must be removed after the final frame with no one-frame snap to the pre-animation pose. Implement as: on finish, write final inline transform, then drop the animation. |
| CSS matrix interpolation between `matrix()` keyframes | Decomposed interpolation: lerp scale, lerp translation `(e,f)`, then re-derive pose offset `= e/z`. Equivalent to `lerpPoseMatrix`. Must handle `z ≤ 0` by snapping to the destination. |
| CSS `transform: scale(z) translate(x,y)` with `transform-origin: center center` | Right-to-left application (translate before scale), origin at element centre; visible displacement = `z·offset`. Host must be 100%×100%, centred, promoted (`will-change: transform`) — promotion is visual-only but non-promotion causes raster seams mid-gesture. |
| `getComputedStyle(el).transform` | Not needed (dead branch). If implemented, parse a 2D affine matrix and recover `scale=hypot(a,b)`, `offset=(e/scale, f/scale)`. |
| `DOMMatrixReadOnly` | Only used in the dead fallback; a simple 2D matrix parser suffices. Malformed/none → `null`/reject. |
| `prefers-reduced-motion` | Read once at construction; no live subscription. |
| No scroll-snap / View Transitions / native pinch in this file | Controller is unaware of those; offsets arrive already clamped by `zoom-session`. |

### Ordering table (must be preserved exactly)

| event | writes | visual notify | commit notify | onFinish |
|---|---|---|---|---|
| `attach(el)` | transform | – | – | – |
| `setPose` pan-only | transform | ✔ | – | – |
| `setPose` zoom-changed / commit | transform | ✔ | ✔ | – |
| `endTracking({commit:false})` | – | – | – | – |
| `beginTracking` (from idle/tracking) | – | – | ✔ | – |
| `beginTracking` (from settling) | transform (caught) | ✔ (catch) | ✔ (catch) + ✔ | – |
| `replacePose` | caught write, then new | ✔ | ✔ | – |
| `catch`/`cancel` | transform | ✔ | ✔ | – |
| `settle` enter | pinned from | ✔ | – | – |
| `settle` finish | commitStyles/cancel/land | ✔ | ✔ | ✔ |
| `settle` identity / reduced / throw | transform | ✔ | ✔ | ✔ |
| `discrete` enter | pinned from | ✔ (after commit) | ✔ (before visual) | – |
| `discrete` finish | land inline | ✔ | ✔ | ✔ |
| `discrete` identity (`from===to`, no path) | – | – | – | ✔ |
| `discrete` reduced/zero/throw | transform | ✔ | ✔ | ✔ |

### Edge cases

- `settle` with a non-empty `path` whose final pose equals `spec.to` still animates (identity test also requires `path.length === 0`).
- `settle` while a discrete animation runs is allowed: it catches (commits the live pose) and starts a component-lerp settle — physically a form change mid-flight; callers avoid it but the controller permits it.
- `setPose` during `discrete` is permitted ("should be gated; still safe", `:282`): it cancels at the live pose and switches to `tracking`.
- Starting an animation when `this.anim` exists always goes through `catchInternal` first, so there is never an orphan WAAPI.
- `anim.oncancel` deliberately leaves `phase` alone: cancellation is only ever initiated by `cancelAnimation`, which immediately restores `tracking` via `catchInternal`, or by `replacePose`, which sets the phase itself.
- On finish, `commitStyles()` failure is swallowed and `land()` substitutes; the returned pose is `spec.to` regardless of the DOM state.
- Zero/negative `durationMs` in `settle` → left as-is for WAAPI (`max(0, ·)`); `duration=0` with `fill:'forwards'` fires `onfinish` synchronously-ish; `pathInfo.duration<=0` makes `livePoseOnPath` return the last pose, so any catch during that instant lands on `spec.to`.
- Listener exceptions are not isolated; snapshot identity changes only in `notifyCommit`, so `useSyncExternalStore` re-renders exactly once per commit epoch, never per pan frame.