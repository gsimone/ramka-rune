# Thumbnail strip — behavioral specification (ramka `Lightbox.ThumbnailStrip`)

All paths relative to `packages/ramka/src/lightbox/`. Note: the strip is **transform-driven, not scroll-driven**. There is no scroll container inside it; all motion is a single `translate3d(Xpx,0,0)` on the track element.

## 1. Component tree / DOM contract

- `LightboxThumbnailStrip` → root `<div>` (`data-ramka-thumbnail-strip`), inline style `position: relative; overflow: clip` merged *before* consumer `style` (consumer wins) (`lightbox-thumbnail-strip.tsx:709-725`).
- Children: consumer-provided; normally `LightboxThumbnailStripTrack` (`lightbox-thumbnail-strip-track.tsx:19-39`) which is a `LightboxThumbnailGroup` (`role="tablist"`, `data-ramka-thumbnail-group`) plus `data-ramka-thumbnail-strip-track`, and registers itself as the transform target via `registerTrack` (`:21-30`).
- `LightboxThumbnail` → `<button type="button" role="tab">` with `id="{baseId}-tab-{index}"`, `aria-controls="{baseId}-panel-{index}"`, `aria-selected={active}`, `tabIndex = active ? 0 : -1` (roving), `data-ramka-thumbnail`, `data-active` when active, `data-index="{index}"` always (`lightbox-thumbnail.tsx:47-92`, `lightbox-data-attributes.ts:175-182`).
- Strip root state attrs: `data-scrubbing` while a discrete scrub is in flight; `data-positioned` once the track has actually been positioned (`lightbox-thumbnail-strip.tsx:63-66`, `lightbox-data-attributes.ts:184-202`). `data-positioned` is never removed once set.
- Group state attr: `data-focus-within` while focus is inside the tablist (`lightbox-thumbnail-group.tsx:20-22,134-139`).
- Group effect calls `registerTablist()`, ref-counted in Root; while ≥1 tablist is mounted, every `Lightbox.Item` becomes `role="tabpanel" aria-labelledby="{baseId}-tab-{i}"` instead of `role="group"` (`lightbox-thumbnail-group.tsx:61`, `lightbox-item.tsx:482-501`).
- CSS var published on the **track**: `--lightbox-thumbnail-strip-travel` = physical end-travel in px, e.g. `-320px` LTR / `+320px` RTL (`lightbox-thumbnail-strip.tsx:196-200`, `lightbox-css-vars.ts:140-147`).

## 2. Geometry (headless: sizes/gaps are consumer CSS)

The library owns **only** midline padding, the track transform, and the travel var. Nothing else about size/gap/expansion/indicator is in the library. Reference default preset: thumb `4.5rem` (72px) square, track `display:flex; width:max-content; gap:0.625rem` (10px), `flex-shrink:0`, `align-items:center`, radius `0.5rem`; stationary indicator `72+10=82px` square, `border-radius:0.5rem+3px`, `border:2px solid` (`apps/docs/app/(docs)/presets/default/css/lightbox.css:681-758`). Strip root `overflow:clip` + a symmetric 40px eased mask fade (`:683-705`). "Active expansion" is **not** a library feature; when a consumer makes the active thumb wider/rotated, the strip reacts purely through remeasurement (see §3, §4.3). Polaroid demo variant: active thumb drops its tilt with `transition: transform 240ms cubic-bezier(0.22,1,0.36,1)` and `transition-delay: 140ms` on the active state (`apps/docs/app/(docs)/debug/thumbnail-strip/strips.css:261-270,327-336`).

## 3. Travel measurement

`measureThumbTravels(thumbs, dir)` (`lightbox-thumbnail-strip-geometry.ts:26-65`):

1. `sign = inlineAxisSign(dir)` = `+1` LTR, `-1` RTL (`lightbox-direction.ts:89-91`).
2. Layout path: `w[i] = thumb.offsetWidth || 0`; `c[i] = thumb.offsetLeft + w[i]/2`. `layoutOk = any(w>0) && (n<2 || ∃i>0: c[i] !== c[0])`.
3. If ok: `travels[i] = (c[i] - c[0]) * sign`; return `{travels, widths}`.
4. Fallback (jsdom / collapsed layout): `w[i] = rect.width || offsetWidth || 0`; `center[i] = rect.width>0 ? rect.left + rect.width/2 : offsetLeft + w[i]/2`; same delta formula. Rectangle path is *not* direction-mirrored (physical), only the final `*sign`.
5. `n === 0` → `{travels: [], widths: []}`.

Consequences to preserve:
- `offsetLeft/offsetWidth` are layout values, so CSS transforms (`rotate`, `scale`) on thumbs do **not** affect travels; flex `gap` **is** included (`:17-24`). Using bounding rects instead would break rotated/expanded thumbs.
- Travels are deltas from thumb 0's center, so they are always monotonically increasing with index in both directions; the track's own width cancels.
- Travels are indexed by **ordinal position in the sorted-by-`index` registration map**, not by the `index` prop (`orderedThumbs`, `:122-126`). A consumer that registers non-contiguous indices gets positional mapping; `selectIndex(i)` uses `travels[i]` directly (see §6).
- `travels` are not mutated by the padding written afterwards (padding shifts every `offsetLeft` equally).

## 4. Track positioning

### 4.1 Padding (both ends reach the midline)
`measureThumbs()` (`lightbox-thumbnail-strip.tsx:170-202`):
```
padStart = max(0, (root.clientWidth - widths[0]) / 2)
padEnd   = max(0, (root.clientWidth - widths[last]) / 2)
track.style.paddingInlineStart = padStart + 'px'
track.style.paddingInlineEnd   = padEnd + 'px'
```
Logical properties: in RTL `padding-inline-start` is the right edge, and thumb 0 (which is packed at the right) is padded there. Written only if `root` exists and `widths[0] > 0`. Never removed via shorthand (`:190-193`). Test: root 320, thumbs 40 → 140/140; widths 80/40/80 → 120/120 (`lightbox-thumbnail-strip.test.tsx:338-339,867-872`). Padding is rewritten on **every** refresh, including pure resizes, *without* rebuilding the ScrollTimeline.

### 4.2 Travel → physical transform
```
inlineTrackTranslateX(travel, dir) = -travel * sign        // lightbox-direction.ts:97-99
trackTransform(travel, dir)        = `translate3d(${inlineTrackTranslateX(travel,dir)}px, 0, 0)`
```
So LTR: `-travel`; RTL: `+travel`. The doc CSS var gets `inlineTrackTranslateX(endTravel, dir)` (`lightbox-thumbnail-strip.tsx:196-200`).

### 4.3 Reads
`readComputedTranslateX(el)`: `getComputedStyle(el).transform`; `''|'none'` → 0; else `new DOMMatrixReadOnly(raw).m41`; regex fallback `matrix(...)` index 4 or `matrix3d(...)` index 12 (`geometry.ts:142-153`). This reads whatever currently wins (inline, WAAPI, ScrollTimeline), so all handoffs read the *live* value.

## 5. Slide → strip coupling

Interpolation chain (`lightbox-slides-geometry.ts:143-167`, `geometry.ts:68-77`):

```
t   = slidesScrollProgressAt(inlineScroll(slides), geometry)    // 0..1
f   = clamp(t,0,1) * max              where max = travels.length - 1
i0  = min(max, floor(f)); i1 = min(max, i0+1)
X   = travels[i0] + (travels[i1] - travels[i0]) * (f - i0)      // piecewise-linear
track.style.transform = translate3d(inlineTrackTranslateX(X, dir)px, 0, 0)
inlineScroll = dir==='rtl' ? (-scrollLeft || 0) : scrollLeft     // lightbox-direction.ts:27-29
```
`slidesScrollProgressAt` is itself piecewise-linear over per-slide snap `offsets`: `≤ offsets[0] → 0`, `≥ offsets[last] → 1`, otherwise for the bracketing pair `(a,b)`: `t = (inline-a)/(b-a || 1)`, result `(i+t)/(count-1)`; `count≤1 → 0`; legacy no-offsets geometry: `clamp((inline-base)/max(0,(count-1)*step), 0, 1)` (`lightbox-slides-geometry.ts:143-167`).

Because thumb travel is interpolated over `travels.length-1` segments and slide progress over `count-1`, the two must have equal counts; otherwise last-thumb/active-slide alignment breaks at intermediate progress.

### 5.1 Native ScrollTimeline path
Armed only if **all** hold (`lightbox-thumbnail-strip.tsx:232-300`):
- not zoomed (`zoomedRef.current === false`),
- track + slides element + `window.ScrollTimeline` constructor exist,
- `slidesGeometryIsUniform(geometry)` — `count<2` or every `|offsets[i] - (base + i*step)| < 1` (`lightbox-slides-geometry.ts:101-105`),
- `travels.length > 0`,
- and either `force` or there is no live link (`linkAnimRef === null || playState === 'idle'`).

Sequence: `pinnedX = readComputedTranslateX(track)`; `track.style.transform = translate3d(pinnedX,0,0)`; `linkAnimRef?.cancel()`; `linkAnimRef = null`; `track.style.removeProperty('animation')`; then
```
timeline = new ScrollTimeline({ source: slides, axis: 'inline' })
keyframes = trackTransformKeyframes(travels, dir)
effect   = new KeyframeEffect(track, keyframes, { duration: 1, fill: 'both', easing: 'linear' })
link     = new Animation(effect, timeline); link.play()
if (keepPaused) link.pause()      // keepPaused = scrubAnim != null || previous link was 'paused'
```
`axis:'inline'` (not `x`) so progress starts at the inline-start edge in RTL (`:283-285`). `duration:1` is required by Firefox or the effect never applies (`:289-292`). `keyframes` (`geometry.ts:104-119`):
- 1 thumb → `[{transform:'translate3d(0px,0,0)'}]`
- uniform (`travels[1] <= 0` counts as uniform, or every `|travels[i] - i*travels[1]| < 1`) → 2 stops: `0px` → `trackTransform(travels[last])`
- else one stop per index at `offset: i/max`.

**Assumption to enforce in RTL parity**: ST progress is linear in *physical scroll offset over `scrollWidth-clientWidth`*, so this is only index-correct when `offsets[0] == 0` and `offsets[last] == scrollWidth-clientWidth`. Non-zero base (asymmetric padding) is not compensated.

### 5.2 JS mirror fallback (no ST, non-uniform geometry, or zoomed)
`refresh` cancels the link, sets `usesScrollTimelineRef=false`, calls `syncNow()` immediately, and (re)binds `scroll` (passive) on the Slides viewport (`:348-362`). `syncNow` bails if a scrub exists; `scheduleSync` coalesces to one `requestAnimationFrame` (`:204-222`). Scroll handler skips while `scrubHoldRef` or `scrubAnimRef` is set (`:355-358`).

### 5.3 Refresh triggers / guards
Layout effect with deps `[subscribeSlidesViewport, slidesViewportRef, measureThumbs, startLinkAnimation, syncNow, scheduleSync, itemCount, trackVersion, thumbVersion]` (`:302-442`):
- `refresh` first bails if `scrubHoldRef.current || scrubAnimRef.current` (returns `false` → `data-positioned` does not land).
- bails if track/slides/root missing.
- bails if `slides.hasAttribute('data-ssr-shift')` — SSR shift stand-in still on; re-enters later through `subscribeSlidesViewport` on retire (`:330-339`; `lightbox-data-attributes.ts:134`).
- `measureThumbs()` → if `startLinkAnimation(force || travelsChanged)` returns true → unbind JS scroll listener → done.
- else JS mirror → return true.
- `attach()` creates a `ResizeObserver` observing **both** `track` and `root` (once), callback → `refreshAndMark(false)`; then `refreshAndMark(true)` (force ST rebuild). `subscribeSlidesViewport(() => refreshAndMark(false))`.
- `data-positioned` is set from **any** successful refresh entry point, in a layout effect, so client-side opens paint with it (`:365-398`).
- Track registration (`registerTrack`) bumps `trackVersion`, re-running the whole effect. Thumb registration coalesces mount/unmount storms into one `requestAnimationFrame` bump of `thumbVersion` (`:130-154`).
- Unmount cleanup: unsubscribe, unbind scroll, disconnect RO, cancel scrubs/links/rAFs, and remove inline `transform`, `animation`, `padding-inline-start/end`, travel var from the track (`:402-431`).

## 6. Discrete selection + scrub state machine

`selectIndex(index, {source='thumbnail'})` (`:522-674`). Guard: **return immediately** if `index === activeIndexRef.current` (synchronous mirror, updated on commit) **or** `navigationLockedRef.current` (user scroll/fling in flight). No side effect at all in that case (`:525`).

```
reduceMotion = matchMedia('(prefers-reduced-motion: reduce)').matches     // if matchMedia exists
fromX = readComputedTranslateX(track)                                     // 0 if no track
toX   = inlineTrackTranslateX(travels[index] ?? 0, dir)
canScrub = scrubOnSelect && !reduceMotion && track && typeof track.animate === 'function'
           && |fromX - toX| >= 0.5
```

**No-scrub path** (`canScrub === false`): only commit. Because the Slides jump is instant (below), the live ScrollTimeline re-maps immediately; in JS-mirror mode the jump fires a `scroll` event handled on next rAF. So a click with no scrub is an instant jump, no easing.

**Scrub path** (exact order, `:547-662`):
1. `scrubAnimRef.current?.cancel()` (previous scrub dropped).
2. `scrubHoldRef.current = true`.
3. `track.style.transform = translate3d(fromX,0,0)`; force reflow `void track.offsetWidth`.
4. Cancel the ScrollTimeline link (`link.cancel()`, *not* pause — a paused ST retargets on the Slides jump and can paint the destination for a frame on Safari), `linkAnimRef=null`, `usesScrollTimelineRef=false`.
5. `track.animate([{transform: translate3d(fromX,0,0)},{transform: translate3d(toX,0,0)}], { duration: 450, easing: 'cubic-bezier(0.22, 1, 0.36, 1)', fill: 'forwards' })`, then `pause()`, `currentTime = 0`, store in `scrubAnimRef` (constants `SCRUB_DURATION_MS = 450`, `SCRUB_EASING = 'cubic-bezier(0.22, 1, 0.36, 1)'`, `:60-61`).
6. Register `scrubAnim.finished.then(onFulfil, onReject)` (below).
7. Commit active index: `applyIndex` sets `activeIndexRef.current = index` then `setActiveIndex(index, source)`; wrapped by `wrapSelectCommit(commit, slides, index)` if provided, else `commit()`. `commit` uses `flushSync` so the Slides jump happens synchronously inside the click (`:644-657`).
8. Only then `scrub.play()`, then `setScrubbing(true)` (order avoids a `wrapSelectCommit` flush landing between pause and play) (`:659-662`).

The scrub runs **on top of** a Slides jump that is already instant; the user sees the slide cut while the strip glides 450ms. No `startViewTransition` is invoked for a thumbnail select (`lightbox-thumbnail-strip.test.tsx:755-802`).

**On `finished` (fulfilled)** → `releaseToScrollLink` (`:576-619`):
- bail if `scrubAnimRef.current !== scrubAnim` (a newer scrub took over);
- `scrubAnim.commitStyles()` (try/catch);
- `scrubAnimRef = null`; `measureThumbs()` (thumbs may have resized during the scrub); `armed = startLinkAnimation()`;
- if `armed && link` (ST available): wait `link.ready` → **two** `requestAnimationFrame`s → `dropScrub`: if a newer scrub exists, do nothing; else `scrubAnim.cancel()`, `track.style.removeProperty('transform')`, `hold=false`, `setScrubbing(false)`. (The DocumentTimeline scrub stays on top with `fill:forwards` while the ST is armed underneath, hiding Safari's keyframe-0 frame.)
- if not armed: `scrubAnim.cancel()`, `track.style.transform = translate3d(toX,0,0)`, `syncFromScroll()`, `hold=false`, `setScrubbing(false)`, `reattach()` (force refresh → JS mirror re-binds).

**On `finished` (rejected/interrupted)** (`:626-641`): bail if stale; `transform = toX`; `scrubAnim.cancel()`; ref null; `measureThumbs()`; if `startLinkAnimation()` returned true → remove inline `transform`, else `syncFromScroll()` + `reattach()`; `hold=false`; `setScrubbing(false)`.

While `scrubHoldRef`/`scrubAnimRef` are set, the ResizeObserver, the viewport subscription, the JS scroll listener and the zoom observer's reattach are all inert (`:323`, `:356`, `:387`).

`selectIndex` is published to Root via `thumbnailStripSelectRef` in a layout effect; Root's `navigate(index, source)` routes through it when a strip is mounted, else `setActiveIndex` (`lightbox-thumbnail-strip.tsx:676-690`, `lightbox-root.tsx:927-935`). Sources that reach it: `'thumbnail'` (thumbnail click), `'keyboard'` (Content handler → `navigate`), `'button'` (Prev/Next), plus `'trigger' | 'scroll' | 'imperative'` pass-through (`lightbox-context.tsx:19`).

## 7. Click / pointer

- Thumb click → `thumbnailStrip.selectIndex(index)` when inside a strip, else `setActiveIndex(index, 'thumbnail')` (`lightbox-thumbnail.tsx:63-69`). No pointerdown/move/up handlers anywhere in the strip/group/thumbnail: **click only**, standard `<button>` activation (pointer up, Enter, Space).
- **Dragging / scrubbing the strip to change slides is not implemented.** The strip root is `overflow: clip` and the track is a plain flex box, so there is nothing to drag or scroll; no wheel/touch handlers exist. Native consequence: touch/wheel over the strip does nothing to the strip itself; if the consumer docks the strip inside the Slides scroller (sticky child), wheel/trackpad scroll chains to the Slides scroller and the strip follows purely through the scroll link (`apps/docs/app/lightbox-demo/thumbnail-strip-scroll-link.css:9-29`). For Rune: do **not** add drag-to-scrub; only clicks + linked motion.
- Clicking the already-active thumb is a no-op (guard §6), including no re-scrub.

## 8. Keyboard (tablist)

`LightboxThumbnailGroup.handleKeyDown` (`lightbox-thumbnail-group.tsx:63-118`), attached to the tablist:

```
delta = arrowKeyIndexDelta(key, dir)
  ArrowRight: rtl ? -1 : +1;  ArrowLeft: rtl ? +1 : -1;  ArrowDown: +1;  ArrowUp: -1;  else 0
   (lightbox-direction.ts:68-81)
delta !== 0 → next = loop ? (activeIndex+delta+itemCount) % itemCount
                           : clamp(activeIndex+delta, 0, itemCount-1)
Home → 0;  End → itemCount-1;  other keys → return (no preventDefault)
event.preventDefault()                       // ALWAYS, before any guard
if (navigationLockedRef.current || itemCount === 0) return   // no nav, no focus rove
if (next === activeIndex) return
strip ? strip.selectIndex(next, {source:'thumbnail'}) : setActiveIndex(next, 'thumbnail')
getThumb(next)?.focus({ preventScroll: !!strip })            // not awaited
```
Notes:
- Next index is computed from **activeIndex**, not `document.activeElement` (a swipe moves the index without moving focus) (`:91-95`).
- Tablist arrow keys report source **`'thumbnail'`**, not `'keyboard'` (`:98`). Content's own handler reports `'keyboard'` (`lightbox-root.tsx:928-935`, `use-content-keyboard.ts:183-188`).
- `preventDefault` signals Content to defer (`use-content-keyboard.ts:58-61`) — single navigation authority.
- Focus is roved after selection with `preventScroll: true` when inside a strip (`overflow: clip` would otherwise pan an ancestor scroller). Test: `focus` called with `{preventScroll:true}` (`lightbox-thumbnail-strip.test.tsx:623-633`).
- No Home/End/loop logic difference between strip and stage (shared `arrowKeyIndexDelta`, same clamp/loop formula in `use-content-keyboard.ts:169-181`).
- Content keyboard additionally: ignores modified keys (`metaKey|ctrlKey|altKey`), ignores when focus is outside the Stage, ignores while zoomed (arrows pan instead), ignores editable targets, `Escape` closes, `+/-/0` zoom (`use-content-keyboard.ts:61-188`).

## 9. RTL

- `dir` comes from context; all navigation/travel math is in *inline* space; only two places flip sign: `inlineAxisSign` and `inlineTrackTranslateX` (`lightbox-direction.ts:89-99`).
- Travels are identical to LTR; only `translateX` flips (`geometry.ts:95-97`). Test asserts `readTranslateX` = `-step*i` LTR, `+step*i` RTL (`lightbox-thumbnail-strip.test.tsx:837-865`).
- Padding is logical (`padding-inline-start/end`), so thumb 0's edge is padded first in both directions.
- ScrollTimeline uses `axis: 'inline'`; keyframes still start at `translate3d(0px)`/end at mirrored value (`:879-892`).
- `readInlineScroll` = `-scrollLeft || 0` (CSSOM RTL reports 0 at inline-start, negative inward) (`lightbox-direction.ts:10-29`).

## 10. Zoom coupling

A `MutationObserver` on the dialog element watches `data-zoomed` (`useEffect`, not layout, because Content assigns `dialogElementRef` in its own layout pass) (`lightbox-thumbnail-strip.tsx:444-520`):
- **Zoom in**: capture `baseline = {scrollWidth, clientWidth}` of the Slides viewport; `zoomedRef = true`; `reattach()` → `startLinkAnimation` refuses ST while zoomed → JS mirror takes over (ST progress over the grown `scrollWidth` would drift the track).
- **Zoom out**: poll each rAF until `!slides || !baseline || slides.clientWidth !== baseline.clientWidth || slides.scrollWidth <= baseline.scrollWidth || now-start > 1000ms`; then `zoomedRef=false`, `baseline=null`, `reattach()` (re-arm ST). The 1000 ms cap prevents a permanent wait. Unzoom is *never* armed before the zoom overflow leaves `scrollWidth` (WebKit keeps it a few frames), otherwise the last slide maps short of progress 1 and the strip visibly drifts then snaps.
- A `data-zoomed` flip during a scrub is a no-op at that instant; the scrub release re-runs `startLinkAnimation` which consults the same ref.
- Strip mounted mid-zoom: an initial `sync()` handles it.

## 11. Reduced motion

`prefers-reduced-motion: reduce` disables **only** the discrete scrub (`canScrub` false). Scrolling still drives the track continuously (both ST and JS mirror are passive and unthrottled by this), and the Slides jump is already instant. There is no alternate crossfade.

## 12. Edge cases checklist

| Case | Behavior |
|---|---|
| 0 thumbs | `travels=[]`; `thumbTravelAtProgress` → `travels[0] ?? 0`; ST refuses (`travels.length === 0`); padding skipped (`widths[0]` undefined → 0). |
| 1 thumb / 1 item | ST keyframes single stop `translate3d(0px)`; progress always 0; padding = `(rootW - w0)/2` both ends. |
| First/last slide | Progress clamps to 0/1; padding makes both ends reach the midline; travel var = end travel. |
| Non-uniform thumbs | ST still armed if *slide* geometry is uniform; keyframes get one stop per index; JS mirror uses piecewise travel regardless. |
| Slide geometry non-uniform | ST refused; JS mirror always. |
| Thumb sizes change (active expansion) | RO on track + root → `measureThumbs` → if any travel moved > 0.5px (`thumbTravelsEqual`, `geometry.ts:86-92`) the ST is force-rebuilt (pin → cancel → new link). Pure root resize rewrites padding only, keeping the live ST. During a scrub these callbacks are inert; remeasure happens at scrub release. |
| Click during fling | Dropped (lock), no state change (`lightbox-thumbnail-strip.test.tsx:804-824`). |
| Rapid successive clicks | Second call sees the new `activeIndexRef` immediately (flushSync commit), and a new scrub cancels the old one; old `finished` handlers bail on ref mismatch. |
| SSD/hydration | Strip bails on `data-ssr-shift`, reports `positioned=false`; lands `data-positioned` pre-paint on client opens. Consumers hide with opacity until then (`presets/default/css/lightbox.css` equivalent; doc demo `thumbnail-strip-scroll-link.css:86-93`). |
| No `track.animate` | No scrub; commit only. |
| Scrub distance < 0.5px | No scrub; commit only. |
| `scrubOnSelect={false}` | No scrub; strip follows the slide jump through the link. |
| `wrapSelectCommit` provided | Called with `(commit, slidesEl, index)`; the scrub is paused at t=0 until `play()` after it returns, so a consumer can arm chrome before the jump. |
| Unmount mid-scrub | Both animations cancelled, inline styles removed from track. |

## 13. Browser/native equivalents to port

| Web primitive | Observable behavior to reproduce natively |
|---|---|
| `ScrollTimeline({source, axis:'inline'})` | Track X = piecewise-linear function of the Slides scroll offset, evaluated every frame with zero latency (no rAF latch), including mid-swipe/fling and rubber-band. Progress must be computed from the *inline* offset so RTL mirrors. |
| `element.animate(...)` scrub | 450 ms, `cubic-bezier(0.22, 1, 0.36, 1)`, from live X to `-travels[i]*sign`; must be cancellable, must keep its fill until the new scroll link has been armed and 2 frames have rendered. |
| `commitStyles` + `fill:'forwards'` layering | Two simultaneous X contributors: a settling discrete animation on top of a live scroll link, with the top layer dropped only after 2 frames. |
| `flushSync` commit | Active index + Slides jump applied synchronously inside the click handler, before the scrub's first frame. |
| `ResizeObserver(track, root)` | Recompute padding + travels on any thumb/track/root size change; rebuild link only when travels changed. |
| `MutationObserver([data-zoomed])` + rAF settle poll | ST↔JS-mirror handoff with the 1000 ms cap described in §10. |
| `offsetLeft/offsetWidth` | Layout-box measurement ignoring CSS transforms; must include flex gap. |
| `matchMedia('(prefers-reduced-motion: reduce)')` | Disable only the 450 ms scrub. |
| `scrollend` (Slides side) | Not used by the strip, but the strip depends on `navigationLockedRef` which Slides maintains via `scrollend`/`SCROLL_IDLE_MS` fallback, and on `scrollToIndex` performing an **instant** write (`scrollBehavior:'auto'`, snap temporarily `none`, re-assert + restore next frame) (`lightbox-slides.tsx:352-413,823-838`). Thumb selection must produce an instant slide cut, never a smooth scroll and never a View Transition. |