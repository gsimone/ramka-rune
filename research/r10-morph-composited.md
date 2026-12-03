# Morph internals — behavioral spec (ramka → Rune port)

All paths under `reference/ramka/packages/ramka/src/lightbox/`.

## 0. Model in one paragraph

A morph = one document View Transition that captures exactly one named group, `lightbox-morph` (`vt-constants.ts:8`). The page behind is the `root` group and crossfades. The morph group is a **frozen box at the destination geometry** whose `transform` is the only thing animated: `translate(tx,ty) scale(sx,sy)` about `transform-origin: 0 0`, with `overflow: hidden` so the visible region is the scaled box. Inside it sit two snapshots (`::view-transition-old/new`), each sized to its intrinsic captured pixel size and **counter-transformed per frame** so the picture behaves like `object-fit: cover` against the *animated* box (no distortion). Border-radius is a separate sampled track expressed as elliptical radii in the frozen box's local space. All tracks are numerically sampled from the same eased progress `q(p)`; the animation itself is linear (`vt-composited-morph.ts:802-813`, `400-430`).

## 1. Non-negative-z ordering (what paints over what)

| Layer | Rule | Cite |
|---|---|---|
| morph group | `z-index: 2`, `overflow: hidden`, `animation-fill-mode: both` | `vt-structural-styles.ts:127-133` |
| root snapshots (`old/new(root)`) | default z (below group), fade over full duration with `cubic-bezier(0.16,1,0.3,1)` | `vt-structural-styles.ts:117-121`, `vt-timing.ts:114` |
| `old` vs `new` snapshot | UA paint order: `new` above `old`. Hard-cut: `old` opacity **1** always (paint fallback), `new` **1** on open / **0** on close | `vt-structural-styles.ts:95-105,146-152` |
| consumer-named elements | neutralized: `:root[data-ramka-vt-isolate] * { view-transition-name: none !important }`; the morph target re-declares inline `!important` | `vt-structural-styles.ts:83-85`, `use-view-transition-morph.ts:594-610` |
| live trigger | hidden while its item is open: `opacity:0; transition:opacity 200ms cubic-bezier(0.16,1,0.3,1)`, with `transition:none` while `data-ramka-view-transition` is present | `morph-target-hide.ts:34-39` |

Consequence: on **open** the visible layer is the opaque `new` (destination); on **close** `new` is transparent, so the **`old` (item) snapshot is the visible layer** — all counter-transform errors are therefore visible on close and hidden on open (`vt-composited-morph.ts:250-257`).

## 2. Timing presets (single clock for group, radius, snapshots, root fade)

`vt-timing.ts:151-167`; selected by `data-ramka-vt-preset` on `<html>` (`use-view-transition-morph.ts:424-429`), values published as vars on `::view-transition` by static rules (`vt-structural-styles.ts:57-67`).

| preset | duration | numeric ease `q(p)` | `cssEasing` (fallback tracks) |
|---|---|---|---|
| default | 360 ms | cubic-bezier(0.44, 0.58, 0, 1) | same |
| snappy | 340 ms | cubic-bezier(0.38, 0.66, 0, 1) | same |
| relaxed | 400 ms | cubic-bezier(0.48, 0.5, 0, 1) | same |
| spring | 450 ms | `protectedSpring(1, 0.22, 0.08)` | cubic-bezier(0.22,1,0.36,1) |

Close crossfade dissolve easing is always `cubic-bezier(0.22, 0, 0.35, 1)` (`vt-timing.ts:120`); root fade always `cubic-bezier(0.16,1,0.3,1)` (`:114`).

**Cubic-bezier evaluator** (`vt-timing.ts:18-36`): x-polynomial `B(t) = (1-3p2+3p1)t³ + (3p2-6p1)t² + 3p1t`; bisection on `t∈[0,1]` starting at `t=x`, 32 iterations, stop when `|B(t)-x| < 1e-6`; return `B_y(t)`. `p<=0→0`, `p>=1→1`.

**Spring** (`vt-timing.ts:58-85`), `z = clamp(zeta,0.2,1)`:

```
vSeg = (2q/a)(1-a) ; v = vSeg/(1-q)
z>=1: A=9.2, C=A-v, f(u)=e^(-Au)(1+Cu), end=1-f(1), seg(u)=(1-f(u))/end
z<1 : alpha=6.9, omega=alpha/z, wd=omega*sqrt(1-z²),
      B=(alpha-v)/wd, f(u)=e^(-alpha·u)(cos(wd·u)+B·sin(wd·u)),
      end=1-f(1), seg(u)=(1-f(u))/end
q(p): p< a → q·(p/a)² ;  else q + (1-q)·seg((p-a)/(1-a))
```

Spring preset instantiates `a=0.22, q=0.08` → linear-in-shape wind-up to `q(0.22)=0.08`, launch slope handed into a critically damped settle (`A=9.2`, `C≈8.5834`).

## 3. Keyframe count

```
steps = clamp( round(duration / 8), 24, 120 )      // vt-composited-morph.ts:745
frames = steps + 1, offset_i = i/steps, i = 0..steps
```
⇒ default **46** frames, snappy 44 (43 steps), relaxed 51, spring 57. Each frame's value is sampled at `q = ease(offset)`; offsets stay linear (`:802-813`). Numeric serialization rounds to 4 decimals (`fmt`, `:538`).

## 4. Geometry math (the core)

Inputs, read once in the `ready` microtask (`:605-720`):

- `w0,h0` = UA `from` frame width/height (old element box), `w1,h1` = `to` frame width/height (destination box) (`:616-618,660-663`).
- `fromT/toT` = `{sx,sy,tx,ty}` parsed from the UA group keyframes' `transform` (`parseScaleTranslate`, `:428-454`): accepts `matrix(a,b,c,d,e,f)` and 2D `matrix3d`; **rejects** if `|b|>1e-3 || |c|>1e-3` (rotation/skew), `a<=0 || d<=0`, or any off-axis/`m34`/`m44-1` term `>1e-3`. `none`/empty ⇒ `null` ⇒ stock fallback (Safari 18 returns empty strings).
- `fx,fy` = UA `transform-origin` as a fraction of the group's *current* box: `originX / originBoxW`, else **0.5** (`:709-720`).
- End geometry fallback: if the `to` frame is missing/unparsable, pause the UA anim, seek to `uaDuration`, read computed style of the group pseudo, restore on failure (`:660-677`).

Sampling at eased progress `q` (`:763-800`):

```
w  = lerp(w0,w1,q)         h  = lerp(h0,h1,q)
sxm= lerp(from.sx,to.sx,q) sym= lerp(from.sy,to.sy,q)
tx = lerp(from.tx,to.tx,q) ty = lerp(from.ty,to.ty,q)

renderedW = w*sxm                    renderedH = h*sym
left      = tx + fx*w*(1-sxm)        top       = ty + fy*h*(1-sym)

group = translate(left, top) scale(renderedW / w1, renderedH / h1)
```

(`left/top` reconstruct the old-style rect: the UA matrix is applied about `(fx·w, fy·h)`, so the left edge at local `x=0` maps to `tx + fx·w·(1−sx)`. `scale` is relative to the **frozen** destination box, which is the group's base geometry after the UA animation is cancelled.)

Snapshot counter-transform, for a snapshot with intrinsic captured size `(wi,hi)` (`:787-792`):

```
k  = max(w/wi, h/hi)                       // cover fit into the UA box
dx = ((w - k*wi)/2) * w1/w
dy = ((h - k*hi)/2) * h1/h
counter = translate(dx, dy) scale(k*w1/w, k*h1/h)
```
`old` uses `(w0,h0)`, `new` uses `(w1,h1)` (`:797-798`). Effective rendered snapshot size = `k*wi*sxm × k*hi*sym`, i.e. exactly `object-fit: cover` in the animated box. Property order is `translate() scale()` (translate outer), origin `0 0`.

**Border radius** (`vt-morph-radius.ts:43-63`), computed only if any endpoint radius `> 0` (`:743`):

```
min0=min(w0,h0) min1=min(w1,h1) minQ=min(w,h)
rUa[c] = lerp( rFrom[c]/min0 , rTo[c]/min1 , q ) * minQ     // size-relative roundness
rH[c]  = rUa[c]*w1/w      rV[c] = rUa[c]*h1/h              // compensates non-uniform group scale
value  = "rH px rH px rH px rH px / rV px rV px rV px rV px"
```
Corners ordered `[tl,tr,br,bl]`; input strings are used px lists expanded from 1–4 tokens (`vt-morph-radius.ts:25-33`). Endpoint radii are themselves resolved to used px with the CSS corner-overlap factor `f = min(1, w/(tl+tr), w/(bl+br), h/(tr+br), h/(tl+bl))`, `infinity`/`%`/`rem`/`em` resolved first, `calc(infinity*1px)` → `1e9` (`use-view-transition-morph.ts:305-412`).

Within one frame **every track uses the same `q`**, so group and counters stay mutually consistent even where a numeric bezier differs from the browser's rounding (`vt-composited-morph.ts:62-65`).

Test-verified anchor: `FROM = 200×150 @ (100,200)`, `TO = 800×600 @ (0,0)`, identity scales, default origin → frame 0 = `translate(100px,200px) scale(0.25,0.25)`, frame 100% = `translate(0,0) scale(1,1)` (`vt-composited-morph.test.ts:27-28,834-841`).

**Trigger-side endpoint correction** (WebKit only, multicol capture bug), `:505-533,691-698`: applies only if the endpoint is unscaled (`|sx-1|,|sy-1| <= 1e-3`), the live trigger is connected, its rect is non-empty, its `|w-w0|,|h-h0| <= 1.5px` (or `w1/h1` on close), and its `left/top` differ from the endpoint by `> 1.5px`; then `from/to = {1,1,rect.left,rect.top}`. Chosen by `data-ramka-view-transition` = `opening` → `from`, `closing` → `to`.

## 5. Animation creation, handover, teardown

**Preconditions** (validate before mutating anything; else stock UA morph) `:571-622`: `window.__RAMKA_VT_COMPOSITED__ !== false`; `transition.ready` exists; `document.getAnimations` exists; a group animation named `-ua-view-transition-group-anim*` with an effect exists; parsable `from` transform+size; finite `uaDuration > 0`. Ready rejection is swallowed (`:576-578`).

**Non-WebKit (WAAPI)**: inject static pseudo overrides, set `data-ramka-vt-composited` (`:736-739`; sheet at `:330-348`: group `animation:none; transform-origin:0 0`; snapshots `width/height:auto; inset:0 auto auto 0 !important; transform-origin:0 0; animation:none` — dropping `right/bottom` so RTL cannot over-constrain the anchor, `:236-261`). Then `uaAnim.cancel()` (`:729` — needed so Gecko releases `finished`). Animations created in this exact order: **group, radius (if any), old, new (unless crossfade)** (`:879-888`), all with `{duration: presetDuration, easing:'linear', fill:'both', pseudoElement}` (`:815-820`). Radius is a *separate* animation so the paint property doesn't demote the transform track (`:880-884`). If `animate()` throws, cancel all created, remove attribute, rewind UA anim to 0 and `play()` (`:889-897`).

**Handover** (`:925-933`): `uaElapsed = clamp(uaAnim.currentTime, 0, uaDuration)`, taken **before** cancelling (progress-based, not `startTime`-based).
- Gecko with a live timeline: `startTime = timeline.currentTime − uaElapsed` (resolves play-pending synchronously; avoids one frame of intrinsic-size `old`).
- Otherwise: `currentTime = uaElapsed` (a *hold*; the animation anchors at its first presented frame, so a cold heavy open still plays from its beginning). If `uaElapsed === 0`, nothing is set.

**WebKit (CSS path)**: `isWebKit()` = `'GestureEvent' in window` (`:284-286`). Static rules injected once (`:364-398`), then per morph one `@keyframes` set of fixed names suffixed by a claimed slot (`:102-122, 851-876`), then `data-ramka-vt-composited-css="<slot>"`. Slot pool = **16**; sheet emptied only when all 16 are taken (pre-capture), and at idle **1500 ms** after a finished morph if neither `data-ramka-vt-composited-css` nor `data-ramka-view-transition` is still present (`:206-221`). Static timing: `animation-duration: var(--lightbox-vt-duration, 360ms) !important; timing-function: linear; delay: 0s; fill: both` (`:365-369`). Group runs **two** animation names: group + radius (radius track always emitted, possibly empty, so the static name list resolves, `:849-856`). Keyframes carry `width/height` of the captured size on first and last frames only (`:855-873`) — constant, since the values are equal. No elapsed compensation on this path (runs before the first UA frame, `:844-847`).

**Teardown** on `transition.finished` (`:936-945`): cancel created animations, remove `data-ramka-vt-composited` and `…-css`, then schedule the 1500 ms sheet cleanup. Keyframes are never deleted per-morph.

**Crossfade** (`Trigger crossfade` = `open|close|both`, `use-view-transition-morph.ts:269-273`): steps 1, 2, 4 only — group track only, no radius-less new/old tracks (`vt-composited-morph.ts:807-812,857-874`). Snapshots keep `width/height:100%`, `object-fit: fill`, `mix-blend-mode: plus-lighter`, `animation: revert !important` with **dissolve duration = 0.48 × morph duration**, fill `both`, open easing = preset `cssEasing`, close easing = `cubic-bezier(0.22,0,0.35,1)`, old 1→0 / new 0→1 on the same clock (additive blend stays opaque) (`vt-structural-styles.ts:154-186`). Because they fill the frozen box, they track the group's scale for free — no counter-transform.

**Hard-cut**: `object-fit: cover`, `width/height:100%`, `animation:none !important`, `mix-blend-mode: normal`; opacities from `--lightbox-morph-old/new-opacity` (`vt-structural-styles.ts:135-152`).

## 6. Gating waits (ordered pipeline)

**Open** (`use-view-transition-morph.ts:738-1026`), exactly this order:

1. `acquireVtInputGuard('open')` — synchronously, before anything (`:764`).
2. Read trigger radius, resolve trigger + crossfade mode (`:770-783`).
3. `flushSync(commitPrepare)` — mount viewer `visibility:hidden` (still lays out) (`:793`).
4. **Image decode** (only if `decodeMaxWait > 0`, default **200 ms**, `vt-constants.ts:5`): only awaits if the destination `<img>` is not `complete && naturalWidth>0`; `img.decode()` raced against `setTimeout(maxWait)`; both settle paths idempotent (`:142-160,813-837`). Skipped await ⇒ path stays synchronous.
5. **`onBeforeOpen`** consumer promise (unbounded, abortable by `AbortController`); on throw ⇒ `commitAbortPrepare` + release (`:842-880`).
6. **Android-Blink snapshot-root settle** (`isAndroidBlinkSnapshotRoot()`): rAF loop until the tuple `innerW×innerH | visualViewport.height | rounded scrollX,Y` is unchanged for **8 consecutive frames** *and* `|innerHeight − vvH| <= 1`; gives up at **1000 ms** (only if aligned) or hard at **1500 ms** (`:55-115`).
7. **Capture yield**: if `document.getElementsByTagName('*').length >= 2500` (`vt-capture-yield.ts:25,33-36`), `await afterNextRenderFrame(waitedSinceMount ? 1 : 2)` — 2 rAFs if no await passed since mount, 1 otherwise (`:49-59`, call `:902-903`).
8. Read destination radius, `canMorph = triggerTarget && destinationRect.w>0 && h>0` (`:918-945`). If not, force crossfade (`:949-952`).
9. `applyMorphState` → phase attr, preset attr, crossfade attr, isolation attr *only if* the page declares foreign names, prewarm keyframe sheet (`:558-592`; detection `vt-name-isolation.ts:102-111`, inline-style probe is a single `[style*="view-transition-name"]` query each call, stylesheet scan memoized on `styleSheets.length/adoptedStyleSheets.length`).
10. Name trigger, `startViewTransition(cb)`; **cb is synchronous**: clear trigger name → `flushSync(commitReveal)` → name destination → Firefox full-bleed +1px slide padding (`:967-995`).
11. `maybeUpgradeToCompositedMorph(transition, {from,to}, triggerTarget)` (`:1000`).
12. On `finished`: release guard, restore inset, clear destination name, clear morph state (owner-guarded), `scrollTriggerOnOpenComplete()`, `onOpenComplete()` (`:1003-1026`).

Any await checks `closeGenRef.current !== gen` → release guard and bail, leaving the newer morph's state alone.

**Close** (`:1029-1160`):

- Before `close()` runs, `setOpen(false)` may **wait for the trigger to be revealed**: only when a `scrollTriggerIntoView` `reveal` option exists, `resolveCloseTriggerElement()` is null, and VT will be used (`lightbox-root.tsx:1310-1341`). First awaits the consumer `reveal()` promise, then `waitForStableTrigger`: rAF loop, max **8 frames** (~130 ms @60 Hz); settles when the trigger's `getBoundingClientRect()` `top/left/width/height` are **exactly equal** for **2 consecutive frames**; settles anyway at the frame budget (`reveal-wait.ts:7-46`).
- `close()` acquires the guard synchronously (`:1038`), then if `>=2500` elements defers to **one** rAF before capturing (`:1046-1058`).
- `runClose`: read item/trigger/radii (all reads batched before writes, `:1075-1096`), `applyMorphState('closing')`, Firefox: instant `activeZoom.reset(true)` if zoomed (so the old snapshot is unclipped, `:1110-1115`), Firefox inset + name item **before** `startViewTransition` (`:1120-1124`), then the sync callback: restore inset → clear item name → `flushSync(commitClose)` → `scrollTriggerEl` → name trigger (`:1126-1140`).
- `finished`: release guard, restore inset, clear trigger name, clear state, `onCloseComplete(triggerEl)` (`:1148-1159`).

**Interruption**: transitions are exclusive; a new one skips the active one, whose finalizer runs a microtask later. All shared document state is owner-tagged (`morphStateOwner`, `:545,591,622-631`) so a stale finalizer cannot wipe a live morph. A new morph also re-swallows wheel (`vt-input-guard.ts:192-193`).

## 7. Input guard (exact)

Ref-counted, attached on first hold, detached when `holdCount===0 && !touchInFlight && no wheel quiet timer` (`vt-input-guard.ts:90-94,185-203`). Held from the start of open (before prepare) or close (synchronously) until `transition.finished`, **then extended until the in-flight gesture ends**:

- `document.documentElement.style.overscrollBehaviorX = 'none'` while attached, original value restored on detach (`:150-162,172`).
- `touchstart` capture **passive**, sets `touchInFlight` (`:96-98`).
- `touchmove` capture **non-passive**: `preventDefault()` **only if `event.cancelable`** (a move from a pre-existing scroll would just warn) (`:100-106`).
- `touchend`/`touchcancel` capture passive: when `touches.length === 0` clear `touchInFlight`, maybe detach (`:108-112`).
- `wheel` capture; **passive** while in pass-through, non-passive while held (`:114-121`). Every wheel: clear + restart a **1000 ms** quiet timer (`WHEEL_QUIET_MS`), compute `gap = timeStamp − lastWheelTime`.
  - If a close hold just began and the first wheel arrives within **50 ms** (`WHEEL_STREAM_GAP_MS`), mark `closeTail = true` (that flick's momentum is swallowed until a ≥50 ms gap).
  - If pass-through: return (event untouched).
  - Pass-through condition: `holdCount === 0 && target !== document.documentElement && (!closeTail || gap >= 50)` → switch to passive pass-through and let the event through (`:133-136`).
  - Otherwise: `preventDefault()` if cancelable and `stopPropagation()` (so Content's pull/zoom wheel handlers never see a re-targeted tail) (`:137-143`).
- Detach clears listeners, resets pass-through/close-tail/timer, restores `overscrollBehaviorX` (`:164-178`).

Observable: while a morph runs, **all** touch panning and wheel are cancelled (any target); holding a finger or a wheel stream past `finished` keeps swallowing until the gesture ends / 1000 ms of silence. After an **open**, a wheel stream still aimed at `<html>` stays swallowed across gaps; a wheel that hit-tests live DOM passes immediately. After a **close**, a continuous stream aimed at the page is swallowed until a ≥50 ms gap. Keyboard, pointer and click are **not** touched by the guard (during a VT the pseudo tree hit-tests to `<html>` anyway, `:5-11`).

## 8. Frame-by-frame observable result (target semantics for a native engine)

For `t ∈ [0, D]`, `p = t/D`, `q = ease(p)`:

1. Compute `w,h,sxm,sym,tx,ty,left,top` (§4). Draw the **clip rect** = `{left, top, w·sxm, h·sym}` in the destination-box coordinate system, with corner radii `rH/rV` from §4.
2. Draw `old` (the item, on close) / `new` (destination, on open) as a cover-fit of its captured bitmap into that rect: place bitmap at `translate(left+dx, top+dy)` with size `k·wi·sxm × k·hi·sym`.
3. Everything outside the clip is cut (`overflow:hidden`); the page behind shows the root crossfade (`old(root)`→`new(root)`, full duration, ease-out-expo) plus the chrome (backdrop/caption/counter), which are part of the root snapshot — never their own group.
4. Crossfade morphs: clip rect animates identically, but both bitmaps are stretched to fill it (`object-fit: fill`, i.e. ignore aspect ratio) and blended additively with opacities `old: 1→0`, `new: 0→1` over `0.48·D` (open: preset ease; close: `cubic-bezier(0.22,0,0.35,1)`), then held.
5. At `t=D` the clip rect equals the destination box, scale 1, radius `rTo`, opacity 1 — and the pseudo tree is torn down in the same frame; the live destination element takes over.

Native equivalents required: (a) a compositor-only rect+scale animation with an inner clip and per-child inverse transform — replace with a single quad + UV crop / stencil; (b) `overflow:hidden` on the scaled group = scissor to the transformed rect; (c) `plus-lighter` additive blend for crossfade; (d) `object-fit: cover` math per §4 (do not use a GPU `object-fit` since the box is animating non-uniformly); (e) the sampled `1/s(t)` counter track cannot be expressed as an easing, so sample it (46 points) or evaluate the closed-form bezier per frame.

## 9. Fallback / bail matrix

| Condition | Behaviour |
|---|---|
| `prefers-reduced-motion: reduce` | no `startViewTransition` at all (`vt-constants.ts:10-16`); structural sheet is inside `@media (prefers-reduced-motion: no-preference)` (`vt-structural-styles.ts:112`) ⇒ plain fade path |
| low-end device (`deviceMemory<4` or `hardwareConcurrency<4`) | VT path skipped (`vt-constants.ts:26-49`) |
| `window.__RAMKA_VT_COMPOSITED__ = false` | stock UA group morph (interpolates width/height + transform, keeps square corners, `vt-structural-styles.ts:123-133`) |
| !`transition.ready`, no UA group anim, unparsable/rotated/skewed endpoint, `uaDuration<=0` | stock UA morph, nothing mutated (`vt-composited-morph.ts:603-677`) |
| pseudo-element WAAPI throws | rollback: cancel created, remove attr, `uaAnim.currentTime=0; play()` (`:889-897`) |
| no trigger, or destination box 0×0 (decode timed out) | forced crossfade, no morph name (`use-view-transition-morph.ts:925-952`) |
| morph runtime chunk fails to load | plain non-VT open (`lightbox-root.tsx:1270-1279`) |
| `awaitImageDecode={false}` (`decodeMaxWait=0`) | decode step skipped; open stays synchronous |