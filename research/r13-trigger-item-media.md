# Ramka — Trigger / Item / Media behavioral spec

All paths relative to `packages/ramka/src/lightbox/`. Every fact is cited `file:line`.

---

## 1. Lightbox.Trigger (`lightbox-trigger.tsx`)

### 1.1 Rendered element

Renders `<button>` by default (`defaultTagName: 'button'`, :500), `render` prop may swap the tag, ref forwarded to the button. Merged props, in order (later wins, so consumer props override everything): :460–499

| prop | value |
|---|---|
| `type` | `"button"` (:462) |
| `aria-haspopup` | `"dialog"` (:463) |
| `aria-expanded` | `open` (bool) (:464) |
| `aria-controls` | content DOM id `${baseId}-content`, **only while `open`** (:408, :465, root:1567) |
| `onClick` | `handleClick` (:466) |
| `onPointerEnter`, `onFocus`, `onPointerDown` | `warmEngines` (:467–469) |
| `data-ramka-trigger` | `""` (:474) |
| `data-crossfade` | `crossfade` prop value `open\|close\|both`, omitted when unset (:475) |
| `data-morph-target` | only when `morphTarget && isServerPaint` (:495) |
| state attrs | `open ? data-popup-open : ∅`, `active ? data-active : ∅` (:152–159) |

`morphTarget` is **suppressed** from React serialization (`ignoreStateAttribute`, :158) — on the client the attribute is written imperatively (§1.5).

No `disabled` handling, no `preventDefault`, no `stopPropagation`, no hover-to-open, no pointerdown-to-open. Nothing happens on hover/focus/pointerdown except warm-up (§1.3). Keyboard open = native `<button>` activation (Enter/Space → `click`), which also fires `onFocus` warm-up first.

Error: throws if neither an enclosing Root nor a `handle` prop exists (:194–198). Dev `console.error` if `itemId` is not a string (:199–201).

### 1.2 State bits & subscription

Three bits packed into one number (:148–150): `OPEN_BIT=1`, `ACTIVE_BIT=2`, `MORPH_TARGET_BIT=4`.

`readBits()` (:223–234), client:
```
host = handle ? getLightboxHandleHost(handle) : root.keyedHost
if (!host || !host.getOpen()) return 0            // CLOSED ⇒ all bits 0
resolved = host.getItemIndex(itemId)              // -1 if item not mounted
if (resolved < 0) return 0
bits = (host.getActiveIndex() === resolved ? ACTIVE : 0)
     | (el && host.getMorphTargetElement() === el ? MORPH_TARGET : 0)
     | (el && host.getOpeningElement() === el ? OPEN : 0)
```
Consequences (edge cases):
- `data-active` and `data-popup-open` and `data-morph-target` all exist **only while the lightbox is open**. Closed triggers carry none.
- `data-popup-open` is on the trigger that *actually opened* the viewer (element identity, not `itemId`), so duplicate triggers for one item stay distinct (:399–407).
- A trigger whose `itemId` has no mounted `Lightbox.Item` never reports open/active.

`readServerBits()` (:241–245) — used for server render and hydration render:
```
if (!rootContext || !state.open || state.activeItemId !== itemId) return 0
return ACTIVE | (state.morphTo === 'origin' ? 0 : MORPH_TARGET)
```
No `OPEN_BIT` server-side (no opening trigger on a fresh page). Detached (`handle`) triggers get only `readBits` server snapshot.

Subscription: `useSyncExternalStore(subscribe, readBits, readServerBits)` (:246). Subscribe target is the handle store or `root.store` (:214–221).

### 1.3 Warm-up (intent prefetch)

`warmEngines` (:385–391), bound to `pointerenter`, `focus`, `pointerdown` (:467–469) — **no delay, no debounce, no once-guard**; the loaders memoize by cached promise so repeated fires are free:
```
host = handle ? getLightboxHandleHost(handle) : root.keyedHost   // read at event time
if (host?.getViewTransition()) prefetchMorphRuntime()            // gated on viewTransition prop !== false
prefetchZoomRuntime()                                            // always
prefetchPullRuntime()                                            // always
```
Loader semantics (`lightbox-morph-loader.ts:14–46`, `lightbox-zoom-loader.ts:15–39`, `lightbox-pull-loader.ts:12–36`): one `pending` promise per runtime, `cached` after success, `pending = null` on failure so the next intent retries; prefetch swallows rejections. **Warm-up never opens the lightbox and never changes DOM.**

Open itself unconditionally prefetches again: `viewTransition !== false ⇒ prefetchMorphRuntime(); prefetchZoomRuntime()` (root:1477–1480).

Root's *idle* warm-up (separate, non-trigger): only for morph, only if `viewTransition !== false && supportsViewTransitions() && !isLowEndDevice()` (:1405–1408), scheduled by `schedule-warm-up.ts` (§5).

### 1.4 Click

`handleClick` (:361–370):
```
host = handle ? getLightboxHandleHost(handle) : root.keyedHost
reg  = registrationRef.current
if (host && reg) host.openFromTrigger(reg, payload)
else             handle?.open(itemId, { payload })   // unbound handle → warns
```
No modifier-key, no double-click, no `detail` handling. `openFromTrigger` → `performOpen(reg.itemId, {payload}, {element: reg.element, image: reg.image})` (root:1557–1558).

`performOpen` side-effect order (root:1410–1484) — matters because Item's placeholder reads these refs:
1. resolve itemId (arg or current) (:1419)
2. if no origin element, adopt the item's mounted trigger (`findTrigger`, :1424–1430)
3. `openingItemIdRef = itemId` (:1431)
4. payload committed if changed (:1433–1435)
5. resolve index from the item registry; if the item isn't mounted, set `pendingOpenItemIdRef` and `resolvingOpen = true` (:1443–1454)
6. `openingTriggerIndexRef = resolvedIndex`, `setActiveIndex(resolvedIndex, 'trigger')` (:1456–1461)
7. `openingTriggerElementRef` / `openingTriggerImageRef` set from the origin; else from `triggerAt(index)`; else `null` (:1463–1475)
8. prefetch runtimes (:1477–1480)
9. `setOpen(true)` (:1481)

Then the morph engine (opening): waits ≤ **200 ms** for the destination image's `decode()` (`vt-constants.ts:5 DEFAULT_DECODE_MAX_WAIT=200`; `use-view-transition-morph.ts:813–837`), skips the await entirely if the destination is already `complete && naturalWidth > 0` (:149, :176). `canMorph = !!triggerTarget && destinationRect.width>0 && height>0` (:930); else plain root crossfade (:938–952).

### 1.5 `data-morph-target` (trigger hiding) — imperative

Resolved morph element = `morphRef` node if attached, else the trigger root (:322). Written by `syncMorphTargetAttribute` (:320–347) from a layout effect (:430–441); no setState. Rules:
- previous element clears the attr if the resolved element changed (:326–328);
- if a `morphRef` node exists and differs from the root, the root's (SSR-stamped) attribute is removed (:335–337);
- on deactivate: remove from resolved element and from any previous element (:342–346); cleanup on unmount removes it (:433–440).

The effect also re-runs when `useIsServerPaint()` flips (`isServerPaint` in deps, :441) so React removing its SSR prop copy does not leave the trigger visible.

CSS delivered twice — hoistable `<style href="ramka-morph-target-hide" precedence="ramka">` for server paint (:521–525) and once-per-document CSSOM sheet (:416–418; `morph-target-hide.ts:29–32`):
```
[data-morph-target]{opacity:0;transition:opacity 200ms cubic-bezier(0.16,1,0.3,1);}
:root[data-ramka-view-transition] [data-morph-target]{transition:none;}
```
Observable: the morph-target becomes opacity 0 with a **200 ms** ease-out-expo-ish fade when the attribute is set while no transition attribute is present; during a morph the transition is `none` so the change is instant. Attribute removal drops the rule (and the transition property with it) ⇒ snaps back to opacity 1.

### 1.6 Registration

`useLayoutEffect` (:276–291) builds `{id: useId(), itemId, overflowItemIds, element, image, morphElement}` and registers with the handle (`registerHandleTrigger`) or the Root (`registerKeyedTrigger`); returns cleanup. `overflowItemIds` is keyed by *content* (`join('\u0000')`, :273, re-split :284). Ref callbacks (`mergedRefCallback`, `imageRef`, `morphRef`) mutate the same registration object in place and call `syncRegistration` → `touchHandleTrigger` / `touchKeyedTrigger` (:262–270, :293–358).

Root side (`root.tsx:1499–1543`): `syncTrigger` maps trigger element → morph element in a `WeakMap`, and adds the registration into `keyedTriggers[itemId]` and `overflowTriggers[itemId...]`; `unsyncTrigger` removes. `pickTriggerRegistration` (root:327–340) prefers the element that opened the viewer, otherwise the **last** connected registration; disconnected elements are skipped. `findTrigger` (root:859–865) returns the item's own trigger first (`standIn:false`), else an overflow stand-in with `image: null, standIn:true`.

Mid-open remount adoption (root:1503–1511): if open and the opening trigger's element is disconnected and a new registration with the same `itemId` mounts, the new element becomes the origin (keeps `aria-expanded`, focus return, duplicate picks).

`getMorphTargetElement()` = the element the **close** would land on, or `null` when closed (root:1566). Index resolution (`scroll-trigger.ts:129–143`):
```
morphTo==='origin' → openingIndex
morphTo==='active' or hasTrigger(activeIndex) → activeIndex
else nearest index outward: d=1,2,… check (active-d) then (active+d)
else activeIndex
```
which is what makes a trigger get `data-morph-target` (hidden) while open.

Crossfade: `data-crossfade` is read off the **trigger element** at morph time (`use-view-transition-morph.ts:775`, :1090); `shouldUseCrossfade(mode, phase)` (:269–273): `both`→always, `open`→opening only, `close`→closing only, absent→never. A `standIn` ("+N") trigger **always** crossfades on close (:1090). Fallback-to-root-crossfade forces crossfade on (:947–952). Crossfade also sets `data-ramka-crossfade` on `<html>` (:573, :625).

---

## 2. Lightbox.Item (`lightbox-item.tsx`)

### 2.1 Mount / visibility

```
isActive  = !state.resolvingOpen && index === state.activeIndex        (:154)
linearDist = |index - activeIndex|
distance   = (loop && itemCount>0) ? min(linearDist, itemCount-linearDist) : linearDist   (:158–160)
isVisible  = !state.resolvingOpen && distance <= preload              (:156–162)
```
`preload` default = `1` inside `Lightbox.Slides` (`lightbox-slides.tsx:185`), `Number.POSITIVE_INFINITY` when no Slides provider (`lightbox-slides.tsx:89`) ⇒ every item stays mounted outside Slides. `resolvingOpen` (an open still waiting for its item) force-hides all content (:157, store:66–71).

`if (!isVisible) return null` (:561) — the element (and its children) are absent from the DOM; the Item still runs all hooks, keeps registrations, and its slide box still exists. Children are computed lazily only when visible (:473–478).

Rendered attributes (:519–556): `data-ramka-item`, `data-active` (state map :107–110), `data-index` (always, string), `id = ${baseId}-panel-${index}`, `role="tabpanel" aria-labelledby=${baseId}-tab-${index}` when a thumbnail tablist exists else `role="group"` (:497–501), `aria-hidden` = `!isActive` (:540), `inert` while `!isActive` (:541, `inertWhen`), `data-ssr-active` only during server paint on the active item (:534).

Base style (:542–553), consumer `style` merged last:
```
width: 100%; height: 100%;
willChange: isActive ? 'transform' : undefined
```
So the Item fills the Slide's content box exactly; all padding/insets are the consumer's (docs: put chrome/safe-area padding on `Lightbox.Slide`, `lightbox-slide.tsx:22–24`). `Lightbox.Stage` adds **no** layout at all (only `data-ramka-stage`, `lightbox-stage.tsx:155–160`). Media sizes itself inside `Lightbox.Zoom`, which fills 100%/100% and is a **size container** (`containerType:'size'`, `lightbox-zoom.tsx:390–398`) wrapped around a centered flex box (`display:flex; align-items/justify-content:center; width/height:100%`, `lightbox-zoom.tsx:359–375`).

### 2.2 Geometry registration for the morph

Three registry roles:
- `registerMorphElement()` (:177–187): resolves `morphRef ?? Media node ?? imageRef` and stores it in `itemMorphElementsRef` **keyed by the item container element**; deletes when none.
- `activeItemElementRef` = the item container, set in a layout effect when active (:457–461) — no cleanup, so it stays as the last-active element (read only during morph).
- `registerItem(index)` (passive effect, :463–465) → Root's item count; `registerItemId(itemId, index)` (layout effect, :244–250) → `itemIndexById` / `itemIdByIndex`, resolves a pending `itemId` open, warns on duplicate `itemId` with a different index (root:1624–1650).

Ordering guarantee: `registerItemId` runs *before* the placeholder effect, which reads the trigger for its own index (:242–244).

Morph target resolution (`morph-target.ts:18–23, 54–62`): destination = Stage `morphRef` if present, else `registry.get(itemEl) ?? itemEl`. No DOM hunting for `<img>`. If it degrades to the bare item element and the open morphs, dev warns "morphing into its own element" (`use-view-transition-morph.ts:222–236`).

### 2.3 Thumbnail placeholder pipeline (blank-frame bridge)

Runs in a layout effect with deps `[isVisible]` only (:452). Ordering & guards:

1. `if (!isVisible) return` (:271); `if (!img = imageNodeRef.current) return` (:272–273); `if (img.complete && img.naturalWidth>0) return` (:274) — already decoded ⇒ **no placeholder at all**.
2. Source thumbnail (:276–279):
```
clicked = (openingTriggerIndexRef === index) ? openingTriggerImageRef : null
trigger = triggerAt(index)                 // own trigger, else +N stand-in (image:null)
source  = clicked ?? trigger?.image ?? null
src     = source?.currentSrc ?? ''         // honours srcset: the candidate the browser actually fetched
```
3. `src === ''` ⇒ dev warn **once per item** (`warnedRef`) only when the DOM trigger actually contains an `<img>` and is not a stand-in (:281–307); then return (no placeholder).
4. `fit` = `getComputedStyle(img).objectFit === 'contain' ? 'contain' : 'cover'` — every other value (`fill`, `none`, `scale-down`) behaves as `cover` (:311). `objectPosition` = computed value (:337).
5. Host choice: `canvasHost = morphNodeRef ?? mediaNodeRef` (:330). Canvas used only if `canvasHost && canvasHost !== img` (:331–340); otherwise the CSS-background fallback (§2.4).

**Canvas paint** (`lightbox-placeholder.ts:64–134`):
- bail → `null` if: no source; `!(source.complete && naturalWidth>0 && naturalHeight>0)`; `host === img`; `!(boxW>0 && boxH>0)`; no 2D context; `drawImage` throws.
- `boxW = img.clientWidth || host.clientWidth`, same for height.
- `dpr = min(devicePixelRatio || 1, 3)`; canvas backing store `max(1, round(box*dpr))` to both dims.
- canvas style: `position:absolute; top:0; inset-inline-start:0; width:100%; height:100%; z-index:-1; pointer-events:none` and attribute `data-ramka-placeholder`.
- object-fit math: `scale = fit==='cover' ? max(boxW/natW, boxH/natH) : min(...)`; `drawW = natW*scale`, `drawH = natH*scale`; offset from `resolveObjectPosition(objectPosition, boxW-drawW, boxH-drawH)`:
  ```
  token '' / 'center' → 0.5 ; 'left'|'top' → 0 ; 'right'|'bottom' → 1 ; 'NN%' → NN/100 ; anything else → 0.5
  x = freeX * fraction(parts[0], 'x') ; y = freeY * fraction(parts[1] ?? 'center', 'y')
  ```
  (single token ⇒ vertical centered) (:28–49).
- `ctx.scale(dpr,dpr); ctx.drawImage(source, posX, posY, drawW, drawH)` inside try/catch (cross-origin taint is fine — never read back) (:111–118).
- host made a stacking context: if computed `position:static` → `relative`; `isolation:isolate`; canvas `insertBefore(canvas, host.firstChild)`. Restore fn removes canvas and writes back the *previous inline* position/isolation values (:123–134).

When the canvas host is the Media node, `data-placeholder` is flipped on via `registerPlaceholder` callback (:344–349; Media state map `lightbox-media.tsx:48–50`).

**CSS-background fallback** (:350–380): only when no canvas host. Saves the four inline styles (`backgroundImage/Size/Position/Repeat`), then
```
img.style.backgroundImage = `url("${src}")`
scale = fit==='contain' ? min(boxW/natW, boxH/natH) : max(boxW/natW, boxH/natH)   // only if all four > 0
backgroundSize     = `${natW*scale}px ${natH*scale}px`   else  fit keyword
backgroundPosition = computedObjectPosition || 'center'
backgroundRepeat   = 'no-repeat'
```
Restore writes back the saved strings verbatim.

**Removal gating** (:382–452) — two independent conditions, whichever lands last performs the single restore:
```
openSettled = !openTransitionPendingRef.current      // captured at effect run (mount / becoming visible)
imagePainted = false
tryRestore(): if (cleared || !imagePainted || !openSettled) return; cleared = true; restore()
onLoad: if cleared return; img.decode ? img.decode().then(scheduleRestore, scheduleRestore) : scheduleRestore()
scheduleRestore: rAF → rAF → markPainted()
subscribeOpenComplete(() => { openSettled = true; tryRestore() })   // only if !openSettled at effect time
```
So: `decode()` resolves → **2 animation frames** → considered painted; then wait for open-complete if an open transition was in flight. `openTransitionPendingRef` is true from open start and released by `settleOpenTransition`, which fires both on open completion **and on close start** (root:699–716) so an interrupted open cannot strand the placeholder. Items that become visible *after* the open see `openTransitionPending=false` and clear on load alone (:387–392).

Cleanup (:442–448): remove `load` listener, unsubscribe, cancel both rAFs, `if (!cleared) restore()`.

Edge cases to reproduce:
- Image finished loading before the effect subscribed (`complete && naturalWidth>0`) ⇒ early return, no placeholder.
- Broken image (`complete === true`, `naturalWidth === 0`) with a valid src ⇒ placeholder is painted, `load` never fires ⇒ placeholder persists until visibility flip/unmount (cleanup restore).
- No `triggerAt(index)` and no clicked trigger ⇒ `src === ''` ⇒ nothing painted.
- `decode()` rejecting still proceeds (both callbacks = `scheduleRestore`).
- Non-image items (video/canvas/custom): no `imageRef` target ⇒ no placeholder; the decode-wait in the open path also resolves immediately (no `<img>`, `use-view-transition-morph.ts:144–145`). Video/canvas still morph as long as their box is non-zero (§1.4 `canMorph`).

---

## 3. Lightbox.Media (`lightbox-media.tsx`)

### 3.1 Fit box

Intrinsic dims (`:52–57`, `:137–142`):
```
width  = propWidth  ?? autoDims?.width
height = propHeight ?? autoDims?.height
autoDims from the discovered <img>:  Number(img.getAttribute('width')) || img.naturalWidth  (same for height)
hasFitBox = width>0 && height>0
```
Fit-box style (`:59–68`, applied only when `hasFitBox`, :273–276):
```
ratio = width / height
width: min(100cqw, calc(100cqh * ratio))
aspectRatio: `${width} / ${height}`
```
`cqw/cqh` resolve against the nearest size container = `Lightbox.Zoom` host's **padding box** (`lightbox-zoom.tsx:40–45, 394`). Result: contain-fit — full width if the box is wide enough, otherwise width shrinks so height = 100cqh. **No `max-height`, no padding of its own**; there is no `object-fit: contain` applied by Media (consumer owns `object-fit`) — the letterboxing of the image content inside the box is the consumer's `object-fit`, while the fit-box only constrains the box. With no dims resolvable (`hasFitBox === false`) the host gets no width/aspect ⇒ as a `flexShrink:0` flex item it takes the media's intrinsic size (can overflow; the docs demand `width`/`height`).

### 3.2 Structural styles (`:263–277`)

```
position: relative; flexShrink: 0; display: grid; isolation: isolate;
[+ fitBoxStyle when hasFitBox]
...consumer style (merged last, :312–315)
```
`display:grid` + the fill rule makes a single in-flow `<img>/<video>/<canvas>` child exactly the fit box:
```
[data-ramka-media]:not(#_) > img:not([data-ramka-media-poster]),
[data-ramka-media]:not(#_) > video,
[data-ramka-media]:not(#_) > canvas { width:100%; height:100%; min-width:0; min-height:0; }
```
(`:86–91`; `min-*: 0` defeats Grid's automatic minimum so a broken WebKit image cannot overflow). Delivered twice: CSSOM sheet `ensureLibrarySheet('data-ramka-media-fill', …)` in an insertion effect (:293–295) and a hoistable `<style href="ramka-media-fill" precedence="ramka">` for server paint (:341–345). Consumer CSS can still win on the child via higher specificity, but the host rule is `:not(#_)`-boosted.

Attributes (:304–311): `id` (prop or `useId()`), `data-ramka-media`, and `data-width`/`data-height` (string) only when `hasFitBox`. `data-placeholder` while the canvas underlay bridges (:48–50, :135).

### 3.3 Primary image discovery & wiring

`syncImage` (:175–238), run in a layout effect and re-run by a `MutationObserver(host, {childList:true, subtree:true})` (:240–254):
1. `direct` = first **direct child** `<img>` that is not the managed poster; else `nested` = first `host.querySelectorAll('img')` non-managed `<img>`; else `null` (:179–184).
2. If an `<img>` is found: remove any managed poster; recompute `autoDims` (skips state update when unchanged); if it is a different node than the wired one, call `item.imageRef(img)` (so Item's placeholder effect targets it) (:186–197).
3. Else if `<video>` with a non-empty `poster` attribute/property: lazily create a managed `<img data-ramka-media-poster alt="" aria-hidden="true">` with inline `position:absolute; inset:0; width/height:100%; opacity:0; pointer-events:none`, inserted as `host.firstChild`; mirror the video's computed `objectFit` (contain only if exactly `contain`, else cover) and `objectPosition` (`|| 'center'`); set `src` to the poster; `autoDims` forced to `null`; `item.imageRef(managedPoster)` (:199–230).
4. Else: remove managed poster, `autoDims = null`, `item.imageRef(null)` (:232–237).

Unmount/ref-null (:246–253, :155–158): disconnect observer, remove managed poster, `item.imageRef(null)`. `setMediaNode` also registers the node with Item (`registerMedia`) and registers the placeholder setter (:144–161) — this is what makes Media the preferred morph/placeholder host and gives Item a `data-placeholder` flip channel.

`MutationObserver` has **no `attributes`**, so changing `src`/`width` on the same `<img>` re-wires nothing (and `autoDims` is not re-read).

### 3.4 Non-image content

`<video>`: becomes the morph target as the sole child filling the fit box; placeholder bridging uses the synthesized poster `<img>` (which is not part of the fill rule, so it stays absolutely positioned behind/under the video, opacity 0 — it exists only to be decoded/painted by the Item canvas path). `<canvas>` and arbitrary HTML: fill rule applies to `canvas`/`video`/direct `img` only; anything else is a normal grid child, and the morph uses the Media box, placeholder only if an `<img>` is discoverable.

---

## 4. `use-server-paint.ts`

`useIsServerPaint()` = `useSyncExternalStore(emptySubscribe, () => false, () => true)` (:25–31). True during the server render *and* the hydration render (identical bytes), flipped to `false` after React's post-hydration consistency check (a passive effect — the flip lands after the commit, usually before paint). Pure client mounts read `false` from render #1. Used for SSR-only stamps: Trigger `data-morph-target` (:495) and Item `data-ssr-active` (:534).

---

## 5. `schedule-warm-up.ts`

```
WARM_UP_IDLE_TIMEOUT_MS     = 1000      // :22
WARM_UP_FALLBACK_DELAY_MS   = 200       // :29
scheduleWarmUp(task):                   // :41–52
  if no window → no-op cancel
  if requestIdleCallback exists → requestIdleCallback(task, { timeout: 1000 }), cancel via cancelIdleCallback
  else → setTimeout(task, 200), cancel via clearTimeout
```
Returns a cancel fn. Only consumer in this area is Root's idle morph prefetch (root:1405–1408). Native equivalent: an idle task with a 1000 ms deadline; a 200 ms timer when no idle scheduler exists.

---

## 6. Browser-specific bits → native equivalents

| Web behavior | Where | Observable requirement |
|---|---|---|
| `min(100cqw, 100cqh*ratio)` with `containerType:size` | media:65, zoom:394 | Fit box = `min(stage.w, stage.h*ratio) × that/ratio`, centered in the stage/Zoom box. Compute from the Zoom box's padding box, not the viewport. |
| `aspect-ratio` + `display:grid` fill of a replaced child | media:59–91 | Media box is exactly the fit box; child fills it 100% with `min=0` (no intrinsic-min blow-up). |
| `isolation:isolate` + `z-index:-1` canvas | media:269–271, placeholder:101,126 | Placeholder layer paints *under* the destination image but above the page; explicit layer order in a GPU pipeline. |
| `canvas.drawImage` letterbox math | placeholder:104–115 | Pre-rasterized placeholder: output rect = (posX,posY,drawW,drawH) with object-fit + object-position math above; raster scale capped at `min(dpr,3)`. |
| `requestAnimationFrame` ×2 | item:419–424 | Wait 2 presented frames after `decode()` before considering the image painted. |
| `img.decode()` | item:427–431, morph:142–160 | "Pixels ready" future, both resolve and reject proceed; 200 ms cap on the open path. |
| `MutationObserver(childList,subtree)` | media:244–245 | Re-discover media child after any subtree insertion/removal. |
| CSS transition on `[data-morph-target]` | morph-target-hide:34–39 | 200 ms fade-out to opacity 0 with `cubic-bezier(0.16,1,0.3,1)`; instant when applied under an active morph; instant restore on removal. |
| `inert` / `aria-hidden` on inactive items | item:540–541 | Inactive slides reject pointer/focus and are absent from the a11y tree. |
| View Transition naming of trigger/Itdestination | morph:960, 988, 993 | Trigger (or `morphRef`) is the morph source, Media/destination the target; `data-skip-fade` is set on the active item for the duration of the open transition. |
| `currentSrc` | trigger:47–49, item:279 | Placeholder must use the *actually fetched* candidate of a `srcset` image, not the `src` attribute. There is **no** library-level low-res→hi-res swap: the consumer's `<img srcset>` does the swap; Ramka only bridges with the decoded trigger thumbnail and removes it after decode + 2 frames + open-complete. |
| scroll-snap / scrollport | (adjacent area) | Items beyond `preload` (default 1) have no DOM even though their snap box exists; with `loop`, distance is circular. |