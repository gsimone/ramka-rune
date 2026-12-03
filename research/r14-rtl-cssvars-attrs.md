# RTL + Styling Contract — ramka lightbox

All paths below are under `packages/ramka/src/lightbox/`.

## 1. Direction primitives (the only place direction is interpreted)

`lightbox-direction.ts` defines `TextDirection = 'ltr' | 'rtl'` (:18) and the whole logical/physical bridge. Geometry and navigation math are **inline-space** (distance from inline-start, never negative); only these functions know physical coordinates (:1-15).

| fn | formula | cite |
|---|---|---|
| `readInlineScroll(viewport, dir)` | `dir === 'rtl' ? -viewport.scrollLeft \|\| 0 : viewport.scrollLeft` | :27-29 |
| `writeInlineScroll(viewport, dir, inline)` | `viewport.scrollLeft = dir==='rtl' ? -inline \|\| 0 : inline` | :32-38 |
| `toInlineOffset(left, width, referenceWidth, dir)` | `rtl ? referenceWidth - (left + width) : left` | :54-61 |
| `arrowKeyIndexDelta(key, dir)` | Right: `rtl ? -1 : 1`; Left: `rtl ? 1 : -1`; Down: `+1`; Up: `-1`; else `0` | :68-81 |
| `inlineAxisSign(dir)` | `rtl ? -1 : 1` | :89-91 |
| `inlineTrackTranslateX(travel, dir)` | `-travel * inlineAxisSign(dir)` → LTR `-travel`, RTL `+travel` | :97-99 |

`-x || 0` normalizes `-0` out of inline space (:20-26). RTL scrollers report `scrollLeft = 0` at the inline-start (right) edge and run **negative** to `-(scrollWidth-clientWidth)` in every supported engine (:11-14) — native code must reproduce this sign convention or map both.

## 2. Every behavioural effect of RTL

**2.1 Snap geometry (`lightbox-slides-geometry.ts`)**
- Measurement (`measureSlidesGeometry`, :63-87): `clientWidth = viewport.clientWidth || 1`; `referenceWidth = dir==='rtl' ? clientWidth : 0` (:74) — mirroring is around the **client** box, not `scrollWidth` (RTL flex packs slide 0 at the right edge, later slides get negative `offsetLeft`; :69-73).
- Per slide: `width = slide.offsetWidth || clientWidth`; `left = toInlineOffset(slideOffsetLeftInViewport(...), width, referenceWidth, dir)`; snap offset `offsets[i] = left + width/2 - clientWidth/2` (:76-82).
- `base = offsets[0] ?? 0`; `step = (offsets[1]-offsets[0]) > 0 ? that : clientWidth` (:83-86). Values are therefore identical in LTR/RTL for mirrored layout.
- `slideInlinePositionForIndex`: clamp index to `[0,count-1]`, return `offsets[i] ?? base + i*step` (:108-113).
- `slideIndexFromInlinePosition`: if no offsets or uniform (all |offset−(base+i·step)| < 1) → `clamp(round((inline-base)/step), 0, count-1)`; else nearest by |inline−offset| (:116-136).
- `slidesScrollProgressAt`: piecewise linear over offsets, 0 at `offsets[0]`, 1 at `offsets[count-1]` (:143-167).
- Physical fallback measurement adds `viewport.scrollLeft` (negative under RTL) to the rect delta (:35-38).

**2.2 Programmatic jumps (`lightbox-slides.tsx`)**
- `max = scrollWidth - clientWidth` is the largest **inline** position; physical target range is `[0,max]` LTR, `[-max,0]` RTL, handled by `writeInlineScroll` (:366-370).
- Jump writes `writeInlineScroll(viewport, dir, target)` with snap temporarily `none`, restore in rAF, re-assert if `|readInlineScroll - target| >= 1`, programmatic window held one more frame (:362-413). Skipped if already within 1px (:371).
- Index derivation always `slideIndexFromInlinePosition(readInlineScroll(viewport, dir), geometry)` (:328-333).
- Scroll behaviour baked into viewport style: `display:flex; overflowX:auto; overflowY:hidden; overscroll-behavior-x:contain; scroll-snap-type:x mandatory; scroll-behavior:auto; scrollbar-width:none; overflow-anchor:none; position:relative; container-type:size` (:819-846). `SLIDES_SCROLL_SNAP_TYPE='x mandatory'` (:166); scroll idle fallback 140 ms (:156); repaint debounce 120 ms (:163).

**2.3 Arrow keys**
- Content keyboard (`use-content-keyboard.ts`): horizontal arrows mirrored via `arrowKeyIndexDelta(key, dir)`; vertical arrows always document order (:167-169). Home→0, End→count−1 regardless of dir (:175-178). Loop wrap `(active+delta+count) % count`, else clamp (:171-174). Only `preventDefault` when index actually changes (:183-185).
- Thumbnail tablist (`lightbox-thumbnail-group.tsx:63-107`) uses the **same** helper (:68), loop/clamp (:71-73), Home/End (:74-77). Ordering: `preventDefault()` fires **before** the `navigationLockedRef` / `itemCount===0` bail (:84-89) so native scroll is always blocked; locked swipes skip even the focus rove (:86-89). Navigation is relative to `activeIndex`, not focused tab (:91-96). Focus moves with `focus({preventScroll: !!thumbnailStrip})` (:106).
- While zoomed (`zoom > 1`) arrows **pan physically in both directions** (ArrowRight = viewport right), step `keyboardPanDistance` (default 50 content px) (:133-162); no RTL mirroring.

**2.4 Thumbnail strip**
- Travels measured in inline space: `travels[i] = (center[i] - center[0]) * inlineAxisSign(dir)` (:26-65, sign :35, :47/:62). Uses `offsetLeft + offsetWidth/2` first; rect fallback when layout collapses (:36-64).
- Track translate `translate3d(${inlineTrackTranslateX(travel, dir)}px,0,0)` (`lightbox-thumbnail-strip-geometry.ts:95-97`); keyframes use the same (:104-119).
- Midline padding is **logical**: `track.style.paddingInlineStart = max(0,(root.clientWidth-firstWidth)/2)px`; `paddingInlineEnd = max(0,(root.clientWidth-lastWidth)/2)px` (`lightbox-thumbnail-strip.tsx:180-194`). In RTL inline-start is the right edge, i.e. where thumb 0 sits.
- `--lightbox-thumbnail-strip-travel` = `inlineTrackTranslateX(endTravel, dir)` in px (physical; negative LTR, positive RTL) (:196-200).
- ScrollTimeline uses `axis: 'inline'`, **not** `'x'`, so progress starts at inline-start in both directions (:283-285). JS mirror `track.style.transform = trackTransform(travel, dir)` from `slidesScrollProgressAt(readInlineScroll(slides, dir), …)` (:204-214).
- Scrub: `fromX = readComputedTranslateX(track)` (physical), `toX = inlineTrackTranslateX(travels[index], dir)`; direction enters only through the travel value (:534-537). Duration 450 ms, easing `cubic-bezier(0.22, 1, 0.36, 1)`, `fill:'forwards'`, only if `|fromX−toX| >= 0.5` and no reduced motion (:59-61, :538-569).

**2.5 SSR shift stand-in (`ssr-initial-slide.ts`)**
CSS (delivered as hoistable `<style href="ramka-ssr-initial-slide">`, :62-77):
```
[data-ssr-active]{scroll-initial-target:nearest}
[data-ssr-shift] [data-ssr-active]{scroll-initial-target:none}
[data-ssr-shift] [data-ramka-slide]{
  transform: translateX(calc(var(--lightbox-ssr-index,0) * var(--lightbox-ssr-shift-sign,-1) * (100% + var(--lightbox-ssr-slide-gap,0px))));
}
```
Shift wins over `scroll-initial-target` (both would double-shift, :46-50). Inline vars written only while `ssrShiftActive` (`lightbox-slides.tsx:877-885`): `--lightbox-ssr-index = activeIndex`, `--lightbox-ssr-shift-sign = rtl ? 1 : -1`; also `overflowX/Y:'clip'`, `scrollSnapType:'none'`. Attribute `data-ssr-shift` present server-paint→hydration (:300-301, :803); retired in the same pre-paint commit as the real scroll write (:497-525).

**2.6 Morph geometry (View Transitions)**
- Snapshots are positioned by **physical top-left** with `transform-origin: 0 0`; RTL's over-constrained `inset:0` used to pin `old` to the group's right edge (`vt-composited-morph.ts:236-259`). Fix: `SNAPSHOT_ANCHOR = 'inset: 0 auto auto 0 !important'` (:261) so top/left win in both directions. The containing block's `direction` is what decides (Firefox reports `ltr` on the snapshot itself, :244-246).
- No other RTL branch in the morph; all counter transforms are physical.

**2.7 Direction plumbing**
- Root: `dir: TextDirection = dirProp ?? 'ltr'` — behaviour default is always LTR; the `dir` attribute is written **only when the prop was given** (`lightbox-root.tsx:365-369`). Omitting it in an RTL app keeps CSS RTL by inheritance but runs navigation LTR; dev warning fires.
- Portal writes `dir={dirAttribute}` **before** `{...rest}` so an explicit `dir` on Portal wins (`lightbox-portal.tsx:121-133`); host also gets `data-ramka-portal` (:133).
- `dirAttribute` = prop exactly as passed, `undefined` when omitted (`lightbox-context.tsx:96-102`, `lightbox-root.tsx:1785`).
- Dev warning (`use-direction-mismatch-warning.ts:24-40`): effect on `[elementRef, dir]`; no-op in production (:25), when no element or `getComputedStyle` absent (:27); `computed = getComputedStyle(el).direction === 'rtl' ? 'rtl':'ltr'` (:29); warn if mismatch (:30-39), exact text: `[ramka] Lightbox.Root resolves dir="<dir>" but Lightbox.Slides renders with direction: <computed>. Navigation will resolve the wrong slide.\nPass dir="<computed>" to Lightbox.Root — it mirrors navigation and is written to the Portal host, so CSS and behavior agree. If a \`dir\` is set on Portal or Content, make it match Root.` Called from Slides with the viewport ref (`lightbox-slides.tsx:326`).
- `scrollTriggerIntoView.inline` is logical, browser-mirrored (`scroll-trigger.ts:45-52`).
- `VirtualSlides` passes `dir` through to `measureSlidesGeometry` and writes `--ramka-virtual-slides-gap` on the scrollport (`lightbox-virtual-slides.tsx:57,91,161`).

## 3. CSS custom properties (library-written unless marked consumer)

| property | meaning / exact semantics | written when | site |
|---|---|---|---|
| `--lightbox-pull-progress` | `progress = min(\|dy\|/100, 1)` from damped pull; 0 at rest → 1 at dismiss threshold. Raw progress float as string. Set on **both** Content and Backdrop. | Every pointer/wheel move of a pull (`applyTransform`); reset to `'0'` at snap-back start; **removed** at spring end / dismiss reset. | `pull-math.ts:64`, `use-pull-to-dismiss.ts:269-271,338-343,379-388,403-421` |
| `--lightbox-pull-snap-duration` | Snap-back duration, `${duration}ms`; `270` ms, or `0` under `prefers-reduced-motion`. Content+Backdrop. | At snap-back start; removed at rest. | `:27,305-307,338,383-385` |
| `--lightbox-pull-snap-easing` | `linear(...)` spring easing `springEasingLinear(normalizedVelocity, damping=1, settle=7.5)` when CSS `linear()` supported, else `cubic-bezier(0.33, 1, 0.68, 1)`. Normalized velocity `clamp(velocity*(duration/1000)/releaseY, -2.5, 2.5)`. | Same moment; removed at rest. | `:31-39,315-329` |
| `--lightbox-zoom-progress` | `clamp((scale − minZoom) / max(0.01, min(maxZoom, minZoom+1) − minZoom), 0, 1)` — reaches 1 at +1× above min (2× when min=1). From the **visual** scale (live WAAPI transform during discrete zoom), not committed pose. | Each visual update on Content; held `'0'` during zoom-out until animation ends; **removed** when progress and committed progress are both 0 and no zoom animation. | `zoom-chrome.ts:24-27,53-98` |
| `--lightbox-vt-duration` | Morph/root-snapshot duration (`${preset.duration}ms`) | **Always** on the Portal host; during morph exposed via static pseudo rules (not inline on `<html>`). | `lightbox-portal.tsx:102-107`, `vt-structural-styles.ts:57-67` |
| `--lightbox-vt-easing` | Morph easing / open dissolve CSS easing | Portal host always; pseudo rules during morph | same |
| `--lightbox-vt-root-easing` | Root snapshot cross-fade easing (`cubic-bezier(0.16,1,0.3,1)`) | Portal host always; pseudo rules | same |
| `--lightbox-vt-crossfade-close-easing` | Close dissolve easing `cubic-bezier(0.22,0,0.35,1)` | Only in the structural sheet's preset-keyed `::view-transition` rules | `vt-timing.ts:120`, `vt-structural-styles.ts:63` |
| `--lightbox-morph-old-opacity` / `--lightbox-morph-new-opacity` | Hard-cut snapshot opacities: old `1` while any morph; new `1` opening, `0` closing | Static rules on `:root[data-ramka-view-transition]::view-transition` | `vt-structural-styles.ts:89-105` |
| `--lightbox-ssr-index` | Active index at server render (number) | Inline on Slides scrollport only while `data-ssr-shift` | `lightbox-slides.tsx:882` |
| `--lightbox-ssr-shift-sign` | `-1` LTR / `1` RTL | Same | `:883` |
| `--lightbox-ssr-slide-gap` | **Consumer-set** track `gap` as length; default `0px`; only read under `data-ssr-shift` | consumer | `lightbox-css-vars.ts:128-137` |
| `--lightbox-thumbnail-strip-travel` | Physical end `translateX` (`(count-1)*step` sign-flipped): negative px LTR, positive RTL | Set on ThumbnailStripTrack on every successful measure; removed on teardown | `lightbox-thumbnail-strip.tsx:196-200,423-430` |
| `--ramka-virtual-slides-gap` (undocumented) | Measured track gap string | VirtualSlides measure | `lightbox-virtual-slides.tsx:57,91` |

Content preserves `--lightbox-pull-progress`, `--lightbox-pull-snap-duration`, `--lightbox-pull-snap-easing`, `--lightbox-zoom-progress` across React re-renders by re-injecting their live inline values into `style` (`lightbox-content.tsx:17-35,381-384`). Native port: these must survive prop/style reconciliation too.

Presets (`vt-timing.ts:151-167`): `default` 360 ms `cubic-bezier(0.44,0.58,0,1)`; `snappy` 340 ms `(0.38,0.66,0,1)`; `relaxed` 400 ms `(0.48,0.5,0,1)`; `spring` 450 ms `protectedSpring(ζ=1, a=0.22, q=0.08)` with CSS approximation `cubic-bezier(0.22,1,0.36,1)`; all share root fade `cubic-bezier(0.16,1,0.3,1)` and close dissolve `cubic-bezier(0.22,0,0.35,1)`.

## 4. Data attributes (name → values → when)

Identity markers `data-ramka-*` are stable lookup hooks, one per DOM primitive (`lightbox-data-attributes.ts:8-12`, list :271-293; Root exempt). Plain `data-*` are transient UI state.

**Trigger** (`lightbox-trigger.tsx`): `data-ramka-trigger` always (:474); `data-popup-open` when open **and this trigger was the opener** (:148-159, :229-233); `data-active` when its index is active (:230); `data-morph-target` on the *resolved morph element* (trigger root or `morphRef` node), set imperatively when this trigger is morph source (:320-347), and on the trigger root during server paint only (:492-495); `data-crossfade="open|close|both"` when the prop is set (:475).

**Portal**: `data-ramka-portal` always, plus `dir` when given (`lightbox-portal.tsx:121-133`).

**Content** (`lightbox-content.tsx:374-396`): `data-ramka-content`; exactly one of `data-open` / `data-closed` on every render (closed = parked `keepMounted`). Imperative: `data-pulling` while a vertical pull drag is live (set on first committed pull, `use-pull-to-dismiss.ts:530-531`, wheel :776-777); dropped at release/dismiss (:340-341, :561-563); `data-pull-snapping` latched from snap-back start until spring finishes (:341, :386); `data-pull-dismissing` set when threshold/velocity crossed, survives the close animation and is cleared only on the next opening edge (:561, :403-436); `data-zooming` while pinch/zoom gesture active, removed 350 ms after end (`use-zoom-gestures.ts:256-278`); `data-zoomed` when zoom > 1, held through discrete zoom-out and removed at rest (`zoom-chrome.ts:65-83`).

**Backdrop** (`lightbox-backdrop.tsx:20-29,115`): `data-ramka-backdrop`; `data-open`/`data-closed`; `data-pulling` + `data-pull-snapping` mirrored from Content (`use-pull-to-dismiss.ts:531,340-341`).

**Close / Stage**: `data-ramka-close`, `data-ramka-stage`.

**Item** (`lightbox-item.tsx:108-109,520-541`): `data-ramka-item`; `data-active`; `data-index="<n>"`; `data-skip-fade` set on the active item immediately before the open VT capture (`use-view-transition-morph.ts:992-994`) and not removed by library code (grep shows only the set + docs calling it transient); `data-ssr-active` only in server HTML/hydration render for the server-time active item (:534). Inactive items also get `aria-hidden`+`inert`.

**Slides** (`lightbox-slides.tsx:176-179,799-819`): `data-ramka-slides`; `data-active-index="<n>"`; `data-direction="forward|backward"` (index comparison, not reading direction — `lightbox-root.tsx:448-459`); `data-orientation="horizontal"` always; `data-ssr-shift` while the transform stand-in is applied.

**Slide**: `data-ramka-slide`.

**Previous / Next / ZoomIn / ZoomOut**: marker + `data-disabled` when navigation/zoom unavailable (doc :142-154, :224-236).

**Counter**: `data-ramka-counter`. **Caption**: `data-ramka-caption` + `data-has-caption` when active item has a caption.

**Thumbnail group / thumbnail**: `data-ramka-thumbnail-group`, `data-focus-within` while focus is inside; `data-ramka-thumbnail`, `data-active`, `data-index`.

**Thumbnail strip** (`lightbox-thumbnail-strip.tsx:63-66,697-711`): `data-ramka-thumbnail-strip` (root), `data-ramka-thumbnail-strip-track` (track), `data-scrubbing` while a discrete-nav WAAPI scrub runs (:662), `data-positioned` once the track has **successfully** been positioned — absent in SSR and on bailed attempts (e.g. while `data-ssr-shift` is on, :325-340); flips in a layout effect, so client opens have it on the first painted frame (:123-128, :374-376). Root style: `position:relative; overflow:clip`.

**Media** (`lightbox-media.tsx:48-50,302-311`): `data-ramka-media`; `data-placeholder` while the open-morph placeholder canvas bridges; `data-width` / `data-height` when a fit-box is resolved (both dims known, from prop or child img `width`/`height`/natural size, :52-57).

**Zoom** (`lightbox-zoom.tsx:83-92`): `data-ramka-zoom` host; `data-zoom` when zoom > 1; `data-dragging` while pointer-panning.

**Document (`<html>`)** (`use-view-transition-morph.ts:558-631`): `data-ramka-view-transition="opening"|"closing"` during a morph; `data-ramka-crossfade` when that phase dissolves trigger↔item (removed/absent for hard cut); `data-ramka-vt-preset="default|snappy|relaxed|spring"` for the morph duration (`promoteVtMotionTokens` :424-429, unknown/`true` → `default`); `data-ramka-vt-isolate` only when the page declares foreign `view-transition-name`s (:580-582). All cleared together via an ownership token so a stale finaliser cannot wipe a newer morph (:545, :622-631).

Unmapped render state would leak as `data-<key.toLowerCase()>`; every internal key must map or be suppressed (`lightbox-state-attributes.ts:1-11`). Native port must not expose extra attributes.

## 5. Injected stylesheets / cascade contract

- `lightbox-style-sheets.ts`: prefer constructed sheets (`CSSStyleSheet` + `replaceSync` + `adoptedStyleSheets`, :38-44) via assignment `document.adoptedStyleSheets = [...current, sheet]` (:46-57); fallback `<style marker>` prepended (for jsdom/old engines, :59-70). Adopted sheets sort **after all document stylesheets** (cascade change: ramka now wins head-on ties; `--lightbox-*` overrides and `!important` still work, :16-23). `insertLibrarySheet(css, marker)` returns `{release()}` (:72-79).
- `vt-style-sheets.ensureLibrarySheet` adds once per document (global Symbol marker shared across duplicate library copies; :16-39).
- `vt-structural-styles.ts` (marker `data-ramka-lightbox-vt-styles`, :24) emits: `:root[data-ramka-vt-isolate] * { view-transition-name:none !important }` (:83-85); per-preset `:root[data-ramka-vt-preset="…"]::view-transition { --lightbox-vt-* }` (:57-67); hard-cut opacity vars (:95-105); and, inside `@media (prefers-reduced-motion: no-preference)` (:112): root old/new duration/easing (:117-121); `::view-transition-group(lightbox-morph)` `overflow:hidden; z-index:2; animation-fill-mode:both; duration/easing from vars` (:127-133); old/new `object-fit:cover; width/height:100%; animation:none !important; mix-blend-mode:normal` (:137-152); under crossfade `object-fit:fill; mix-blend-mode:plus-lighter; animation:revert !important; duration = calc(morph * 0.48); fill both; opacity revert` (:172-181); closing uses close easing (:183-186). Duration fallback = preset default (`var(--lightbox-vt-duration, 360ms)` etc., :35-45).
- Morph-target hide is delivered eagerly by every Trigger/VT-independent: `[data-morph-target]{opacity:0;transition:opacity 200ms cubic-bezier(0.16,1,0.3,1)}` and `:root[data-ramka-view-transition] [data-morph-target]{transition:none}` (`morph-target-hide.ts:34-39`).
- Media fill rule (constant text, one sheet per document): `[data-ramka-media]:not(#_) > img:not([data-ramka-media-poster]), >video, >canvas { width:100%;height:100%;min-width:0;min-height:0 }` (`lightbox-media.tsx:86-91`).

## 6. Edge cases / native equivalents to flag

- **RTL mid-session (dir prop change)**: warning re-runs; geometry re-measures because `measure` depends on `dir`; scroll offsets are re-derived from inline space, so the scroll position must be re-written (jump) after the flip.
- `-0` must be normalized in inline scroll state/serialization.
- Snap offsets with variable widths must stay per-slide; `step` is only a representative value.
- Interrupted thumb scrub: a newer scrub cancels the old; the release path keeps fill:forwards over the rebuilt ScrollTimeline, drops it two rAFs after `link.ready` (:576-641).
- `data-positioned` must not appear until a real successful measure; a strip mounted during zoom starts unzoomed and re-attaches on mutation (:444-520).
- ScrollTimeline is disabled while `data-zoomed`, and on unzoom it waits until `scrollWidth` has shrunk (or 1000 ms cap) before re-arming (:232-300, :471-506).
- Pull markers are never set before the drag commits to vertical (`DIRECTION_LOCK_DISTANCE = 6`, `use-pull-to-dismiss.ts:24`); `data-zooming` blocks pull; `data-pulling`/`data-pull-dismissing` block zoom gestures (`use-zoom-gestures.ts:343,493,674-675`).
- Native replacements needed: CSS scroll-snap (`x mandatory`, `scroll-snap-stop:always` behaviour), `scrollend` + 140 ms quiet-gap fallback (Firefox treated as no-`scrollend`, `lightbox-slides.tsx:563-588`), `scroll-initial-target`, `ScrollTimeline(axis:'inline')`, View Transitions pseudo-tree, `getComputedStyle().direction`, `insetInlineStart`, `padding-inline-*`, `dir` attribute inheritance across a portal, `prefers-reduced-motion`.
- RTL does **not** reorder DOM children, thumbnails, or counters; it only changes scroll sign, arrow mapping, track translate sign, SSR shift sign, and (previously) morph snapshot anchoring.