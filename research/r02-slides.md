# Ramka `Lightbox.Slides` — exact behavioural spec

## 1. DOM / CSS contract

**Scrollport** (`lightbox-slides.tsx:823-886`, inline style, overrides merge under consumer `style` except `position`/`containerType` which come after):
`display:flex; overflow-x:auto; overflow-y:hidden; overscroll-behavior-x:contain; scroll-snap-type:x mandatory; scroll-behavior:auto; scrollbar-width:none; overflow-anchor:none; position:relative; container-type:size`. `role="group"`, `data-ramka-slides`, `data-orientation="horizontal"`, `data-active-index`, `data-direction` (`forward|backward`) (`:176-179`, `:799`, `:819`). **No tabIndex** on the scroller (`:810-818`).

**Slide** (`lightbox-slide.tsx:52-60`): `scroll-snap-align:center; scroll-snap-stop:always; overflow:visible; position:relative`, `data-ramka-slide`. Slide **width is consumer CSS**; documented default is `flex:0 0 100%; min-width:100%` (docs `slide-track.excerpt.css:16-17`, presets `default/css/lightbox.css:158`). Gap is consumer CSS (demo `gap:1.25rem` mobile, `0` ≥768px, `default/css/lightbox.css:142-153`). No `scroll-padding`/`scroll-margin` anywhere.

**Slot semantics:** slide boxes are always mounted; only `Lightbox.Item` *content* is gated by `preload` (default `1`, `lightbox-slides.tsx:185`, `:88-93`): item renders iff `distance(index, activeIndex) <= preload`, where `distance = loop ? min(|Δ|, itemCount-|Δ|) : |Δ|` (`lightbox-item.tsx:156-162`).

**SSR stand-in (only when `ssrSlideShift` + server paint, `:300-301`, `:877-885`):** `overflow-x/y: clip`, `scroll-snap-type:none`, CSS vars `--lightbox-ssr-index = activeIndex`, `--lightbox-ssr-shift-sign = rtl?1:-1`; rule (`ssr-initial-slide.ts:71-77`) translates each slide by `translateX(index * sign * (100% + var(--lightbox-ssr-slide-gap,0px)))`. Slideshow-wide slides only. Real jump deferred to the retire commit (`:516-524`).

## 2. Geometry (`lightbox-slides-geometry.ts`)

Measured on mount / `itemCount` change (`:486-495`) and on resize. Per slide, physical left edge (`:26-39`):
- `slide.offsetParent === viewport` → `slide.offsetLeft`
- same shared offsetParent → `slide.offsetLeft - viewport.offsetLeft`
- else rect fallback → `slideRect.left - viewportRect.left + viewport.scrollLeft`

Then (`:74-82`), with `referenceWidth = rtl ? clientWidth : 0`, `width = slide.offsetWidth || clientWidth`, `leftInline = toInlineOffset(left, width, refWidth, dir)` where `toInlineOffset = rtl ? refWidth - (left + width) : left` (`lightbox-direction.ts:54-61`):

```
offsets[i] = leftInline_i + width_i/2 − clientWidth/2      // inline px that centers slide i
base       = offsets[0] ?? 0
step       = count>1 ? offsets[1]−offsets[0] : clientWidth ; if step<=0 → clientWidth
count      = measured slide boxes (0 → offsets:[], base:0, step:clientWidth)
```

`slidesGeometryEqual`: exact equality of `base`, `step`, `count`, `offsets` (`:90-98`).
`slidesGeometryIsUniform`: true if `count<2` or every `|offsets[i] − (base + i*step)| < 1` (`:101-105`).

**Index from scroll position** (`:116-136`), input = inline scroll position `readInlineScroll(vp, dir) = rtl ? -scrollLeft || 0 : scrollLeft` (`lightbox-direction.ts:27-29`):
```
count <= 1                       → 0
uniform (or offsets empty) && step>0
                                 → clamp( round((inline − base)/step), 0, count−1 )   // round-half-up
otherwise                        → argmin_i |inline − offsets[i]|, strict '<' ⇒ ties go to the LOWEST index
```
Consequences: no hysteresis, no velocity term, no threshold — the marker flips as soon as the resting/current position crosses the halfway point (test `lightbox-slides.test.tsx:526-544`: 1.6W→2, 1.4W→1). Out-of-range positions clamp (`:647-658`).

**Progress** (used by thumbnail strip): piecewise-linear over offsets, 0 at `offsets[0]`, 1 at `offsets[count-1]`, `(i + t)/(count-1)` between stops (`:143-167`).

**Virtual variant** (`lightbox-virtual-slides.tsx`): geometry from mounted window, `base = offsets[0] − start*step`, offsets empty (forces uniform fast path); window `[max(0,idx−r), min(count, idx+r+1))`, `r = max(1, preload+overscan)`, `overscan` default `2` (`:48`, `:69`, `:83-85`, `:97`, `:113`). Spacers width `slides*(100% + gap) − gap` (`:154-166`); `gap` read as `columnGap`, `normal`→`0px` (`:62-65`). Warns if non-uniform or track > 8,000,000px (`:60`, `:99-111`).

## 3. Programmatic navigation = instant exact jump

`scrollToIndex(index)` (`lightbox-slides.tsx:362-413`), called from the `activeIndex` layout effect only when `indexFromScroll(viewport) !== activeIndex` (`:513-525`):

```
max    = scrollWidth − clientWidth
target = clamp( slideInlinePositionForIndex(index), 0, max>0?max:0 )   // index clamped to [0,count−1] first
if |readInlineScroll() − target| < 1 px → return (no window, no write)
programmaticRef = true ; jumpTarget = target ; gen = ++jumpGen
if snapSuppressDepth == 0: viewport.style.scrollSnapType = 'none'
snapSuppressDepth += 1
writeInlineScroll(target)                      // scrollLeft = rtl ? −target : target, instant
rAF:
  snapSuppressDepth = max(0, depth−1)
  if depth == 0: scrollSnapType = 'x mandatory'
  if gen stale → return
  if |scroll − target| >= 1 → keep programmatic window open, re-write target
  rAF:
    if gen stale → return
    programmaticRef = false
    debounce(REPAINT_IDLE_MS = 120ms) → repaintSlide(index)   // style.visibility hidden → read offsetWidth → restore
```
Notes: snap is turned off precisely so `scroll-snap-stop:always` cannot intercept the exact set (`:352-361`); overlap safety is depth-counted, never save/restore of live style (`:359-361`); the Safari tile repaint only fires after jumps go idle (`:405-408`). Caller ordering: `setActiveIndex` commits synchronously (thumbnail path uses `flushSync`, `lightbox-thumbnail-strip.tsx:644-657`), the layout effect writes scroll in the same commit — **no smooth scroll exists for slide travel; `scroll-behavior:auto` intentional (`:829-832`)**. There is no duration, easing, or animation on the carousel jump.

The only animation in the navigation path belongs to the *thumbnail strip's own track* when `scrubOnSelect` and not reduced-motion: `450ms`, `cubic-bezier(0.22, 1, 0.36, 1)`, only if |Δtranslate| ≥ 0.5px; the slide jump is still instant (`lightbox-thumbnail-strip.tsx:60-61`, `:538-574`).

## 4. Scroll → marker, and the navigation lock (state machine)

Listeners (`:745-753`): `scroll` (passive), `scrollend`, `wheel` (passive, capture), `gesturestart`/`gesturechange` (capture), `touchstart/touchmove/touchend/touchcancel` (passive, capture).

**`onScroll`** (`:639-651`): `refitIfResized()`; if `!programmatic && !resizing && !isParkedOnJumpTarget()` → `lockUserScroll()`, `sawScrollSinceLock = true`; coalesce one `process()` per frame.

`isParkedOnJumpTarget` = `|inlineScroll − jumpTarget| < 1` (`:601`).

**`lockUserScroll`** (`:589-599`): skip if `programmaticRef`; reset `sawScrollSinceLock` when not already locked; `navigationLocked = true`; arm idle fallback.

**`process`** (`:603-638`): `refitIfResized()`; if `programmatic || resizing` → clear lock/flags/timer, return; if parked on jump target → same clear; if `!locked` → return; else `derived = indexFromScroll(); if derived !== activeIndex → setActiveIndex(derived,'scroll')`.

**`settle`** (`:543-562`): cancel pending rAF; clear idle timer, `sawScrollSinceLock`, pinch/touch-lift flags, `navigationLocked`, `programmatic`; `refitIfResized()`; **if `resizingRef` → return without adopting index**; else `derived` → `setActiveIndex(derived,'scroll')` if different.

**Idle fallback** (`:572-588`): `scrollendReliable = 'onscrollback' in window && !isFirefox()` (`onscrollend` in code, `:572`). `armIdleFallback` returns early (no timer) iff reliable **and** no pinch interruption **and** no touch-lift-while-locked; otherwise `setTimeout(settle, 140ms)`, restarted on every scroll.

**Touch speculative lock** (`:660-729`), only to pre-empt iOS starting a compositor scroll before the first `scroll` event, and only at rest zoom (`getZoom() <= 1+1e-6`, `:666`):
- `touchstart`, 1 finger: record start, `singleFingerSlid=false`, `touchLiftedWhileLocked=false`.
- `touchstart`, >1 finger: `hadMultiTouch=true`; if a single finger had already slid horizontally and still at 1× → lock.
- `touchmove`, 1 finger, no multi-touch, not yet slid: `TOUCH_LOCK_PX = 10`; if `hypot(dx,dy) < 10` return; then `singleFingerSlid = true`; lock iff at 1× **and** `|dx| >= |dy|` (vertical = pull-to-dismiss, no lock).
- `touchend`/`touchcancel` at 0 touches: reset; if locked and **no** scroll was seen → `settle()` immediately (speculative lock with nothing to end); if locked and a scroll happened → `touchLiftedWhileLocked = true; armIdleFallback()`.
- `hadMultiTouch` suppresses the leftover-finger `touchmove` path entirely after any pinch (`:694`).

**Trackpad pinch interruption** (`:735-743`): while locked, `wheel` with `ctrlKey||metaKey`, or `gesturestart`/`gesturechange` → `pinchInterrupted = true; armIdleFallback()` (forces the 140 ms path even on `scrollend` engines, because pinch may abort the fling with no `scrollend`).

**Upstream gate** (`lightbox-root.tsx:469-486`): `setActiveIndex` **drops (does not queue)** navigation whose source is `'keyboard' | 'thumbnail' | 'button'` while `navigationLocked`. Sources `'scroll'` and `'trigger'`/`'imperative'` always pass. Observable: any discrete nav issued during a swipe/fling is discarded; after settle it works normally (test `:546-570`). Thumbnail strip additionally early-returns on `index===active || locked` (`lightbox-thumbnail-strip.tsx:525`).

**Direction** is derived, not stored (`lightbox-root.tsx:455-459`): on active-index change, `direction = next > prev ? 'forward' : 'backward'`, committed in the same render.

## 5. Keyboard (Content-owned; `use-content-keyboard.ts`)

While mounted, focus inside the content, not `defaultPrevented`, not `meta/ctrl/alt`, not a text field (`:52-93`). `+`/`=`/`-`/`_`/`0` are only handled when not scrolling (`:109-123`). If `getZoom() > 1` arrows become pan commands (`keyboardPanDistance` content px) and navigation never runs (`:137-162`). Otherwise, when Stage is mounted and focus is outside Stage, gallery keys are ignored (`:129-131`).

`arrowKeyIndexDelta` (`lightbox-direction.ts:68-81`): `ArrowRight = rtl?-1:+1`, `ArrowLeft = rtl?+1:-1`, `ArrowDown = +1`, `ArrowUp = −1`. Then `loop ? (active+delta+itemCount)%itemCount : clamp(active+delta,0,count−1)`; `Home → 0`, `End → count−1` (`:164-181`). `preventDefault` then `navigate(next,'keyboard')` only if index actually changes. Loop is **index-level only** — the scroller never wraps: last→first writes the offset for slide 0 (instant backwards jump across the whole track). Tests confirm (`lightbox-slides.test.tsx:1859-1909`).

Prev/Next buttons: `disabled = !loop && activeIndex >= itemCount-1` (Next) / `activeIndex<=0` (Previous, mirrored), `navigate(..., 'button')` (`lightbox-next.tsx:32-38`).

## 6. Mouse drag / wheel

- **No mouse drag on the carousel.** There are no pointer/mouse handlers in `lightbox-slides.tsx`; scrollbars are hidden (`scrollbar-width:none`), so a mouse can only scroll it via wheel. Nothing implements grab-to-pan.
- **Horizontal wheel/trackpad** is untouched by the library: passive listeners only (`:747`); pull-to-dismiss classifies `|deltaX| > |deltaY|` (ties → vertical, `pull-math.ts:107-110`) as horizontal and returns, so native (snapping) scroll runs (`use-pull-to-dismiss.ts:745-754`).
- **Vertical wheel (pixel-mode only, `deltaMode===0`)** is pull-to-dismiss: ignored while `zoom>1`, `data-zooming`, pointer-pull active, `ctrlKey`, outside Stage, or wheel-stream tail; requires ≥3 events and 100px of accumulated `−deltaY` to dismiss (`use-pull-to-dismiss.ts:25`, `:597-609`, `:692-712`, `:808`). During any horizontal wheel stream the pull latches `horizontal` while `navigationLocked`, and keeps latched until a ≥50ms stream gap after settle (so a mid-gesture turn vertical cannot start a pull) (`:723-743`). Starting a pull sets `overflow-x:hidden` on the slides scrollport (user scroll disabled, `scrollLeft` preserved) and restores the previous inline value on release (`:230-245`).
- **Zoom wheel** intercepts before slides (capture on Stage/Content, `use-zoom-gestures.ts:977-997`); non-passive only when needed for Safari momentum.

## 7. Browser snap behaviour that must be reimplemented

`scroll-snap-type: x mandatory` + per-slide `scroll-snap-align:center` + `scroll-snap-stop:always` yields:
1. Exactly one snap offset per slide, at the inline position that centers it (section 2 formula). The scrollable range is `[0, scrollWidth−clientWidth]` inline; snap offsets outside that range are unreachable/clamped.
2. **A single flick/fling/gesture advances at most one slide** — `always` forbids passing more than one snap position per scrolling operation (documented intent `lightbox-slides.tsx:36-38`; relied on by VirtualSlides `lightbox-virtual-slides.tsx:28-30`).
3. **Always at rest on a snap offset.** Any user scroll (touch pan, trackpad, momentum coast, overscroll bounce) ends by animating to the *nearest* snap offset, i.e. the index the marker derives after settle. There is no free-scroll resting state, no "half-swiped" state, and no way for the index to rest between slides.
4. **Edge overscroll:** at index 0 (and last), the gesture rubber-bands (iOS/WebKit) or stops (Chrome/Gecko) but never chains — `overscroll-behavior-x: contain` on the scrollport (`:827`) plus `overscroll-behavior:contain` on Content (`lightbox-content.tsx:374-376`) and root `overscroll-behavior-x:none` while open (`vt-input-guard.ts:155-172`). So swipe-back on slide 0 cannot trigger browser back/forward or page scroll; the marker stays 0. The bounce itself is engine-native and unobserved by JS except as `scroll` events with positions outside `[0,max]` (clamped by the index math).
5. Interrupting an in-flight snap with new input retargets natively; the library only observes. Programmatic jumps never fight momentum because they are refused while locked.

Rune equivalents: no CSS snap → implement "snap offset set = per-slide centering offsets", "one snap per gesture", "animate deceleration to nearest offset after release", "hard clamp at ends with optional visual rubber-band that returns to 0". Because index is a pure function of position, Rune may drive index directly from the (possibly animating) position each frame, matching the marker-flips-at-halfway behaviour.

## 8. Resize / refit

Scroll entry points call `refitIfResized()` first: if `clientWidth`/`clientHeight` differ from the size captured at last measure, run `refit()` early (`:476-483`, `:415-421`). `refit()` (`:436-466`): re-measure; **if geometry deep-equals previous → return** (skips the RO initial callback, `:428-435`); else `gen = ++resizeGen`, `resizing=true`, clear pinch/touch-lift/lock/idle, `notifySlidesViewport()`, `scrollToIndex(activeIndex)`; then two rAFs: if gen current → `scrollToIndex(activeIndex)` again and `resizing=false`. While `resizing`, `process`/`settle` never adopt a derived index (`:609`, `:556-559`) — mid-resize stale `scrollLeft` must not look like a swipe.

## 9. Interaction with zoom

- Zoom host sets `touch-action: zoom>minZoom ? 'none' : 'pan-x pan-y'` (`lightbox-zoom.tsx:395`), so at >1× native carousel panning from the media is dead; only slide padding (auto touch-action) can still pan natively.
- Zoom gestures are disabled for the engine while `navigationLocked` (passed as `disabled = !isActive`, plus `isScrollingRef` guards inside: gesture start must not arm mid-swipe, `use-zoom-gestures.ts:1029-1046`), and zoom buttons / `+/-/0` are dropped while locked (`lightbox-zoom-in.tsx:42`, `use-content-keyboard.ts:116`).
- Pull-to-dismiss is refused while `zoom > 1` or `data-zooming` (`use-pull-to-dismiss.ts:471-473`, `:704`).
- The Slides touch-lock (10px heuristic) is skipped when zoomed, precisely so one-finger pan/pinch is not aborted (`:658-666`, `:704`).
- Navigating away does not explicitly reset zoom; zoom state survives while the slide's content stays mounted (within `preload`), and is lost when the item unmounts (outside `preload`) — only the active slide publishes global zoom controls (`lightbox-zoom-runtime.tsx:417-423`).

## 10. Timing constants

| Constant | Value | Use |
|---|---|---|
| `SCROLL_IDLE_MS` | 140 ms | quiet-gap settle where `scrollend` unreliable (`:156`) |
| `REPAINT_IDLE_MS` | 120 ms | debounce WebKit tile repaint after jump (`:163`) |
| jump epsilon | 1 px | skip write / parked-on-target (`:371`, `:394`, `:601`) |
| `TOUCH_LOCK_PX` | 10 px | touch → swipe lock heuristic (`:660`) |
| at-rest zoom epsilon | `1 + 1e-6` (`:666`) | lock only at 1× |
| snap type string | `'x mandatory'` (`:166`) | restored on unmount if mid-jump (`:314-318`) |

No spring/decay/easing participates in carousel motion; the native scroller's own fling/snap physics (engine-defined) is the entire animation.