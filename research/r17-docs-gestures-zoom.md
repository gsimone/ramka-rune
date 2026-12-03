# ramka — documented behaviour (acceptance checklist)

Path key (all absolute): docs pages under `/Users/gsimone/Projects/ramka-rune/reference/ramka/apps/docs/app/(docs)/docs/lightbox/` — **G**=gestures/page.tsx, **Z**=zoom/page.tsx, **VT**=view-transitions/page.tsx, **SL**=state-lifecycle/page.tsx, **C**=composition/page.tsx, **R**=rtl/page.tsx, **API**=api/page.tsx. **GEN**=`/Users/gsimone/Projects/ramka-rune/reference/ramka/apps/docs/app/_content/lightbox/api/generated.ts`, **META**=`…/_content/lightbox/api/meta.ts`. Library (`followed for constants the docs only describe qualitatively`): **UPS**=`/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/use-pull-to-dismiss.ts`, **VTT**=`…/vt-timing.ts`, **PM**=`…/pull-math.ts`, **MTH**=`…/morph-target-hide.ts`.

## 1. Prop defaults (API reference is authoritative)

| Part | Prop | Type | Default | Cite |
|---|---|---|---|---|
| Root | defaultOpen | boolean | `false` | GEN:27-31 |
| Root | open / onOpenChange | boolean / cb | uncontrolled; cb fires **immediately**, before enter/exit motion | GEN:33-41, SL:67-68 |
| Root | onOpenChangeComplete | cb | fires after motion settles (`true` open, `false` close) | GEN:43-46, SL:68-69 |
| Root | defaultValue | string | first item's itemId | GEN:48-52 |
| Root | value / onValueChange | itemId / `(value, {index, source})` | — | GEN:54-62 |
| Root | itemIds | readonly string[] | — (SSR/paint + required by VirtualSlides; ignored once items mount) | GEN:64-67, C:236-241 |
| Root | loop | boolean | `false` | GEN:69-73 |
| Root | dir | TextDirection | `'ltr'` **behaviour**; no `dir` attribute written when omitted | GEN:75-79 |
| Root | viewTransition | boolean \| preset | `true` | GEN:81-85, VT:46-50 |
| Root | scrollTriggerIntoView | option \| option[] | `null` | GEN:87-91 |
| Root | morphTo | `'active'\|'origin'\|'closest'` | `'active'` | GEN:93-97 |
| Root | awaitImageDecode | boolean \| number | `true` (~200 ms cap) | GEN:99-103 |
| Root | defaultPayload, onBeforeOpen, onBeforeClose | — | unset | GEN:22-25,105-113 |
| Trigger | itemId | string | **required** | GEN:117-121 |
| Trigger | overflowItemIds | readonly string[] | — | GEN:123-126 |
| Trigger | payload | Payload | — (required if handle declares payload) | GEN:128-131 |
| Trigger | crossfade | `'open'\|'close'\|'both'` | omit = hard cut | GEN:138-141 |
| Content | pullToClose | boolean | `true` | GEN:179-183 |
| Portal | container | PortalContainer | `document.body` (`null` = render in place) | GEN:155-159 |
| Portal | keepMounted | boolean | `false` (parked: `visibility:hidden; pointer-events:none`, inert) | GEN:161-165 |
| Slides | preload | number | `1` | GEN:259-263 |
| Slides | ssrSlideShift | boolean | `false` | GEN:265-269 |
| VirtualSlides | preload / overscan | number | `1` / `2` | GEN:278-288 |
| VirtualSlides | children | `(index, itemId) => ReactNode` | required; needs Root `itemIds`; uniform scrollport-wide slides; `ssrSlideShift` unsupported | GEN:290-294, META:226 |
| Counter | children | `({current,total}) => ReactNode` | renders `"1 / 12"` | GEN:317-321 |
| Zoom | minZoom | number | `1` | GEN:392-396 |
| Zoom | maxZoom | number | auto: first `<img>` natural px ÷ container; fallback **4** | GEN:398-402 |
| Zoom | zoomStep | number | `2` | GEN:404-408 |
| Zoom | scrollToZoom | boolean | `false` | GEN:410-414 |
| Zoom | wheelSensitivity | number | `100` | GEN:416-420 |
| Zoom | keyboardPanDistance | number | `50` (px per keypress) | GEN:422-426 |
| Zoom | doubleClickDelay | number | `300` ms | GEN:428-432 |
| ThumbnailStrip | scrubOnSelect | boolean | `true` | GEN:363-366 |
| ThumbnailStrip | wrapSelectCommit | `(commit, slides, index) => void` | invokes `commit` immediately | GEN:368-371 |
| CSPProvider | nonce | string | — | GEN:460-463 |
| handle | open(itemId?, {payload}?), close(), goTo(itemId), isOpen | — | `open()` with no id = current item; call only from event/effect | GEN:506-527 |
| Zoom ref | zoom, maxZoom, offsetX, offsetY, zoomIn(), zoomOut(), zoomTo(target,{rapid,dx,dy}), reset(rapid?) | — | — | GEN:528-569 |

NavigationSource = `'trigger' | 'keyboard' | 'thumbnail' | 'button' | 'scroll' | 'imperative'` (API:147-159); handle open/goTo ⇒ `imperative`; scroll-driven Slides ⇒ `scroll` (API:156-158, C:58-60).
LightboxCrossfade = `'open' | 'close' | 'both'` (API:160-168).

## 2. Pull-to-dismiss (Content; Stage if present)

- Touch drag-down and trackpad wheel both pull; surface **scales** while pulling and publishes `data-pulling` / `data-pull-dismissing` + `--lightbox-pull-progress` (0→1) (G:47-52).
- Hit target = Stage-wide, or Content if Stage omitted. Letterbox / empty Stage area starts a pull. Interactive controls (buttons, links, inputs, `[data-ramka-no-pull]`) keep their press. Side panels **outside** Stage never start a pull (G:53-59, META:125).
- Disabled while zoomed > 1× **and** while Slides is scrolling, until `scrollend` (G:60-63). `data-zooming` (during pinch) also blocks it (GEN:628-630).
- Backdrop optional; pull works with no Backdrop; if present nest it inside Portal beside Content (G:64-67).
- Released **short of threshold** ⇒ springs back; for the spring's duration the lib publishes `--lightbox-pull-snap-duration` / `--lightbox-pull-snap-easing` so consumer opacity/blur transitions ride the same curve (G:75-81, GEN:906-913, 920-933).
- Crossed threshold ⇒ dismiss animation runs under `data-pull-dismissing`; `data-pulling` is dropped on release, `data-pull-snapping` latches the park phase so chrome can transition (GEN:616-626, 656-662).
- `--lightbox-pull-progress`: `0` rest → `1` at dismiss threshold, clamped (GEN:902-905, PM:28-30). Backdrop scales/mirrors the sameness (GEN:920-933).
- Source constants the docs only name as “threshold” (UPS:24-41): direction lock **6 px**; dismiss distance **100 px**; dismiss velocity **400 px/s**; snap duration **270 ms**; snap damping **1** (critically damped); settle **7.5**; max snap velocity **2.5**; surface min scale **0.85**; velocity samples **5**; snap easing fallback `cubic-bezier(0.33,1,0.68,1)` (UPS:36). Wheel-pull stream: idle end **90 ms**, stream gap **50 ms**, min events **3**, cross-axis ratio **2**, cross-axis floor **4 px** (UPS:597-610).
- Demo-only (do **not** port as library): backdrop open opacity `calc(1 − progress*0.6)` and `transition:none` while `[data-pulling]` — `open-close.css` / `pull-progress.css` under `apps/docs/app/lightbox-demo/`.
- Other pull-adjacent data: `--lightbox-zoom-progress` 0 at 1× → 1 once zoom has risen 1× above min (2× when min=1), from the *visual* scale, cleared at rest (GEN:914-917).

## 3. Zoom & pan

Desktop (Z:64-77, 238-273):
- Trackpad pinch: focal at cursor; Safari `GestureEvent`, Chrome/FF via `ctrlKey`+wheel; **elastic past bounds, snaps back**.
- Ctrl/⌘+wheel: focal at cursor; **hard-clamped** at min/max (not rubber-band).
- Bare wheel: off by default (`scrollToZoom=false`) — no-op at 1×, **pans** when zoomed (uses deltaX/deltaY) (Z:68,71).
- Double-click: toggles zoom focal at cursor, `doubleClickDelay` 300 ms window.
- Drag pan: grab/grabbing cursor (inline style wins over consumer cursor once scaled), elastic + momentum.
- Buttons: `zoomStep` ×2, focal at **centre**, not cursor (Z:72, 268-273).
- Keyboard: `+` `=` zoom in, `−` `_` zoom out, `0` reset; arrows pan **50 px** when zoomed (Z:73-74, GEN:404-426).
- Max zoom: auto-cap to image native resolution; fallback 4× (Z:75).
- At 1×: no zoom-in affordance from the library; `data-zoom` present only while >1× (Z:76, 389-396).

Touch (Z:97-108, 336-374):
- Pinch: focal at pinch midpoint, image glued to centroid (pinch+pan together); elastic past bounds; snaps back with **haptic tick**.
- Double-tap: toggles, focal at tap; commit **deferred to pointerup** so a flick never misfires.
- 1-finger pan (zoomed): elastic, velocity tracked.
- 2-finger pan (zoomed): centroid pans immediately; zoom frozen until fingers actually pinch (iOS recognizer slop); then scale rebases so jitter never pops.
- Release with velocity: momentum pan, decelerates, clamps to bounds.
- Swipe L/R navigates **only at 1×**; swipe down = pull-to-dismiss, blocked >1×.
- `touch-action`: `none` when zoomed, `pan-x pan-y` at 1×.
- Native page pinch-zoom suppressed while Content is mounted (also G:171-174).
- Zoom level **persists** after release; Instagram-style pinch-to-peek is explicitly *not* the default (Z:367-372).

Delegation & chrome: `ZoomIn`/`ZoomOut` outside Zoom act on the **active** slide via Root's active-zoom bridge (G:106-111); Content reflects `data-zooming` / `data-zoomed` (the latter “held through zoom-out animation”, GEN:628-633). Zoom fills host, is `container-type: size`, does **not** set overflow (META:374-377). Zoom data: `data-zoom` (>1), `data-dragging` (pointer pan) (GEN:835-848).

## 4. Keyboard ownership (Content is the authority while open)

- `Esc` ⇒ close.
- Arrow keys ⇒ pan when zoomed, otherwise previous/next.
- `+` / `−` / `0` ⇒ zoom in / out / reset on the active Zoom.
- **Unmodified keys only** for image zoom: ⌘/Ctrl + `+ - 0` and other modified combos are left to the browser so page zoom (WCAG 1.4.4) still works (G:115-170, META:105).
- With Stage mounted, arrows/Home/End, unmodified zoom keys, pinch/ctrl+wheel and pull are scoped to Stage; without Stage, Content is the stage (C:154-171, META:104-125). C:166-168 adds `Home`/`End` gallery navigation to the Stage-scoped set.
- Focus trapped in the dialog; closing restores focus to the opening Trigger (G:171-174).
- WCAG notes: 2.5.1 pass (double-tap + buttons), 2.1.1 pass, 2.5.7 **partial** (no non-drag single-pointer pan; keyboard does not satisfy it), 2.5.8 consumer; target ≥24 px, 44 px touch norm (Z:111-173, 453-462).

## 5. Interaction matrix (G:189-212)

| State | Pull | Zoom chrome/buttons | Prev/Next |
|---|---|---|---|
| Idle, zoom=1 | allowed | allowed | allowed |
| Zoomed >1 | blocked | allowed | arrows pan; buttons still navigate |
| Slides flinging | blocked | blocked | blocked until settle |
| Pulling | active | should idle | should idle |

## 6. View transitions / morph

- On by default; clicking a Trigger morphs in, close morphs back; morph engine loads on first use — `false` skips the download (VT:46-50, GEN:81-85).
- Fallback = **plain fade** when unsupported, `prefers-reduced-motion`, or low-end device (VT:40-41, GEN:84).
- Presets (VT:304-318; exact curves VTT:151-167): `"default"` = **360 ms**, `cubic-bezier(0.44,0.58,0,1)`; `"snappy"` = **340 ms**, `cubic-bezier(0.38,0.66,0,1)`; `"relaxed"` = **400 ms**, `cubic-bezier(0.48,0.5,0,1)`; `"spring"` = **450 ms**, critically damped `protectedSpring(1, 0.22, 0.08)`, CSS approximation `cubic-bezier(0.22,1,0.36,1)`. `true` and unknown strings ⇒ default (VTT:173-179). Close dissolve easing always `cubic-bezier(0.22,0,0.35,1)` (VTT:120); root fade always `cubic-bezier(0.16,1,0.3,1)` (VTT:114).
- One clock: preset duration drives morph + crossfade + root fade; published on `--lightbox-vt-duration`, `--lightbox-vt-easing`, `--lightbox-vt-root-easing` **always on the Portal host** and, during a morph, on `documentElement` with `data-ramka-vt-preset` (VT:327-336). Consumer must not set them.
- `crossfade` (VT:106-141): omit ⇒ hard cut, `data-ramka-crossfade` unset; `both` dissolves open+close; `open`/`close` one direction. Sets `data-crossfade` on Trigger and `data-ramka-crossfade` on `<html>`.
- Structural rule: snapshots are `object-fit: cover` and hard-cut by default; dissolving uses UA fade + `plus-lighter` + `object-fit: fill` on a **shorter** window than the size settle; open dissolve uses the morph ease-out; close uses the complementary close easing (VT:358-367, GEN:970-981).
- `morphTo` (VT:143-163, GEN:93-97): `active` (default; no morph if item has no trigger), `origin` (always the opening trigger), `closest` (active item's trigger else nearest registered trigger). `overflowItemIds` makes a curated +N tile receive the close morph for the listed ids; an item's own trigger always wins (VT:167-195).
- `scrollTriggerIntoView` (VT:197-240, GEN:87-91): single option or array; moments `onChange` (preemptive, respects `morphTo`), `onOpenComplete` (invisible while open; `behavior:'instant'` recommended), `onClose` (before the close morph, visible jump). `behavior` default `smooth`, `block`/`inline` default `nearest`; `inline:'center'` for variable-width strips. `reveal` handles unmounted (virtualized) triggers; on `onClose` return a Promise to make close wait or `false` to skip.
- Open ordering (SL:82-97): *prepare (mount hidden) → optional image decode (cap ~200 ms default, or numeric ms; whichever first) → optional `onBeforeOpen` (may return Promise; no library cap; `ctx.signal` aborts if superseded) → `startViewTransition`*. Non-image destinations: `awaitImageDecode={false}` + wait in `onBeforeOpen`.
- `onBeforeClose`: synchronous at close start, **before** the old snapshot; cannot delay close (return ignored); `onOpenChange(false)` runs inside the transition callback, i.e. too late (SL:100-108, GEN:110-113).
- Programmatic `handle.open(itemId)` morphs from that item's **mounted** Trigger; without one it falls back to the fade path (VT:242-252). Trigger clicks always morph.
- Injected CSS (VT:340-386): one stylesheet at the **start of `<head>`** on first Root mount, so consumer styles override without `!important`. Name isolation runs always; **everything else gated under `prefers-reduced-motion: no-preference`**. Morph group interpolates clipping + border-radius (radius read from trigger and item). Root snapshot kept as a **single** root group. `[data-morph-target]` gets `opacity:0` with a **200 ms** fade-back (`cubic-bezier(0.16,1,0.3,1)`), disabled during the transition so it can't be captured mid-flight (MTH:36).
- Styling contract: `data-ramka-view-transition` = `opening|closing`; `--lightbox-morph-old/new-opacity` (hard-cut path: new = 1 on open, 0 on close); Trigger `data-morph-target`, Item `data-skip-fade` (VT:262-288, GEN:870-887, 957-965). `data-ramka-vt-isolate` only when foreign `view-transition-name`s exist (GEN:883-886).
- Lifecycle for consumer CSS: Content/Backdrop stay **mounted** through exit animations; may be `visibility:hidden` while a VT open prepares; prefer `onOpenChangeComplete` for post-motion work (VT:387-396).

## 7. State & lifecycle

- Controlled `open`/`onOpenChange`, `value`/`onValueChange`; uncontrolled `defaultOpen`/`defaultValue` (SL:37-47, GEN:27-52). `value` is the active Item's `itemId`; `onValueChange` also passes `details.index` (SL:43-46).
- `createHandle()`: pass same handle to detached Triggers and Root; `open(itemId)` morphs from that item's Trigger; `goTo(itemId)` navigates **without opening** (SL:53-63, GEN:506-527).
- Callbacks: `onOpenChange` immediate (URL sync), `onOpenChangeComplete` after settle (cleanup/focus), `onValueChange(itemId, {index, source})` (SL:65-80).
- SSR: items register in effects (never during SSR); pass Root `itemIds` in viewer order so counter/caption/slide position paint right before hydration; prop ignored after mount (C:236-241, GEN:64-67). Root `defaultPayload` pairs with `defaultValue` for deep links (GEN:22-25).
- `defaultValue` = first item.

## 8. Composition / layout promises

- `Slides`: horizontal snap carousel wired to active item; emits `role="group"`; consumer supplies translated `aria-roledescription="carousel"` + `aria-label` (META:206-220). Index geometry via `offsetLeft`/`offsetWidth`; navigation locked during user flings (META:209).
- `Slide` bakes **only** `scroll-snap-align: center` + `scroll-snap-stop: always` (C:81-84); width is consumer CSS (`flex:0 0 100%; min-width:100%` for full-bleed, C:84-100).
- Nesting: Item (and Zoom) **inside** Slide; pull transforms the item, not the snap box (C:47-51). Slide boxes always mounted; `preload` gates only Item content (C:42-45, GEN:259-263).
- Item render-prop: `active` = current item; `visible` = inside preload window (lightweight prefetch only) (C:62-66). Scroll-driven changes report `source:'scroll'` (C:57-60).
- `Media` fit-box: `min(100cqw, 100cqh × w/h)` + `aspect-ratio: w/h`; used with Zoom's `container-type:size`; dims from props or child `<img>` `width`/`height`; `display:grid` so direct img/video fill the box; radius on Media (morph target) (C:131-144, META:190-198).
- `Thumbnail`: registers by `index`, matching the Item at that position (C:211-213). `ThumbnailStrip`: always centres active thumb on midline; Slides→track sync via native `ScrollTimeline` + WAAPI, JS scroll→transform fallback when unavailable; discrete nav scrubs on `DocumentTimeline` (scrubOnSelect); `--lightbox-thumbnail-strip-travel` = `-(count-1)*step` for uniform thumbs (META:342-360, GEN:946-951).
- `itemCount` is derived from registered items; indices need not be contiguous but Counter, loop edges and preload distance use the count — prefer dense `0…n-1` (C:228-235).
- ARIA: Content is `role="dialog"` `aria-modal`, needs `aria-label`/`aria-labelledby` (dev warning) (META:104-105); Item is `tabpanel` wired to its Thumbnail when ThumbnailGroup exists, else `group` requiring consumer `aria-roledescription="slide"` + position label; caption does not name it (META:174-183, R:200-229). Thumbnails become the tabs naming items (R:226-229). Counter is an `aria-live` region (META:282-285).
- Stacking: `isolation:isolate` on app root; `keepMounted` needs consumer z-index on Portal host; document order keeps Backdrop under Content (C:213-218).

## 9. RTL

- `dir="rtl"` on Root is the whole setup; written to the **Portal host** as `dir`, so CSS follows across `document.body`; also scopes one RTL viewer in an LTR page (R:88-108, GEN:75-79).
- If whole app is RTL and prop omitted: nothing written, layout inherits, but **behaviour stays `'ltr'`** ⇒ wrong index↔scroll mapping (marker drifts from visible slide); dev-mode warning (R:110-124).
- Mirrored: slide order & scroll (index 0 at inline-start/right), horizontal arrows (`ArrowLeft` **advances**), ThumbnailStrip track/padding/indicator, Previous/Next positions, morph geometry (it measures trigger and slide) (R:33-74).
- Not mirrored: `Home`/`End` (positions, not sides), zoomed panning (ArrowRight pans right), pull-to-dismiss (R:44-68, 126-131).
- Imperative/item order never mirrors: same `itemId` in both directions; `index` 3 is still the fourth item; same for `value`/`onValueChange` (R:155-171).
- Consumer duties: logical properties; mirror directional glyphs via `.nav:dir(rtl) svg{transform:scaleX(-1)}`; safe-area insets are physical; Counter needs `direction:ltr; unicode-bidi:isolate` or `1 / 7` reorders to `7 / 1` (R:174-198). Library ships **zero** strings — all labels/roledescriptions are consumer-provided (R:200-229).

## 10. Data attributes & CSS vars (contract to reproduce)

Content: `data-ramka-content`, `data-open`, `data-closed`, `data-pulling`, `data-pull-snapping`, `data-pull-dismissing`, `data-zooming`, `data-zoomed` (GEN:602-635). Vars: `--lightbox-pull-progress`, `--lightbox-pull-snap-duration`, `--lightbox-pull-snap-easing`, `--lightbox-zoom-progress` (GEN:901-918). Backdrop mirrors `data-open/closed/pulling/pull-snapping` + same pull vars (GEN:642-663, 920-933).
Trigger: `data-ramka-trigger`, `data-popup-open` (only the opening trigger; click or the trigger the handle morphed from), `data-active`, `data-morph-target` (may be a descendant when `morphRef` is used), `data-crossfade` (GEN:574-595).
Stage `data-ramka-stage`; Portal `data-ramka-portal`; Slides `data-ramka-slides`, `data-active-index`, `data-direction` (`forward|backward`), `data-orientation` = always `horizontal`, `data-ssr-shift` (GEN:596-601, 636-641, 710-749). Item `data-ramka-item`, `data-active`, `data-index`, `data-skip-fade`, `data-ssr-active` (server-only) (GEN:670-691). Media `data-ramka-media`, `data-placeholder`, `data-width`, `data-height` (GEN:692-709). Previous/Next `data-disabled`; ZoomIn/Out `data-disabled` (GEN:756-775, 849-868). Caption `data-has-caption` (GEN:782-791). ThumbnailStrip `data-scrubbing`, `data-positioned` (absent in SSR HTML — hide strip until it lands) (GEN:816-833).

## 11. Browser-specific → native equivalents

| Web mechanism | Documented observable | Native need |
|---|---|---|
| CSS scroll-snap (`scroll-snap-align:center`, `scroll-snap-stop:always`) + native momentum | horizontal fling between slides, one-slide-at-a-time stops, `scrollend` locks pull/zoom/nav (G:60-63, C:81-84) | implement snap physics + a settle signal equivalent to `scrollend` |
| `touch-action: none / pan-x pan-y` | gesture arbitration at 1× vs zoomed (Z:105) | route pointers by zoom state; no browser gesture stealing |
| View Transitions (`startViewTransition`, `::view-transition-*`, `plus-lighter`) | one morph group from trigger rect/radius to item rect/radius; single root cross-fade; snapshots hidden | animate a GPU layer between two rects; composite cross-fade additively |
| `documentElement` attributes during morph | `data-ramka-view-transition`, `data-ramka-crossfade`, `data-ramka-vt-preset`, `--lightbox-vt-*` cleared at end (VT:262-288) | app-level state exposed for theming; must clear exactly at transition end |
| `@starting-style` | first-frame opacity 0 for backdrop/content (demo CSS only) | set initial opacity explicitly on mount |
| `:dir()` / logical properties | RTL mirroring of chrome | direction flag in layout |
| `scroll-initial-target` / SSR slide transform | SSR-open paints active slide at offset 0 before hydration (GEN:688-690, 728-731) | first-frame scroll offset computed synchronously |
| Container queries (`container-type:size`, `cqw/cqh`) | Media fit-box before pixels load (C:132-141) | layout constraint solver for inscribed box |
| Native page pinch-zoom suppression | page pinch disabled while Content mounted (G:171-174, Z:106) | ignore multi-touch/OS magnification in dialog |
| Haptics | light tick on zoom snap-back (Z:98,107) | platform haptic API, fire once per snap-back |
| WAAPI + `ScrollTimeline` thumbnail link | track translateX follows scroll continuously, scrub on discrete nav (META:342-360) | scroll-offset → translate mapping, no per-frame React state |

Acceptance invariants worth asserting: pull threshold/publish semantics with the `data-pull-snapping` latch; pull blocked by zoom>1 and any in-flight slide scroll; `--lightbox-pull-progress` reaching exactly 1 at the dismiss point; zoom clamp hard for wheel vs elastic for pinch; double-tap commit on pointerup (not pointerdown); maxZoom = native-res else 4; `scrollToZoom` false ⇒ bare wheel no-op at 1×, pan when zoomed; keyboard `+ − 0` and arrows 50 px; modified combos never intercepted; focus restore to the opening Trigger; morph presets 360/340/400/450 ms with the beziers above and the single shared clock; `awaitImageDecode` 200 ms cap; `onBeforeClose` before snapshot and non-delayable; `morphTo` resolution incl. `overflowItemIds`; RTL mirrors navigation/arrows/strip but not Home/End/pan/pull; counter/ARIA all consumer-supplied.