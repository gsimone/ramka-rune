# Virtualized slides & large galleries — behavioral spec

Files (absolute):
`/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/lightbox-virtual-slides.tsx` (V), `.../lightbox-placeholder.ts` (P), `.../lightbox-slides.tsx` (S), `.../lightbox-slides-geometry.ts` (G), `.../lightbox-item.tsx` (I), `.../lightbox-slide.tsx` (D), `.../lightbox-direction.ts` (R), `.../lightbox-root.tsx` (O), `.../lightbox-placeholder.test.tsx` (PT), `.../lightbox-virtual-slides.test.tsx` (VT), `.../reveal-wait.ts` (W), `.../scroll-trigger.ts` (T), `/Users/gsimone/Projects/ramka-rune/reference/ramka/apps/docs/app/(docs)/docs/lightbox/large-galleries/page.tsx` (DOC), `/Users/gsimone/Projects/ramka-rune/reference/ramka/apps/docs/app/(docs)/examples/lightbox/infinite-scroll/infinite-scroll-feed.tsx` (EX).

## 1. Contract

`VirtualSlides` is the *same scroll engine* as `Slides` with two seams replaced: `measureGeometry` (whole-collection geometry) and `resolveSlideElement` (index → mounted element). Everything else (snap engine, locks, 140/120 ms timers, scrollend logic) is inherited verbatim (V:25-33, V:133-143).

Props (V:36-55, V:69): `preload` default **1**, `overscan` default **2**, `children: (index, itemId) => node`. `ssrSlideShift` and `preload` are excluded from the inherited `Slides` props; `preload` is re-added with a different meaning (content gate AND window radius). Requires `itemIds: readonly string[]` on Root, in viewer order (V:32, V:70-79).

Dev warning if `!itemIds` — `console.warn('[ramka] Lightbox.VirtualSlides needs `itemIds` on Lightbox.Root: the itemId of every item, in viewer order.')`, once per instance (`warnedRef`), and nothing renders at all (V:73-79; VT:265-270).

Root bookkeeping: `useLayoutEffect(() => registerVirtualSlides(), …)` (V:81) increments a ref-count; Root's `effectiveItemCount = virtualSlidesCount > 0 && itemIds ? itemIds.length : itemCount > 0 ? itemCount : itemIds?.length ?? 0` (O:571-577). So Counter / Next / Previous / End key off the *full* gallery (VT:157-161).

## 2. Windowing rules (exact)

```
count   = itemIds.length                       // 0 when no itemIds
radius  = max(1, preload + overscan)           // default 1+2 = 3
start   = max(0, min(activeIndex, count-1) - radius)
end     = min(count, activeIndex + radius + 1)
mounted indices = [start, end)                 // end exclusive, ascending
```
(V:83-85, V:124-130)

Consequences (must be reproduced exactly):

* Window is **not** rebalanced and **not** wrapped. At index `0` it is `[0, preload+overscan+1)` — i.e. 4 slides with defaults, not 7 (VT:150-155 prints `[0,1,2,3]`; spacer count 1). At the last slide it truncates on the right (VT:169-181: index 999 → `[996,997,998,999]`).
* With `loop`, the window still does not wrap: standing on index 0 does **not** pre-mount index count-1 (V:84-85). A loop-jump from 0 → 999 remounts the window at the tail, then jumps scrollToIndex.
* `count === 0` ⇒ `min(activeIndex,-1) = -1` ⇒ `start=0`, `end=0`, loop body never runs, no slides and no spacers (V:84-85, V:125-130).
* Default gallery mounts **7** slide boxes, of which the middle **3** carry item content (DOC:42-48). `activeIndex === -1` (unresolved open) behaves as `start=0` truncation: `min(-1, count-1) = -1`.
* Slides are keyed by `itemId` (`<Fragment key={itemId}>`, V:128): a window shift that keeps an id mounted does **not** remount it (decoded images survive); ids entering/leaving mount/unmount.
* `children` is called only for the mounted window, with `(collectionIndex, itemId)` (V:126-129). Docs example: `<Lightbox.Slide style={{flex:'0 0 100%'}}>` (excerpt `virtual-slides.tsx`, DOC:52-70).

## 3. Spacers

Two spacer divs are the first and last children of the flex track (V:140-142):

```
leading  = start        slides   (omitted when <= 0)
trailing = count - end  slides   (omitted when <= 0)
```
`VirtualSlidesSpacer` (V:154-166) renders, when `slides > 0`:
```
<div aria-hidden style="flex:none; pointer-events:none;
     width: calc(<slides> * (100% + var(--ramka-virtual-slides-gap, 0px)) - var(--ramka-virtual-slides-gap, 0px))">
```
Rationale/observable: as a flex item the spacer also consumes exactly one track `gap`, so `N` spacers occupy `N slides + N gaps` and the track's total scroll extent, snap offsets and scroll offset equal a fully mounted track (V:20-23, V:150-153).

Gap source: `getComputedStyle(viewport).columnGap`; `'normal'` or `''` → `'0px'` (V:62-65); written as an **inline** CSS custom property `--ramka-virtual-slides-gap` on the viewport during each `measureGeometry` call (V:91). Therefore: gap is read only at measure time (mount / `count` change / viewport resize), not continuously; spacers must be sized from `gap`, **not** margins (DOC:78-82).

Restrictions that follow: no `:nth-child` styling of slides (spacers are siblings) — use `Item`'s `data-active` (DOC:83-89); no `ssrSlideShift` (DOC:90-96, V:36 excludes it so `ssrShiftActive` is always false — S:301); ThumbnailStrip is not virtualized (DOC:97-102).

## 4. Geometry extension

`measureGeometry(viewport, dir)` (V:89-116):

1. write gap var;
2. `measured = measureSlidesGeometry(viewport, dir)` — the inherited measurement over the *mounted* slides only (G:63-87):
   `width_i = slide.offsetWidth || clientWidth`; `left_i` from `offsetLeft` (three cases: `offsetParent === viewport`, shared offsetParent, rect fallback + `scrollLeft`, G:26-39); RTL mirrors around `clientWidth` via `toInlineOffset(left,width,clientWidth,'rtl') = clientWidth-(left+width)` (G:74-82, R:54-61);
   `offsets[i] = left_i + width_i/2 - clientWidth/2` (G:76-82) — the inline scroll position that **centers** slide i; `base = offsets[0]`; `rawStep = count>1 ? offsets[1]-offsets[0] : clientWidth`; `step = rawStep > 0 ? rawStep : clientWidth` (G:83-86).
3. If `measured.count === 0 || count === 0` → return `{offsets: [], base: 0, step: clientWidth || 1, count: 0}` (V:93-95).
4. Otherwise extend:
```
base = measured.offsets[0] - start * measured.step
return { offsets: [], base, step: measured.step, count: itemIds.length }
```
(V:96-113)

Key invariant: `offsets` is **always empty** for VirtualSlides, so index math uses only the O(1) uniform path:
```
indexFromInline(inline) = clamp(round((inline - base) / step), 0, count-1)   // count<=1 → 0
inlineForIndex(i)       = base + clamp(i,0,count-1) * step                   // count<=0 → 0
```
(G:107-124; `offsets.length===0` forces the fast path, G:120-124). Index changes at the **0.5 · step** crossing.

Dev warnings (both guarded by the same `warnedRef`, so only the *first* fires per instance; the missing-`itemIds` warning above can consume it) (V:98-112):
* non-uniform mounted widths (`slidesGeometryIsUniform`: `|offset_i - (base + i*step)| < 1` for all i, G:101-105) → `'[ramka] Lightbox.VirtualSlides needs uniform, scrollport-wide slides (`flex: 0 0 100%`). The mounted slides measured different widths, so positions of the others will be wrong.'`
* `count * step > 8_000_000` → `'…: <count> slides make a <round(count*step)>px track, wider than some browsers can lay out, so the last slides may be unreachable.'` (`MAX_TRACK_WIDTH = 8_000_000`, V:59-60; DOC:104-107: "~8,000 slides on a 1000px-wide viewer").

Geometry lifetime: `measure()` runs in the engine's `useLayoutEffect` keyed on `itemCount, measure, refit, notifySlidesViewport` (S:486-495) and from `refit()` on ResizeObserver / `refitIfResized()` (S:436-483). `measureGeometry` itself is memoised on `[count]` (V:115). It is **not** re-measured when the window slides (`activeIndex` change) — safe because `base`/`step` are collection-wide and `base` is invariant to `start` (V:97). Stale-gap caveat in §3.

## 5. Element lookup / repaint

```
resolveSlideElement(viewport, index):
  offset = index - start   (startRef, always latest committed window)
  if offset < 0 → null
  else viewport.querySelectorAll('[data-ramka-slide]')[offset] ?? null
```
(V:118-122, `SLIDE_SELECTOR = '[data-ramka-slide]'` G:41, set by `Slide` D:51).

Only consumer is the Safari half-decoded-tile repaint: `visibility:hidden` → read `offsetWidth` (forced reflow) → restore, debounced `REPAINT_IDLE_MS = 120` ms after a jump settles (S:163, S:338-350, S:401-409). Out-of-window indices return `null` → repaint silently skipped.

## 6. Neighbour preload (content gate)

The engine provides `preload` through `LightboxSlidesPreloadContext` (default `Infinity`) (S:89-93, S:774). `VirtualSlides` passes its own `preload` both via context (S:774, V:136) and as the window radius. `Item` reads it and renders **null** (no `data-ramka-item`, no media, no img) outside the gate:

```
isVisible = !resolvingOpen && distance <= preload
distance  = loop && itemCount > 0 ? min(|i-active|, itemCount - |i-active|) : |i-active|
```
(I:156-162; `itemCount` = `itemIds.length` under VirtualSlides). `isActive = !resolvingOpen && i === activeIndex` (I:154). `resolvedChildren` is `null` when `!isVisible` (I:473-478) and the component returns `null` (I:561).

Two independent levels, both defaulting to 1 here:
1. **slide box** mounted iff `start <= i < end` (radius = preload+overscan = 3);
2. **item content** mounted iff `|i-active| <= preload` (default 1) → middle 3 of 7.
So `overscan` (2 each side) adds *empty* slide boxes that keep the track's snap positions/extent and give the native snap engine a target if a gesture overshoots by one.

Observable consequences:
* Items outside the gate still keep their slide box, so `scrollWidth`, snap offsets, `End` jump and `Counter` are those of the full gallery (VT:157-181).
* `resolvingOpen === true` makes **every** item invisible and non-active until the pending open resolves to an index (I:154-162) — this is how `handle.open('photo-800')` lands on an unmounted slide (VT:223-231).
* Items/render-fns receive `{active, visible, index, imageRef, morphRef}` (I:65-85, I:476).
* `Item` sets `aria-hidden` and `inert` when not active (I:540-541) and `will-change: transform` only on the active one (I:551).
* Trigger lookup is by `itemId` through Root's registry, so a Trigger whose slide is unmounted still resolves the index (`itemAt`/`listedIndexById`, O:414-436; VT:233-263).

## 7. Window-shift timing (critical to match)

`activeIndex` is driven from the scroll itself: on each scroll, an rAF `process()` computes `indexFromInline` and calls `setActiveIndex(derived,'scroll')` while `navigationLockedRef` is held (S:603-651). Therefore the window re-centers **mid-gesture**, at the moment the nearest-index crossing (0.5·step) happens — not at settle. Because `Slide` carries `scroll-snap-stop: always` (D:52-61), one gesture advances at most one slide, so the window always already contains the destination; the spacer resize + slide swap happen in a single React commit and total extent is unchanged, so nothing visible moves (V:20-30).

The engine's inverse path (marker → scroll) is an instant exact `scrollToIndex` with snap temporarily `none` and restored next frame (S:362-411); it is only ever run at rest because discrete navigation is dropped while `navigationLockedRef` is true (S:53-77, S:589-599). Consequence: keyboard/Prev/Next/End/thumbnail jumps always land on a slide the new window is about to mount; a jump never "outruns" the window. `scrollToIndex` early-returns if `|inline - target| < 1` px (S:371) and clamps target to `[0, scrollWidth-clientWidth]` (S:369-370) — so a jump near the end may be clamped short of `base+(count-1)*step` (last slide may not be perfectly centred when padding exists).

Swipe-driven index change is also the *only* thing that triggers re-windowing from a gesture; `handle.goTo` / key / button produce `activeIndex` changes that re-render the window first, then the layout effect calls `scrollToIndex` (S:513-525).

Reference numbers from the virtual suite (WIDTH = one scrollport, `step = WIDTH`): default window at 500 = `[497..503]`; spacers `497*` / `496*` (VT:142-148); after swiping to 501 = `[498..504]` and `scrollLeft = 501·W` (VT:183-191); `End` → `[996..999]`, `scrollLeft = 999·W`, `data-active` on 999 (VT:169-181); RTL is the mirrored physical scroll (`scrollLeft = -inline`) with the same window (VT:273-342, R:27-38).

## 8. Appending (infinite galleries)

Appending ids to `itemIds` grows `count` → `end` grows, trailing spacer grows, and `measure` re-runs (`itemCount` effect dep, S:486-495 / V:115). Existing ids keep their keys and their snap offsets, so the current photo does not move; Counter/Next pick up the new total (DOC:153-157, EX:19-30). No `scrollToIndex` is issued on count change.

Recommended trigger rule (EX:53-64, 144-153): `onValueChange((id, {index}) => { if (index >= count - LOAD_AHEAD) loadMore(); })` with `LOAD_AHEAD = 15` slides, which must stay **> `preload`** so new slides exist before their media is needed (EX:58-64). The example renders `preload={2}` (EX:230) → radius 4, 9 boxes, 5 with photos. Append is guarded by a `pendingRef` in-flight flag and pages are 48 items (EX:52, 129-142). Grid (consumer side, not library): TanStack `useWindowVirtualizer` with `overscan: 3` rows, row height `(width - 2·(cols-1))/cols + 2`, load-ahead when `totalSize - viewportBottom < 3 * innerHeight` (EX:350-370), and `document.documentElement` `overscroll-behavior-y: none` so reaching the loaded end doesn't rubber-band (EX:166-173).

## 9. Placeholder paint (`lightbox-placeholder.ts`)

Purpose: bridge the blank frame of the open morph by drawing the *trigger's already-decoded* thumbnail into a `<canvas>` behind the destination `<img>`; synchronous `drawImage` guarantees pixels exist in the view-transition "new" snapshot and across the VT→live handoff (P:51-63).

`resolveObjectPosition(objectPosition, freeX, freeY)` (P:28-49):
```
axisFraction(token, axis):
  undefined → 0.5 ; 'center' → 0.5
  'left'|'top' (x|y) → 0 ; 'right'|'bottom' → 1
  endsWith('%') → parseFloat/100 (NaN → 0.5)
  anything else (e.g. '20px') → 0.5
parts = trim().split(/\s+/)
x = freeX * axisFraction(parts[0], 'x')
y = freeY * axisFraction(parts[1] ?? 'center', 'y')
```
A single value sets horizontal and centres vertical. No support for keyword-second forms (`center top` works only because 'center' happens to be 0.5) or length offsets.

`tryPaintCanvasPlaceholder({img, source, fit, objectPosition, host})` → restore fn or `null` (P:64-135). Bail order and exact values:
1. `!source` → `null` (P:66)
2. `!(source.complete && source.naturalWidth > 0 && source.naturalHeight > 0)` → `null` (P:72)
3. `host === img` → `null` (replaced element can't host a sibling canvas, P:74-75)
4. `boxW = img.clientWidth || host.clientWidth`, `boxH` likewise; `!(boxW>0 && boxH>0)` → `null` (P:77-79)
5. `document.createElement('canvas')` + `getContext('2d')` in try/catch; missing ctx or throw → `null` (P:81-89)
6. `dpr = min(window.devicePixelRatio || 1, 3)`; `canvas.width = max(1, round(boxW*dpr))`, height likewise (P:91-93)
7. attribute `data-ramka-placeholder`; style `position:absolute; top:0; inset-inline-start:0; width:100%; height:100%; z-index:-1; pointer-events:none` (P:94-102)
8. fit math: `scale = cover ? max(boxW/natW, boxH/natH) : min(...)`; `drawW = natW*scale`, `drawH = natH*scale` (P:104-108); `{x:posX,y:posY} = resolveObjectPosition(objectPosition, boxW-drawW, boxH-drawH)` (P:109)
9. `ctx.scale(dpr,dpr)` then `ctx.drawImage(source,posX,posY,drawW,drawH)` inside try/catch → `null` on throw (P:111-118). Cross-origin taint is acceptable (never read back).
10. host stacking: save `host.style.position` / `isolation`; if `getComputedStyle(host).position === 'static'` set `position:relative`; always set `isolation:isolate` (P:120-126)
11. `host.insertBefore(canvas, host.firstChild)` — canvas is the **first** child (P:128)
12. restore = `canvas.remove(); host.style.position = saved; host.style.isolation = saved` (P:130-134)

Caller (`Item`, I:270-452), effect keyed on `[isVisible]` only:
* `!isVisible` → return; no `imageRef` → return; `img.complete && naturalWidth > 0` → return (cache hit, nothing painted) (I:271-274; PT:307-329).
* Source precedence: the **clicked** trigger's image when `openingTriggerIndexRef.current === index`, else `triggerAt(index)?.image`; `src = source?.currentSrc ?? ''` (I:276-279). Empty src → dev warn only if the resolved trigger element really contains an `<img>` and the match isn't a `standIn` `+N` tile, then return (I:281-308; PT:331-356, PT:358-385).
* `fit = computedStyle.objectFit === 'contain' ? 'contain' : 'cover'` (I:310-311). Host = `morphNodeRef ?? mediaNodeRef` (`Media` or explicit `morphRef`, never the `<img>`); canvas used only when `host && host !== img` (I:330-340).
* If the host is `Media`, `setPlaceholder(true)` → `Media` renders `data-placeholder` (`LightboxMediaState.placeholder`, lightbox-media.tsx:31-49, 135, 256); restore sets it `false` (I:343-349).
* Fallback when no canvas path: paint the thumbnail as the `<img>`'s own CSS background — save `backgroundImage/Size/Position/Repeat`; `background-image: url("<src>")`; if `boxW,boxH,natW,natH > 0` set `background-size: <natW*scale>px <natH*scale>px` with the same cover/contain scale, else `background-size: <fit>`; `background-position: computed objectPosition || 'center'`; `background-repeat: no-repeat` (I:350-380).
* Removal gate — **both** conditions (I:394-413): `imagePainted` (image `load` → `img.decode().then/scheduleRestore` → two chained rAFs, I:415-432) **and** `openSettled` (`!openTransitionPendingRef.current` at effect time; otherwise `subscribeOpenComplete`, which fires on open finish *and* on close so an interrupted open still releases it, I:392-440). Cleanup removes listener, unsubscribes, cancels rAFs and restores if not already cleared (I:442-448).
* Virtualization relevance: a *preloaded neighbour* has no pending open transition, so `openSettled = true` and the placeholder only waits on decode + 2 frames; a neighbour that enters the window mid-navigation paints its grid thumb immediately (its `triggerAt` thumbnail is already decoded). If that neighbour's trigger was unmounted by a virtualized grid, `src` is empty → **no placeholder at all** (I:276-308).
* Localisation: `Item` also needs `imageRef` wired (or `Media`) — plain children fall back to the CSS background (PT:556-583). Example turns off `awaitImageDecode` because trigger thumb and slide share one source (EX:196-197).

## 10. Close morph when the trigger tile is unmounted

Virtualized grids need `reveal`; used at three moments `onChange`, `onOpenComplete`, `onClose`, always with `behavior:'instant'` (T:1-8, DOC:120-150, EX:188-194).
* If the close target element resolves, `scrollIntoView({block, inline, behavior})` with defaults `nearest/nearest/smooth` (T:94-121).
* Else `reveal({itemId, index, payload, reason, signal})` is called; `signal` aborts when a newer navigation/open/close supersedes it (T:14-34, O:979-993).
* Close: if `reveal` returns `false` → close immediately; if it returns a Promise → the close waits for it first; otherwise the morph opens `waitForStableTrigger`: first rAF tick, then require the rect (top/left/width/height) to be **identical for 2 consecutive frames**, or give up after **8 frames** (~130 ms @60 Hz), then morph / fade (W:7-47, O:1315-1341). Non-morph (no View Transition) closes do not wait — `reveal` is still called, then `setOpenNow(false)` (O:1322-1327).
* While open, a `reveal` requested for `onChange`/`onOpenComplete` is fired only when the trigger is not mounted; a new request aborts the previous one (O:997-1013).

## 11. Constants table

| Value | Meaning | Ref |
|---|---|---|
| `preload = 1` | item-content radius (both Slides & VirtualSlides) | V:42-43, S:107 |
| `overscan = 2` | extra empty slide boxes per side, VirtualSlides only | V:46-48 |
| `radius = max(1, preload+overscan)` = 3 | window half-width | V:83 |
| window = 7 boxes / 3 with content | defaults | DOC:42-48 |
| `MAX_TRACK_WIDTH = 8_000_000` px | dev warning threshold (`count*step`) | V:60 |
| `--ramka-virtual-slides-gap` | inline var, from `columnGap`, `normal|''`→`0px` | V:57, 62-65 |
| `REPAINT_IDLE_MS = 120` | debounce before Safari tile repaint | S:163 |
| `SCROLL_IDLE_MS = 140` | scroll-idle fallback for missing scrollend | S:156 |
| `SLIDES_SCROLL_SNAP_TYPE = 'x mandatory'` | restored snap | S:166 |
| `TOUCH_LOCK_PX = 10` | touch lock distance | S:660 |
| 1 px | `scrollToIndex` no-op epsilon; clamp; parked test | S:371, 394, 601 |
| `REVEAL_TRIGGER_MAX_FRAMES = 8`, `..._STABLE_FRAMES = 2` | close-reveal wait | W:7-9 |
| example: `LOAD_AHEAD = 15`, `PAGE_SIZE = 48`, `FETCH_DELAY_MS = 500`, grid `overscan = 3` rows, `GAP_PX = 2`, `LOAD_AHEAD_SCREENS = 3`, cols 5/4/3 | infinite scroll demo | EX:52-74, 350-370 |

## 12. Browser-specific → native equivalents

* **CSS scroll-snap with `scroll-snap-stop: always`, center alignment, mandatory + one-axis** (S:823-845, D:52-61). Observable: a fling advances at most one slide; resting position is always a slide centre; the engine never animates scroll itself (`scroll-behavior: auto`). Native must reproduce "one slide per gesture", "snap on release", and instant programmatic jumps.
* **`scrollend` + 140 ms idle fallback**, Firefox treated as unreliable, plus the "touch lifted while locked" and "trackpad pinch interrupted" extra fallbacks (S:563-588, S:708-743). Observable: discrete navigation is *dropped* while a user scroll is in flight and only re-enabled once the scroll rests.
* **Overflow clipping for SSR shift** (`overflow: clip`, snap disabled while shifted, WebKit scrollWidth-shortening quirk) (S:497-525, S:838-886). VirtualSlides never enables this path.
* **`overflow-anchor: none`**, `overscroll-behavior-x: contain`, `container-type: size`, `position: relative` on the scroller (S:823-845).
* **Layout limits**: Firefox cannot lay out a track wider than ~8.9 M px (V:59); VirtualSlides caps its warning at 8 M px. Native: use f64 offsets, no per-slide DVCE; a virtual track of `count*step` px must be representable.
* **`inert`** on non-active items (I:541) and `aria-hidden` — native must suppress focus/hit-testing for all but the active item.
* **Canvas placeholder + `devicePixelRatio` cap 3**, `isolation: isolate` stacking context, `z-index:-1` behind the img (P:91-128). Native: draw the decoded thumb to an offscreen texture sized `round(box*dpr)` (dpr capped 3), letterbox with the same cover/contain + object-position math, composite beneath the destination image, remove after the destination texture is committed (2 frames) AND the open transition completed.
* **`scrollIntoView` / virtualizer reveal** (T:101-122, W:18-47): native equivalent = ask the owner of the grid to make the row visible, then poll the target rect per frame for 2 stable frames or 8 frames total.

## 13. Edge cases checklist

* No `itemIds`: one dev warn, zero slides, zero spacers, Root's count falls back to registered items (V:73-79, O:576-577, VT:265-270).
* `itemIds` empty (`[]`): `count = 0` → geometry `{step: clientWidth||1, count:0}` → index always 0 (V:71, V:93-95, G:118).
* `itemIds` present but window empty (measured count 0): geometry `count = 0` too → `indexFromInline` returns 0 (V:93-94, G:118).
* `activeIndex` beyond range (`-1` unresolved, or `> count-1`): `start` clamps via `min(activeIndex, count-1)`, `end` via `min(count, …)`; empty windows. `slideInlinePositionForIndex` clamps to `[0,count-1]` (V:84-85, G:108-113).
* Boundary windows are smaller (4 boxes at either end), never re-balanced; `overscan` at the ends is wasted.
* `loop` + boundary: previous slide (`count-1`) is *not* pre-mounted at index 0; the wrap is a full jump + window relocation (V:84-85, VT:212-221).
* RTL: window indices, spacer counts and radii identical; only the physical scroll position flips (`scrollLeft = -inline`, 0 at the right edge) and geometry mirrors around `clientWidth` (V:132-143 unchanged, R:11-38, G:69-82, VT:273-342). Arrow keys mirror (`ArrowLeft` = +1 in RTL, R:68-81).
* Duplicate / reordered `itemIds`: slides are keyed by `itemId`, so a reorder remounts nothing but moves DOM order; `base`/`step` re-measured only on `count` change or resize.
* Gap changed without a viewport resize → spacers keep the stale gap (var written only in `measureGeometry`).
* Non-uniform slide widths → dev warn, geometry silently wrong past the window (V:98-104).
* `count*step > 8e6` → dev warn; last slides may be unreachable (V:105-111).
* `ssrSlideShift` unsupported → server-rendered-open pages may jump on hydration; client opens unaffected (DOC:90-96).
* ThumbnailStrip in a huge gallery renders every thumbnail (DOC:97-102).
* `:nth-child` on slides mis-counts because spacers are siblings (DOC:83-89).
* Two virtual sliders under one Root (e.g. two galleries): `registerVirtualSlides` ref-counts, `effectiveItemCount` uses `itemIds.length` while any is mounted (O:571-577).