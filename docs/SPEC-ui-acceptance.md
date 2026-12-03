# SPEC — UI, keyboard/a11y, thumbnails, homepage demo, public API, acceptance tests

Status: normative. Scope: everything in ramka's lightbox that a user can *see, focus, press or hear* outside the core gesture/morph engines — keyboard ownership, focus management and ARIA, chrome buttons, counter and caption, the thumbnail strip, the exact visual/interaction spec of the https://ramka.dev homepage gallery, the public part/prop surface, and the acceptance-test suite ported from ramka's Playwright e2e specs (plus source-derived tests for the areas above).

Companion specs in `docs/› own the carousel scroll physics (scroll-snap, fling, settle), the zoom/pan engine, pull-to-dismiss and the open/close morph. This spec references them where behaviour crosses over and restates only the numbers that the tests below assert.

Contents: §1 state contract (UI-001–006) · §2 keyboard (UI-100–112) · §3 focus (UI-200–210) · §4 ARIA (UI-300–308) · §5 buttons & dismissal (UI-400–406) · §6 counter/caption (UI-450–452) · §7 thumbnail strip (UI-500–515) · §8 homepage demo (UI-600–630) · §9 browser-emulated (UI-700–716, UI-790) · §10 public API (UI-800–804) · §11 SKIP · §12 acceptance tests (AT-E/K/F/A/B/C/T/H) · Appendix A corrections.

## 0. Conventions

- **MUST / SHOULD / MAY** are used in the RFC 2119 sense. Every numbered requirement (`UI-nnn›) is a MUST unless it says otherwise.
- **Citations.** Paths are relative to `reference/ramka/›. Prefixes: `L/› = `packages/ramka/src/lightbox/›, `D/› = `apps/docs/app/›, `DC/› = `apps/docs/components/›, `E/› = `e2e/›. `file:12-34› means lines 12–34 of that file at the pinned checkout. Where source and research reports disagree, source wins (see Appendix A).
- **Tags.**
  - `[LIB]› — library behaviour; belongs in the reusable crate.
  - `[DEMO]› — homepage-skin behaviour (docs CSS/TSX, not library); belongs in the demo app.
  - `[BROWSER-EMULATED]› — ramka gets this from the browser for free; the port must implement the stated observable behaviour itself. Each carries best-known parameters and a validation method (§9).
  - `[VERIFY-LIVE]› — the number is derived from source + engine knowledge but not proven by a ramka test; confirm against https://ramka.dev (procedure in UI-790) before freezing.
- **Units.** Lengths are CSS px = logical points (1 rem = 16 px). Times in ms. Easings are CSS `cubic-bezier(x1, y1, x2, y2)›; CSS keywords map to: `ease› = (0.25, 0.1, 0.25, 1), `ease-out› (Tailwind) = (0, 0, 0.2, 1), `ease-in-out› = (0.42, 0, 0.58, 1), `linear›.
- **md breakpoint.** "≥md" means viewport width ≥ 768 px (Tailwind v4 `--breakpoint-md: 48rem›, media `(min-width: 768px)›); "<md" means ≤ 767 px.
- **Inline/physical.** "inline" positions are measured from the reading-direction start edge and always grow with index; "physical" is screen x. Only two places flip sign: `inlineAxisSign(dir)› = +1 LTR / −1 RTL and `inlineTrackTranslateX(travel, dir) = −travel·sign› (`L/lightbox-direction.ts:89-99›).

## 1. Shared state contract (what tests observe)

**UI-001 [LIB] Observable state.** The port MUST expose, for headless assertion, the following state (names are suggestions; the DOM attribute it replaces is given for traceability):

| Observable | ramka DOM source | Semantics |
|---|---|---|
| `content.present› | `[data-ramka-content]› attached | Content mounted (open or animating closed). |
| `content.open› / `content.closed› | `data-open› / `data-closed› | `open› state, flips immediately at `setOpen›; Content stays present through exit motion (`L/lightbox-content.tsx:388›). |
| `content.zoomed›, `content.zooming› | `data-zoomed›, `data-zooming› | Active slide zoom > min (held through a discrete zoom-out until it finishes); pinch in progress. |
| `content.pulling› / `pull_snapping› / `pull_dismissing› | same names | Pull-to-dismiss phases (pull spec). |
| `zoom_progress› | `--lightbox-zoom-progress› | `clamp((scale − min)/(min(max, min+1) − min), 0, 1)› of the *visual* scale (`L/zoom-chrome.ts:24-27›). |
| `slides.active_index› | `[data-ramka-slides][data-active-index]› | Active index (integer, dense 0…n−1). MUST change only on real index commits (no transient writes; see AT-E06, AT-E07). |
| `slides.direction› | `data-direction› | `forward› if new index > previous, else `backward›; initial `forward› (`L/lightbox-root.tsx:448-458›). |
| `slides.scroll_physical› | `scrollLeft› | 0 at inline-start edge; LTR positive inward, RTL **negative** inward down to −(scrollWidth − clientWidth) (`L/lightbox-direction.ts:11-29›). |
| `slide_count› | count of `[data-ramka-slide]› | All slide boxes exist always. |
| `items_mounted›, `item[i].active›, `item[i].inert› | `[data-ramka-item]›, `data-active›, `inert› | Item content is windowed by `preload›; inactive items are inert. |
| `zoom.active.{scale,x,y}› | computed matrix of `[data-ramka-item][data-active] [data-ramka-zoom] > *› (`a›, `e›, `f›) | Transform of the active slide's zoom wrapper: `scale(z) translate(ox, oy)› ⇒ matrix `(z,0,0,z, z·ox, z·oy)› (`L/pose-controller.ts:64-76›). `x›,`y› are screen px. |
| `zoom.active.zoomed_attr› | `data-zoom› on the zoom host | Present only while scale > 1. |
| `zoom_in.disabled›, `zoom_out.disabled›, `prev.disabled›, `next.disabled› | `disabled› / `data-disabled› | §5. |
| `counter.text›, `caption.text›, `caption.has_caption› | element text, `data-has-caption› | §6. |
| `strip.track_x› | computed `translateX› (`m41›) of `[data-ramka-thumbnail-strip-track]› | Physical px. |
| `strip.scrubbing›, `strip.positioned› | `data-scrubbing›, `data-positioned› | §7. |
| `strip.pad_start›, `strip.pad_end› | track `padding-inline-start/end› | §7. |
| `thumb[i].active›, `thumb[i].tab_stop› | `data-active›, `tabIndex 0/−1› | §7. |
| `focus.key› | `document.activeElement› | Keyed element holding focus; `focus.visible› = whether a focus ring is shown. |
| `transition_phase› | `<html data-ramka-view-transition>› | `opening› / `closing› / none, set for exactly the morph's duration (morph spec). |
| `page.scroll_locked› | `<html style="overflow:hidden">› | Page scroll locked from open until close completes (`L/lightbox-root.tsx:768-800›). |
| `portal.dir› | `[data-ramka-portal][dir]› | Root `dir› carried to the viewer layer (`L/lightbox-portal.tsx:121-131›). |

**UI-002 [LIB] Navigation sources.** Every index change carries a source ∈ {`trigger›, `keyboard›, `thumbnail›, `button›, `scroll›, `imperative›} (`L/lightbox-context.tsx:19›). Content keyboard ⇒ `keyboard›; tablist keyboard *and* thumbnail clicks ⇒ `thumbnail›; Previous/Next ⇒ `button›; user scroll/swipe ⇒ `scroll›; handle `open›/`goTo› ⇒ `imperative›.

**UI-003 [LIB] Navigation lock.** While a user scroll/fling of Slides is in flight (`navigationLocked›, owned by the carousel spec; cleared on scroll-end or the 140 ms idle fallback `L/lightbox-slides.tsx:156›), `setActiveIndex› MUST **drop** (not queue) requests whose source is `keyboard›, `thumbnail› or `button›; `scroll›, `trigger›, `imperative› always pass (`L/lightbox-root.tsx:469-484›).

**UI-004 [LIB] Commit semantics.** `setActiveIndex(i, source)›: if `i› equals the current index and item id, no state change; otherwise commit and call `onValueChange(itemId, {index, source})› only when the item id actually changes (`L/lightbox-root.tsx:479-483›).

**UI-005 [LIB] Navigate routing.** `navigate(i, source)› (used by Content keyboard and Previous/Next) MUST route through the mounted ThumbnailStrip's `selectIndex(i, {source})› when a strip is mounted, else call `setActiveIndex› directly (`L/lightbox-root.tsx:928-935›, `L/lightbox-thumbnail-strip.tsx:676-690›). This is what makes keyboard/button navigation scrub the strip.

**UI-006 [LIB] Discrete navigation is an instant cut.** Every non-scroll index change (keyboard, thumbnail, button, imperative) MUST move the slide track to the exact snap position of the new index **instantly** (same frame, no animation, no smooth scroll, no snap interception), and skip the write when already within 1 px (`L/lightbox-slides.tsx:362-411›, `scrollBehavior: auto› `:823-838›). Counter, caption, `active_index›, `direction›, item activation and thumbnail `active› all update in that same frame. The previous slide's zoom resets instantly (pose replaced, no animation) on any index change (`L/lightbox-zoom-runtime.tsx:285-289›).

## 2. Keyboard

**UI-100 [LIB] Single authority.** All lightbox keys are handled by one key-down handler on the Content (dialog) element, receiving events that bubble from any focused descendant (`L/lightbox-content.tsx:281-293, 389›). There is no window-level navigation listener. A consumer key handler on Content runs **before** the internal one and can suppress it by marking the event handled (`preventDefault›) (`L/render/merge-props.ts›; guard `L/use-content-keyboard.ts:61›). The only global key listener is physical-Control tracking for the zoom engine's ctrl+wheel vs pinch discrimination (zoom spec; `L/use-zoom-gestures.ts:898-918›).

**UI-101 [LIB] Guard order.** For each key-down the handler MUST evaluate, in this order (`L/use-content-keyboard.ts:50-93›):
1. Content not mounted (parked `keepMounted›) → ignore.
2. Event target outside the Content subtree → ignore (port: events from other overlay layers never reach this handler).
3. Event already handled by a descendant (tablist, consumer) → ignore.
4. `Escape› → mark handled; close with `focusVisible: true›; stop.
5. Target is a typing surface (text input, textarea, select, contenteditable not `"false"›) → ignore everything else (no mark).
6. Any of Meta/Cmd, Ctrl, Alt held → ignore entirely, do not mark handled (browser page-zoom ⌘/Ctrl +/−/0 and Alt/⌘+arrows keep working). Shift does **not** block.
7. Zoom keys (UI-103), then gallery keys (UI-105).

**UI-102 [LIB] Stage scoping.** `focusOutsideStage = stageMounted && target ≠ Content && !stage.contains(target)› (`L/use-content-keyboard.ts:99-101›). Without a Stage it is always false. With focus on Content itself it is false. Zoom keys and gallery keys require `!focusOutsideStage›; Escape does not. (The homepage has no Stage.)

**UI-103 [LIB] Zoom keys.** Keys are matched on the produced character (`event.key›), not the physical key: zoom-in `+› or `=›; zoom-out `-› or `_›; reset `0› (`L/use-content-keyboard.ts:109-123›). On any of them: **always** mark handled; then if a slide scroll is in flight → stop; else if an active zoom controller exists and `!focusOutsideStage› → call `zoomIn()› / `zoomOut()› / `reset()›. With no zoom mounted the key is swallowed and does nothing.

**UI-104 [LIB] Zoom step semantics** (`L/zoom-session.ts:427-452›, defaults `L/lightbox-zoom.tsx:113-118›):
- `z› = the controller's *committed* zoom (during a discrete animation this is already the target, `L/pose-controller.ts:167-180›), so rapid presses chain on targets.
- `zoomIn›: `t = z·step›; if `z < 1 && t > 1› then `t = 1›; clamp to [min, max]; animate. `zoomOut›: `t = z/step›; if `z > 1 && t < 1› then `t = 1›; clamp; animate. `reset›: pose `{zoom: min, offset: (0,0)}›, animated.
- Defaults: `min = 1›, `max› = auto (image natural px ÷ container; fallback 4), `step = 2›. Homepage: `max = 6› ⇒ in: 1→2→4→6; out: 6→3→1.5→1.
- Button/keyboard zoom is focal at the viewport **centre** (zoom spec). Duration 300 ms, easing `ease-in-out›, interpolated as a matrix so the focal point stays fixed (`L/lightbox-zoom-runtime.tsx:37›, `L/pose-controller.ts:157, 445-481›); an interrupting step carries live zoom velocity (zoom spec). Reduced motion ⇒ 0 ms.

**UI-105 [LIB] Gallery keys while zoomed (pan).** If the key is `ArrowLeft/Right/Up/Down› and the committed zoom > 1 and a zoom controller exists (and `!focusOutsideStage›): pan, mark handled, stop (`L/use-content-keyboard.ts:137-162›). `d = keyboardPanDistance› (default 50, content px). `ArrowRight → panBy(+d, 0)›, `ArrowLeft → (−d, 0)›, `ArrowDown → (0, +d)›, `ArrowUp → (0, −d)›. Pan is **physical — never mirrored in RTL**. `panBy› *subtracts* from offsets: ArrowRight decreases `offsetX› by `d› (image content moves left, viewport moves right like a map); screen travel = `d·z› (100 px at 2×). Home/End are **not** intercepted while zoomed (they navigate, UI-107).

**UI-106 [LIB] Keyboard pan physics** (`L/zoom-session.ts:592-605›, `L/gesture-math.ts:566-593, 1005-1016›):
- If a discrete zoom animation is in flight → the key is consumed but nothing moves.
- Reduced motion → instant step: offsets −= d on overflowing axes, hard-clamped to pan bounds.
- Otherwise start a friction coast with initial offset-velocity `v0 = −(d·λ + sign(d)·S)› per axis, `λ = KEYBOARD_PAN_FRICTION = 5 s⁻¹›, `S = PAN_PHYSICS_STOP_SPEED = 12 px/s›; `v(t) = v0·e^(−λt)›; it stops when `|v| < S›. Travel = `(|v0| − S)/λ = d› exactly; duration = `ln(|v0|/S)/λ› = `ln(262/12)/5 ≈ 617 ms› for d = 50. Past a pan bound it rubber-bands and settles with the mouse spring `{stiffness 480, damping 44}›. Key repeat retargets the coast from the live pose (hold-to-glide). An axis with no overflow is ignored. (ramka bakes this at 60 Hz into ≤ 64 keyframes, linear between samples; the port MAY integrate per frame as long as positions match within 0.5 px.)

**UI-107 [LIB] Gallery navigation keys** (`L/use-content-keyboard.ts:164-188›, `L/lightbox-direction.ts:68-81›). If `itemCount = 0› → stop. `delta›: ArrowRight = (rtl ? −1 : +1), ArrowLeft = (rtl ? +1 : −1), ArrowDown = +1, ArrowUp = −1. For non-zero delta: `next = loop ? (i + delta + n) mod n : clamp(i + delta, 0, n−1)›. `Home → 0›, `End → n−1› (never wrapped, never mirrored). Any other key → stop. **Only if `next ≠ i›**: mark handled and `navigate(next, 'keyboard')› (UI-005). At a non-loop boundary the key is left unhandled (falls through to the platform). Navigation while `focusOutsideStage› → return without marking.

**UI-108 [LIB] Keys during close.** Keys are processed whenever Content is mounted, including during the exit animation (`open› false, `mounted› true).

**UI-109 [LIB] Tablist keyboard** (`L/lightbox-thumbnail-group.tsx:63-118›). A key-down inside a ThumbnailGroup/StripTrack: compute `next› with the same delta/loop/clamp/Home/End rules from the **active index** (not the focused tab); other keys → return untouched (so Escape, `+›, `0› bubble to Content). For nav keys: **always** mark handled (Content then defers), then: if navigation locked or `n = 0› → stop (no navigation, no focus move); if `next = active› → stop; else `strip.selectIndex(next, {source:'thumbnail'})› (or `setActiveIndex(next,'thumbnail')› outside a strip), then move focus to thumb `next› without scrolling any ancestor. Contrast with UI-107: in the tablist a boundary arrow is consumed (no fall-through).

**UI-110 [BROWSER-EMULATED] Key repeat.** Holding a key delivers repeated key-down events at the OS repeat rate (delay and rate are user/OS settings; never hard-code them). Each repeat MUST be processed exactly like a fresh press (arrows: one index per repeat, each restarting the strip scrub from its live position; `+›: chained on committed targets; zoomed arrows: retargeted coast). Native: use the platform's repeat events; web: the browser's `keydown› with `repeat=true›. Validate: hold ArrowRight on ramka.dev for 1 s and count index changes vs. the same on the port with identical OS repeat settings.

**UI-111 [BROWSER-EMULATED] Button activation.** Focused buttons activate exactly as HTML buttons do: **Enter** fires activation on key-down (and again on every auto-repeat); **Space** shows the pressed state on key-down and fires activation on key-up (cancelled if focus leaves before key-up). Activation by keyboard MUST be distinguishable from pointer activation (ramka uses `MouseEvent.detail === 0›, `L/lightbox-close.tsx:25-33›). Content itself never handles Enter/Space.

**UI-112 [LIB] Typing surfaces in content.** If the consumer places a text field inside Content, every key except Escape is left to it (UI-101 step 5). The homepage has none; the rule is library behaviour and is tested in AT-K07.

## 3. Focus management

**UI-200 [LIB] Initial focus.** When Content becomes revealed (mounted and not in the morph "preparing" phase), focus moves to the Content element itself without scrolling (`L/lightbox-content.tsx:173-177›). Content is programmatically focusable but **not** a Tab stop (`tabIndex = −1› while present, `:392›). During the hidden preparing phase no focus move happens.

**UI-201 [DEMO] No ring on Content.** The homepage Content has `outline: none› (`D/_components/lightbox-chrome.tsx:395›): focusing the dialog shows nothing.

**UI-202 [LIB] Tab containment (focus guards).** Two invisible focus sentinels bracket Content (before and after, `L/lightbox-content.tsx:408-410, 441-443›; 1×1, clipped, fixed at inline-start, *not* aria-hidden). Observable behaviour the port MUST reproduce:
- Tab from the last tabbable inside Content → first tabbable; Shift+Tab from the first → last.
- With Content itself focused (initial state): Tab → first tabbable; Shift+Tab → **last** tabbable (it reaches the before-sentinel, which forwards to the last, `:325-331›).
- If Content has no tabbables: focus stays on / returns to Content.
- The tabbable list is evaluated at the moment of wrapping (UI-203).
Rune note: a built-in modal trap is acceptable only if it reproduces these exact endpoints (in particular Shift+Tab from the dialog container lands on the *last* control).

**UI-203 [LIB] Tabbable definition** (`L/lightbox-content.tsx:39-76›): matches `a[href], area[href], input:not([disabled]):not([type=hidden]), select:not([disabled]), textarea:not([disabled]), button:not([disabled]), [tabindex]:not([tabindex="-1"])›, excluding sentinels, keeping only `tabIndex ≥ 0›, not disabled (incl. via fieldset), not inside an inert subtree, and visible (`visibility› not hidden/collapse, no `display:none› ancestor). Roving thumbnails with tabIndex −1 are excluded.

**UI-204 [LIB+BROWSER-EMULATED] Tab order.** Within Content, sequential focus follows document (tree) order. Skipped: disabled buttons; inert items (all inactive slides); elements whose visibility is hidden (note: the demo's hide transitions keep visibility *visible* for 200 ms, so a fading control stays tabbable until the delay elapses); the Slides scroller (deliberately not a stop, `L/lightbox-slides.tsx:810-819›); zoom surfaces (never focusable); non-active thumbnails (roving). Homepage orders (top chrome precedes Slides in the tree, `D/_components/lightbox-chrome.tsx:397-400›): see AT-F02/F03.

**UI-205 [LIB] Focus containment / stranded focus** (`L/lightbox-content.tsx:209-228›). While `open›: when focus leaves Content and the new focus target is *nothing* (focus lost to the window/body because the focused element was removed, hidden, disabled or became inert), then after the current task (microtask) — if still open and focus is still nowhere — focus Content (no scroll). If focus moved to a *real* element outside Content (another overlay layer, e.g. a menu opened from the viewer), leave it there. Not active after `open› becomes false.

**UI-206 [BROWSER-EMULATED] Focus fix-up.** When the focused element becomes unfocusable (hidden, disabled, inert, removed), the platform MUST drop focus (Chromium "focus fixup": activeElement becomes body), which then triggers UI-205. Cases on the homepage: ZoomIn focused and zoom reaches 6× (button disables); the layout toggle focused when zoom starts (hidden after 200 ms); any top-chrome control focused when zooming on <md (top chrome hidden). Expected: focus returns to Content within one frame. `[VERIFY-LIVE]› Chromium's behaviour for a focused button that becomes `disabled› (blur vs. keep) has varied across versions; check on the live site with `document.activeElement› after pressing Enter on Zoom in three times.

**UI-207 [LIB] Return focus on close** (`L/lightbox-root.tsx:656-695, 959-969, 1121-1143, 1177-1183, 1238-1250›):
- Target: the **close trigger**, resolved by `morphTo› via `resolveTriggerIndex› (`L/scroll-trigger.ts:129-143›): `origin› → opening trigger's index; `active› → active index; `closest› → active index if it has a trigger, else search outward `d = 1, 2, …›, checking `i−d› before `i+d›. If that element is gone, re-resolve by the closing item's id among keyed and overflow (`overflowItemIds›) triggers; else the opening trigger if still mounted; else nothing.
- Focus is applied without scrolling, after the close motion completes (morph finished, or exit fade settled). Non-morph path: deferred one frame; morph path: synchronous except on heavy documents (one frame) — the port MAY always defer one frame.
- Focus-ring hint: Escape → ring **on**; Close button activated by keyboard → **on**; Close by pointer → **off**; Backdrop click → off; Content scrim click → off; pull-to-dismiss → off; programmatic `handle.close()› / controlled `open=false› → no hint (platform modality heuristic, UI-208). The hint is consumed once; an open clears it.
- Homepage consequence: closing while on hidden items 12 or 13 returns focus to the "+2" tile (index 11).

**UI-208 [BROWSER-EMULATED] Focus-visible modality.** Ring visibility follows Chromium's `:focus-visible› heuristic: after keyboard interaction, focus moves (Tab, roving, programmatic) show a ring; a pointer press on a button focuses it (Chromium/Firefox; WebKit on macOS does not focus buttons on click — the port MUST follow Chromium) **without** a ring; programmatic focus inherits the last modality. The explicit hint of UI-207 overrides the heuristic for return focus. Validate on ramka.dev in Chrome: click a tile, press Escape (ring on tile); click a tile, click Close (no ring).

**UI-209 [DEMO] Trigger ring.** Homepage tiles show focus as `outline: 2px solid #2b7fff› (Tailwind `blue-500›, oklch(62.3% 0.214 259.815)) offset 2 px, following the tile's radius, only when focus-visible (`D/_components/lightbox-chrome.tsx:719-720›).

**UI-210 [LIB] Parked content.** With `keepMounted› and closed: no sentinels, no tab stop, not focusable, ignores keys and pointer, hidden from AT (`L/lightbox-content.tsx:136-137, 356-359, 385-386, 392›).

## 4. ARIA / accessibility semantics

The library ships **zero strings**; every name below is consumer copy (homepage values in brackets).

**UI-300 [LIB] Content** = `role=dialog›, `aria-modal=true› (omitted when parked), stable id `{baseId}-content›, consumer name [`"ramka demo gallery"›] (`L/lightbox-content.tsx:349-398›; `D/_components/landing-demo.tsx:289›). Port: platform dialog role + modal state; everything outside is hidden from AT while open.

**UI-301 [LIB] Backdrop** is hidden from AT (`aria-hidden=true›) (`L/lightbox-backdrop.tsx›).

**UI-302 [LIB] Trigger** = button with `aria-haspopup=dialog› always; `aria-expanded› true only on the trigger that opened the viewer while open; `aria-controls={contentId}› while open (`L/lightbox-trigger.tsx:461-465›). Name = its content (homepage: the tile image `alt›), except the "+2" tile [`"Show 2 more photos"›] (`D/_components/landing-demo.tsx:243›); the "+2" glyph itself is aria-hidden (`:274›).

**UI-303 [LIB] Slides** = `role=group› with `data-orientation=horizontal›; consumer roledescription/label [`aria-roledescription="carousel"›, `aria-label="Full-size images"›] (`L/lightbox-slides.tsx:796-819›; `D/_components/lightbox-chrome.tsx:480-484›).

**UI-304 [LIB] Item.** If ≥1 ThumbnailGroup/StripTrack is mounted (ref-counted registration, `L/lightbox-thumbnail-group.tsx:61›): `role=tabpanel›, `id={baseId}-panel-{i}›, `aria-labelledby={baseId}-tab-{i}›; else `role=group› (consumer passes `aria-roledescription="slide"› and an "`i+1› of `n›" label). Inactive items: hidden from AT **and** inert (no focus, no pointer) (`L/lightbox-item.tsx:497-501, 536-541›). Homepage: strip present ⇒ tabpanels named by their tab; roledescription "slide"; no per-item label (`D/_components/lightbox-chrome.tsx:518-527›).

**UI-305 [LIB] Thumbnail** = button, `role=tab›, `id={baseId}-tab-{i}›, `aria-controls={baseId}-panel-{i}›, `aria-selected={active}›, roving tab stop (`tabIndex› 0 iff active) (`L/lightbox-thumbnail.tsx:47-92›). Name = image alt (homepage: the item `alt›, `D/_components/lightbox-chrome.tsx:212›). ThumbnailGroup/StripTrack = `role=tablist› [`aria-label="Photo thumbnails"›], exposes "focus within" state (`L/lightbox-thumbnail-group.tsx:120-139›).

**UI-306 [LIB] Live regions.** Counter and Caption are polite, atomic live regions (`L/lightbox-counter.tsx:54-62›, `L/lightbox-caption.tsx:82-90›). On each index commit the platform SHOULD announce the new caption and counter text (homepage: e.g. "Seashells on the shore", "2 of 14"). Port: Rune `Role::Status› (polite) or equivalent live announcement.

**UI-307 [LIB] Buttons.** Close/Previous/Next/ZoomIn/ZoomOut are buttons with no default label (consumer: [`"Close"›, `"Zoom out"›, `"Zoom in"›]); disabled state is exposed as disabled (removes them from Tab order). Stage has no role (`L/lightbox-stage.tsx›). Layout toggle [DEMO]: `aria-pressed={snug}›, label `"Switch to theater layout"› when snug, `"Switch to peek layout"› when bleed (`D/_components/lightbox-chrome.tsx:423-424›).

**UI-308 [LIB] Dev-only warnings** (unnamed dialog, unnamed buttons, `dir› vs CSS mismatch) MAY be implemented as debug-build logs; they have no runtime behaviour. AT-E41 requires that a correctly configured RTL viewer emits none.

## 5. Chrome buttons, backdrop and dismissal

**UI-400 [LIB] Close** closes with `focusVisible = activatedByKeyboard› (`L/lightbox-close.tsx:25-33›).

**UI-401 [LIB] Previous/Next** (`L/lightbox-previous.tsx:32-38›, `L/lightbox-next.tsx:32-38›): Previous disabled iff `!loop && i ≤ 0›; Next disabled iff `!loop && i ≥ n−1› (so with n = 0 both are disabled without loop). Activation (when enabled): Previous → `loop ? (i−1+n) mod n : max(i−1, 0)›; Next → `loop ? (i+1) mod n : min(i+1, n−1)›; `navigate(next, 'button')› (dropped while locked, UI-003). With `loop› and `n = 0› ramka computes NaN; the port MUST treat it as a no-op. (Not rendered on the homepage.)

**UI-402 [LIB] ZoomIn/ZoomOut** (`L/lightbox-zoom-in.tsx:30-44›, `L/lightbox-zoom-out.tsx›): bind to the enclosing Zoom if nested, else to the **active** slide's zoom. `disabled = !canZoomIn› (`zoom < max›) / `!canZoomOut› (`zoom > min›); with no zoom available → disabled (`L/lightbox-zoom-runtime.tsx:400-401›). Activation is dropped while navigation is locked. A fresh slide re-enables ZoomIn and disables ZoomOut (zoom reset, UI-006).

**UI-403 [LIB] Backdrop click** (any pointer click while mounted) closes with `focusVisible: false› (`L/lightbox-backdrop.tsx:99-104›).

**UI-404 [LIB] Scrim click on Content.** Content closes on a click only if the pointer-down **started on Content itself** (not a descendant) **and** the click target is Content itself (`L/lightbox-content.tsx:305-320›), with `focusVisible: false›. A drag that starts on the image and ends on empty space MUST NOT close. On the homepage, Content covers the viewport and the Slides scroller covers Content, so in practice the empty letterbox belongs to slides — taps there do not close; the backdrop is fully covered too (`[VERIFY-LIVE]›: click the empty letterbox beside a snug card on ramka.dev; expected: no close).
Rune note: Rune makes everything outside an active modal inert, so the backdrop/scrim press must be implemented inside the modal subtree.

**UI-405 [LIB] Containment.** Content is a scroll-containment boundary (wheel/trackpad momentum never chains to the page, including the tail after close) and disables text selection (`L/lightbox-content.tsx:374-380›). Only the caption opts back into text selection [DEMO `user-select:text› on caption in the preset; on the homepage the caption inherits `select-none› from Content — `[VERIFY-LIVE]›].

**UI-406 [LIB] Page scroll lock.** From open until close completes the page cannot scroll; if a classic scrollbar disappears, compensate so page content does not shift (`L/lightbox-root.tsx:768-800›). Released after the close motion finishes, also when dismissed by pull.

## 6. Counter and caption

**UI-450 [LIB] Counter** (`L/lightbox-counter.tsx:41-47›): `current = activeIndex + 1›, `total = itemCount›; default text `"{current} / {total}"› (e.g. "1 / 12"); a formatter receives `{current, total}› (homepage and e2e fixtures: `"{current} of {total}"›, `D/_components/lightbox-chrome.tsx:613›). No clamping: with 0 items it renders "1 / 0".

**UI-451 [LIB] Caption** (`L/lightbox-caption.tsx:52-90›): shows the active item's registered `caption›. Fallback content is used **only while no item has registered a caption**; once any caption registered, a missing entry means "no caption". `has_caption› = content non-null. The element always exists (live region) even when empty. Homepage caption text = `caption ?? alt› (`D/_components/lightbox-chrome.tsx:521›).

**UI-452 [LIB] Timing.** Counter and caption change in the same frame as the index commit (UI-006) with no transition (`[DEMO]› has none).

## 7. Thumbnail strip

The strip is **transform-driven, not a scroller**: its root clips (`overflow: clip›, `position: relative›, `L/lightbox-thumbnail-strip.tsx:709-725›), the track (a tablist) is translated with one `translateX›, and nothing inside scrolls. Sizes, gaps and the indicator are consumer styling; the library owns only midline padding, the track transform and the travel value.

**UI-500 [LIB] Input model.** Thumbnails respond to activation (click/tap = pointer up on the same thumb, Enter, Space) and the tablist keys of UI-109 **only**. There is no drag-to-scrub, no wheel, no touch scrolling of the strip (`L/lightbox-thumbnail.tsx:63-69›). Activation → `strip.selectIndex(index)› (source `thumbnail›). Activating the already-active thumb is a complete no-op. Selecting never starts a morph/view transition.

**UI-501 [LIB] Travel measurement** (`L/lightbox-thumbnail-strip-geometry.ts:26-65›). Thumbs are ordered by their `index› prop and addressed by **ordinal position** in that order. For each thumb take its *layout* box (ignoring any render transform such as rotate/scale, but including flex gaps): `w[i]›, centre `c[i] = left[i] + w[i]/2›. `travels[i] = (c[i] − c[0])·sign›. Travels are therefore inline, start at 0 and increase with index in both directions. 0 thumbs → empty.

**UI-502 [LIB] Midline padding** (`L/lightbox-thumbnail-strip.tsx:170-202`). With `R› = strip root inner (client) width: `padStart = max(0, (R − w[0])/2)›, `padEnd = max(0, (R − w[last])/2)›, applied as inline-start/inline-end padding of the track (so in RTL the start padding is on the right). Written only when `w[0] > 0›; rewritten on every remeasure. Examples: R = 320, thumbs 40 → 140/140; widths 80/40/80 → 120/120 (`L/lightbox-thumbnail-strip.test.tsx:338-339, 867-872›).

**UI-503 [LIB] Transform.** `track_x = inlineTrackTranslateX(X) = −X·sign› for an inline travel `X› (LTR negative, RTL positive) (`L/lightbox-direction.ts:97-99›). The published travel value (`--lightbox-thumbnail-strip-travel›) = `inlineTrackTranslateX(travels[last])› px.

**UI-504 [LIB] Scroll coupling.** At rest and during any slide scroll (user drag, fling, snap settle, rubber-band), on **every rendered frame with zero frame latency** (ramka uses a native ScrollTimeline; its JS fallback is rAF-latched, the port MUST NOT add latency):
- `f› = fractional slide index from the Slides inline scroll `s› and the per-slide snap offsets `o[k]› (`o[k] = left_k + width_k/2 − clientWidth/2› in inline space, `L/lightbox-slides-geometry.ts:61-84›): `s ≤ o[0] → f = 0›; `s ≥ o[n−1] → f = n−1›; else for the bracketing pair `f = k + (s − o[k])/(o[k+1] − o[k] || 1)› (`L/lightbox-slides-geometry.ts:143-167›). n ≤ 1 → f = 0.
- `X = travels[⌊f⌋] + (travels[⌊f⌋+1] − travels[⌊f⌋])·(f − ⌊f⌋)› with indices clamped to the thumb range (`L/lightbox-thumbnail-strip-geometry.ts:68-77›).
- So the strip moves 1:1 (piecewise-linear) with the slides, holds at the ends during overscroll, and an active thumb sits exactly on the midline whenever the slides rest on a snap point. Thumb count and slide count MUST be equal (both 14 on the homepage).
- Uniform vs non-uniform slide widths (snug cards) MUST produce the same mapping; ramka's two code paths (ScrollTimeline when uniform, JS mirror otherwise or while zoomed) are an implementation detail.

**UI-505 [LIB] Remeasure.** Any size change of a thumb, the track or the strip root re-runs UI-501/502. Padding is always rewritten; if any travel moved by more than 0.5 px the coupling is rebuilt from the live position without a visible jump (`L/lightbox-thumbnail-strip-geometry.ts:86-92›). Thumbnail mount/unmount bursts coalesce into one remeasure per frame. Remeasure is suspended while a scrub is active (done at scrub release).

**UI-506 [LIB] Positioned flag.** `strip.positioned› becomes true on the first successful positioning and is never cleared while mounted; on a normal client open it is already true on the first painted frame. [DEMO] The homepage hides the strip (opacity 0) until positioned and then shows it with `opacity 200ms ease-out› (`D/lightbox-demo/thumbnail-strip-scroll-link.css:86-93›) — in practice visible from the first frame.

**UI-507 [LIB] selectIndex guard.** `selectIndex(i, {source})› returns immediately, with **no side effects**, if `i› equals the strip's synchronous active index or navigation is locked (`L/lightbox-thumbnail-strip.tsx:522-526›).

**UI-508 [LIB] Scrub decision.** `fromX› = the track's current physical x (whatever is currently showing, including a running scrub); `toX = inlineTrackTranslateX(travels[i] ?? 0)›. Scrub iff `scrubOnSelect› (default true) and not reduced-motion and `|fromX − toX| ≥ 0.5› (`L/lightbox-thumbnail-strip.tsx:527-543›). Otherwise just commit: the slide cut (UI-006) moves the strip through the coupling instantly.

**UI-509 [LIB] Scrub.** (`L/lightbox-thumbnail-strip.tsx:547-662›, constants `:60-61›)
1. Cancel any running scrub (its completion handlers become stale no-ops).
2. Suspend scroll coupling and remeasure ("hold").
3. Commit the index **synchronously** (active index, slide cut, counter, caption, thumb `active› — all before the scrub's first frame), via `wrapSelectCommit(commit, slides, i)› if provided.
4. Animate `track_x› from `fromX› to `toX› over **450 ms** with `cubic-bezier(0.22, 1, 0.36, 1)›; set `strip.scrubbing = true›.
5. On completion: remeasure; re-enable coupling; drop the scrub layer; `scrubbing = false›. If the slides were scrolled during the hold, the strip jumps to the coupled position at this moment (faithful to ramka: the hold ignores scroll until release).
6. On interruption by a new `selectIndex›: the new scrub starts from the live `fromX› with a fresh 450 ms curve (no velocity carry-over).
Reference curve values (`y› of the easing at progress `x›): x = 0.1 → 0.4011, 0.25 → 0.7649, 0.5 → 0.9614, 0.75 → 0.9969.

**UI-510 [LIB] Sources that scrub.** Thumbnail click, tablist arrows/Home/End (source `thumbnail›), Content keyboard (`keyboard›) and Previous/Next (`button›) all scrub because they go through `selectIndex› (UI-005). User swipes never scrub (coupling only). Imperative `goTo›/controlled value changes bypass `selectIndex› and move the strip via coupling (instant).

**UI-511 [LIB] Zoom interplay.** While zoomed the slides cannot scroll (zoom spec), so the strip stays put. The coupling MUST be computed from slide snap geometry, never from a scroll extent inflated by zoomed content; on un-zoom, ramka waits up to 1000 ms for the inflated extent to collapse before re-arming (`L/lightbox-thumbnail-strip.tsx:465-503›). Observable requirement: no strip drift or jump during or after zoom-out.

**UI-512 [LIB] RTL.** Travels identical to LTR; only `track_x› flips sign: thumb `i› centred ⇒ `track_x = +travels[i]›. Padding is logical (UI-502). The indicator (demo) is direction-independent. Thumb `i› always selects slide `i› (no mirroring of indices).

**UI-513 [LIB] Reduced motion** disables only the scrub (instant cut); coupling is unaffected.

**UI-514 [LIB] Edge cases.** 0 thumbs: no padding, `track_x = 0›. 1 thumb: padding `(R − w0)/2› both ends, `track_x = 0› always. Unmount mid-scrub: everything cancelled, no residue. Rapid clicks: each click sees the previous click's committed index immediately (synchronous commit), so A→B→A works.

**UI-515 [LIB] Thumbnail outside a strip** (plain ThumbnailGroup): click → `setActiveIndex(i, 'thumbnail')›; keyboard rove focuses with default scroll-into-view behaviour of its scroller.

## 8. Homepage demo — exact visual and interaction spec [DEMO]

Sources: `D/page.tsx:78-82›, `D/_components/landing-demo.tsx›, `D/_components/lightbox-chrome.tsx›, `D/lightbox-demo/*.css›, `D/globals.css›, `D/layout.tsx›, `DC/ui/tooltip.tsx›. Toolchain pinned by `pnpm-lock.yaml›: Tailwind 4.3.5, lucide-react 1.73.0, @base-ui/react 1.9.0, tw-animate-css 1.4.0. Colours are Tailwind v4 oklch tokens given as their sRGB hex.

### 8.1 Page context

**UI-600 Section.** The gallery sits in `<section class="mx-auto w-full max-w-5xl px-6 pb-24 pt-16 md:pt-24">›: max width 1024, horizontal padding 24, top padding 64 (<md) / 96 (≥md), bottom 96. Inner width `S = min(viewportW, 1024) − 48›. Above the grid a centred hint "Click any image. Swipe, pinch to zoom, pull to dismiss." — 14 px / 20 px line, colour `#a1a1a1› (dark `#525252›), margin-bottom 24 (`D/page.tsx:78-81›). Page background `#ffffff› (dark `#000000›). Font: Inter (variable, Google), grayscale antialiasing (`D/layout.tsx:12, 74, 87›). Theme: follows the system unless the user picked one (`next-themes› `defaultTheme="system"›).

**UI-601 Dark mode** is a global switch; every colour below lists light / dark.

### 8.2 Items

**UI-602 Item table** (index = viewer order; `D/_components/landing-demo.tsx:57-191›; intrinsic sizes verified with `sips› on `D/_assets/photos/›). Tiles 0–11 have triggers; 12–13 are hidden behind the "+2" tile.

| i | id | file | W×H | tile aspect <md | ≥md | caption | alt |
|---|---|---|---|---|---|---|---|
| 0 | meadow | ramka-a.jpg | 1200×1600 | 3/2 | 3/2 | Golden hour in the meadow | Person standing in a sunlit meadow at golden hour |
| 1 | seashells | ramka-b.jpg | 1600×1067 | 4/5 | 4/5 | Seashells on the shore | Seashells scattered along the shoreline |
| 2 | beach-walk | ramka-j.jpg | 1600×900 | 12/7 | 12/7 | Beach walk, kid in tow | Father carrying a child along a sandy beach |
| 3 | curved-facade | ramka-c.jpg | 1600×1000 | 1/1 | 1/1 | Curved facade, in monochrome | Curved building facade in black and white |
| 4 | above-the-clouds | ramka-d.jpg | 1200×1600 | 16/9 | 16/9 | Above the clouds at dusk | Airplane crossing a purple sky above the clouds |
| 5 | concrete-tower | ramka-k.jpg | 1200×1600 | 1/1 | 16/15 | Concrete against a pale sky | Brutalist concrete tower against a pale sky |
| 6 | valley-fog | ramka-e.jpg | 1200×1600 | 16/11 | 5/3 | Fog rolling over the valley | Fog rolling over dark hills |
| 7 | twin-tunnels | ramka-f.jpg | 1600×1000 | 4/5 | 5/6 | Twin tunnels from above | Aerial view of a road entering twin forest tunnels |
| 8 | wedding-car | ramka-g.jpg | 1600×1000 | 4/3 | 10/7 | Through the wedding car window | Bride seen through the windows of a vintage car |
| 9 | city-lights | ramka-l.jpg | 1600×1600 | 16/9 | 16/9 | City lights, out of focus | Out-of-focus city lights glowing at dusk |
| 10 | husky | ramka-n.jpg | 1200×1600 | 4/5 | 4/5 | Husky on the lookout | Husky dog in a harness looking into the distance |
| 11 | hoodoos ("+2") | ramka-h.jpg | 1200×1500 | 16/15 | 16/11 | Hoodoos under a summer sky — Bryce Canyon | Sandstone hoodoos under a summer sky |
| 12 | first-snow (hidden) | ramka-m.jpg | 1600×1000 | — | — | First snow in the forest | Patches of snow on a mossy forest floor |
| 13 | pisa (hidden) | ramka-i.jpg | 1600×1600 | — | — | The leaning arches of Pisa | The Leaning Tower of Pisa at dusk |

Captions shown are `caption ?? alt›; all items have captions.

### 8.3 Thumbnail grid (triggers)

**UI-603 Layout** (`D/_components/landing-demo.tsx:44-56, 233›). CSS multi-column, **column-major**: 3 columns with 8 px column gap below md; 4 columns with 12 px gap at ≥md. Column width `c = (S − (n−1)·g)/n›. Each tile is `c› wide and `c / aspect› tall, followed by a bottom margin of 8 (<md) / 12 (≥md). Forced column breaks:
- <md: column 1 = items 0–3, column 2 = 4–7, column 3 = 8–11.
- ≥md: columns = 0–2, 3–5, 6–8, 9–11.
Height ratio sums are exact (3.5·c per column <md, 2.5·c ≥md), so every column is the same height: `3.5c + 4·8› (<md) / `2.5c + 3·12› (≥md) including margins. Tab/AT order is item order 0…11 (column-major visual order). The port MUST lay out explicit columns with this assignment (not a row grid, not a balancing algorithm).

**UI-604 Tile style** (`D/_components/landing-demo.tsx:248, 261-271›): button, no padding, `overflow: hidden›, radius **10 px** <md / **14 px** ≥md (Tailwind `rounded-lg/xl› resolved through `--radius: 0.625rem›, `--radius-xl = 1.4·radius›, `D/globals.css:44-50, 75›), background `#f5f5f5› / `#171717› (visible only while loading or under the hairline). Image: full tile, centre `object-fit: cover› crop of the same file the viewer shows (no `object-position›), not draggable, not selectable. Overlaid hairline: inset 0.5 px `rgba(0,0,0,0.10)› / `rgba(255,255,255,0.12)› following the radius, above image and scrim, non-interactive. Next/Image blur LQIP is shown until load (`placeholder="blur"›; port MAY show a ≤ 8 px blurred preview or the tile background). Cursor: default arrow (Tailwind v4 preflight gives buttons `cursor: default›). No hover, no press styling. Scroll margin: 48 px block (`scroll-my-12›, used by UI-627).

**UI-605 "+2" tile** = item 11 (`:235-243, 272-279›). Over the image: a full-tile scrim `rgba(0,0,0,0.35)› with centred text `+2› (no space), white, Inter 600, letter-spacing −0.025 em, `text-shadow: 0 1px 12px rgba(0,0,0,0.45)›, 30 px / 36 px line (<md) and 36 px / 40 px (≥md). Order: image < scrim < hairline. Activating it opens **item 11 (hoodoos)**; items 12–13 are reached by swiping/keys. It morphs with `crossfade: both› (dissolve, morph spec) and is the close-morph and focus-return target for items 12–13 (`morphTo: closest›).

**UI-606 Root and viewer configuration** (`D/_components/landing-demo.tsx:205-232, 287-294›; `D/_components/lightbox-chrome.tsx:267-340›): Root `{morphTo:'closest', awaitImageDecode:false, scrollTriggerIntoView:[{type:'onChange',behavior:'instant'},{type:'onOpenComplete',behavior:'instant'}], loop:false, dir:ltr, viewTransition:'default' (360 ms, cubic-bezier(0.44,0.58,0,1))}›. Gallery `{items: 14, ariaLabel:'ramka demo gallery', backdrop:'solid', slidesLayout:'snug' (first-visit default), layoutToggle:true, thumbnails:'always', preload:3, maxZoom:6, zoomControls:true, pullToClose:true}›. `onOpenChange›/`onOpenChangeComplete› pause/resume an unrelated page animation — SKIP.

### 8.4 Viewer surfaces

**UI-607 Backdrop.** Full-viewport, opaque `#ffffff› / `#000000›, no blur, no tint. Opacity: 0 when closed; on open transitions to `1 − 0.6·pull_progress› (1 at rest); transition `opacity› over `--lightbox-pull-snap-duration› if set (during pull snap-back) else `--lightbox-vt-duration› (360 ms), easing pull-snap easing if set else `cubic-bezier(0.16,1,0.3,1)›; no transition while `pulling› (follows finger). First frame after mount starts at 0 (`@starting-style›). Close: back to 0 over 360 ms with the same easing. (`D/lightbox-demo/open-close.css:10-26›, `pull-progress.css:10-17›.)

**UI-608 Content.** Fixed full-viewport flex column; opacity 0 → 1 on open and 1 → 0 on close over 360 ms `cubic-bezier(0.16,1,0.3,1)› (`open-close.css:28-44›). Children in tree order: top chrome row (UI-612), Slides (flex 1, full viewport height), bottom placard (UI-618). With the strip docked inside Slides (LTR).

**UI-609 Letterbox insets** on each slide (`D/lightbox-demo/chrome-insets.css›; homepage Content classes: snug when snug + `strip-always›):

| inset | <md | ≥md |
|---|---|---|
| top | 64 + safe-top | 72 + safe-top |
| bottom (`thumbnails="always"›) | 138 + safe-bottom | 138 + safe-bottom |
| inline, bleed | 0 | 48 |
| inline, snug (used only by the width formula) | 0 | 32 |

Slides track gaps: snug 20 px at all widths; bleed 20 px <md, 0 ≥md.

**UI-610 Slide geometry** (`D/lightbox-demo/chrome-insets.css:79-106›, `snug-slides.css:11-64›). Let `Vw, Vh› = the Slides scrollport (= viewport), `T, Bt, I› = insets, `r = W/H› of the source file.
- Bleed (all widths) and snug <md: slide width = `Vw›, padding top `T›, bottom `Bt›, inline `I› (bleed) / 0 (snug). Content box `(Vw − 2I) × (Vh − T − Bt)›.
- Snug ≥md: slide width `w(r) = min(Vw − 2·32, (Vh − T − Bt)·r)›, inline padding 0; plus a leading spacer `(Vw − w(r_first))/2 − 20› and trailing spacer `(Vw − w(r_last))/2 − 20› (flex gap 20 between every pair), so slide 0 and slide 13 centre exactly. Neighbours peek 20 px away.
- Every slide snaps centred (`scroll-snap-align: center; scroll-snap-stop: always›, `L/lightbox-slide.tsx:50-60›).
- Layout changes MUST NOT animate (the track is rebuilt on toggle, `key={slidesLayout}›).

**UI-611 Media** (`L/lightbox-media.tsx:59-68›, `L/lightbox-zoom.tsx:365-394›; `D/_components/lightbox-chrome.tsx:532-565›). Inside each slide's content box the Zoom host centres the media (flex centre); media box `width = min(cbW, cbH·r)›, `height = width/r› — no crop, no letterbox inside the media. Radius 0 <md (edge-to-edge, no outline), **10 px** ≥md with an inset 0.5 px hairline `rgba(0,0,0,0.10)› / `rgba(255,255,255,0.12)› above the image. Image loads eagerly; items 12–13 show a blur placeholder until decoded; others use the trigger thumbnail as placeholder (morph spec).

### 8.5 Top chrome

**UI-612 Row** (`D/_components/lightbox-chrome.tsx:406-473›): absolutely positioned, inline-end 12 px, top `12 + safe-top›, z-order above zoomed media (z 30), horizontal flex, gap 8. Children in order: layout toggle (≥md only), zoom capsule (≥md only), Close. LTR: Close is rightmost. At ≥md the row is 162 px wide (36 + 8 + 74 + 8 + 36); <md only Close (36).

**UI-613 Glass button token** (36 × 36 border-box circle; `:49-70›):

| property | light | dark |
|---|---|---|
| border | 1 px `rgba(0,0,0,0.20)› | 1 px `rgba(255,255,255,0.25)› |
| fill | `rgba(255,255,255,0.55)› | `rgba(23,23,23,0.45)› |
| icon colour | `#171717› | `#ffffff› |
| backdrop | `blur(40px) saturate(1.5)› of what is behind (UI-706) | same |
| shadow | `0 0.5px 1px rgba(0,0,0,.12), 0 1px 2px rgba(0,0,0,.08), inset 0 0.5px 0 rgba(255,255,255,.65)› | `0 0 0 0.5px #000, 0 0.5px 1px rgba(0,0,0,.45), 0 1px 2px rgba(0,0,0,.35), inset 0 0.5px 0 rgba(255,255,255,.14)› |
| hover (pointer devices only, UI-705) | overlay `rgba(0,0,0,0.05)›, **instant** (background-image is not transitioned) | `rgba(255,255,255,0.08)› |
| pressed | overlay `rgba(0,0,0,0.09)›, scale 0.96 | overlay `rgba(255,255,255,0.12)› |
| focus-visible | 2 px ring `rgba(0,0,0,0.25)› outside the border, combined with the shadows | ring `rgba(255,255,255,0.40)› |
| disabled | opacity 0.3, no pointer events (no hover tint, no tooltip, no press) | same |
| transition | background-color, box-shadow, transform, opacity, color: 150 ms `cubic-bezier(0,0,0.2,1)› | same |

Press scale timing `[VERIFY-LIVE]›: Tailwind v4 `active:scale-[0.96]› writes the CSS `scale› property, which is **not** in the transition list, so the scale should snap in and out instantly while the overlay also snaps; the ring/opacity animate over 150 ms. Confirm by recording a press on ramka.dev's Close button.

**UI-614 Zoom capsule** (`:81-110›): one glass pill (same border/fill/shadow/backdrop as UI-613, fully rounded, clipping), height 36 border-box, containing two flat segments each 36 wide × 34 tall (inside the 1 px border) ⇒ **74 × 36** overall. Order: Zoom out, Zoom in. Segments: no own glass; hover/press overlays as UI-613 but **no scale**; transition background-color/box-shadow/opacity/color 150 ms ease-out; focus-visible is an **inset** 2 px ring `rgba(0,0,0,0.25)› / `rgba(255,255,255,0.40)›; disabled opacity 0.3. Divider on the Zoom-in segment's inline-start edge: 1 px wide, from 22 % to 78 % of the segment height (7.48 px inset top and bottom → 19.04 px long), `rgba(0,0,0,0.15)› / `rgba(255,255,255,0.20)›. At rest Zoom out is disabled (30 %); at 6× Zoom in is disabled.

**UI-615 Icons** (lucide 1.73.0; 24 × 24 viewBox, `fill: none›, `stroke: currentColor›, **stroke-width 2.25** in viewBox units, round caps and joins; centred in their button):

| icon | rendered size | used by | SVG elements |
|---|---|---|---|
| X | 18 × 18 | Close | `<path d="M18 6 6 18"/>› `<path d="m6 6 12 12"/>› |
| ZoomOut | 16 × 16 | Zoom out | `<circle cx="11" cy="11" r="8"/>› `<line x1="21" x2="16.65" y1="21" y2="16.65"/>› `<line x1="8" x2="14" y1="11" y2="11"/>› |
| ZoomIn | 16 × 16 | Zoom in | ZoomOut + `<line x1="11" x2="11" y1="8" y2="14"/>› |
| GalleryHorizontal | 16 × 16 | toggle while **snug** | `<path d="M2 3v18"/>› `<rect width="12" height="18" x="6" y="3" rx="2"/>› `<path d="M22 3v18"/>› |
| RectangleHorizontal | 16 × 16 | toggle while **bleed** | `<rect width="20" height="12" x="2" y="6" rx="2"/>› (1.73.0 geometry; later lucide versions changed it to `y=5 h=14› — use 1.73.0) |

Stroke width scales with the icon: on screen 2.25·(18/24) = 1.6875 px for X, 2.25·(16/24) = 1.5 px for the others.

**UI-616 Layout toggle** (`:341-366, 410-440›): visible ≥md only; icon = miniature of the **current** layout; tooltip names the **target** ("Theater" when snug, "Peek" when bleed). Activation: flip snug ⇄ bleed, persist under key `ramka-docs-slides-layout› (values `snug|bleed›; storage failures ignored; read once at mount, default `snug›), rebuild the slide track at the active index (no geometry animation, zoom dropped — but the toggle is hidden while zoomed). Unless reduced motion, the swap is presented as a full-viewport crossfade from the old frame to the new (browser default View Transition, UI-710). The toggle also hides while pulling and while zoomed (UI-622/623).

**UI-617 Tooltips** (Base UI; provider `delay=600› inside the viewer; `DC/ui/tooltip.tsx›): on Close ("Close"), Zoom out, Zoom in, layout toggle. Shown below the control (`side: bottom›, 4 px offset, centred), popup: background = foreground colour (`#0a0a0a› light / `#fafafa› dark), text = background colour (`#ffffff› / `#000000›), 12 px / 16 px, padding 6 × 12, radius 8, max width 320; arrow 10 × 10 square rotated 45°, radius 2, same colour, pointing at the control. Enter: fade 0→1 + scale 0.95→1 + translate-y −8→0 px; exit: fade 1→0 + scale 1→0.95 (no slide); both 150 ms `ease› `[VERIFY-LIVE]› (tw-animate-css defaults). Open delay 600 ms after hover starts; once one tooltip has been open, moving to a sibling opens instantly (Base UI provider warm window, default 400 ms `[VERIFY-LIVE]›). Disabled controls show none. Tooltips are pointer-hover affordances; focus-triggered display `[VERIFY-LIVE]›.

### 8.6 Bottom placard and strip

**UI-618 Placard** (`:585-617›): absolute, full width, bottom 0, non-interactive, column centred, horizontal padding 12, bottom padding `110 + safe-bottom› (reserves the docked strip row), z 30. Caption: single line, ellipsis truncation, max width `viewport − 24›, Inter 500, 13 px / 16.25 px (line-height 1.25), centred, `#171717› / `#fafafa›; text swaps instantly on index change. Counter: present in the tree for AT, "`{current} of {total}›", visually hidden at all widths on the homepage (`thumbnails="always"› ⇒ sr-only); if rendered it would be 11 px / 1.25, tabular numerals, `#737373› / `#a1a1a1›. No gap between caption and counter (counter takes no space).

**UI-619 Strip dock** (`D/lightbox-demo/thumbnail-strip-scroll-link.css:16-34›; `D/_components/lightbox-chrome.tsx:573-581›): in LTR the strip lives **inside the Slides scroller** as a sticky element pinned to the scrollport with zero net inline size (does not change slide geometry or snap positions), aligned to the bottom, padding inline 12 and bottom `16 + safe-bottom›, z 2 within Slides. Consequences the port MUST reproduce: wheel/trackpad scrolling while the pointer is over the strip scrolls the **slides** (and so the strip via coupling); touch-drag starting on the strip scrolls the slides `[VERIFY-LIVE]›; the dock itself is non-interactive (only the strip is). In RTL the strip is rendered at the end of the placard instead (12 px below the caption, bottom padding 16) — same visual position, but wheel over it does **not** scroll the slides.

**UI-620 Strip cosmetics** (`thumbnail-strip-scroll-link.css:36-142›): strip root full dock width, padding-block 5 (total height 82); edge fade mask 40 px on both inline ends with alpha stops `0, 0.156, 0.5, 0.844, 1› at `0, 25, 50, 75, 100 %› of the fade (smoothstep). Track: horizontal flex, gap 10, vertically centred. Thumb: 72 × 72, radius 8, clip, no border/padding/background; image cover-fit, centre crop, non-interactive image; no hover/active/selected styling (non-active thumbs are never dimmed). Indicator: stationary, centred on the strip root (50 %/50 %), 82 × 82 border-box, radius 11, 2 px solid `#000000› / `#ffffff›, non-interactive, above thumbs. Because the active thumb is kept on the midline, the indicator frames it (3 px gap between thumb and stroke).

### 8.7 State-driven chrome

**UI-621 Chrome hide recipe** (`D/lightbox-demo/pull-progress.css:56-130›): a "hideable" element at rest has opacity 1 and is visible with transition `opacity 200ms ease, visibility 0s›; first frame after mount starts at opacity 0 (so chrome fades in over 200 ms `ease› on open). Hiding: opacity → 0 over 200 ms `ease›; visibility flips to hidden **after** 200 ms (interactive/tabbable until then). Showing: visibility immediately, opacity → 1 over 200 ms.

**UI-622 While zoomed** (`content.zoomed›; armed at zoom-in commit, held through zoom-out until finished): placard hides (recipe); strip dock hides (`zoom-hide›); layout toggle hides; on <md the whole top row hides; ≥md zoom capsule and Close stay. Slides are raised above the placard (z 10 vs 0) and the dock drops to z 0 so zoomed media paints over the fading strip; the top row (z 30) stays above zoomed media. Snug ≥md: the zoomed active card is raised above neighbours (z 1).

**UI-623 While pulling / pull-dismissing**: all hideable chrome (top row, toggle, placard, dock) hides with the recipe; once the dismiss commits (`pull_dismissing›) the transition is removed so they reach opacity 0 instantly. Backdrop follows UI-607.

**UI-624 Snug neighbour dimming (≥md only)** (`pull-progress.css:30-53›): inactive items: `opacity = 1 − 0.85·pull›, and an additional filter `opacity(1 − m)› + `blur(6·m px)› with `m = max(pull, zoom_progress)›. Opacity transitions with the pull-snap duration/easing (fallback 500 ms `cubic-bezier(0.16,1,0.3,1)›), none while pulling/dismissing; the filter is never transitioned (tracks `zoom_progress› live). At 2× neighbours are fully transparent.

**UI-625 Stacking** (back → front): page; backdrop; Content [slides (z auto, 10 when zoomed) ⊃ (slides content, dock z 2 / 0 zoomed)] ; placard z 30 (0 when zoomed); top row z 30; tooltips above all.

**UI-626 Dark-mode deltas** (summary): backdrop #fff→#000; tile bg #f5f5f5→#171717; hairlines black 10 %→white 12 %; glass fill white 55 %→neutral-900 45 %, border black 20 %→white 25 %, icons #171717→#fff, overlays black 5/9 %→white 8/12 %, rings black 25 %→white 40 %; caption #171717→#fafafa; indicator #000→#fff; tooltip #0a0a0a/#fff → #fafafa/#000.

### 8.8 Page coupling

**UI-627 Trigger scroll-into-view** (`L/lightbox-root.tsx:486-547›, `L/scroll-trigger.ts:86-127›): (a) after the open motion completes, and (b) after every index change while open, debounced until 120 ms without further index changes (never on the open edge itself), the page scrolls **instantly** so the close-target trigger (UI-207 resolution) is fully visible with `block: nearest›, honouring the tile's 48 px scroll margin and the document's top scroll padding (56 px <md, 0 ≥md, `D/layout.tsx:74›). Hidden behind the opaque backdrop, so it is invisible; it determines where the close morph lands.

**UI-628 Hidden items.** Items 12–13 have no trigger: opening is only possible via 11; closing from 12/13 morphs into and returns focus to tile 11.

**UI-629 Safe areas.** All `safe-*› terms above are the platform safe-area insets (0 on desktop).

**UI-630 Worked geometry (normative for AT-H tests).** Light mode, safe areas 0, layout snug.
- Grid, 1280 wide: S = 976, c = 235, column x = 0, 247, 494, 741 (relative to the grid origin). Tile heights / y: col 1: #0 156.667 @0, #1 293.75 @168.667, #2 137.083 @474.417; col 2: #3 235 @0, #4 132.188 @247, #5 220.313 @391.188; col 3: #6 141 @0, #7 282 @153, #8 164.5 @447; col 4: #9 132.188 @0, #10 293.75 @144.188, #11 161.563 @449.938. Column height incl. margins 623.5.
- Grid, 412 wide: S = 364, c = 116, column x = 0, 124, 248. col 1: #0 77.333 @0, #1 145 @85.333, #2 67.667 @238.333, #3 116 @314; col 2: #4 65.25 @0, #5 116 @73.25, #6 79.75 @197.25, #7 145 @285; col 3: #8 87 @0, #9 65.25 @95, #10 145 @168.25, #11 108.75 @321.25. Column height 438.
- Viewer 1280 × 720 at index 0: content box height 510; card widths `w(r) = min(1216, 510·r)› → #0 382.5, #1 764.76, #2 906.67, #3 816, #4–#6 382.5, #7–#8 816, #9 510, #10 382.5, #11 408, #12 816, #13 510; leading spacer 428.75, trailing 365. Media #0 = x 448.75–831.25, y 72–582, radius 10. Close x 1232–1268, y 12–48; capsule 1150–1224; toggle 1106–1142. Strip root x 12–1268, y 622–704; pad 592/592; active thumb x 604–676, y 627–699; indicator x 599–681, y 622–704. Caption line box y 593.75–610, centred on x 640. `strip.track_x = −82·i› at rest on index i.
- Viewer 412 × 839 at index 0 (<md): content box 412 × 637 (y 64–701); media #0 412 × 549.333 at y 107.833, radius 0; Close x 364–400, y 12–48 (no capsule/toggle); strip root x 12–400, y 741–823, pad 158/158; caption y 712.75–729; slide stride 432 (412 + 20 gap).

## 9. Browser behaviour the port must emulate [BROWSER-EMULATED]

Each item: observable behaviour → best-known parameters → validation. Items owned by companion specs (scroll-snap physics, fling, View-Transition morph) are listed only where this spec's UI depends on them.

**UI-700 CSS transition semantics.** Every demo transition (backdrop/content 360 ms, chrome 200 ms, glass 150 ms, strip fade 200 ms) MUST follow CSS Transitions Level 1: a change mid-flight starts a new transition **from the current value**; if the new target equals the running transition's start value, the new duration is multiplied by the *reversing shortening factor* (fraction of the old transition completed) and the easing restarts; `transition-delay› holds the old value; `visibility› interpolates as a step that is "visible" whenever either endpoint is visible (so hiding keeps it visible for the delay, showing makes it visible immediately). Validate: on ramka.dev start a pull, release after 100 ms, sample chrome opacity per frame (`requestAnimationFrame› + `getComputedStyle›).

**UI-701 First-frame starting values (`@starting-style›).** Backdrop, Content and every hideable chrome element start their first displayed frame at opacity 0 and transition to their resting value. Port: create the element with the starting value, then target the resting value on the next frame.

**UI-702 Easing evaluation.** `cubic-bezier› must be solved for `t› given `x› (Newton/bisection to < 1e-6), matching browser output within 1e-3. Keyword map in §0.

**UI-703 Sequential focus navigation, focus fix-up and modality** — UI-202…UI-208.

**UI-704 Button activation and pressed state** — UI-111. Pressed (":active") appearance applies while a pointer is down on the control or Space is held on it; it ends on release, cancel, or pointer leaving (Chromium keeps `:active› while the pointer is captured outside — `[VERIFY-LIVE]›).

**UI-705 Hover gating.** Tailwind v4 wraps hover styles in `@media (hover: hover)›: hover overlays and hover tooltips only on devices with a hovering pointer; never after a touch tap. Hover follows the pointer position each frame (including when content moves under a still pointer).

**UI-706 Backdrop filter.** `backdrop-filter: blur(40px) saturate(1.5)›: Gaussian blur with **standard deviation 40 px** of the already-rendered content behind the element, clipped to the element's rounded shape, then a saturate matrix (Filter Effects spec, s = 1.5), then the element's own fill/border/shadows on top. Edge pixels sample with edge clamp/mirror (Chromium mirrors at the backdrop root edge). Rune: `backdrop_blur(sigma)› takes sigma ⇒ 40; saturation must be applied in the same pass or approximated by a colour matrix. Validate by pixel-diffing a screenshot of the Close button over a known photo region (tolerance ΔE ≤ 3).

**UI-707 Mask gradient** for the strip edges — UI-620; linear interpolation of alpha between stops in premultiplied space.

**UI-708 Multi-column layout** for the grid — UI-603 (explicit columns; forced breaks preserve the bottom margin of the tile before the break).

**UI-709 Text.** Inter at the given sizes, single-line `text-overflow: ellipsis› truncation for the caption, `font-variant-numeric: tabular-nums› for the counter, grayscale AA on macOS. Line boxes use the CSS line-height (glyphs vertically centred in the line box).

**UI-710 Default View Transition crossfade** (layout toggle only). `document.startViewTransition› with no names: the whole viewport old frame fades out while the new fades in, both `0.25 s›, timing `ease›, blended additively (`plus-lighter›) so mid-transition opacity stays 1 (UA stylesheet defaults). Under reduced motion or no API: instant swap. Input during the 250 ms is not delivered to the viewer `[VERIFY-LIVE]›.

**UI-711 Scroll chaining over the docked strip** — UI-619. Plus: the carousel's snap/settle behaviour (companion spec). Best-known engine parameters for reference when matching wheel/programmatic animations: Chromium `ScrollOffsetAnimationCurve› ease-in-out `(0.42, 0, 0.58, 1)›; wheel ("inverse delta") duration `clamp(12 − (|Δ| − 120)/60, 6, 12)/60 s› = 100–200 ms; programmatic smooth `min(√|Δ|, 0.7·60)/60 s›; keyboard constant 150 ms. WebKit `ScrollAnimationSmooth›: ease-in-out, `min(distance/1000 px·s⁻¹, 200 ms)›. ramka itself never uses smooth scrolling for navigation (UI-006); these matter only for native snap settles (companion spec). Validate: on ramka.dev, record `scrollLeft› of `[data-ramka-slides]› per frame after a 1000 px horizontal wheel (Chrome) and fit.

**UI-712 Key auto-repeat** — UI-110.

**UI-713 Instant scroll-into-view** — UI-627 (`behavior: instant›, `block/inline: nearest›, scroll-margin and scroll-padding honoured).

**UI-714 Page pinch / OS magnification.** On the web target, browser page pinch-zoom and ctrl+wheel page zoom must not trigger while the viewer is mounted (ramka's native pinch guard, `L/use-native-pinch-guard.ts›); keyboard ⌘/Ctrl `+ − 0› page zoom must still work (UI-101). Native: ignore OS magnify events outside the zoom engine.

**UI-715 Reduced motion source.** `prefers-reduced-motion: reduce› ⇔ OS "reduce motion" (macOS Accessibility; web media query). ramka samples it at mount/use; effects: no morph (fade path), zoom/pan animations 0 ms, pull snap 0 ms, no strip scrub, layout toggle without crossfade. Rune: `system_reduced_motion›.

**UI-716 Live-region announcement** — UI-306 (polite: queued after current speech; atomic: whole text).

**UI-790 Live-site validation procedure.** For every `[VERIFY-LIVE]› and `[BROWSER-EMULATED]› item: run Chromium (Playwright, 1280 × 720, DPR 2, light and dark via `emulateMedia›) against https://ramka.dev; drive the same scripted input as the port's test; sample per frame with an injected `requestAnimationFrame› loop recording `performance.now()›, computed `opacity›/`transform›/`visibility› of the keyed elements (selectors in UI-001), `scrollLeft›, `document.activeElement› and `:focus-visible›. Compare curves to the port's headless trace (Rune `--trace› JSONL) after aligning t = 0 at the input event; pass if positions are within 0.5 px, opacities within 0.01 and event timings within one frame (16.7 ms). Repeat in WebKit for focus/modality items and note divergences.

## 10. Public API surface [LIB]

**UI-800 Parts.** The crate MUST offer these composable parts (names may be idiomatic; behaviour per this spec and companions): Root, Trigger, Portal (viewer layer host), Backdrop, Content, Stage, Slides, VirtualSlides, Slide, Item, Media, Zoom, Close, Previous, Next, ZoomIn, ZoomOut, Counter, Caption, ThumbnailGroup, Thumbnail, ThumbnailStrip, ThumbnailStripTrack; plus `createHandle()›, a Zoom imperative ref, and context accessors for Trigger/Item/Media/Stage render state and payload (`L/index.ts›, `L/lightbox.ts›; `D/_content/lightbox/api/generated.ts›). Required nesting: Root ⊃ {Trigger*, Portal ⊃ {Backdrop?, Content ⊃ {Stage?, Slides ⊃ Slide ⊃ Item ⊃ Zoom? ⊃ Media, chrome parts}}}.

**UI-801 Props and defaults** (`D/_content/lightbox/api/generated.ts:10-566›):

| Part | Prop | Type | Default |
|---|---|---|---|
| Root | `defaultOpen› / `open› + `onOpenChange(open)› | bool | false / uncontrolled; `onOpenChange› fires immediately at the state change |
| Root | `onOpenChangeComplete(open)› | fn | fires after open/close motion settles (not fired for an interrupted close) |
| Root | `defaultValue› / `value› + `onValueChange(itemId, {index, source})› | itemId | first item |
| Root | `itemIds› | string[] | — (SSR paint & VirtualSlides; ignored once items register) |
| Root | `loop› | bool | false |
| Root | `dir› | `'ltr'\|'rtl'› | ltr behaviour; no attribute written if omitted |
| Root | `viewTransition› | bool \| `'default'\|'snappy'\|'relaxed'\|'spring'› | true (= default: 360 ms `(0.44,0.58,0,1)›; snappy 340 `(0.38,0.66,0,1)›; relaxed 400 `(0.48,0.5,0,1)›; spring 450 critically-damped, CSS ≈ `(0.22,1,0.36,1)›) (`L/vt-timing.ts:151-167›) |
| Root | `scrollTriggerIntoView› | option \| option[] \| null; option = `{type:'onChange'\|'onOpenComplete'\|'onClose', behavior:'smooth'\|'instant', block, inline, reveal}› | null; per option `behavior 'smooth'›, `block/inline 'nearest'› (`L/scroll-trigger.ts:86-99›) |
| Root | `morphTo› | `'active'\|'origin'\|'closest'› | active |
| Root | `awaitImageDecode› | bool \| ms | true (≈200 ms cap) |
| Root | `handle›, `defaultPayload›, `onBeforeOpen›, `onBeforeClose› | — | unset |
| Trigger | `itemId› (required), `overflowItemIds›, `payload›, `handle›, `crossfade: 'open'\|'close'\|'both'› | — | crossfade omitted = hard cut |
| Trigger | children render state | `{imageRef, morphRef, open, active}› | — |
| Portal | `container›, `keepMounted› | — | window layer / false |
| Content | `pullToClose› | bool | true |
| Slides | `preload› | int | 1 |
| Slides | `ssrSlideShift› | bool | false (SKIP) |
| VirtualSlides | `preload›, `overscan›, `children(index, itemId)› | int, int | 1, 2 |
| Item | `index›, `itemId›, `caption›; render state `{active, visible, imageRef, morphRef}› | — | — |
| Media | `width›, `height› | px | from child image |
| Zoom | `minZoom›, `maxZoom›, `zoomStep›, `scrollToZoom›, `wheelSensitivity›, `keyboardPanDistance›, `doubleClickDelay›, `onZoomChange› | — | 1, auto (fallback 4), 2, false, 100, 50, 300 ms (`L/lightbox-zoom.tsx:113-118›) |
| Counter | `children({current,total})› | fn | `"{current} / {total}"› |
| Caption | children = pre-registration fallback | — | — |
| Thumbnail | `index› | int | — |
| ThumbnailStrip | `scrubOnSelect›, `wrapSelectCommit(commit, slides, index)› | — | true, calls `commit› immediately |
| Close/Previous/Next/ZoomIn/ZoomOut/Backdrop/Stage/Slide/ThumbnailGroup/Track | element override only | — | — |

**UI-802 Handle** (`createHandle›): `open(itemId?, {payload}?)› (no id = current item; morphs from that item's mounted trigger, else fade), `close()›, `goTo(itemId)› (navigates without opening; source `imperative›), `isOpen›. **Zoom ref**: `zoom›, `maxZoom›, `offsetX›, `offsetY› (content px), `zoomIn()›, `zoomOut()›, `zoomTo(target, {rapid, dx, dy})›, `reset(rapid?)›.

**UI-803 Styling hooks.** Every state in UI-001 MUST be readable by consumer styling (Rune: state passed to view builders / per-part render state) — ramka's contract is data attributes + CSS variables (`--lightbox-pull-progress›, `--lightbox-pull-snap-duration›, `--lightbox-pull-snap-easing›, `--lightbox-zoom-progress› on Content/Backdrop; `--lightbox-thumbnail-strip-travel› on the track; `--lightbox-vt-duration›, `--lightbox-vt-easing›, `--lightbox-vt-root-easing› always on the viewer host).

**UI-804 Demo component** (`LightboxGallery›, `D/_components/lightbox-chrome.tsx:267-340›) is demo code, not library: props `items, ariaLabel, preload=3, maxZoom=6, thumbnails='desktop'\|'always'\|'never', zoomControls=true, pullToClose=true, backdrop='scrim'\|'solid', slidesLayout='bleed'\|'snug', layoutToggle=false, renderItem, overlay, portalProps, ssrSlideShift, captionFallback›. The demo app SHOULD implement it so the e2e fixtures (photos-app: bleed, desktop strip, scrim → `rgba(255,255,255,0.9)› / `rgba(0,0,0,0.9)›) and the homepage share one skin.

## 11. Explicitly out of scope (SKIP)

- **S-01 SSR & hydration:** `itemIds› pre-paint, `ssrSlideShift›, `data-ssr-shift›/`data-ssr-active›, `scroll-initial-target›, server-paint gating, Caption fallback *during hydration* (keep the fallback semantics of UI-451 for API parity only), `data-positioned› SSR hiding motive.
- **S-02 CSP:** `CSPProvider›/`nonce›, CSSOM fallback rule delivery, injected stylesheets, React style hoisting.
- **S-03 React plumbing:** `render› prop / `useRender›, `mergeProps› (keep only "consumer handler first, can suppress", UI-100), `flushSync› (keep the synchronous-commit *observable*), `useSyncExternalStore›, lazy chunk loading and warm-up (zoom/pull/morph loaders, `prefetchZoomRuntime›, failure fallbacks), React-portal event re-bubbling guard (UI-101 step 2 reduces to "events from other layers").
- **S-04 Browser bug workarounds:** Safari multicol abspos paint (grid cells for overlays), WebKit button-as-grid, WebKit sticky-in-RTL (keep only the observable strip placement of UI-619), Firefox ScrollTimeline `duration:1›, Safari keyframe-0 flash avoidance (two-frame scrub drop), iOS address-bar touch containment, iOS `scrollbar-width› note, Chrome `checkVisibilityCSS› alias, `focusVisible› focus-option polyfill behaviour, `-0› normalisation, scroll anchoring opt-out, Safari tile repaint after jumps, ScrollTimeline vs JS-mirror dual path (UI-504 requires one zero-latency mapping), the 1000 ms WebKit unzoom extent poll (UI-511 keeps the observable).
- **S-05 Engine-specific morph plumbing:** composited WAAPI vs CSS paths, `?vtstock›/`vtab› switches, `data-ramka-vt-composited*› markers, view-transition name isolation.
- **S-06 Dev warnings** (UI-308) beyond optional debug logs.
- **S-07 Next.js image pipeline:** srcset/AVIF/WebP variants, `sizes›, CDN hashing; LQIP is optional.
- **S-08 Page extras:** testimonial "glass shine" pause, analytics, structured data, the rest of the landing page.
- **S-09 Low-end heuristic on native:** `isLowEndDevice()› (`deviceMemory < 4› or `hardwareConcurrency < 4›, `L/vt-constants.ts:26-49›) applies only to the web target; native macOS is treated as capable.

## 12. Acceptance tests

### 12.1 Harness contract

Tests run in-process against the real runtime with a virtual clock (Rune: `App::headless_runtime› + `Runtime::frame(1/60)›), no GPU unless a test says "pixels". Each test states **Setup → Input → Expected**. Timing tolerances: one frame (16.7 ms) on event times, 0.5 px on positions, 0.01 on opacity, unless stated.

- **H-01 Device profile.** Default "capable" (morph enabled; ramka forces `hardwareConcurrency = deviceMemory = 8›, `E/support/test.ts:20-32›). Reduced motion off unless stated.
- **H-02 Viewports.** Desktop 1280 × 720, DPR 1 (`playwright.config.ts› desktop projects); "Pixel 7" 412 × 839, DPR 2.625, touch; "iPhone 15" 393 × 659, DPR 3, touch.
- **H-03 settle(open).** After activating a trigger: wait until Content is present, then until `transition_phase› has been non-none and returned to none, or 3000 ms elapsed with no phase (`E/support/lightbox.ts:38-63›). *Port note:* the virtual clock makes this deterministic; assert the phase actually occurred where the test says so.
- **H-04 zoomSettled.** Sample `zoom.active› every 60 ms; "stable" = |Δscale| < 0.001 ∧ |Δx| < 0.5 ∧ |Δy| < 0.5 versus the previous sample; return after 3 consecutive stable samples; fail after 5000 ms (`:102-121›).
- **H-05 dragBy(from, Δ).** Mouse: move to `from›, button down, 12 equal moves to `from + Δ› (one per frame), button up (`:221-231›).
- **H-06 touchDrag(from, Δ).** One touch point: down at `from›; 14 moves to `from + Δ·k/14› (k = 1…14), 8 ms apart, each on its own frame; up at `from + Δ› (`:253-273›). Pointer type = touch.
- **H-07 centreOf(key)** = centre of the element's presented rect. `activeZoom› = the zoom host of the active item (neighbours are preloaded too).
- **H-08 Phase recorder.** Log every change of `transition_phase› with its time; `phaseDuration(p)› = time of first change away from `p› minus time `p› began (`:143-161, 212-218›).
- **H-09 Fixtures.**
  - **F-PHOTOS** (`D/(docs)/examples/lightbox/photos-app/photos-app-view.tsx›): 48 square-tile triggers in a 5-column grid; items `photo-0…photo-47›, alt `"Photo {i+1}"›, caption `"July {(i mod 28)+1}, 2024"›, intrinsic sizes cycling with period 6: 1600×1067, 1067×1600, 1600×1600, 1600×900, 1200×1600, 1600×1200. Root `loop›, instant `scrollTriggerIntoView› ×2, `awaitImageDecode=false›. Viewer = demo gallery with `backdrop solid›, layout **bleed**, thumbnails **desktop** (strip ≥md only), `preload 3›, `maxZoom 6›, counter `"{c} of {n}"›.
  - **F-PHOTOS-RTL**: same with Root `dir=rtl› and page direction RTL.
  - **F-HOME**: the homepage demo (§8), snug unless stated, no stored layout preference.
  - **F-RTL-HANDLE** (`D/(docs)/docs/lightbox/rtl-demos.tsx:28-91›): LTR page; RTL Root bound to a handle; 6 items; a page button "פתיחת הגלריה" calls `handle.open(item0)›; in-viewer overlay buttons "First"/"Photo 4"/"Last" call `handle.goTo(items[0|3|5])›.

### 12.2 Ported from ramka e2e (Playwright)

**AT-E01 Arrow keys move and report position** — `E/carousel.spec.ts:15-31›. Setup: F-PHOTOS, desktop, open trigger 0, settle. Input: ArrowRight, then ArrowLeft. Expected: initially `active_index 0›, counter "1 of 48"; after ArrowRight `1›, `direction forward›, "2 of 48"; after ArrowLeft `0›, `backward›, "1 of 48".

**AT-E02 Horizontal trackpad scroll advances** — `:33-53›. Setup: as E01. Input: pointer to centreOf(activeZoom) = (640, 327) (bleed content box x 48–1232, y 72–582); one horizontal wheel event Δx = +1000, Δy = 0 (pixel-precise). Expected: `active_index› becomes 1 (exactly one step; slide stride 1280, midpoint 640), counter "2 of 48".

**AT-E03 Loop backward** — `:55-60›. Setup: as E01. Input: ArrowLeft. Expected: `active_index 47›, "48 of 48".

**AT-E04 All slide boxes, windowed items** — `:62-75›. Setup: as E01. Expected: `slide_count = 48›; `0 < items_mounted < 48› (preload 3 ⇒ exactly 7: indices 45, 46, 47, 0, 1, 2, 3 — the window wraps under `loop›, distance `min(|d|, n − |d|) ≤ preload›, `L/lightbox-item.tsx:152-161›); exactly one active item, index 0.

**AT-E05 Inactive slides inert** — `:77-81›. Expected: a mounted non-active item is inert (not focusable, not hittable, hidden from AT); the active item is not.

**AT-E06 Resize keeps active slide (full-width)** — `:94-148›. Setup: real window 1280 × 800, F-PHOTOS, open trigger 20, settle; record every write of `active_index›. Input: resize to 1180×800, 1060×700, 940×600, 1060×700, 1280×800, waiting 150 ms after each. Expected: final `active_index 20›; recorded writes = **[]** (no transient change at any step).

**AT-E07 Resize keeps active slide (aspect-fit)** — same file. Setup: F-HOME (snug), open trigger 9. Input/Expected: as E06 with index 9.

**AT-E08 Zoom bounded at rest** — `E/zoom.spec.ts:20-25›. Setup: F-PHOTOS desktop open 0. Expected: `zoom_out.disabled›, `!zoom_in.disabled›, `!zoom.active.zoomed_attr›, scale = 1 ± 0.005.

**AT-E09 Zoom-in marks state** — `:27-39›. Input: activate Zoom in. Expected: `zoomed_attr›, `content.zoomed›, Zoom out enabled; zoomSettled scale > 1.5 (exactly 2 ± 0.005); while zoomed the zoom surface owns touch/pointer drags (a drag pans the image, the carousel never scrolls — ramka asserts `touch-action: none›).

**AT-E10 Drag pans zoomed image** — `:41-61›. Setup: after E09 settled (record `before›). Input: dragBy(centreOf(activeZoom), (−140, 0)). Expected: zoomSettled `x < before.x − 20› (ideal ≈ before.x − 140 within pan bounds); `|scale − before.scale| < 0.05›.

**AT-E11 Arrows pan instead of navigating while zoomed** — `:63-77›. Input: after E09, ArrowRight. Expected: `|x − before.x| > 10› (ideal −100 ± 12 at 2×, UI-105/106); `active_index› still 0.

**AT-E12 Navigating resets zoom** — `:79-95›. Input: after Zoom in (zoomed_attr present), End. Expected: `active_index 47›; `!content.zoomed›; Zoom out disabled; zoomSettled scale = 1 ± 0.05.

**AT-E13 Ctrl+wheel zooms toward pointer** — `:97-113›. Setup: zoom host box B. Input: pointer at (B.x + 0.25·B.w, B.y + 0.5·B.h); physical Control down; wheel (0, −400); Control up. Expected: zoomSettled scale > 1.1 (ideal 2: `min(1 + 400/100, 2)›, `L/gesture-math.ts:285-288›); `x > 0› (focal left of centre pushes the image right).

**AT-E14 Open morph runs and settles** — `E/morph.spec.ts:25-49›. Setup: F-PHOTOS desktop, phase recorder. Input: activate trigger 0, settle. Expected: phases exactly [opening, none]; `phaseDuration(opening) > 80› ms (ideal 360 ± 1 frame); `content.open›; dialog role + modal; no morph-only state left on any element; `page.scroll_locked›.

**AT-E15 / AT-E16 Composited vs stock morph path** — `:51-87›. SKIP as written (S-05). Replacement: the port has one morph backend; assert it produces the E14 phases and leaves no transient state after settle.

**AT-E17 Escape reverses morph and cleans up** — `:89-116›. Setup: E14 settled. Input: Escape; wait until Content not present; settle. Expected: phases [opening, none, closing, none]; `phaseDuration(closing) > 80›; `!page.scroll_locked›; no leaked morph/timing state; `focus.key› = trigger 0, `focus.visible› true (UI-207).

**AT-E18 Reduced motion: no morph, still opens** — `:118-133›. Setup: reduced motion on. Input: activate trigger 0; later Escape. Expected: `content.open›; phase log **[]** throughout; after Escape, Content not present; phase log still [].

**AT-E19 Second open from another trigger** — `:135-148›. Input: open 0, Escape, wait gone + settled, open 3. Expected: phases [opening, none, closing, none, opening, none]; `content.open›; active item index 3.

**AT-E20 Tap morph (mobile)** — `E/mobile/morph.spec.ts:39-56›. Setup: F-PHOTOS, Pixel 7 and iPhone 15. Input: tap trigger 0. Expected: as E14 (phases [opening, none], > 80 ms, open, modal, no leak).

**AT-E21 Platform composited path** — `:58-71›. SKIP (S-05).

**AT-E22 Close tap reverses and cleans up (mobile)** — `:73-93›. Input: after E20, tap Close (zoom buttons and strip are hidden <md). Expected: phases [opening, none, closing, none]; closing > 80 ms; `!page.scroll_locked›; viewer layer fully removed (no portal host).

**AT-E23 Reduced motion tap (mobile)** — `:95-103›. Expected: `content.open›, phase log [].

**AT-E24 Swipe advances** — `E/mobile/touch/swipe.spec.ts:17-26›. Setup: F-PHOTOS Pixel 7, open 0; centre = centreOf(activeZoom) ≈ (206, y). Input: touchDrag(centre, (−round(1.6·206) = −330, 0)). Expected: `active_index 1›, "2 of 48". (−330 px is past the 50 % midpoint of the 432 px stride, independent of fling velocity.)

**AT-E25 Swipe back** — `:28-36›. Input: E24, then touchDrag(centre, (+330, 0)). Expected: `active_index 0›, `direction backward›.

**AT-E26 Long pull dismisses** — `E/mobile/touch/pull-to-dismiss.spec.ts:19-28›. Setup: Pixel 7, open 0. Input: touchDrag(centre, (0, +320)). Expected: Content removed; settled; `!page.scroll_locked›. Intermediate (pull spec, `L/pull-math.ts:46-68›): damped y = 120·(1 − e^(−320/120)) = 111.66 px, progress 1, scale 0.85.

**AT-E27 Short pull snaps back** — `:30-44›. Input: touchDrag(centre, (0, +60)). Expected: `content.open› stays; never `pull_dismissing›; `pull_snapping› clears within 5000 ms (ideal ≈ 270 ms). Intermediate: y = 47.22 px, progress 0.6, scale 0.91; release velocity from the last 5 samples < 400 px/s.

**AT-E28 Swipe with vertical noise is not a pull** — `:46-60›. Input: touchDrag(centre, (−330, +40)). Expected: `content.open›; `active_index ≠ 0›; never `pull_dismissing› (direction lock resolves horizontal after 6 px, `L/pull-math.ts:84-89›).

**AT-E29 RTL viewport** — `E/rtl.spec.ts:35-44›. Setup: F-PHOTOS-RTL desktop open 0. Expected: Slides layout direction is RTL.

**AT-E30 RTL mirrors arrows** — `:46-63›. Input: ArrowLeft, then ArrowRight. Expected: "1 of 48" → ArrowLeft ⇒ index 1, forward, "2 of 48" → ArrowRight ⇒ index 0, backward, "1 of 48".

**AT-E31 RTL scroll goes negative** — `:65-86›. Expected: `scroll_physical = 0› at index 0; after ArrowLeft (index 1) `< 0› (= −1280); after another ArrowLeft (index 2) smaller still and `|s2| = 2·|s1| ± 0.5› (−2560).

**AT-E32 RTL Home returns exactly to 0** — `:88-99›. Input: ArrowLeft ×2 (index 2, `scroll_physical < 0›), Home. Expected: index 0 and `scroll_physical === 0› exactly.

**AT-E33 RTL active slide centred** — `:101-124›. Input: ArrowLeft four times. Expected: after each, index k ∈ {1,2,3,4} and |centre(active item) − centre(Slides viewport)| < 2 px.

**AT-E34 RTL strip advances in index order** — `:126-167›. Expected: `strip.track_x = 0 ± 0.5› at index 0; ArrowLeft, wait 600 ms: `track_x > 0› (= +82 for 72 px thumbs + 10 gap), and |centre(active tab) − centre(strip root)| < 0.5.

**AT-E35 / AT-E36 RTL morph snapshot anchoring** — `:183-232›. Setup: F-PHOTOS-RTL; open trigger 3; later Escape. Expected: throughout both morphs the animated snapshot's box is anchored to the morph group's **physical left/top** (its left offset is 0, never ≈ ±739 px — the trigger↔destination width difference) (`:217-218›). Port form: sample the morph layer rect each frame and assert it equals the interpolated group rect.

**AT-E37 RTL zoom pans physically** — `:255-269›. Setup: for LTR (F-PHOTOS) and RTL (F-PHOTOS-RTL): open 0, Zoom in, zoomSettled (scale > 1.5). Input: ArrowRight. Expected: |Δx_ltr| > 10; `sign(Δx_rtl) = sign(Δx_ltr)›; `|Δx_rtl − Δx_ltr| < 0.5›; index 0 in both; RTL scale unchanged ± 0.05.

**AT-E38 RTL advancing key still pans when zoomed** — `:271-286›. Input: RTL zoomed, ArrowLeft. Expected: |Δx| > 10; index 0.

**AT-E39 RTL End releases zoom** — `:288-301›. Input: RTL zoomed, End. Expected: index 47; `!content.zoomed›; scale 1 ± 0.05.

**AT-E40 RTL thumbnail click selects its own index** — `:309-330›. Input: activate thumbnail ordinal 5. Expected: `active_index 5›, active item index 5, `thumb[5].active›.

**AT-E41 RTL imperative API on an LTR page** — `:343-389›. Setup: F-RTL-HANDLE desktop; capture warning/error logs. Input: press "פתיחת הגלריה"; then "Photo 4"; then "First". Expected: viewer visible; page direction LTR, viewer RTL; `portal.dir = rtl›; after open index 0 and `scroll_physical === 0›; after goTo(3): index 3, `scroll_physical < 0›, active item 3; after goTo(0): index 0, `scroll_physical === 0›; zero log lines containing "[ramka]" (or the port's equivalent prefix).

**AT-E42 Low-end device: no morph** — `E/low-end-device.spec.ts:19-37›. Setup: web target with hints `hardwareConcurrency = 2›, `deviceMemory = 1›. Input: activate trigger 0; Escape. Expected: `content.open›; phase log [] throughout; after Escape Content removed; `!page.scroll_locked›.

**AT-E43 Capable device: morph** — `:43-55›. Setup: hints 8/8. Expected: within 5000 ms phase log = [opening, none]. (Thresholds: low-end iff `deviceMemory < 4› or `hardwareConcurrency < 4›, `L/vt-constants.ts:26-49›; native = capable.)

### 12.3 Source-derived tests — keyboard (AT-K)

Unless stated: a 3-item gallery (`n = 3›), no Stage, Content focused, index 0, no loop, Zoom on each item with `maxZoom 6›.

**AT-K01 Home/End** (`L/lightbox.test.tsx:915-919›). Input: End; Home. Expected: index 2 (key handled); index 0.
**AT-K02 Boundary without loop** (`:921-925›). Input: ArrowLeft at 0. Expected: index 0; key **not** handled (propagates to the platform/app `on_key›); ArrowRight at 2 likewise.
**AT-K03 Loop wrap** — `loop=true›. Input: ArrowLeft at 0; ArrowRight at 2. Expected: 2; 0. Home at 2 → 0, End at 0 → 2 (never wrapped beyond).
**AT-K04 Vertical arrows** — Input: ArrowDown, ArrowUp. Expected: 1, 0 — in both LTR and RTL.
**AT-K05 Stage scoping** (`:980-1006›). Setup: Stage around the slides plus a focusable sidebar outside the Stage inside Content. Input: focus sidebar; ArrowRight; `+›; Escape. Expected: index stays 0 and the key is not handled; `+› is handled (swallowed) but no zoom; Escape closes. With focus on Content itself ArrowRight navigates.
**AT-K06 Modifiers ignored** — Input: Cmd+`+›, Ctrl+`0›, Alt+ArrowRight, Cmd+ArrowRight. Expected: no zoom, no navigation, none handled. Shift+`=› (`+›) zooms in.
**AT-K07 Typing surface** — Setup: a text field inside Content focused. Input: `+›, ArrowRight, `0›; then Escape. Expected: field receives the characters/caret moves; no zoom/navigation; Escape closes with focus-ring hint true.
**AT-K08 Zoom key chain** — Input: `+› `+› `+› `+› pressed within 100 ms total. Expected committed targets 2, 4, 6, 6 (fourth clamped); Zoom in disabled at 6; then `-› ×3 → 3, 1.5, 1; `=› → 2; `0› → 1 (animated 300 ms `ease-in-out›, centre-focal). Reduced motion: each step applies on the next frame with no animation.
**AT-K09 Zoom keys during a fling** — Setup: start a slide fling (navigation locked). Input: `+›, ArrowRight, End, Zoom-in click. Expected: `+› handled but no zoom; ArrowRight/End dropped (index unchanged when the fling ends unless the fling itself moved it); click ignored.
**AT-K10 Keyboard pan** (`:6150-6188›). Setup: zoom `zoomTo(2, rapid)›, image overflowing both axes. Input: ArrowRight. Expected: `offsetX ∈ (−56, −44)› content px (ideal −50), `offsetY = 0›; screen `x› ideal −100; motion duration ∈ (350, 750) ms (ideal 617 ± 17); ArrowDown → `offsetY ∈ (−56, −44)›; after `zoomTo(4, rapid)› one more ArrowDown changes `offsetY› by a value in (−56, −44) (constant content-px step).
**AT-K11 Pan into the edge** (`:6190-6205›). Setup: content 400 px wide at 2× in a 400 px viewport (pan range ±100), parked at `offsetX = −100›. Input: ArrowRight. Expected: settles at −100 ± 1e-5 (rubber-band overshoot then spring back with {480, 44}); index unchanged.
**AT-K12 Pan under reduced motion** (`:6207-6230›). Expected: offsets change by exactly −50 (clamped) on the next frame, no animation.
**AT-K13 Zoomed Home/End navigate** — Setup: zoomed 2×. Input: Home from index 1. Expected: index 0; previous slide's zoom reset instantly; `content.zoomed› false.
**AT-K14 Arrows during zoom-in / zoom-out animations** — (a) Press `+› then ArrowRight 50 ms later: arrow is handled, no pan (discrete zoom in flight), no navigation. (b) From 2×, press `-› then ArrowRight 50 ms later: committed zoom is 1 so the arrow **navigates** to index 1 while the zoom-out is still animating (UI-104/105).
**AT-K15 Tablist keys** (`L/lightbox-thumbnail-group.tsx:63-118›). Setup: strip with 3 thumbs, focus thumb 0. Input: ArrowRight; End; ArrowRight; Home. Expected: index 1 with focus on thumb 1 (source `thumbnail›, strip scrub); index 2, focus thumb 2; ArrowRight at the end is **handled** (no fall-through) and nothing changes; index 0, focus thumb 0. Escape from a thumb closes; `+› from a thumb zooms.
**AT-K16 Tablist during lock** — Setup: fling in flight, focus thumb 0. Input: ArrowRight. Expected: handled; no navigation; focus stays on thumb 0.
**AT-K17 Key repeat** — Setup: F-HOME desktop, index 0. Input: ArrowRight key-down then 5 auto-repeat key-downs 33 ms apart. Expected: index 6 after the last repeat; each step an instant slide cut; the strip scrub restarts from its live x on each repeat and, 450 ms after the last repeat, `track_x = −492›.

### 12.4 Source-derived tests — focus (AT-F)

**AT-F01 Initial focus** — F-HOME open 0. Expected: after reveal `focus.key = content›, `focus.visible› false (no ring drawn); no focus during the preparing phase.
**AT-F02 Tab cycle, desktop** — F-HOME 1280 × 720, index 0, not zoomed (Zoom out disabled). Input: Tab ×5. Expected sequence: layout toggle → Zoom in → Close → thumbnail 0 → layout toggle (wrap). From Content, Shift+Tab → thumbnail 0; Shift+Tab again → Close.
**AT-F03 Tab cycle, mobile** — F-HOME 412 × 839. Expected: Tab: Close → thumbnail 0 → Close.
**AT-F04 Tab cycle while zoomed (desktop)** — After Zoom in + 250 ms. Expected: Zoom out → Zoom in → Close → wrap (toggle and strip are hidden; placard has no stops). During the first 200 ms after zooming, the toggle and thumbnail are still reachable (visibility delay).
**AT-F05 No tabbables** — F-HOME 412 × 839 zoomed (top chrome hidden after 200 ms, strip hidden). Input: Tab, Shift+Tab. Expected: focus remains on Content.
**AT-F06 Return focus, keyboard close** — F-HOME: focus tile 3 by keyboard, Enter (opens 3), Escape. Expected: after the close morph completes, `focus.key = tile 3›, ring visible (2 px #2b7fff, offset 2).
**AT-F07 Return focus, pointer close** — Click tile 3, click Close. Expected: focus on tile 3, **no** ring. Same with Close activated by Enter → ring.
**AT-F08 Return focus to closest trigger** — Open tile 11 ("+2"), ArrowRight ×2 (index 13), Escape. Expected: close morph lands on tile 11; focus on tile 11 with ring. (ArrowRight ×1 → index 12 → same result.)
**AT-F09 Stranded focus recovery** — F-HOME desktop: Tab to Zoom in, press Enter three times (1→2→4→6). Expected: Zoom in becomes disabled; focus returns to Content within one frame `[VERIFY-LIVE]›; ArrowLeft then pans (zoomed), not navigates.
**AT-F10 Pointer focus on controls** — Click thumbnail 4 (pointer). Expected: index 4, thumbnail 4 focused without ring (Chromium model); ArrowRight now goes through the tablist (focus moves to thumbnail 5, source `thumbnail›).

### 12.5 Source-derived tests — ARIA, buttons, counter, caption (AT-A, AT-B, AT-C)

**AT-A01 Dialog semantics** — F-HOME open. Expected (accessibility tree): dialog, modal, name "ramka demo gallery"; everything outside hidden; Slides group roledescription "carousel", name "Full-size images"; tablist "Photo thumbnails" with 14 tabs named by item alt, exactly one selected (the active), only it in Tab order; 14 tabpanels each labelled by its tab, only the active one exposed.
**AT-A02 Trigger state** — Before open: tile 0 has haspopup=dialog, not expanded. While open from tile 0: tile 0 expanded and controls the dialog; other tiles not expanded. "+2" tile name "Show 2 more photos".
**AT-A03 Live announcements** — Navigate 0 → 1. Expected: polite announcements "Seashells on the shore" and "2 of 14" (one each; atomic).
**AT-A04 Layout toggle state** — Snug: pressed = true, name "Switch to theater layout", tooltip "Theater". After activation: pressed false, "Switch to peek layout", tooltip "Peek".
**AT-A05 Item roles without strip** — Gallery with `thumbnails="never"›: items are `group›s with roledescription "slide" and names "i of n"; no tabpanels.

**AT-B01 Previous/Next** — 3 items, no loop. Expected: at 0 Previous disabled, Next enabled; Next → 1 (source `button›); at 2 Next disabled. With loop both always enabled; Next at 2 → 0. With 0 items both disabled (no loop) and activation is a no-op (with loop).
**AT-B02 Zoom buttons enablement** (`L/lightbox.test.tsx:6823-6887›). F-PHOTOS desktop. Expected: rest: Zoom out disabled; Zoom in ×3 → 2, 4, 6 then Zoom in disabled; navigate (End) → new slide: Zoom in enabled, Zoom out disabled.
**AT-B03 Zoom button during fling** — Click Zoom in while navigation is locked. Expected: no zoom.
**AT-B04 Close modality** — Close via pointer → close hint off; via Enter/Space → on (see AT-F07).
**AT-B05 Scrim click** — Library-level fixture where Content has empty area. Input: (a) press and release on the empty area; (b) press on the image, drag onto the empty area, release; (c) click on the Backdrop. Expected: (a) closes, (b) does not, (c) closes; all with ring hint off.
**AT-B06 Homepage has no tap-to-close** — F-HOME desktop: click the empty letterbox to the left of the snug card at (100, 360). Expected: stays open (Slides covers Content; no Backdrop/scrim reachable).

**AT-C01 Counter format** — Default formatter: "1 / 12" at index 0 of 12; homepage formatter "1 of 14"; 0 items → "1 / 0".
**AT-C02 Caption follows index** — F-HOME: index 0 "Golden hour in the meadow"; End → "The leaning arches of Pisa"; changes in the same frame as the slide cut.
**AT-C03 Caption fallback** — Caption with fallback "X", items registered without captions: shows nothing (`has_caption› false) once any caption registered; with no registrations at all shows "X".
**AT-C04 Caption truncation** — F-HOME 412 wide: item 11 caption "Hoodoos under a summer sky — Bryce Canyon" fits or ellipsizes within 388 px (pixels: single line, ellipsis if wider).

### 12.6 Source-derived tests — thumbnail strip (AT-T)

**AT-T01 Midline padding** (`L/lightbox-thumbnail-strip.test.tsx:330-342, 860-875›). Root 320 px; thumbs 40/40/40 → pad 140/140; widths 80/40/80 → 120/120. F-HOME 1280: 592/592; 412: 158/158.
**AT-T02 Coupling at rest and mid-scroll** — F-HOME 1280, snug (offsets o = 0, 593.63, 1449.34, … UI-630). Set the slides inline scroll to 296.815 (halfway o0→o1) without settling. Expected: `track_x = −41.00 ± 0.5›; at 593.63 → −82; during a rubber-band past o0 (s < 0) → 0.
**AT-T03 Click scrub curve** — F-HOME 1280 at rest index 0. Input: click thumbnail 5. Expected: in the same frame index 5, slide cut to `s = o[5] = 3352.43›, caption "Concrete against a pale sky", `strip.scrubbing› true; `track_x› at t = 45 / 112.5 / 225 / 337.5 / 450 ms = −164.45 / −313.59 / −394.17 / −408.73 / −410.00 (± 1 px; sample at frame times and interpolate); `scrubbing› false after 450 ms (+ ≤ 2 frames); no morph phase.
**AT-T04 Same-thumb click** — Click the active thumbnail. Expected: nothing changes, no scrub, no `onValueChange›.
**AT-T05 Click during fling** — Expected: dropped (`L/lightbox-thumbnail-strip.test.tsx:804-824›).
**AT-T06 Reduced motion** — Click thumbnail 5. Expected: `track_x = −410› on the same frame; no `scrubbing›.
**AT-T07 Interrupted scrub** — Click 5, at t = 100 ms click 2. Expected: second scrub starts from the live x at 100 ms (−294.24 on the 0→−410 curve) and reaches −164 at +450 ms; index 2 from the second click's frame.
**AT-T08 Keyboard scrubs** — Content ArrowRight from 0: slide cut + 450 ms scrub to −82 (source `keyboard›); Previous/Next (library fixture) likewise with source `button›.
**AT-T09 Swipe never scrubs** — Touch-swipe from 0 to 1: `scrubbing› never true; `track_x› equals the UI-504 mapping of the live scroll every frame (± 0.5).
**AT-T10 Scroll during scrub** — Click 5, then within 200 ms start a swipe. Expected: strip ignores the swipe until t = 450 ms, then jumps to the coupled position (faithful hold).
**AT-T11 Remeasure** — Change root width 1256 → 1000 mid-session. Expected: padding becomes 464/464 within one frame; `track_x› unchanged (travels unchanged).
**AT-T12 Strip hidden when zoomed** — F-HOME: Zoom in. Expected: strip dock opacity → 0 over 200 ms `ease›, hidden (not hittable/tabbable) from t = 200 ms; restored after zoom-out finishes (visible immediately, opacity → 1 over 200 ms).
**AT-T13 Wheel over docked strip** — F-HOME desktop: pointer over the strip at (900, 663); horizontal wheel Δx = +1000. Expected: the **slides** advance by one (index 1) and the strip follows by coupling. RTL fixture: the same wheel over the strip does nothing.

### 12.7 Homepage visual and interaction tests (AT-H)

**AT-H01 Grid geometry 1280** — F-HOME page at 1280 wide. Expected tile rects as UI-630 (± 0.5 px, relative to the grid origin), radius 14, hairline present, tile 11 scrim + "+2" 36 px semibold white.
**AT-H02 Grid geometry 412** — as UI-630 412 numbers, radius 10, "+2" 30 px.
**AT-H03 Breakpoint switch** — Resize 800 → 760 wide. Expected: 4 → 3 columns, column assignment per UI-603, gaps 12 → 8, radius 14 → 10.
**AT-H04 Viewer geometry 1280 × 720** — Open tile 0, settle. Expected: all rects of UI-630 desktop (media, Close, capsule, toggle, strip root, active thumb, indicator, caption).
**AT-H05 Viewer geometry 412 × 839** — Open tile 0. Expected: UI-630 mobile rects; no capsule/toggle; counter not visible but present.
**AT-H06 Snug neighbours** — 1280 × 720 index 1: neighbour cards #0 and #2 visible 20 px from #1's edges; cards are 382.5 / 764.76 / 906.67 wide.
**AT-H07 Open/close fades** — With morph disabled (reduced motion off but no morph path, e.g. low-end web): backdrop and content opacity follow `cubic-bezier(0.16,1,0.3,1)› over 360 ms (at 90 ms ≈ 0.826, 180 ms ≈ 0.972); chrome follows `ease› over 200 ms (at 100 ms ≈ 0.802). Close: reverse to 0 over 360 ms.
**AT-H08 Glass button states (pixels)** — Close button over a uniform mid-grey background: hover adds 5 % black overlay instantly; press adds 9 % and scale 0.96 `[VERIFY-LIVE]› timing; keyboard focus shows a 2 px 25 %-black ring; disabled Zoom out at 30 % opacity and no tooltip on hover.
**AT-H09 Icons (pixels)** — Render each icon at its size and compare to lucide 1.73.0 SVG rasterised with stroke 2.25 (SSIM ≥ 0.98).
**AT-H10 Tooltip** — Hover Close for 599 ms: no tooltip; at 600 ms tooltip "Close" begins entering below (4 px gap, centred), fully in at 750 ms; move to Zoom in: its tooltip appears without the 600 ms delay `[VERIFY-LIVE]›; leave: exit 150 ms.
**AT-H11 Layout toggle** — 1280 × 720, index 3, snug. Input: activate the toggle. Expected: layout bleed (slide width 1280, media inset 48 px), still index 3 with no slide animation, preference stored as "bleed", the frame swap is a 250 ms crossfade; reopen the viewer → bleed; activate again → snug, stored "snug". Reduced motion: no crossfade.
**AT-H12 Zoomed chrome** — 1280: Zoom in. Expected: placard, strip, toggle fade out (200 ms) and hide; capsule + Close remain; neighbours fully transparent and blurred 6 px once `zoom_progress = 1›. 412: pinch-zoom (zoom spec) → top row also hides.
**AT-H13 Pull chrome** — 412 touch: drag down 60 px and hold. Expected: all hideable chrome fading out over 200 ms; backdrop opacity = 1 − 0.6·0.6 = 0.64 with no transition; release → snap back and chrome fades back in.
**AT-H14 Hidden items close to +2** — Open tile 11, ArrowRight → index 12 (caption "First snow in the forest"), Escape. Expected: close morph targets tile 11, dissolving (crossfade both); page scrolled (instantly, while open) so tile 11 is visible with ≥ 48 px margin.
**AT-H15 Dark mode** — System dark. Expected colours per UI-626 (pixel probes: backdrop #000, caption #fafafa, indicator stroke #fff, glass fill rgba(23,23,23,0.45) over black).
**AT-H16 Keyboard tour** — Tab to tile 0 (ring), Enter (opens 0), ArrowRight ×13 (index 13, strip at −1066), ArrowRight (no-op, unhandled), Home (index 0, strip scrub back to 0 over 450 ms), `+› (2×), ArrowDown (pans), `0› (1×), Escape (focus back on tile 0 with ring).

## Appendix A — Corrections to research

| # | Report | Claim | Source truth |
|---|---|---|---|
| A1 | r11 §4 | Tabbable selector lists a/area/input/select/textarea/[tabindex] | Also `button:not([disabled])› (`L/lightbox-content.tsx:45›). |
| A2 | r11 §4 | Return focus = "trigger for the close item id, else opening trigger" | Primary target is the **close trigger resolved by `morphTo›** (`resolveTriggerIndex›, `L/scroll-trigger.ts:129-143›; `L/lightbox-root.tsx:959-969›); item-id and opening-trigger lookups are fallbacks when that element is gone (`:667-695›). Non-morph close always defers focus one frame (`:1247›). |
| A3 | r15 §4.6 | Zoom capsule 72 × 36, divider inset ≈ 7.9 px | 74 × 36 (two 36 px segments inside a 1 px border); segment height 34 ⇒ divider inset 22 % = 7.48 px (`D/_components/lightbox-chrome.tsx:81-110›). |
| A4 | r15 §2 | Mobile column height `3.5c + 3·8› | 4 tiles per column each with an 8 px bottom margin: `3.5c + 4·8›. |
| A5 | r15 §3 step 4 | Page scrolls the trigger into view on open and again at open-complete | `onChange› never fires on the open edge; only `onOpenComplete› at open; `onChange› after index changes while open, debounced 120 ms (`L/lightbox-root.tsx:486-547›). |
| A6 | r15 §6.8 | "tap-to-select animates the slides scroll" | Slides always cut instantly (`L/lightbox-slides.tsx:362-411›); only the strip track animates (450 ms scrub). |
| A7 | r15 §4.6, r16 | Press = animated `scale(0.96)› | Homepage chrome is Tailwind v4 (`active:scale-[0.96]› → CSS `scale› property, not in the transition list) ⇒ likely instant; the preset's plain-CSS variant uses `transform› and animates. Flagged `[VERIFY-LIVE]›. |
| A8 | r15 §4.6 | Tooltip exit "mirrored" | Exit is fade-out + zoom-out-95 only; the slide-in-from-top applies to enter only (`DC/ui/tooltip.tsx›). |
| A9 | r18 low-end | Thresholds "not pinned", "≤ 4" | `deviceMemory < 4› or `hardwareConcurrency < 4› (`L/vt-constants.ts:26-49›); VT also disabled under reduced motion (`:10-16›). |
| A10 | r12 §1 / r16 | Default-preset numbers quoted for the homepage (media radius 0.5 rem) | Homepage uses the docs Tailwind chrome: media radius `rounded-lg› = **10 px** via `--radius: 0.625rem› (`D/globals.css:44-50, 75›); strip numbers are identical in both skins. |
| A11 | r15 §4.3 | (implicit) inline inset 48 px for snug | Snug uses 32 px (2 rem) ≥md as a width cap only; slides have no inline padding (`D/lightbox-demo/chrome-insets.css:65-91›). r15 states it; r16's "inline 3rem" applies to bleed only. |
| A12 | r18 C8 | Item window size unspecified | With `loop› the preload window wraps (`min(d, n−d) ≤ preload›, `L/lightbox-item.tsx:152-161›): 7 items mounted at index 0 of 48 with preload 3. |
| A13 | r15 §4.4 / §4.7 | Counter visible "12 of 14" | Counter is sr-only at **all** widths on the homepage (`thumbnails="always"›), format "`{c} of {n}›" (`D/_components/lightbox-chrome.tsx:609-615›). (r15 says sr-only; listed to pin the "all widths" detail.) |
| A14 | r11 §3 | "getLiveZoom returns committed target" (unverified in report) | Confirmed: `PoseController.getPose()› returns the committed target during discrete animations (`L/pose-controller.ts:167-180›) — hence AT-K14. |
| A15 | r19 §2 | Keyboard pan expected "≈ 100 screen px" | Confirmed (`matrix e = z·offsetX›, `L/pose-controller.ts:76›): −100 px at 2× for ArrowRight. |

Everything else spot-checked (key table, delta/loop/clamp math, Escape/modifier/typing guards, zoom step formulas and defaults, keyboard pan λ/stop/spring and the 617 ms duration, scrub 450 ms / `(0.22,1,0.36,1)› and its guards, travel/padding/translate formulas, ScrollTimeline/zoom 1000 ms cap, VT preset table, pull constants and damping, grid aspects and break columns, photo dimensions, lucide path data, all colours and insets) matched the source.
