# ramka.dev homepage demo gallery — exact behavioral spec

## 0. Scope / file map

| Concern | File |
|---|---|
| Homepage section, copy above grid | `apps/docs/app/page.tsx:78-84` |
| Grid, tiles, `+2`, Root props | `apps/docs/app/_components/landing-demo.tsx` |
| Lightbox chrome (top row, bottom placard, strip, layout toggle) | `apps/docs/app/_components/lightbox-chrome.tsx` |
| Backdrop/content fade, pull/zoom chrome, scrim | `apps/docs/app/lightbox-demo/open-close.css`, `pull-progress.css` |
| Insets (letterbox) | `apps/docs/app/lightbox-demo/chrome-insets.css` |
| Snug slide widths | `apps/docs/app/lightbox-demo/snug-slides.css` |
| Thumbnail strip cosmetics | `apps/docs/app/lightbox-demo/thumbnail-strip-scroll-link.css` |
| Motion tokens | `apps/docs/app/lightbox-demo/motion.css` |
| Theme (radii, colours, dark class) | `apps/docs/app/globals.css` |
| Fonts | `apps/docs/app/layout.tsx:12,74` (Inter, `--font-sans`) |
| Library timing/preset | `packages/ramka/src/lightbox/vt-timing.ts:151-167` |

Breakpoint `md` = **768px** (`--breakpoint-md: 48rem`). Dark mode = `.dark` class on `<html>`, default follows system (`theme-provider.tsx:5-9`).

Section: `mx-auto w-full max-w-5xl px-6 pb-24 pt-16 md:pt-24` (page.tsx:78). Max width 1024px, 24px side padding → inner width `S = min(100vw, 1024px) − 48px`. Above the grid: hint text `mb-6 text-center text-sm text-neutral-400 dark:text-neutral-600` → 14px/1.43, #a1a1a1 / #525252, margin-bottom 24px, text "Click any image. Swipe, pinch to zoom, pull to dismiss." (page.tsx:79-81).

---

## 1. Image list (order = item index)

All assets: `apps/docs/app/_assets/photos/`, statically imported in `_components/images.generated.ts`. In production they are served as Next-optimized, content-hashed `/_next/static/media/*` variants (`next.config.ts` `deviceSizes: [640,828,1080,1200,1920,3840]`, `minimumCacheTTL` 31 days). Intrinsic dimensions below were read from the files with `sips` — they are also what Next/Image passes as `width`/`height` (so they define the lightbox slide aspect).

| # | id | file | intrinsic W×H (ratio) | tile aspect <768 | tile aspect ≥768 | caption | alt |
|---|---|---|---|---|---|---|---|
| 0 | meadow | ramka-a.jpg | 1200×1600 (0.75) | 3/2 | 3/2 | Golden hour in the meadow | Person standing in a sunlit meadow at golden hour |
| 1 | seashells | ramka-b.jpg | 1600×1067 (1.5) | 4/5 | 4/5 | Seashells on the shore | Seashells scattered along the shoreline |
| 2 | beach-walk | ramka-j.jpg | 1600×900 (1.778) | 12/7 | 12/7 | Beach walk, kid in tow | Father carrying a child along a sandy beach |
| 3 | curved-facade | ramka-c.jpg | 1600×1000 (1.6) | 1/1 | 1/1 | Curved facade, in monochrome | Curved building facade in black and white |
| 4 | above-the-clouds | ramka-d.jpg | 1200×1600 (0.75) | 16/9 | 16/9 | Above the clouds at dusk | Airplane crossing a purple sky above the clouds |
| 5 | concrete-tower | ramka-k.jpg | 1200×1600 (0.75) | 1/1 | 16/15 | Concrete against a pale sky | Brutalist concrete tower against a pale sky |
| 6 | valley-fog | ramka-e.jpg | 1200×1600 (0.75) | 16/11 | 5/3 | Fog rolling over the valley | Fog rolling over dark hills |
| 7 | twin-tunnels | ramka-f.jpg | 1600×1000 (1.6) | 4/5 | 5/6 | Twin tunnels from above | Aerial view of a road entering twin forest tunnels |
| 8 | wedding-car | ramka-g.jpg | 1600×1000 (1.6) | 4/3 | 10/7 | Through the wedding car window | Bride seen through the windows of a vintage car |
| 9 | city-lights | ramka-l.jpg | 1600×1600 (1.0) | 16/9 | 16/9 | City lights, out of focus | Out-of-focus city lights glowing at dusk |
| 10 | husky | ramka-n.jpg | 1200×1600 (0.75) | 4/5 | 4/5 | Husky on the lookout | Husky dog in a harness looking into the distance |
| 11 | hoodoos (**the “+2” tile**) | ramka-h.jpg | 1200×1500 (0.8) | 16/15 | 16/11 | Hoodoos under a summer sky — Bryce Canyon | Sandstone hoodoos under a summer sky |
| 12 | first-snow (hidden) | ramka-m.jpg | 1600×1000 (1.6) | — | — | First snow in the forest | Patches of snow on a mossy forest floor |
| 13 | pisa (hidden) | ramka-i.jpg | 1600×1600 (1.0) | — | — | The leaning arches of Pisa | The Leaning Tower of Pisa at dusk |

Source of truth: `landing-demo.tsx:57-191`. Note the deliberate cross-aspect: portrait files sit in wide tiles and vice versa, so opening morphs the frame (landing-demo.tsx:25-56). Every tile is a **centre `object-cover`** crop of the same file the viewer shows (`landing-demo.tsx:30-35`).

---

## 2. Thumbnail grid

Container: `columns-3 gap-2 md:columns-4 md:gap-3` (landing-demo.tsx:233) — CSS multi-column: 3 columns, 8px column-gap below 768px; 4 columns, 12px gap at ≥768. Tiles are column-major (heights balanced, forced breaks), **not** a row grid.

Each tile (`Lightbox.Trigger`, a `<button>`, landing-demo.tsx:237-249):

```
mb-2 block w-full break-inside-avoid scroll-my-12 overflow-hidden
rounded-lg bg-neutral-100 p-0
md:mb-3 md:rounded-xl dark:bg-neutral-900
+ per-tile breakClass + focus-visible:outline-2 outline-offset-2 outline-blue-500
```

- `mb-2` = 8px, `md:mb-3` = 12px bottom gap between tiles.
- `scroll-my-12` = 48px block scroll-margin (used by `scrollTriggerIntoView` so the tile is not flush with the viewport edge, landing-demo.tsx:243-247).
- Radius tokens are **overridden** by `globals.css:44-50`: `--radius: 0.625rem`; `--radius-lg = radius` → **10px**; `--radius-xl = radius × 1.4` → **14px**. So mobile 10px, desktop 14px.
- Background `#f5f5f5` (neutral-100 `oklch(97% 0 0)`), dark `#171717` (neutral-900 `oklch(20.5% 0 0)`). Only visible under the 0.5px hairline/while image loads.
- No hover styling at all; Tailwind v4 preflight leaves buttons at the UA default cursor (no `cursor:pointer` in v4 preflight), so the tiles show the **arrow cursor**.
- Focus (keyboard only): 2px outline, 2px offset, colour blue-500 `oklch(62.3% 0.214 259.815)` ≈ **#2b7fff** (`lightbox-chrome.tsx:719-720`). Outline (not ring) so it hugs each tile's own radius.

Inner structure (landing-demo.tsx:261-280): a `<span class="grid rounded-[inherit]">` holding
1. `<Image>` — `col-start-1 row-start-1 block h-full w-full select-none object-cover <tileAspect>`, `sizes="(min-width:768px) 25vw, 33vw"`, `placeholder="blur"` (Next blurDataURL LQIP), `loading="eager"` on the homepage (`eager` default true), `draggable={false}`. `imageRef` is wired so the thumb becomes the morph placeholder.
2. If stack tile: `<span aria-hidden class="z-10 col-start-1 row-start-1 flex items-center justify-center bg-black/35 text-3xl font-semibold tracking-tight text-white [text-shadow:0_1px_12px_rgba(0,0,0,0.45)] md:text-4xl">+2</span>` → 35% black scrim, white 30px/36px (mobile) / 36px/40px (≥md) semibold, letter-spacing −0.025em, shadow `0 1px 12px rgba(0,0,0,.45)`, text `+2` (no space).
3. `::after` hairline: `pointer-events-none z-20 col-start-1 row-start-1 rounded-[inherit]`, inset shadow `inset 0 0 0 0.5px rgba(0,0,0,0.1)`, dark `rgba(255,255,255,0.12)`.

The scrim and hairline use stacked grid cells rather than absolute positioning because Safari mis-paints abspos children of multicol items (landing-demo.tsx:251-260).

**Column assignment** — forced with `break-before: column` (`breakClass`), exact heights so columns are rectangles (landing-demo.tsx:44-56):

- <768px (3 cols): col1 = items 0-3 (break before #4), col2 = 4-7 (break before #8), col3 = 8-11.
- ≥768px (4 cols): col1 = 0-2 (break before #3), col2 = 3-5 (break before #6), col3 = 6-8 (break before #9), col4 = 9-11.

Height sums (height ratio = 1/aspect), given column width `c`:

- mobile: `2/3+5/4+7/12+1 = 9/16+1+11/16+5/4 = 3/4+9/16+5/4+15/16 = 3.5`
- desktop: `2/3+5/4+7/12 = 1+9/16+15/16 = 3/5+6/5+7/10 = 9/16+5/4+11/16 = 2.5`

Layout math: `c = (S − (n−1)·g)/n` with `g=8, n=3` below 768 and `g=12, n=4` at/above. Tile height `= c / aspect`. Column total `= 2.5c + 3·12` (desktop), `= 3.5c + 3·8` (mobile). Example at 1440px viewport: S=976 → c=235px; first tile 235×156.7px.

**The “+2” tile** (`i === lastIndex`, landing-demo.tsx:235): it is item **11 (hoodoos)**. Clicking it opens **hoodoos**, not a hidden photo. Extras:
- `crossfade="both"` — the open/close dissolve is used instead of morphing the scrim/badge (landing-demo.tsx:240-242).
- `aria-label="Show 2 more photos"` overriding the alt-derived name; its visible content is the scrim + `+2` (landing-demo.tsx:243, 277).
- Hidden items 12-13 are still in the track/strip, reachable by swiping from hoodoos. `morphTo="closest"` makes a close from 12/13 morph back to the nearest registered trigger (the +2 tile), landing-demo.tsx:205-208.
- Hidden items open with `destinationBlur: true` (no trigger thumb to bridge), landing-demo.tsx:170-190.

---

## 3. Open/close choreography (observable)

Root props (landing-demo.tsx:205-232): `viewTransition` default `true` → **default preset 360ms**; `awaitImageDecode={false}`; `scrollTriggerIntoView=[{onChange, instant},{onOpenComplete, instant}]`; no `loop` (default false, `lightbox-root.tsx:355`).

Preset `default` = 360ms, morph ease `cubic-bezier(0.44, 0.58, 0, 1)`; close crossfade `cubic-bezier(0.22, 0, 0.35, 1)`; root snapshot fade `cubic-bezier(0.16, 1, 0.3, 1)` (vt-timing.ts:151-167, 114, 120). Library publishes `--lightbox-vt-duration: 360ms` (+ easings) on the Portal host at all times (lightbox-portal.tsx:99-108).

On trigger activation:
1. Trigger gets `aria-expanded=true`, `aria-controls`; portal mounts a host `<div dir=… style="--lightbox-vt-duration:360ms">` on `document.body` containing Backdrop then Content (port `<div>` is unstyled).
2. View transition starts; the clicked tile's rect morphs to the destination media rect (wide↔tall where aspects differ); trigger image hidden during the morph with `opacity:0; transition: opacity 200ms cubic-bezier(0.16,1,0.3,1)` (morph-target-hide.ts:36).
3. Backdrop fades `0→1` over **360ms** `cubic-bezier(0.16,1,0.3,1)`; Content does the same; chrome (`lightbox-demo-chrome-hide`) fades `0→1` over **200ms** with CSS `ease` (i.e. `cubic-bezier(0.25,0.1,0.25,1)`), all via `@starting-style` (open-close.css:10-42; pull-progress.css:56-68).
4. Page scrolls (instant) so the trigger is in view; again on open-complete.
5. Focus moves into Content (`tabindex=-1`); Tab is trapped by focus guards (lightbox-content.tsx:~330-365).

Close paths: Close button, Escape (`setOpen(false,{focusVisible:true})` — restores a visible ring on the trigger), click on empty Content area (`focusVisible:false`), click on Backdrop, pull-to-dismiss commit, `zoom reset`? no. Content closes on a click whose **press started on the scrim** and whose target is Content itself (lightbox-content.tsx:298-325). Close animates the reverse morph over 360ms while backdrop/content fade to 0.

`onOpenChange(open)` → pauses the testimonial canvas; resume only after `onOpenChangeComplete(false)` (landing-demo.tsx:220-231).

---

## 4. Lightbox chrome — complete visual spec

### 4.1 Backdrop
`Lightbox.Backdrop className="lightbox-demo-backdrop bg-white dark:bg-black fixed inset-0"` (lightbox-chrome.tsx:391) — **opaque** white `#fff` / black `#000`, **no blur, no tint**. Base opacity 0; `[data-open]{opacity: calc(1 − var(--lightbox-pull-progress,0)·0.6)}` (so at rest 1.0, at full pull 0.4); transition `opacity var(--lightbox-pull-snap-duration, var(--lightbox-vt-duration,360ms)) var(--lightbox-pull-snap-easing, ease-out-expo)`; `[data-pulling]{transition:none}` (open-close.css:10-19, pull-progress.css:10-17).

### 4.2 Content
`fixed inset-0 flex flex-col overscroll-contain outline-none` + `lightbox-demo-content` (+ `-snug`, `-strip-always`), opacity 0→1 360ms ease-out-expo (lightbox-chrome.tsx:392-396; open-close.css:28-42). `overflow:hidden`, `overscroll-behavior:contain`, `user-select:none` (library). Direction inherits the Root (`dir` copied onto the portal host).

### 4.3 Letterbox insets (Slide padding, CSS vars on Content)
- <768px: top `4rem` (64px) + `env(safe-area-inset-top)`; bottom `4rem`; inline 0. With `thumbnails="always"` (this demo) bottom = **`8.625rem` = 138px** at all widths (chrome-insets.css:6-37).
- ≥768px: top `4.5rem` (72px); bottom `8.625rem` (138px); inline `3rem` (48px) for bleed, `2rem` (32px) for snug (chrome-insets.css:17-28, 65-73).
- Slide: `padding-top/bottom = inset`, `padding-inline = inset`, `flex: 0 0 100%; min-width: 100%` (chrome-insets.css:79-104); snug md+ uses `flex:0 0 auto; width: var(--lightbox-snug-slide-width); padding-inline:0`.

### 4.4 Slides track (snug = first visit default)
`Lightbox.Slides key={slidesLayout}` with `aria-roledescription="carousel"`, `aria-label="Full-size images"`, `preload={3}`, `flex-1`, `[&::-webkit-scrollbar]:hidden` (lightbox-chrome.tsx:476-504). Library sets `display:flex; overflow-x:auto; overflow-y:hidden; scroll-snap-type:x mandatory; scroll-snap-stop:always per slide; scroll-snap-align:center; container-type:size; overscroll-behavior-x:contain; scroll-behavior:auto; overflow-anchor:none` (lightbox-slides.tsx:166, 818-846; lightbox-slide.tsx:50-60). Gap `--lightbox-snug-gap: 1.25rem` (20px) on snug; bleed uses `gap-5` (20px) below md, `md:gap-0` (snug-slides.css:11-28; lightbox-chrome.tsx:487-495).

Snug card width (md+), with `w = 100cqw`, `h = 100cqh` (the Slides scrollport = full viewport height):

```
cardW = min( w − 2·inset-inline , (h − inset-top − inset-bottom) · intrinsicRatio )
intrinsicRatio = width/height of the source file
::before width = (w − cardW_start)/2 − gap
::after  width = (w − cardW_end)/2 − gap
```
(snug-slides.css:11-63). Example: meadow ratio 0.75 on 1440×900 → card 517×690px. Below 768px snug slides are full scrollport width and the media is inscribed by `min(100cqw, 100cqh·ratio)`.

### 4.5 Media card
`Lightbox.Zoom maxZoom={6}` → `Lightbox.Media` with intrinsic `width`/`height`, classes: `overflow-hidden rounded-none after:pointer-events-none after:absolute after:inset-0 after:z-10 after:rounded-[inherit] md:rounded-lg md:after:shadow-[inset_0_0_0_0.5px_rgba(0,0,0,0.1)] md:dark:after:shadow-[inset_0_0_0_0.5px_rgba(255,255,255,0.12)]` (lightbox-chrome.tsx:532-565). So mobile edge-to-edge, square corners, no outline; md+ radius **10px** + 0.5px inset hairline. Media box: `display:grid; position:relative; isolation:isolate; width:min(100cqw, 100cqh·ratio); aspect-ratio:W/H`; child `<img>` stretched `width/height:100%` (lightbox-media.tsx:60-70, 91-99). Because the fit box shares the photo's ratio there is no object-fit crop in the viewer. Images `loading="eager"`, no placeholder except `destinationBlur` items (12/13).

### 4.6 Top chrome row
Container (lightbox-chrome.tsx:407-409):

```
lightbox-demo-chrome-top lightbox-demo-chrome-hide
absolute end-3 top-[calc(0.75rem+env(safe-area-inset-top,0px))] z-30 flex gap-2
```
→ pinned to inline-end 12px, top 12px+safe-area, 8px gaps, above zoomed media. Contents in order: layout toggle (md+), zoom capsule (md+), Close.

**Glass button token** (lightbox-chrome.tsx:49-70), 36×36:

| property | light | dark |
|---|---|---|
| size / radius | `h-9 w-9` 36px, `rounded-full` | same |
| border | 1px `rgba(0,0,0,0.20)` | 1px `rgba(255,255,255,0.25)` |
| fill | `rgba(255,255,255,0.55)` | `rgba(23,23,23,0.45)` |
| text | #171717 | #fff |
| blur | `backdrop-filter: blur(40px) saturate(1.5)` | same |
| shadow | `0 0.5px 1px rgba(0,0,0,.12), 0 1px 2px rgba(0,0,0,.08), inset 0 0.5px 0 rgba(255,255,255,.65)` | `0 0 0 0.5px #000, 0 0.5px 1px rgba(0,0,0,.45), 0 1px 2px rgba(0,0,0,.35), inset 0 0.5px 0 rgba(255,255,255,.14)` |
| transition | `background-color, box-shadow, transform, opacity, color` **150ms** `ease-out` = `cubic-bezier(0,0,0.2,1)` | same |
| hover | `background-image: linear-gradient(rgba(0,0,0,.05),…)` — **snaps** (background-image is not in the transition list) | `rgba(255,255,255,.08)` |
| press | `scale(0.96)` + overlay `rgba(0,0,0,.09)` | overlay `rgba(255,255,255,.12)` |
| focus-visible | 2px ring `rgba(0,0,0,.25)` | 2px ring `rgba(255,255,255,.40)` |
| disabled | `pointer-events:none`, `opacity:0.3` (no hover tint, no tooltip) | same |

**Zoom capsule** (lightbox-chrome.tsx:81-106): one pill `h-9`, `rounded-full`, `overflow-hidden`, `inline-flex items-stretch`, same border/fill/shadow/blur as the button; **two 36px-wide flat segments** → 72×36 total, 2:1. Segment transition excludes transform: `background-color, box-shadow, opacity, color` 150ms ease-out; hover/press overlays as above; focus-visible is an **inset** 2px shadow (`inset 0 0 0 2px rgba(0,0,0,.25)` / white .4) because the pill clips outset rings. Divider on the ZoomIn segment's leading edge: `before:absolute inset-y-[22%] start-0 w-px bg-black/15` (dark `white/20`) → 1px line, ~7.9px inset top/bottom (lightbox-chrome.tsx:109-110).

**Close**: `Lightbox.Close` = glass button, `aria-label="Close"`, icon X **18×18**, `strokeWidth 2.25`, tooltip "Close".

**Layout toggle** (lightbox-chrome.tsx:410-440): glass button, `hidden md:inline-flex` (desktop only), `aria-pressed={snug}`, label "Switch to peek layout" when snug else "Switch to theater layout"; icon 16×16 `strokeWidth 2.25` — `GalleryHorizontal` when snug (miniature of current layout), `RectangleHorizontal` when bleed; tooltip names the **target** ("Theater" / "Peek"). Clicking flips `snug⇄bleed`, stores `localStorage['ramka-docs-slides-layout']`, remounts Slides (`key`), and wraps the flip in `document.startViewTransition` + `flushSync` (default UA crossfade) unless `prefers-reduced-motion` or no VT API (lightbox-chrome.tsx:341-366, 182-200).

**Tooltips**: Base UI, provider `delay={600}` inside the viewer (first tooltip after 600ms, then warm for the group); `side="bottom"`, `sideOffset={4}`; popup `bg-foreground text-background text-xs rounded-md px-3 py-1.5 max-w-xs`, i.e. 12px text, 8px radius, 12px x-pad, 6px y-pad, max 320px; light: bg #0a0a0a / text #fff; dark: bg #fafafa / text #000. Arrow 10×10 rotated 45°, radius 2px, offset −2px. Enter = `fade-in` + `zoom-in-95` + `slide-in-from-top-2` (8px down→0), **150ms** `ease` (tw-animate default); exit mirrored (components/ui/tooltip.tsx:28-63).

**Icons** (lucide 1.73.0, 24×24 viewBox, `fill=none stroke=currentColor stroke-width` overridden to **2.25**, `stroke-linecap=round`, `stroke-linejoin=round`):
- X: `M18 6 6 18` / `m6 6 12 12`
- ZoomIn: `circle cx=11 cy=11 r=8`; `line 21,21→16.65,16.65`; `line 11,8→11,14`; `line 8,11→14,11`
- ZoomOut: same circle+handle; `line 8,11→14,11`
- GalleryHorizontal: `M2 3v18`; `rect x=6 y=3 w=12 h=18 rx=2`; `M22 3v18`
- RectangleHorizontal: `rect x=2 y=6 w=20 h=12 rx=2`
- (Unused on this page: ChevronLeft `m15 18-6-6 6-6`, ChevronRight `m9 18 6-6-6-6` — `lightbox-chrome.tsx:676-690`.)

### 4.7 No prev/next arrows, no visible counter
This gallery renders **no previous/next buttons anywhere** — navigation is swipe/scroll, keyboard, and the thumbnail strip only. `lightbox-chrome.tsx` defines `LightboxPrevButton`/`LightboxNextButton` for other demos but `LightboxGallery` does not use them. The counter is rendered (`"12 of 14"`, aria-live polite) but permanently `sr-only` here because `thumbnails="always"` (lightbox-chrome.tsx:609-615).

### 4.8 Bottom placard (caption + counter)
`ChromeBottom` (lightbox-chrome.tsx:585-617):

```
lightbox-demo-chrome-bottom lightbox-demo-chrome-hide pointer-events-none
absolute inset-x-0 bottom-0 z-30 flex flex-col items-center px-3
pb-[calc(6.875rem+env(safe-area-inset-bottom,0px))]   // docked strip reserves its row
```
- Caption: `block max-w-full truncate text-[13px] font-medium leading-tight text-neutral-900 dark:text-neutral-50` → 13px/1.25 (16.25px), weight 500, #171717 / #fafafa, single line ellipsis, centred, max width = viewport − 24px. Text = `caption ?? alt` of the active item (lightbox-chrome.tsx:604-607). Swaps instantly on slide change (no crossfade).
- Counter (sr-only): `text-[11px] leading-tight tabular-nums text-neutral-500 dark:text-neutral-400`, format `` `${current} of ${total}` `` (lightbox-chrome.tsx:610-614; lightbox-counter.tsx:46-47). Not visible.
- The placard block is `flex flex-col items-center text-center` with **no gap** — caption baseline sits directly above the (invisible) counter.
- While pulling/dismissing, this whole band fades out over 200ms (visibility delayed 200ms); on `data-pull-dismissing` the transition is removed so the fade finishes instantly (pull-progress.css:70-83).

### 4.9 Thumbnail strip
Docked **inside** `Lightbox.Slides` when `dir !== 'rtl'` (LTR here), so wheel/trackpad over it scrolls the slides; RTL would render it in the bottom band instead (lightbox-chrome.tsx:224-259, 573-581).

Dock (`thumbnail-strip-scroll-link.css:16-34`): `order:-1; position:sticky; inset-inline:0; z-index:2; flex:none; align-self:flex-end; width:100cqw; margin-inline-end: calc(-100cqw − gap)` (zero net inline size so slide geometry/snap unchanged); `padding-inline:0.75rem`; `padding-bottom: calc(1rem + safe-area)` = 16px; `pointer-events:none` (children re-enable).

Strip (`thumbnail-strip-scroll-link.css:36-124`): `--lightbox-demo-thumb-h: 4.5rem` (72px); `padding-block: 0.3125rem` (5px) so total 82px tall; `width:100%`; horizontal fade mask of 40px on both edges with smoothstep stops `0 → .156@25% → .5@50% → .844@75% → 1@100%`; hidden (`opacity:0`) until library sets `data-positioned`, then `opacity:1` 200ms ease-out. Track: `display:flex; width:max-content; gap:0.625rem` (10px), `align-items:center`. Thumb (`role=tab` button): 72×72, `border-radius:0.5rem` (8px), `overflow:hidden`, `border:0; padding:0; margin:0; background:transparent`; inner `<img>` 100%×100% `object-fit:cover`, `pointer-events:none`; no hover/active styling, `aria-selected` only; `tabindex` 0 on active, −1 elsewhere; clicking scrolls the slides to that item.

Selection indicator: a **stationary** square at 50%/50% of the strip: `82×82` (`thumb + 10px`), `border-radius: calc(0.5rem + 3px)` = 11px, `border: 2px solid #000` (dark: `#fff`), `transform: translate(-50%,-50%)`, `pointer-events:none` (thumbnail-strip-scroll-link.css:126-143). Because the track translates so the active thumb is centred under the midline, the indicator always frames the active thumb (Photos-style); non-active thumbs are never dimmed at rest.

The library keeps the active thumb centred: it writes `padding-inline-start/end` to the track and translates it 1:1 with the Slides scroll via a native `ScrollTimeline` (WAAPI), with a JS scroll→transform fallback (lightbox-thumbnail-strip.tsx:71-75, 184-215).

### 4.10 Zoom chrome states
- Zoom limits: min 1, max **6**, button/keyboard step **×2** (`DEFAULT_ZOOM_STEP=2`). ZoomIn: `target = z·2` clamp[1,6] (1→2→4→6); ZoomOut: `z/2`, snapping to 1 when `z>1 && target<1` (6→3→1.5→1). Discrete animation **300ms**, `ease-in-out`; interrupted steps carry live zoom velocity and merge (zoom-session.ts:428-439, 244-280; pose-controller.ts:157, 445). Reduced motion → 0ms.
- Enabling: `canZoomIn = zoom < maxZoom`, `canZoomOut = zoom > minZoom`; disabled buttons render `disabled` + `data-disabled` + `pointer-events:none opacity-30` (lightbox-zoom-in.tsx:36, 58; lightbox-zoom-out.tsx:36). At rest ZoomOut is faded to 30%; at 6× ZoomIn is. Clicks during an in-flight swipe/fling are dropped.
- Keyboard: `+`/`=`, `-`/`_`, `0` reset (skipped when a scroller lock is active, when focus is in a text field, and with any ⌘/Ctrl/Alt modifier). While zoomed, arrow keys **pan** (content-space step) instead of navigating (use-content-keyboard.ts:100-160).
- Zoomed chrome (`data-zoomed` on Content, `--lightbox-zoom-progress` 0→1 over `minZoom→minZoom+1` i.e. perfectly 1 at 2×) (zoom-chrome.ts:24-27, 53-83):
  - bottom band + strip dock fade out and become `visibility:hidden` after 200ms; Slides raise to `z-index:10`, bottom band to 0 (pull-progress.css:85-106).
  - below 768px the **top chrome hides too**; at ≥768px it stays (pull-progress.css:108-116).
  - layout toggle carries `lightbox-demo-zoom-hide` → always fades out while zoomed (any breakpoint), because remounting the track would drop the zoom (lightbox-chrome.tsx:420-425; pull-progress.css:124-130).
  - inactive snug neighbours: `opacity: 1 − pull·0.85`, `filter: opacity(1−max(pull,zoomProgress)) blur(max(pull,zoomProgress)·6px)`, opacity eased by pull-snap (500ms fallback) but filter untransitioned; disabled entirely below 768px (pull-progress.css:30-49).
  - active zoomed slide gets `z-index:1` (pull-progress.css:51-53).

### 4.11 Pull-to-dismiss chrome
`data-pulling` / `data-pull-dismissing` on Content: everything with `lightbox-demo-chrome-hide` (top row, bottom band, strip dock) goes `opacity:0; visibility:hidden` over 200ms with visibility delayed 200ms; on dismiss commit the transition is removed (instant) so the close View Transition can't snapshot half-faded chrome (pull-progress.css:56-83). Backdrop opacity follows `1 − 0.6·progress` with no transition while dragging.

---

## 5. Accessibility / semantics

- Trigger: `<button type=button aria-haspopup="dialog" aria-expanded=… aria-controls=…>`, accessible name = inner img `alt` (or the `+2` override).
- Content: `role=dialog aria-modal=true aria-label="ramka demo gallery"`.
- Slides: `role` group/listbox? — scroll container with `aria-roledescription="carousel"`, `aria-label="Full-size images"`.
- Each Item: `role="tabpanel"`, `aria-labelledby=<tab id>` when a strip exists (no per-item `aria-label`); otherwise `role="group"`, `aria-roledescription="slide"`, `aria-label="${i+1} of ${total}"`; inactive items `aria-hidden` (lightbox-item.tsx:486-540, lightbox-chrome.tsx:518-527).
- Strip: track `role="tablist"` `aria-label="Photo thumbnails"`; thumbs `role="tab"`, `aria-selected`, `aria-controls=panelId` (lightbox-thumbnail.tsx:78-90).
- Caption and Counter are `aria-live="polite" aria-atomic="true"`.
- Focus trap: focus guards before/after Content; Escape closes; ⌘/Ctrl+/-/0 never intercepted.

---

## 6. Edge cases / flags for native reimplementation

1. **Grid**: CSS multicol + `break-before: column` is load-bearing: visual order is column-major, with exact height sums; a naive row-major CSS grid produces a different arrangement. Reimplement as 3/4 explicit columns with the mapping in §2.
2. **Snug slide sizing** depends on container queries (`100cqw`/`100cqh` against the scrollport = viewport) and the *source* aspect (not the tile aspect). Cards are content-width on md+ with 20px gaps and half-gap end spacers.
3. **View Transitions** are the morph engine (element snapshots, clip/scale, crossfade for `crossfade="both"`). Native equivalent: animate the trigger rect → media rect yourself with 360ms `cubic-bezier(0.44,0.58,0,1)`; hide the trigger image with 200ms `cubic-bezier(0.16,1,0.3,1)`; dissolve the +2 tile with `cubic-bezier(0.22,0,0.35,1)`; root page fade uses `cubic-bezier(0.16,1,0.3,1)`.
4. **Native scrolling** is the carousel: `scroll-snap-type:x mandatory`, `scroll-snap-align:center`, `scroll-snap-stop:always`, one slide per swipe, no loop (clamps at 0 and 13). Rune must reproduce snap thresholds and "one slide per gesture" semantics itself.
5. **`@starting-style`** drives the chrome's 200ms entrance; without it the chrome pops in. Same for backdrop/content.
6. **`backdrop-filter: blur(40px) saturate(1.5)`** on every control — a live GPU blur of the photo behind; on Rune this is a per-frame backdrop sample (cost note: 3–4 blurred 36px pills in a row).
7. **`env(safe-area-inset-*)`** in top and bottom chrome, strip dock, and letterbox insets.
8. **ScrollTimeline** keeps the thumbnail track locked to scroll position (1:1, no easing); tap-to-select animates the slides scroll (library scroll path), while the strip re-centres.
9. **`prefers-reduced-motion`**: layout toggle skips the VT (instant swap); zoom discrete animation duration 0; the rest (open/close morph) is library policy, not overridden by this skin.
10. **RTL**: `dir` propagates to the portal host; strip un-docks into the bottom band (WebKit ignores sticky in RTL scrollers); divider uses logical `start`; horizontal arrows reverse; the layout maths use `end-3`/`inset-inline`.
11. **Dark mode** flips: backdrop white→black, tile bg #f5f5f5→#171717, hairlines black 10%→white 12%, chrome fill white 55%→neutral-900 45%, borders black 20%→white 25%, text #171717→#fff, captions #171717→#fafafa, indicator black→white.
12. **Interrupted transitions**: reopening during a close doesn't fire `onOpenChangeComplete(false)`, so the glass-shine stays paused for the whole session; the library's close hold keeps Content mounted at `visibility:hidden` on VT-less/Android paths.
13. **First/last**: at index 0 no previous exists (no arrows; swipe right hits the snap boundary with overscroll contained), at 13 no next; strip first/last thumbs are centred by the computed end-spacers, not clipped to the edge.
14. Images are 1200–1600px masters rendered ≤ ~484 CSS px wide in the grid, so `sizes="25vw/33vw"` picks 640/828px variants (`q=75`, AVIF→WebP). Blur LQIP is Next's 8px-ish inline data URL.