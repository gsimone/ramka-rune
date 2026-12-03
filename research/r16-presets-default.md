# Default preset + photos-app — behavioral/composition spec

## 1. Files

| role | path |
|---|---|
| preset page | `apps/docs/app/(docs)/presets/default/page.tsx` |
| preset demo (app UI) | `apps/docs/app/(docs)/presets/default/demo.tsx` |
| preset package, CSS variant | `apps/docs/app/(docs)/presets/default/css/lightbox.tsx` + `css/lightbox.css` |
| preset package, Tailwind variant | `apps/docs/app/(docs)/presets/default/tailwind/lightbox.tsx` |
| photos-app page / RTL route | `apps/docs/app/(docs)/examples/lightbox/photos-app{, -rtl}/page.tsx` |
| photos-app view | `apps/docs/app/(docs)/examples/lightbox/photos-app/photos-app-view.tsx` |
| shared viewer chrome used by photos-app | `apps/docs/app/_components/lightbox-chrome.tsx` |
| docs skin CSS used by photos-app | `apps/docs/app/lightbox-demo/{index,open-close,chrome-insets,pull-progress,snug-slides,thumbnail-strip-scroll-link,motion}.css` |
| homepage hero | `apps/docs/app/page.tsx:82` → `_components/landing-demo.tsx` |

---

## 2. Default preset — composition tree

**Page shell.** `ExampleShell` (`max-w-4xl px-6 py-14 md:px-10 md:py-16`, header `mb-10`, h1 `text-4xl`, description `max-w-2xl text-[15px] leading-7`) → `PresetVariantPreview` = Tabs with two `TabsContent`s (`tailwind`, `css`), each → `ComponentPreview frame={false}` → a bare `div.py-4` → `<DefaultPresetDemo variant=…>` (`page.tsx:72-87`, `preset-variant-preview.tsx:34-49`, `component-preview.tsx:41-44`).

**Demo root:** `<div class="flex w-full max-w-md flex-col gap-8">` with three independent `Lightbox.Root`s, in order: `AlbumPlusNMorph`, `ListingCardMorph`, `UserCardMorph` (`demo.tsx:140-146`). Each section is preceded by a label `<p class="mb-2 text-xs font-medium tracking-wide text-neutral-500 uppercase">` (`demo.tsx:158,196,259`).

**Seed data** `trip`: 12 items, ids `trip-a…trip-l`, intrinsic `width×height` per item: a 1200×1200, b 1600×1000, c 1600×1000, d 1200×1500, e 1600×1000, f 1200×1200, g 1600×1000, h 1200×1500, i 1600×1000, j 1200×1200, k 1600×1000, l 1200×1500 (`demo.tsx:18-127`). Aspect ratios used by snug geometry: 1.0, 1.6, 0.8.

### 2.1 `AlbumPlusNMorph` (`demo.tsx:254-293`)
- `Root { morphTo="closest", awaitImageDecode={false} }`.
- Label `+N overlay with crossfade`.
- Grid wrapper: `grid aspect-[3/2] w-full grid-cols-2 grid-rows-2 gap-0.5 overflow-hidden rounded-xl` → 2px gaps, 12px corner radius, 3:2 box.
- First 4 photos; `extra = 12-4 = 8`; tile index 3 gets `crossfade="both"` and a `+8` overlay.
- Each `Trigger { itemId, crossfade?, className }` with class `relative block min-h-0 min-w-0 overflow-hidden border-0 bg-transparent p-0` plus per-index corner class: i0 `rounded-tl-xl` (12px) only; i1 `rounded-tr-xl`; i2 `rounded-bl-xl`; i3 `rounded-br-xl` — all other corners 0 (`demo.tsx:240-247`). Corner radius must be on the Trigger (morph reads it).
- Trigger child: `<img ref={imageRef} width height src={thumb} alt class="absolute inset-0 size-full object-cover">`; overlay `pointer-events-none absolute inset-0 flex items-center justify-center bg-black/50` with inner `text-2xl font-bold text-white` showing `+8`.
- `Gallery { items={trip}, ariaLabel="Trip photos" }` → 12 items → snug layout, strip shown.

### 2.2 `ListingCardMorph` (`demo.tsx:191-237`)
- `Root { awaitImageDecode={false} }`; uses `trip[1]` (1600×1000).
- Trigger card class: `w-full overflow-hidden rounded-2xl border border-neutral-300 bg-white text-start shadow-[0_1px_2px_rgb(0_0_0/0.06),0_4px_12px_rgb(0_0_0/0.06)] dark:border-neutral-600 dark:bg-neutral-800 dark:shadow-[0_1px_2px_rgb(0_0_0/0.4),0_4px_16px_rgb(0_0_0/0.35)]`.
- Image gets **both** refs: `ref={n => { imageRef(n); morphRef(n) }}` → only the image morphs, chrome stays. Class `aspect-[16/10] w-full rounded-t-2xl object-cover` (10:6.25 = 1.6).
- Body `block space-y-0.5 p-3`; title `text-sm font-semibold text-neutral-900 dark:text-neutral-50`; meta `text-xs text-neutral-500`; price `text-sm font-medium text-neutral-800 dark:text-neutral-200` with `night` as `font-normal text-neutral-500`.
- `Gallery { items=[{...listing, caption:'Cliffside cottage · Big Sur'}], ariaLabel="Cliffside cottage" }` → **solo** (1 item).

### 2.3 `UserCardMorph` (`demo.tsx:150-185`)
- `Root { awaitImageDecode={false} }`; `trip[0]` (square).
- Trigger `crossfade="both"` (whole trigger morphs), class `flex w-44 flex-col items-center gap-3 rounded-2xl border border-neutral-300 bg-white p-4 text-center shadow-[…same as card…]` (176px wide).
- Image `size-16 rounded-full object-cover` (64px circle).
- `Gallery { items=[portrait], ariaLabel="Maya Chen portrait" }` → **solo**.

### 2.4 `Gallery` (preset skin) — full tree (`css/lightbox.tsx:265-406`, tailwind:569-730)
```
Portal.lb-portal
├─ Backdrop.lb-backdrop
└─ Content.lb-content (+lb-content-snug) (+lb-content-solo)  aria-label
   ├─ div.lb-top-right.lb-chrome-gesture-hide
   │   ├─ button.lb-control.lb-control-md.lb-control-layout  aria-pressed={snug}
   │   │     aria-label = snug ? "Switch to theater layout" : "Switch to peek layout"
   │   │     icon = snug ? IconLayoutSnug : IconLayoutBleed   onClick=toggle
   │   ├─ div.lb-control-group.lb-control-md → ZoomOut, ZoomIn
   │   └─ Close.lb-control aria-label="Close" → IconX
   ├─ Slides key={slidesLayout} aria-label="Full-size images"
   │     aria-roledescription="carousel" preload={2}
   │     class=lb-slides (+lb-slides-snug)
   │     style={--lb-snug-ratio-start, --lb-snug-ratio-end}
   │   ├─ Slide (per item) class=lb-slide (+lb-slide-snug) style=--lb-snug-ratio
   │   │   └─ Item index itemId caption={caption ?? alt} aria-roledescription="slide"
   │   │        (+aria-label="i+1 of N" only when solo)
   │   │      └─ Zoom maxZoom={6}
   │   │         └─ Media width height
   │   │            └─ img width height src alt loading="eager" draggable={false}
   │   └─ StripDock (only if !solo && ctx.dir !== 'rtl') → GalleryThumbnailStrip
   └─ BottomBand solo strip
       └─ div.lb-caption-group → Caption, Counter(render-prop) (Counter omitted when solo)
```
`GalleryThumbnailStrip` returns `null` when `items.length <= 1`; otherwise `ThumbnailStrip.lb-thumbnail-strip-desktop` → `ThumbnailStripTrack aria-label="Photo thumbnails"` → `Thumbnail index` + `<img src={thumb} alt draggable={false}>`, plus `span.lb-thumbnail-strip-indicator aria-hidden` (218-233).

**Layout state:** `slidesLayout = prop ?? internal`, internal initialised `readStoredSlidesLayout() ?? 'snug'` (`css/lightbox.tsx:276-278`). localStorage key `ramka-lightbox-slides-layout`, values `snug|bleed`; guarded in try/catch, no `window` → null (94-112). Toggle: `snug→bleed`, `bleed→snug`; always persists, always fires `onSlidesLayoutChange`, updates internal only when uncontrolled (284-297). `solo = items.length <= 1` (282). Toggling remounts Slides (`key={slidesLayout}`) so geometry never animates.

### 2.5 Concrete styling (CSS variant, `css/lightbox.css`)

- Token: `--lb-ease-out-expo: cubic-bezier(0.16, 1, 0.3, 1)` on `.lb-portal` (19-21).
- Trigger: `font/color: inherit; appearance:none; cursor:pointer`; `:focus-visible{outline:2px solid #3b82f6; outline-offset:2px}` (25-39).
- Backdrop: `fixed inset 0; opacity 0; background #fff` (dark `#000`); `transition: opacity var(--lightbox-pull-snap-duration, var(--lightbox-vt-duration, 360ms)) var(--lightbox-pull-snap-easing, var(--lb-ease-out-expo))`; `@starting-style` opacity 0 on `[data-open]`; `[data-open]{opacity: calc(1 - var(--lightbox-pull-progress,0)*0.6)}`; `[data-pulling]{transition:none}` (46-79).
- Content: `fixed inset 0; flex column; overscroll-behavior:contain; opacity 0`; `transition: opacity var(--lightbox-vt-duration,360ms) var(--lb-ease-out-expo)`; `[data-open]{opacity:1}` + starting-style 0 (81-137).
  Insets — mobile: `--lb-inset-top/bottom: calc(4rem + env(safe-area-inset-*))` (64px), `--lb-inset-inline: 0` (98-100). `md ≥768px`: top `calc(4.5rem+…)` (72px), bottom `calc(8.625rem+…)` (138px), inline `3rem` (48px); `.lb-content-solo` bottom `4.5rem` (72px); `.lb-content-snug` inline `2rem` (32px) (103-127).
- Slides: `flex:1; gap:1.25rem` (20px); `md: gap:0`; scrollbar hidden (141-155).
- Slide: `flex:0 0 100%; min-width:100%; height:100%`, padding top/bottom/inline = the three inset vars (157-164). Snug slide: `padding-inline:0` (168-170).
- Snug width (`min(scrollport − 2·gutter, letterbox-height · ratio)`):
  `--lb-snug-width = min(100cqw − 2·--lb-inset-inline, (100cqh − top − bottom)·--lb-snug-ratio)`;
  track `--lb-snug-gap:1.25rem`; `--lb-snug-width-start/-end` same formula with first/last ratio, default 1; `md` slide `flex:0 0 auto; min-width:0; width:var(--lb-snug-width)`; `::before/::after` spacers `flex: 0 0 calc((100cqw − width_start|end)/2 − gap)` (215-259). cqw/cqh resolve against the Slides scrollport, which the library makes a size container.
- Neighbor dim (md+ only): `[data-ramka-item]` opacity `1 − pull·0.85`; `filter: opacity(1 − max(pull,zoom)) blur(max(pull,zoom)·6px)`; opacity transition `var(--lightbox-pull-snap-duration,500ms) var(--lightbox-pull-snap-easing, ease-out-expo)`; `transition:none` inside `[data-pulling]/[data-pull-dismissing]` (276-295). Zoomed active snug slide gets `z-index:1` (298-300).
- Media: `overflow:hidden`; `md { border-radius:0.5rem }` + `::after{position:absolute; inset:0; z-index:10; border-radius:inherit; box-shadow: inset 0 0 0 0.5px rgb(0 0 0/0.1)}` (dark `rgb(255 255 255/0.12)`); `img { user-select:none }` (172-203).
- Gesture chrome: resting `opacity:1; visibility:visible; transition: opacity 200ms, visibility 0s linear 0s`; starting-style opacity 0. `[data-pulling]/[data-pull-dismissing]` → `opacity:0; visibility:hidden; transition: opacity 200ms, visibility 0s linear 200ms`; committed dismiss → `transition:none`. `[data-zoomed]` hides `.lb-bottom` + `.lb-strip-dock`; below 768 also `.lb-top-right` (307-348).
- Top-right: `position:absolute; inset-inline-end:0.75rem` (12px); `top: calc(0.75rem + safe-top)`; `z-index:3`; `display:flex; gap:0.5rem` (8px) (350-358).
- Bottom band: `pointer-events:none; position:absolute; inset-inline:0; bottom:0; z-index:1; flex column; align-items:center; gap:0.75rem` (12px); `padding-inline:0.75rem`; `padding-bottom: calc(1rem + safe-bottom)` (16px). `md`, docked: `padding-bottom: calc(6.875rem + safe)` (110px). Solo: `justify-content:center; min-height: var(--lb-inset-bottom); padding-bottom: safe-bottom` (360-424).
- Strip dock: `box-sizing:border-box; pointer-events:none; position:sticky; inset-inline:0; z-index:2; order:-1; flex:none; align-self:flex-end; width:100cqw; margin-inline-end: calc(-100cqw − var(--lb-snug-gap,0px)); padding-inline:0.75rem; padding-bottom: calc(1rem + safe)`. `[data-zoomed]` → z 0. Hidden <768 (391-416).
- Caption: `pointer-events:auto; user-select:text; display:block; max-width:100%; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; font-size:0.8125rem` (13px); `font-weight:500`; `line-height:1.25`; `#171717` / dark `#fafafa` (435-452).
- Counter: `direction:ltr; unicode-bidi:isolate`; `font-size:0.6875rem` (11px); `line-height:1.25`; `tabular-nums`; `#737373` / `#a3a3a3`. `md+` collapses to sr-only (`position:absolute; width:1px; height:1px; margin:-1px; padding:0; overflow:hidden; clip:rect(0,0,0,0); white-space:nowrap; border:0`) (457-487).
- Control pill: `2.25rem × 2.25rem` (36px); `border-radius:9999px`; `border:1px solid rgb(0 0 0/0.2)`; `background: rgb(255 255 255/0.55)`; `color:#171717`; `box-shadow: 0 0.5px 1px rgb(0 0 0/0.12), 0 1px 2px rgb(0 0 0/0.08), inset 0 0.5px 0 rgb(255 255 255/0.65)`; `backdrop-filter: blur(40px) saturate(1.5)`; `transition: background-color/box-shadow/transform/opacity/color 150ms ease-out`. Hover overlay `rgb(0 0 0/0.05)`; active `scale(0.96)` + `0.09`; focus-visible ring `0 0 0 2px rgb(0 0 0/0.25)` + resting shadows; disabled `opacity:.3; cursor:not-allowed` (no press scale). Dark: border `rgb(255 255 255/0.25)`, bg `rgb(23 23 23/0.45)`, color `#fff`, shadow `0 0 0 0.5px #000, 0 .5px 1px rgb(0 0 0/.45), 0 1px 2px rgb(0 0 0/.35), inset 0 .5px 0 rgb(255 255 255/.14)` (491-578).
- Control group: same glass on the pill; segments `width:2.25rem; height:auto; border:0; border-radius:0; background-color:transparent; box-shadow:none; backdrop-filter:none`; active no scale; focus-visible inset ring 2px; divider `::before{inset-inline-start:0; top:22%; bottom:22%; width:1px; background:rgb(0 0 0/0.15)}` (dark `rgb(255 255 255/0.2)`) → capsule exactly 2:1 (583-657).
- Icons: `svg{width:1rem;height:1rem}`; Close and layout glyph `1.125rem` (666-677). `.lb-control-md` hidden <768 (660-664).
- Strip: `--lb-thumb-size:4.5rem` (72px), `--lb-strip-fade:40px`, mask gradient alpha stops 0 / .156 / .5 / .844 / 1 at 0/25/50/75/100 % of the fade; `padding-block:0.3125rem` (5px). Track `display:flex; width:max-content; gap:0.625rem` (10px). Tab `72×72; border-radius:0.5rem`; img cover. Indicator `left/top:50%; width/height calc(72px + 10px)=82px; border-radius calc(0.5rem+3px)=11px; border:2px solid #000` (dark `#fff`); `transform:translate(-50%,-50%)` (681-762). `.lb-thumbnail-strip-desktop` hidden <768.

### 2.6 Tailwind variant — differences
API identical (736-759). Values are the same numbers expressed as utilities: `size-9`=36px pills, `gap-5`=20px, `md:gap-0`, `[--lb-thumb-size:4.5rem]`, `py-[0.3125rem]`, `text-[0.8125rem]`, `text-[0.6875rem]`, `md:sr-only`, `max-md:hidden` for the md-only controls, `max-md:hidden` for the strip. Only cosmetic deltas: icons are lucide (`XIcon`, `ZoomInIcon`, `ZoomOutIcon`, `GalleryHorizontalIcon`, `RectangleHorizontalIcon`, strokeWidth 2.25); focus ring implemented via `box-shadow` instead of outline; Trigger also carries `data-slot="lightbox-trigger"` and `focus-visible:outline-2 outline-offset-2 outline-blue-500`; the `dark` variant uses `.dark` class classing. Behavior, geometry and timings are identical.

### 2.7 Props actually used (preset)
- `Root`: `morphTo`, `awaitImageDecode`, `children`. (No loop/`dir`/`viewTransition` → defaults: loop false, ltr, `viewTransition` = `"default"` = **360 ms** `cubic-bezier(0.44, 0.58, 0, 1)` (`vt-timing.ts:153`).)
- `Trigger`: `itemId`, `crossfade` (`"both"`), `className`, render-function children using `imageRef` (and `morphRef` in the listing card).
- `Gallery` (skin-only component): `items`, `ariaLabel` (optional `slidesLayout`, `onSlidesLayoutChange` unused here).
- `Slides`: `key`, `aria-label`, `aria-roledescription`, `preload=2`, `className`, `style` (CSS vars).
- `Slide`: `key`, `className`, `style` (`--lb-snug-ratio`).
- `Item`: `index`, `itemId`, `caption`, `aria-roledescription`, conditional `aria-label`.
- `Media`: `width`, `height`. `Zoom`: `maxZoom={6}`.
- `Close`: `aria-label`, children override. `ZoomIn`/`ZoomOut`: `aria-label`, children override.
- `ThumbnailStrip`: `className`; `ThumbnailStripTrack`: `aria-label`; `Thumbnail`: `key`, `index`; `Counter`: render fn `({current,total}) => …`; `Caption`: none.
- Never used: `Previous`, `Next`, `ThumbnailGroup`, `payload`, `handle`, `defaultOpen/open/value`, `itemIds` — exported for consumers.

---

## 3. photos-app — composition tree

**Page** `photos-app/page.tsx:11-13` → `<PhotosAppView />`; RTL route renders the same view with `dir="rtl"` (`photos-app-rtl/page.tsx`, same file).

**`PhotosAppView`** (`photos-app-view.tsx:86-250`):
```
div.min-h-screen.select-none
└─ Lightbox.Root  loop  dir={dir}  awaitImageDecode={false}
     scrollTriggerIntoView=[{onChange,instant},{onOpenComplete,instant}]
   ├─ div
   │   ├─ div[style view-transition-name: photos-toolbar]   sticky top-14 md:top-0 z-30
   │   │    flex items-center gap-3 border-b border-black/[0.06] bg-background px-4 py-2.5
   │   │    dark:border-white/[0.08]
   │   │    ├─ "Library"  text-[19px] font-bold leading-6 tracking-tight
   │   │    ├─ "48 Photos · July 2024"  text-[11px] font-medium leading-4 neutral-500
   │   │    └─ capsule gap-0.5 rounded-full bg-black/[0.05] p-0.5 dark:bg-white/[0.09]
   │   │        ├─ Minus  aria-label "Smaller photos"  h-7 w-7 rounded-full
   │   │        │    disabled when columns>=10 → columns+1
   │   │        └─ Plus   aria-label "Larger photos"   disabled when columns<=2 → columns-1
   │   └─ div.grid gap-0.5 [style gridTemplateColumns: repeat(columns,minmax(0,1fr));
   │        view-transition-name: photos-grid]
   │        └─ 48 × Trigger itemId="photo-i" class="relative block aspect-square
   │             cursor-pointer overflow-hidden bg-transparent p-0 md:scroll-mt-16" + triggerFocusClass
   │             └─ next/image ref=imageRef placeholder=blur sizes=`${round(100/columns)}vw`
   │                loading=lazy class="block size-full object-cover"
   │             (+ Heart 16px bottom-1.5 start-1.5 fill-white for i=0,15,24)
   └─ LightboxGallery items=48 ariaLabel="Library photos" backdrop="solid"
        renderItem=(item,i) => Zoom maxZoom=6 > Media width height
                                class="overflow-hidden rounded-none md:rounded-lg"
                                > next/image sizes=100vw priority draggable=false select-none
```
Items: `id:'photo-'+i`, `src=thumb=photo.image`, `alt:'Photo '+(i+1)`, `caption:'July '+((i%28)+1)+', 2024'` (38-44). 48 assets (`images.generated.ts` imports 0…47).

**Grid zoom** (`photos-app-view.tsx:90-108`): `zoomIn = columns−1` (fewer columns ⇒ larger photos), `zoomOut = columns+1`; clamp 2…10; no-op when unchanged. If `document.startViewTransition` missing or `prefers-reduced-motion: reduce` → set state directly; else `startViewTransition(() => flushSync(() => setColumns(next)))` (single crossfade of the named grid). Constants `MIN=2, MAX=10, DEFAULT=5` (52-54).

**RTL** (`photos-app-view.tsx:73-84`): on mount (layout effect), if `dir==='rtl'` set `documentElement.dir='rtl'`, restore previous value on unmount. Both `<html dir>` and `Root dir` are required (behavior vs paint).

**Viewer (shared `LightboxGallery`, defaults):** `preload=3`, `maxZoom=6`, `thumbnails='desktop'`, `zoomControls=true`, `pullToClose=true`, `slidesLayout='bleed'`, `layoutToggle=false`, `ssrSlideShift=false`, no overlay, no portalProps (`lightbox-chrome.tsx:267-340`). So:
```
Portal (document.body, no container override)
├─ Backdrop .lightbox-demo-backdrop + solid tone
│    class `lightbox-demo-backdrop bg-white dark:bg-black fixed inset-0`
└─ Content aria-label="Library photos" pullToClose class
     `lightbox-demo-content fixed inset-0 flex flex-col overscroll-contain outline-none`
     (bleed → no -snug; showStrip → no -solo)
   ├─ TooltipProvider delay=600
   │  └─ div.lightbox-demo-chrome-top.lightbox-demo-chrome-hide
   │       absolute end-3 top-[calc(0.75rem+safe)] z-30 flex gap-2
   │     ├─ div.lightboxChromeButtonGroup (hidden md:inline-flex, h-9)
   │     │   ├─ ZoomOut segment  aria-label="Zoom out" + tooltip "Zoom out"
   │     │   └─ ZoomIn  segment + divider  aria-label="Zoom in" + tooltip "Zoom in"
   │     └─ Close .lightboxChromeButton aria-label="Close" + tooltip "Close" (X 18px)
   ├─ Slides key="bleed" aria-label="Full-size images" aria-roledescription="carousel"
   │     preload=3 ssrSlideShift=false
   │     class "lightbox-demo-slides flex-1 gap-5 [--lightbox-ssr-slide-gap:1.25rem]
   │            md:gap-0 md:[--lightbox-ssr-slide-gap:0px] [&::-webkit-scrollbar]:hidden"
   │   ├─ 48 × Slide class "lightbox-demo-slide-pad h-full"
   │   │     → Item index itemId caption aria-roledescription="slide" (no aria-label: strip present)
   │   │       → renderItem: Zoom maxZoom=6 → Media width height
   │   │            class "overflow-hidden rounded-none md:rounded-lg"
   │   │            → next/image sizes=100vw priority draggable=false select-none
   │   └─ StripDock (preset `dir!=='rtl'`) div
   │        "lightbox-demo-strip-dock lightbox-demo-chrome-hide lightbox-demo-zoom-hide hidden md:block"
   │        → ThumbnailStrip "pointer-events-auto lightbox-demo-thumbnail-strip hidden md:block"
   │          → ThumbnailStripTrack aria-label="Photo thumbnails"
   │             → 48 × Thumbnail index + next/image thumb sizes=144px placeholder=blur
   │          → span.lightbox-demo-thumbnail-strip-indicator[aria-hidden]
   └─ ChromeBottom class "lightbox-demo-chrome-bottom lightbox-demo-chrome-hide
        pointer-events-none absolute inset-x-0 bottom-0 z-30 flex flex-col items-center px-3"
        docked: "pb-[calc(6.875rem+safe-bottom)]"   (undocked: "gap-3 pb-[calc(1rem+safe-bottom)]")
      └─ div "flex max-w-full flex-col items-center text-center"
         ├─ Caption "block max-w-full truncate text-[13px] font-medium leading-tight
         │            text-neutral-900 dark:text-neutral-50"
         └─ Counter "text-[11px] leading-tight tabular-nums text-neutral-500
                     dark:text-neutral-400 md:sr-only"  → `${current} of ${total}`
```

**Concrete styling, docs skin** (identical numbers to the preset, different var names):
- `--lightbox-inset-top/bottom = calc(4rem + safe)` mobile; `md` top `4.5rem`, bottom `8.625rem`, inline `3rem`; `-strip-always` and `-solo` variants adjust bottom (`chrome-insets.css:6-48`).
- Slide pad = those three vars; bleed slide `flex:0 0 100%; min-width:100%`; snug (unused here) width formula with `--lightbox-snug-ratio*` and `--lightbox-snug-gap:1.25rem` (`chrome-insets.css:79-106`, `snug-slides.css:11-64`).
- Backdrop open/close: `opacity 0 → calc(1 − pull·0.6)` on `[data-open]`; transition `var(--lightbox-pull-snap-duration, var(--lightbox-vt-duration,360ms)) var(--lightbox-pull-snap-easing, var(--ease-out-expo))`; `[data-pulling]{transition:none}`; `@starting-style` 0 (`open-close.css:10-44`, `pull-progress.css:10-17`). `--ease-out-expo: cubic-bezier(0.16,1,0.3,1)` (`motion.css:7`).
- Content `opacity 0 → 1` on `[data-open]`, transition `opacity var(--lightbox-vt-duration,360ms) var(--ease-out-expo)`; starting-style 0 (`open-close.css:28-44`).
- Solid backdrop (photos-app) = opaque `#fff` / dark `#000`, **no** scrim translucency (scrim = `rgb(255 255 255/0.9)` / dark `rgb(0 0 0/0.9)`, `pull-progress.css:132-139`).
- Gesture chrome: same 200 ms opacity / 0 s-delayed visibility recipe, `transition:none` on `[data-pull-dismissing]` (`pull-progress.css:56-83`).
- Zoomed: `.lightbox-demo-slides` `z-index:10`; bottom band `z-index:0`; strip dock `z-index:0`; below 768 the top chrome is also hidden (`pull-progress.css:85-116`, `thumbnail-strip-scroll-link.css:31-34`). `.lightbox-demo-zoom-hide` = hidden while zoomed (none active here because `layoutToggle=false`; zoom/close stay visible).
- Strip: `--lightbox-demo-thumb-h:4.5rem`, fade 40px, same mask (alphas .156/.5/.844 at 25/50/75 %); `padding-block:0.3125rem`; track `gap:0.625rem`; tab `72×72`, radius 8px; indicator 82×82, radius 11px, 2px border; strip `opacity:0` until `[data-positioned]`, then `opacity:1` with `200ms ease-out` (`thumbnail-strip-scroll-link.css:95-142`).
- Control pill: 36×36, radius 9999, border `black/20`, bg `white/55`, the same 3-part shadow, `backdrop-blur: 2xl (40px) + saturate 150`, `transition 150ms ease-out` on background-color/box-shadow/transform/opacity/color, hover overlay black 5 %, active `scale(.96)` + 9 %, disabled `pointer-events-none; opacity:.3` (tooltips suppressed while disabled — deliberate) (`lightbox-chrome.tsx:49-70`). Capsule & segments identical values plus tooltip semantics; segments are `w-9` (36px) with `inset-y-[22%]` divider (`81-110`).
- Caption 13 px / leading-tight / 500; counter 11 px / tabular-nums, `md:sr-only` (`lightbox-chrome.tsx:605-615`).
- Tooltip delay 600 ms for the first tooltip in the group, then instant across siblings (`lightbox-chrome.tsx:406`).
- Top chrome uses `z-30` here (preset: `z-3`), `end-3` (12 px), `top: calc(0.75rem + safe)`.

**Props used per part (photos-app):** `Root {loop, dir, scrollTriggerIntoView, awaitImageDecode}`; `Portal {}`; `Backdrop {className}`; `Content {aria-label, pullToClose, className}`; `Slides {key, aria-label, aria-roledescription, preload, ssrSlideShift, className}`; `Slide {key, className}` (no style: bleed); `Item {index, itemId, caption, aria-roledescription}`; `Zoom {maxZoom}`; `Media {width, height, className}`; `ThumbnailStrip {className}`; `ThumbnailStripTrack {aria-label}`; `Thumbnail {index, key}`; `ZoomOut/ZoomIn {className, aria-label}`; `Close {className, aria-label}`; `Caption {className}`; `Counter {className, children render fn}`; `Trigger {itemId, className, render children → imageRef}`. Unused: `Previous`, `Next`, `ThumbnailGroup`, `crossfade`, `morphRef`, `slidesLayout` override, `layoutToggle`.

---

## 4. Differences vs homepage hero (`_components/landing-demo.tsx`, rendered at `app/page.tsx:82`)

| aspect | photos-app | homepage hero (`LandingDemo`) |
|---|---|---|
| Root | `loop`, `dir`, `awaitImageDecode=false`, `scrollTriggerIntoView` instant ×2 | `morphTo="closest"`, `awaitImageDecode=false`, same `scrollTriggerIntoView`, plus `onOpenChange`/`onOpenChangeComplete` pausing the testimonial glass canvas (205-232). `loop` false, `dir` unset |
| Triggers | 48, `aspect-square`, CSS `grid` with dynamic `repeat(columns,…)` + `gap-0.5`, VT name `photos-grid` | 12 masonry tiles in `columns-3 gap-2 md:columns-4 md:gap-3`; explicit per-tile `aspect-*` + `break-before-column` classes; `mb-2 md:mb-3`, `scroll-my-12`, `rounded-lg md:rounded-xl`, inner `<span class=grid>` with 0.5px inset `::after` (233-284) |
| +N overlay | none (album grid in the preset demo has `+8`, `bg-black/50`) | last tile = `+2` stack, `crossfade="both"`, `aria-label="Show 2 more photos"`, scrim `bg-black/35` with `text-3xl md:text-4xl` (242-279) |
| Viewer | `backdrop="solid"`, `slidesLayout` default **bleed**, thumbnails **desktop**, no legit layout toggle | `backdrop="solid"`, `slidesLayout="snug"`, `layoutToggle`, `thumbnails="always"` (287-294) ⇒ strip on mobile, bottom inset `8.625rem` at all widths (`chrome-insets.css:35-37`) |
| Item count / hidden items | 48 all with triggers | 14 items, 12 triggers; hidden 2 rely on `morphTo="closest"` and `destinationBlur` |
| Chrome | no tooltips wrapping? yes — tooltips present; toolbar sticky above grid | same shared chrome, no page toolbar |
| Backdrop tone | opaque white/black | opaque white/black (same) |

**Docs hero (`(docs)/docs/lightbox/hero-demo.tsx:16-42`)** differs from both: `Root` with **no props** (loop false, `morphTo='active'`, `awaitImageDecode` default = wait ≤ ~200 ms), 3 square triggers in `grid max-w-md grid-cols-3 gap-2`, and `LightboxGallery` all defaults → **scrim** backdrop (`rgb(255 255 255/0.9)` / dark `rgb(0 0 0/0.9)`), bleed, desktop-only strip, `preload=3`, `maxZoom=6`; no layout toggle.

---

## 5. Native/Rune port flags

- `position:sticky` strip dock inside the scroll container (wheel/trackpad chaining) — observable: wheel over the thumbnail strip scrolls the slide track; dock must scroll away vertically with content while staying pinned horizontally (`thumbnail-strip-scroll-link.css:9-29`).
- RTL branch: strip dock disabled when `ctx.dir === 'rtl'` (WebKit sticky-in-RTL bug) → strip rendered in the bottom band instead; only observable as strip position, never as missing strip (`css/lightbox.tsx:242-258`).
- `100cqw/100cqh` container-query units on the Slides scrollport for snug width/spacers; `@starting-style` for first-frame fade; `:has()` for zoomed active slide z-order; `backdrop-filter blur(40px) saturate(1.5)`; `mask-image` gradient edge fade; CSS `scroll-snap`/`scroll-initial-target` (library-owned) — in Rune these become explicit sizes, a one-frame opacity ramp from 0, a z-order flag, an approximated blur (blur radius 40 px, saturation 1.5) and a gradient alpha mask with the exact stops above.
- local `storage` keys: preset `ramka-lightbox-slides-layout`; docs chrome `ramka-docs-slides-layout` (values `snug|bleed`), read guarded.
- `scrollTriggerIntoView: [{onChange,'instant'},{onOpenComplete,'instant'}]` means the page repositions the (hidden-behind-opaque-backdrop) trigger instantly on every slide change and after open completes, so the close morph always lands on an on-screen tile — no visible scroll.