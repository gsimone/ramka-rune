# Morph open/close — behavioral spec

Paths are relative to `…/reference/ramka/packages/ramka/src/lightbox/`. `VM` = `use-view-transition-morph.ts`, `CM` = `vt-composited-morph.ts`, `SS` = `vt-structural-styles.ts`, `TM` = `vt-timing.ts`, `R` = `vt-morph-radius.ts`.

## 0. Contract names (VM:8, morph-target-hide.ts:34-39, lightbox-data-attributes.ts:34-40)

| thing | value |
|---|---|
| view-transition-name | `lightbox-morph` (vt-constants.ts:8) |
| root phase attr | `data-ramka-view-transition` = `opening` \| `closing` |
| preset attr | `data-ramka-vt-preset` = `default`\|`snappy`\|`relaxed`\|`spring` |
| crossfade marker | `data-ramka-crossfade` (presence, no value) |
| isolation marker | `data-ramka-vt-isolate` |
| trigger-morph element marker | `data-morph-target` (on the *resolved morph node*, not necessarily the button) |
| destination-item marker | `data-skip-fade` (transient, never removed by the library) |
| throttle marker | `data-ramka-vt-composited`, `data-ramka-vt-composited-css="<slot>"` |
| DOM hide rule (eager, delivered by every Trigger) | `[data-morph-target]{opacity:0;transition:opacity 200ms cubic-bezier(0.16,1,0.3,1)}` and `:root[data-ramka-view-transition] [data-morph-target]{transition:none}` |

CSS vars: `--lightbox-vt-duration`, `--lightbox-vt-easing`, `--lightbox-vt-crossfade-close-easing`, `--lightbox-vt-root-easing`, `--lightbox-morph-old-opacity`, `--lightbox-morph-new-opacity` (lightbox-css-vars.ts:66-110).

## 1. Timing presets (TM:151-167)

`default` 360 ms, bezier(.44,.58,0,1) · `snappy` 340 ms, bezier(.38,.66,0,1) · `relaxed` 400 ms, bezier(.48,.5,0,1) · `spring` 450 ms, critically damped spring (below), CSS approximation bezier(.22,1,.36,1).

Global, preset-independent: root-fade easing `cubic-bezier(0.16,1,0.3,1)` (TM:114); close crossfade easing `cubic-bezier(0.22,0,0.35,1)` (TM:120); crossfade dissolve duration = `duration * 0.48` (SS:45).

`resolveViewTransitionTiming(v)`: any known preset string → that preset; `true`, `undefined`, unknown string → `default` (TM:177-183). Active timing is read from `documentElement[data-ramka-vt-preset]` (TM:191-200).

**Bezier evaluation** (TM:18-36): sample(t,p1,p2)= (1−3p2+3p1)t³+(3p2−6p1)t²+3p1·t; for x≤0→0, x≥1→1; else 32-iteration bisection on x with ε=1e−6, return sample(t,y1,y2). (Bisection only yields exact-browser parity within ~1e−6; a native port should use this exact algorithm, not a lookalike.)

**Spring (`spring` preset)** (TM:58-85): zeta=1, a=0.22, q=0.08.
```
vSeg = (2q/a)(1−a);  v = vSeg/(1−q)          // q=.08,a=.22 → v ≈ 0.61663
A = 9.2; C = A − v
f(u) = e^(−A·u)(1 + C·u);  end = 1 − f(1)
ease(p): p≤0→0; p≥1→1
         p< a → q·(p/a)²
         else → q + (1−q)·(1 − f((p−a)/(1−a)))/end
```
(The <1−zeta branch exists generically: alpha=6.9, omega=alpha/zeta, wd=omega·√(1−zeta²), B=(alpha−v)/wd, f(u)=e^(−alpha·u)(cos(wd·u)+B·sin(wd·u)); unused by shipped presets.)

## 2. Open sequence (VM:738-1027)

Preconditions at call site: `viewTransition !== false && supportsViewTransitions() && !isLowEndDevice()`; otherwise the plain path (§8). `supportsViewTransitions()` = `'startViewTransition' in document && !matchMedia('(prefers-reduced-motion: reduce)').matches` (vt-constants.ts:10-16). `isLowEndDevice()` = `deviceMemory < 4` **or** `hardwareConcurrency < 4`, false if absent (26-48).

Caller (`lightbox-root.tsx:1177-1284`) bumps `closeGenRef` **before** `open()`, aborts any prior `onBeforeOpen` controller, prefetches zoom; the morph runtime chunk is loaded lazily (lightbox-morph-loader.ts) and `ensureVtStructuralStyles()` is injected before the first morph; a chunk-load failure degrades to the plain path (1270-1279).

Ordered steps:

1. `gen = closeGenRef.current`; `releaseInputGuard = acquireVtInputGuard('open')` (764) — capture-phase, non-passive `touchmove` preventDefault + wheel veto, `overscroll-behavior-x:none` on `<html>`, ref-counted, released only when no touch/wheel stream is in flight (vt-input-guard.ts:150-200; WHEEL_QUIET_MS=1000, WHEEL_STREAM_GAP_MS=50).
2. `beforeOpenAbort = new AbortController()` stored for supersede (767).
3. Trigger: `openingTriggerElementRef.current ?? triggerAt(openingTriggerIndexRef.current)?.element`; `triggerTarget = findTriggerMorphTarget(triggerEl, registry)` = registry override else the trigger element itself (773-774, morph-target.ts:39-44). `useCrossfade = shouldUseCrossfade(triggerEl.dataset.crossfade,'opening')` (775) where `both`→true, `open`→true only when opening (269-273).
4. `fromRadius = resolveMorphBorderRadius(triggerTarget)` read **now**, pre-mount, from clean style (783; §5).
5. `flushSync(commitPrepare)` (793): `mounted=true, preparing=true` — the whole viewer+gallery mounts with `visibility:hidden` (not `display:none`) plus `pointer-events` off (R:1060-1063, lightbox-content.tsx:370-388). Hidden tree is absent from the old snapshot.
6. Decode wait, only if `decodeMaxWait > 0` **and** `getPendingDecodeImage(itemTarget)` is non-null (image not `complete`/`naturalWidth>0`), await `img.decode()` raced with `setTimeout(maxWait)`; default max 200 ms; `awaitImageDecode={false}`→0 (skip), `true`→200, number→`max(0,n)` (813-837, VM:142-178, lightbox-root.tsx:386-391). Sets `waitedSinceMount=true`; bail if `closeGen != gen` (release guard, clear abort ref).
7. `onBeforeOpen({destination, signal})` if provided; destination = shared Stage `morphRef` → item `morphRef`/`imageRef` → item element (842-880, morph-target.ts:54-62). Throw → `commitAbortPrepare()` if gen current; aborted-without-throw → same teardown; both release the guard.
8. Android-Blink-only snapshot-root settle (884-893): wait until `innerHeight` vs `visualViewport.height` differ ≤1 and the key (`WxH|vv|scrollX,Y`) is unchanged for **8** consecutive rAF frames, or 1000 ms (aligned), or 1500 ms hard.
9. Heavy-document capture yield (902-910): `document.getElementsByTagName('*').length >= 2500` → await 1 rAF if any await already ran (`waitedSinceMount`), else 2 rAF (vt-capture-yield.ts:25-59).
10. Recompute `itemTargetPrep = findDestinationMorphTarget(...)`; `canMorph = !!triggerTarget && rect.width>0 && rect.height>0` of that element (930, VM:200-204). Read `toRadius` only if `canMorph` (945).
11. `applyMorphState(docEl,'opening',{useCrossfade: canMorph ? useCrossfade : true, preset})` (949-952, 558-592). Order inside: `pageNeedsNameIsolation()` probe **first**, then set phase attr, preset attr (`isViewTransitionPreset(preset)?preset:'default'`), optional `data-ramka-crossfade`, optional `data-ramka-vt-isolate`, `prewarmCompositedCssSheet()`, and return `++morphStateOwner`.
12. If `canMorph`: `setMorphName(triggerTarget)` — inline `view-transition-name: lightbox-morph !important` (960, 608-610).
13. `startViewTransition(cb)` (967-995). Callback, in order: `clearMorphName(triggerTarget)`; `flushSync(commitReveal)` (`preparing=false, mounted=true, lockScroll({deferSelectionGuard:true})`, fire `onOpenChange(true)`); then `setMorphName(itemTarget)` where `itemTarget = findDestinationMorphTarget(...)`; then Firefox full-bleed inset (989, §6); then `itemEl.setAttribute('data-skip-fade','')` (993).
14. `maybeUpgradeToCompositedMorph(transition,{from: fromRadius,to: toRadius}, triggerTarget)` (1000, §5).
15. `transition.finished.finally` (1003-1026): release input guard → restore Firefox inset → **gen check** (return if stale) → `clearMorphName(itemTarget)` → `clearMorphState(docEl, token)` (only if `token === morphStateOwner`, removes phase/crossfade/preset/isolate) → `scrollTriggerOnOpenComplete()` (scroll or `reveal` the close-target trigger while the page is covered) → `onOpenComplete()` (`applySelectionGuard`, `settleOpenTransition`, `onOpenChangeComplete(true)`).

Notably the open callback contains **no layout reads** (everything measured in step 10) so old-capture → callback → new-capture is one rendering update.

## 3. Close sequence (VM:1029-1160)

Caller bumps `closeGenRef`, `settleOpenTransition()`, `notifyBeforeClose`, computes `closeFocusItemId`. If the close-target trigger is not mounted and `scrollTriggerIntoView.onClose.reveal` exists and VT is enabled: `reveal()` then `waitForStableTrigger` (max **8** rAF frames, needs **2** consecutive identical rects — reveal-wait.ts:7-9), then proceed; abortable/superseded by any newer open/close, and repeated closes join the same wait (lightbox-root.tsx:1300-1344). Non-VT: just `reveal`, no wait.

1. `releaseInputGuard = acquireVtInputGuard('close')` synchronously; sets `closeStartTime` so a wheel stream already flowing within 50 ms is swallowed to its end (vt-input-guard.ts:185-200, 128-133).
2. If `shouldYieldBeforeCapture()`: `requestAnimationFrame(...)` then gen-check → `runClose`. Viewer stays fully visible/unchanged for that frame (1046-1058).
3. `runClose`: `itemTarget` (shared dest → item target), `trigger = triggerAt(resolveCloseTriggerIndex())`, `triggerEl`, `triggerTarget`. `canMorph = !!triggerTarget && !!itemTarget` — **no size check** on close (1088). `useCrossfade = canMorph ? (trigger.standIn || shouldUseCrossfade(triggerEl.dataset.crossfade,'closing')) : true` (1089-1091) — a "+N" stand-in always crossfades.
4. Read both radii before writes: `fromRadius = resolveMorphBorderRadius(itemTarget)`, `toRadius = resolveMorphBorderRadius(triggerTarget)` (1095-1096).
5. `applyMorphState(docEl,'closing',{useCrossfade, preset})` (1100).
6. Firefox only: if `activeZoom.getZoom() > 1` → `activeZoom.reset(true)` (instant/rapid, no animation) so the old snapshot is the resting unclipped box (1110-1115).
7. Firefox full-bleed inset applied to the **item** *before* `startViewTransition` (old snapshot), then `setMorphName(itemTarget)` (1120-1124).
8. `startViewTransition(cb)` (1126-1140). Callback order: restore the Firefox inset (so the new/trigger capture is unpadded); `clearMorphName(itemTarget)`; `flushSync(commitClose)` (set open=false, fire `onOpenChange(false)`; on Android Blink keeps portal mounted but `preparing=true` i.e. `visibility:hidden` until finished, elsewhere unmounts immediately); `scrollTriggerEl(triggerEl, resolveScrollTriggerOption(...,'onClose'))` (skip if none; defaults behavior `'smooth'`, block/inline `'nearest'` — scroll-trigger.ts:85-122); `setMorphName(triggerTarget)`.
9. `maybeUpgradeToCompositedMorph(transition,{from: fromRadius,to: toRadius}, triggerTarget)` (1145).
10. `finished.finally`: release guard → restore FF inset → `clearMorphName(triggerTarget)` → `clearMorphState(docEl, token)` (unconditional on gen for the names/state! only `onCloseComplete` is gen-guarded) → if gen current `onCloseComplete(triggerEl)` → `unlockScroll()`, `setPreparing(false)`, `setMounted(false)`, focus return (deferred one rAF on heavy docs) (1148-1159, R:1121-1143).

## 4. Close-target lookup / offscreen fallback

`resolveCloseTriggerIndex` (lightbox-root.tsx:957-970, scroll-trigger.ts:129-143):
```
morphTo='origin' → openingTriggerIndex
morphTo='active' → activeIndex
else ('closest'): activeIndex if it has a trigger; else scan d=1,2,…,
  testing activeIndex−d before activeIndex+d, until
  max(itemCount, itemIdByIndexCount); fallback activeIndex.
```
`triggerAt(index)` = itemId of mounted item → `findTrigger(itemId)`: own trigger registrations first (connected only, preferring the element that opened), else overflow/"stand-in" registrations (`standIn:true`, "different photo" → crossfade). None connected → `triggerAt` returns null → `canMorph=false` → plain root crossfade. The close always lands on the **currently resolvable** trigger, so closing on a different slide than opened is normal and seamless.

## 5. What morphs: geometry, radius, crop

The view transition is a single group over the `lightbox-morph` name: the box animates from the old element's captured border box to the new element's, `overflow:hidden` (clip), `z-index:2`, `animation-fill-mode:both`, duration/easing = preset (SS:127-133). Old snapshot = trigger pixels; new snapshot = destination pixels. Nothing is cross-faded between them by default (hard cut, §6).

**Composited upgrade** (CM:581-946) replaces the UA `width/height+transform` track with transform only, group frozen at the destination box `(w1,h1)`, `transform-origin: 0 0`. Endpoint data from the UA keyframes: `fromT/toT` = `translate(tx,ty) scale(sx,sy)` (matrix/matrix3d parse, rejects rotation/skew/non-positive scale, ε=1e−3 — CM:411-454), `w0,h0,w1,h1` = endpoint box sizes. Origin fractions `fx,fy` = UA `transform-origin` / UA box size, defaulting to 0.5 (CM:709-720). UA animation captured at `uaElapsed = clamp(currentTime, 0, uaDuration)` before being cancelled (CM:635-639, 729).

Sampling, `q = ease(offset)`, `steps = clamp(24, 120, round(duration/8))` (45 groups for default; CM:745, 802-813):
```
w = lerp(w0,w1,q);  h = lerp(h0,h1,q)
sxm,sym,tx,ty = lerp(from→to, q)
renderedW = w*sxm;  renderedH = h*sym
left = tx + fx*w*(1−sxm);  top = ty + fy*h*(1−sym)
group  = translate(left,top) scale(renderedW/w1, renderedH/h1)
counter(wi,hi): k = max(w/wi, h/hi)
   dx = ((w − k*wi)/2) * w1/w ;  dy = ((h − k*hi)/2) * h1/h
   → translate(dx,dy) scale(k*w1/w, k*h1/h)
old = counter(w0,h0);  new = counter(w1,h1)
```
i.e. each snapshot keeps its intrinsic captured size and is `object-fit: cover`-fitted into the animated box, centered, in group-local coordinates — reproducing the UA crop per frame with no distortion (CM:784-792). Lifted snapshots: `inset:0 auto auto 0` (physical top-left; drops `right/bottom` so LTR/RTL both anchor top-left — CM:236-261), `width/height:auto`.

**Crop consequence (the "cover thumbnail → contain image" case):** the animated box interpolates from thumbnail rect to the fitted destination rect. The *new* image is drawn cover-fitted into that box at every frame; at q=1 the box aspect equals the image aspect, so cover == contain exactly. The *old* thumbnail is likewise re-cover-fitted into the growing box (it is cropped more as the box becomes wider/taller than the thumbnail). No interpolation of object-fit, no image-side crop animation — only the box + per-frame cover fitting. Output numbers formatted `toFixed(4)`.

Endpoint correction (WebKit multicol bug only): if unscaled endpoint, connected el, measured rect within 1.5 px of the captured box size, and translate differs by >1.5 px → replace translate with `rect.left/top`; open fixes `fromT`, close fixes `toT` (CM:505-533, 691-698).

Handover: WAAPI path resumes from `uaElapsed` the same painted progress — Gecko sets `startTime = now − uaElapsed` (synchronous resolve), others set `currentTime = uaElapsed` (hold) (CM:899-933). Crossfade morphs get **only** group + radius tracks (no counter transforms).

**Radius** (`resolveMorphBorderRadius`, VM:370-412): `getComputedStyle().borderRadius`, drop the `/` elliptical half; per-corner px: `calc(infinity…)`/unparsable → 1e9; `%` → width·pct/100; `rem`→×root font-size (default 16); `em`→×element font-size; clamp ≥0. Then CSS corner-overlap: `f = min(1, W/(tl+tr), W/(bl+br), H/(tr+br), H/(tl+bl))`, all corners ×f, round to 0.01 px, serialize to the minimal 1/2/3/4-value shorthand.

**Radius interpolation** (R:43-64), at eased q, box from w0,h0,w1,h1 and current w,h:
```
roundness(r,min) = min>0 ? r/min : 0
n_i = lerp(roundness(rFrom_i, min(w0,h0)), roundness(rTo_i, min(w1,h1)), q)
rUa_i = n_i * min(w,h)
rx_i = (rUa_i * w1 / w) ;  ry_i = (rUa_i * h1 / h)
→ "rx1 rx2 rx3 rx4 / ry1 ry2 ry3 ry4"  (toFixed(4))
```
So a 28 px radius on a 56 px avatar → roundness 0.5 → a true circle at every intermediate size. The radius track is a separate animation (never mixed with transform) and is omitted when both endpoint lists are all-zero (CM:741-743, 880-884).

## 6. Backdrop, chrome, root fade, crossfade modes (SS:89-187)

Hard-cut default (no `data-ramka-crossfade`): `::view-transition-old/new(lightbox-morph)` get `object-fit:cover; width/height:100%; animation:none; mix-blend-mode:normal`. Old opacity = `--lightbox-morph-old-opacity` (always **1**), new opacity = **1** on `opening`, **0** on `closing` (SS:95-105, 137-152). Observable: open shows the destination image wiping/revealing out of the thumbnail box (thumbnail only a paint fallback underneath); close shows the item image shrinking into the trigger box and the trigger photo never appears (its pixels only arrive when the live element becomes visible).

Crossfade path (`trigger.crossfade` and/or fallback): snapshots get `object-fit:fill`, `mix-blend-mode:plus-lighter`, UA fade revived (`animation: revert !important`), `animation-duration: duration*0.48 !important`, fill both, shared clock so old 1→0 and new 0→1 sum to 1; timing = morph easing on open, `cubic-bezier(0.22,0,0.35,1)` on close (SS:172-186). No counter transforms; snapshots fill the frozen box and stretch with it.

Root/backdrop/chrome: the whole page-behind is a **single** `::view-transition-old/new(root)` crossfade with `animation-duration: duration` and `cubic-bezier(0.16,1,0.3,1)` (SS:112-121). Backdrop and Content carry no name (they're in the root snapshot); Backdrop/Content are `visibility:hidden` during prepare, so the *old* root snapshot contains only the page, and the *new* one contains page+backdrop+viewer → the viewer/backdrop fades in over `duration` via that root crossfade while the page fades out. Lightbox chrome (thumbnails, zoom controls) fades with the same root snapshot; a re-render must not animate it separately. During close the viewer is in the *old* root snapshot (unmount immediately on non-Android-Blink; Android Blink hides it but keeps it mounted), so the backdrop fades out on the same clock. All of this is inside `@media (prefers-reduced-motion: no-preference)` (SS:112).

Name isolation: `:root[data-ramka-vt-isolate] * { view-transition-name: none !important }` (SS:83-85) armed only if the page declares foreign names (inline `[style*="view-transition-name"]` or any stylesheet rule with a non-`none` value; sheet scan memoized on stylesheet-count — vt-name-isolation.ts:32-111). The morph node re-declares its name inline `!important`.

## 7. Hiding the source thumbnail (morph-target-hide.ts:34-39, lightbox-trigger.tsx:236-345)

`data-morph-target` is on `morphRef ?? trigger root`, and is present exactly while the lightbox is open, this trigger is the active item's, and `morphTo !== 'origin'` (trigger.tsx:236-242, 274-345). It sets `opacity:0` so the live trigger cannot double-paint behind/through the viewer (including SSR'd open lightboxes). Its 200 ms `cubic-bezier(0.16,1,0.3,1)` fade-back covers the close handover but is disabled (`transition:none`) for the whole time `data-ramka-view-transition` is set, so the fade can't be captured mid-flight in either snapshot. When the close unmount makes the trigger non-active, the attribute is removed → 200 ms ease-out fade-in of the thumbnail.

## 8. Fallback paths (no VT)

`runWithoutViewTransition` (lightbox-root.tsx:1218-1251). Open: `commitOpen()` (mount, scroll lock, `onOpenChange(true)`), then 1 rAF, then `Promise.allSettled(dialog.getAnimations().map(a=>a.finished))` → `scrollTriggerOnOpenComplete`, `settleOpenTransition`, `onOpenChangeComplete(true)` (all gen-guarded). Close: optional `scrollTriggerEl`, open=false, `onOpenChange(false)`, keep mounted until the dialog's animations settle, then unmount, `unlockScroll`, 1 rAF → focus return, `onOpenChangeComplete(false)`. No library animation of its own: the fade is the consumer skin's CSS, which should use `--lightbox-vt-duration` / `--lightbox-vt-easing` / `--lightbox-vt-root-easing` — always published on the Portal host (lightbox-portal.tsx:99-107), never `--lightbox-vt-crossfade-close-easing`. Reached by: reduced motion, no `startViewTransition`, low-end device, `viewTransition={false}`, morph-chunk load failure. Programmatic/controlled `open` prop changes are also plain mount swaps (no VT).

## 9. Interruption & ownership

- Every `setOpenNow` bumps `closeGenRef` first (R:1179). Each morph captures `gen`; every await (decode, onBeforeOpen, Android settle, capture yield, close yield) re-checks and bails without touching document state — a superseding morph owns the tree (VM:829-835, 868-877, 889-892, 906-909, 1050-1053).
- `beforeOpenAbortRef.current?.abort()` on each new open/close; abort-without-throw on `onBeforeOpen` triggers `commitAbortPrepare` (hidden tree unmounted), as does a throw.
- `morphStateOwner` (VM:545-591, 622-631): document-level attributes/vars are owned by a monotonic token; a skipped transition's `finished.finally` (which runs a microtask *after* the next morph's state is applied) is a no-op because its token is stale. Native code needs the same "ownership token, newest wins" rule, otherwise a rapid reopen loses `--lightbox-morph-new-opacity:1` (image vanishes).
- The input guard is ref-counted and its release defers teardown while a touch is down or a wheel stream is live (vt-input-guard.ts:17-66).
- Composited upgrade is skipped when `transition.ready` rejects (transition skipped/aborted) and silently falls back to UA geometry; the WAAPI animation set is cancelled and both attributes removed in its own `finished.finally` (CM:566-579, 936-945). Keyframes are never deleted mid-session; sheet cleared at idle 1500 ms after finish, with 16 slots to avoid redefining live names (CM:118-221).
- Object-fit / crop never animates: only the box and its clip.
- RTL: the composited snapshot anchor is forced to physical top-left so the old snapshot isn't displaced by `groupWidth − snapshotWidth` (CM:236-261) — mirror this explicitly in a native port.
- Firefox full-bleed workaround (VM:431-524): if the morph element's **layout** box (`offsetWidth/Height`, pre-transform) is within 0.5 px of `documentElement.clientWidth/Height` on an axis, pad the closest `[data-ramka-slide]` by **1 px** on that axis' two sides (open: inside the callback after naming; close: before `startViewTransition`), force layout read, restore on capture/finish. Firefox only; also instant zoom reset on close when zoomed.