# ICRs from D-SKIN (demo skin state)

Package: **D-SKIN** (`demo/src/gallery/skin.rs`). UI-607, 608, 616, 621…624, 701, 710 are implemented; the
files that consume the skin (`gallery/viewer.rs`, `gallery/chrome.rs`) and `Skin::poll`'s argument list are
not D-SKIN's to edit, so the integration seams below are requests. `cargo clippy -p ramka-demo --all-targets
-- -D warnings`, `cargo test -p ramka-demo --lib` (13 skin tests) and the wasm32 check pass with them.

---

## D-SKIN-1: consumers must read the skin's per-frame accessors

- Package: D-SKIN (provider) → D-VIEWER, D-CHROME (consumers)
- File/symbol: `demo/src/gallery/skin.rs` :: `Skin`; `demo/src/gallery/viewer.rs` :: `viewer`,
  `chrome_targets`, `Slider::slide`, `ThumbStrip`; `demo/src/gallery/chrome.rs` :: `top_chrome`,
  `activate_layout`
- Kind: change (consume an added API; answers D-VIEWER-1 and D-CHROME-3/4)
- Why: the 200 ms chrome hide recipe, the zoomed rules, the snug neighbour dim and the strip fade are demo
  skin state, but `El` styling is applied while the viewer/chrome build the tree. The skin now publishes
  exactly the reference's sampled values; nothing reads them yet, so the demo currently paints the resting
  state and ignores the crossfade.
- Provided (bodies implemented, tested):
  ```rust
  impl Skin {
      pub fn slides_layout(&self) -> SlidesLayout;
      pub fn top_chrome(&self, md: bool) -> ChromeVisibility;   // UI-621/622, see D-SKIN-2
      pub fn bottom_chrome(&self) -> ChromeVisibility;          // placard, dock, layout toggle
      pub fn strip_opacity(&self) -> f32;                       // UI-620, multiply into the dock/placard
      pub fn neighbour_dim(&self) -> ItemDim;                   // UI-624 inactive items (snug md only)
      pub fn item_dim(&self, active: bool) -> ItemDim;          // active ⇒ rest
      pub fn layout_crossfade(&self) -> Option<LayoutCrossfade>;// UI-710, see D-SKIN-3
      pub fn toggle_layout(&mut self, prefs: &mut Prefs, reduced_motion: bool, tx: &mut Tx);
  }
  pub struct ChromeVisibility { pub opacity: f32, pub visible: bool } // visible ⇒ tabbable/hit-testable
  pub struct ItemDim { pub opacity: f32, pub filter_opacity: f32, pub blur: f32 }
  pub struct LayoutCrossfade { pub old_opacity: f32, pub new_opacity: f32 }
  ```
- Suggested wiring: `viewer` applies `top_chrome(md)` to the top row (`.opacity`, `.inert` when not visible),
  `bottom_chrome()` to the placard and dock, multiplies `strip_opacity()` into the strip, and
  `item_dim(item.active)` in `Item::with_state` only when `snug && md`; `chrome::activate_layout` calls
  `s.skin.toggle_layout(&mut s.prefs, cx.is_reduced_motion(), tx)` instead of flipping `Prefs` itself.
- Workaround in place: `viewer::chrome_targets` renders the recipe's resting target from `ViewState.content`
  (0 while pulling/dismissing/zoomed, 1 otherwise); the strip is gated on `StripView.positioned`; neighbour
  dimming is absent; the toggle paints the resting state.
- Affected packages: D-VIEWER, D-CHROME, T-HOME (AT-H11/H12/H13), F-SIGNOFF.

---

## D-SKIN-2: `Skin::poll` cannot see the viewport, so the top row's `md` rule is the caller's

- Package: D-SKIN
- File/symbol: `demo/src/gallery/skin.rs` :: `Skin::poll(&mut self, now_s: f64, lb: &LightboxState,
  tx: &mut Tx)`; `demo/src/app.rs` :: `poll`
- Kind: change (or accept the documented workaround)
- Why: UI-622 hides the **whole top row** while zoomed only below `md` (`@media (max-width: 767px)`), and
  `md` is `Cx::layout_size("root") >= 768`, which only `view` sees. `poll` gets neither `Cx` nor a width,
  and `DemoApp::view` takes `&DemoApp`, so the skin cannot store it either.
- Proposed signature (either): pass the viewport/`md` to `poll` (`poll(s, now, md, tx)`), or let the skin
  read `Measurements.viewport` from `LightboxState`.
- Workaround in place: two transition tracks with identical targets except for zoom. At `md`+ the top row
  uses its own track (`pulling || dismissing`); below `md` it returns `bottom_chrome()`, whose target is
  exactly the row's target there (`pulling || dismissing || zoomed`) with the same 200 ms `ease` recipe.
  Exact for a fixed width; a viewport crossing 768 px mid-fade would restart from the other track's value
  instead of continuing one transition. `md` is passed at read time, so no stored breakpoint can go stale.
- Affected packages: D-VIEWER (call site), T-HOME (AT-H12 at 412).

---

## D-SKIN-3: the layout crossfade has no old-frame snapshot to draw

- Package: D-SKIN
- File/symbol: `demo/src/gallery/skin.rs` :: `LayoutCrossfade`; Rune (read-only) has no viewport-snapshot API
- Kind: add (optional)
- Why: UI-710 is `document.startViewTransition`'s default crossfade: the whole viewport's **old frame** fades
  out while the **new** one fades in, 250 ms `ease`, additively (`plus-lighter`). The skin publishes the two
  opacities exactly (`1 − ease(t)` / `ease(t)`, `AT-H11`), but after the keyed track rebuild the demo can
  only re-render the new frame; there is no old-frame image to put under it (the morph flight re-renders
  endpoints, not a viewport).
- Proposed seam: a `Tx`/layer frame-snapshot primitive (like the morph flight but for an arbitrary subtree),
  or an accepted, documented presentation: fade the swapped viewer in at `new_opacity` over the page.
- Workaround in place: the exact schedule is published (`layout_crossfade()`), the swap commits with
  `tx.instant()` (no geometry animation, UI-616), reduced motion returns `None`. The visual composite is the
  integrator's choice until a snapshot exists. A second toggle inside the 250 ms window restarts a fresh
  crossfade (`old 1 → new 0`): the reference's new View Transition would take the currently displayed
  composite as its old frame, which the demo cannot re-render either.
- Affected packages: D-VIEWER (consumes), T-HOME (AT-H11), L-COMPARE.

---

## D-SKIN-4: `app::poll` steps the skin before the lightbox publishes this frame's view

- Package: D-SKIN
- File/symbol: `demo/src/app.rs` :: `poll` (`let skin = s.skin.poll(now, &s.lb, tx); let lb =
  s.lb.poll(now, tx);`)
- Kind: change (two-line reorder)
- Why: `Skin::poll` derives every target (chrome hide/show, neighbour dim, strip `positioned`) from
  `LightboxState::view()`. `app::poll` runs it **before** `LightboxState::poll`, so the skin always reads the
  previous frame's published view: a pull/animation class that appears in frame N is acted on at frame N+1,
  and the `@starting-style` chrome fade-in begins one frame after Content mounts. The values themselves are
  sampled at the right time (`now`), only the style-change instant is one frame late (§3.2's
  input-before-rAF rule).
- Proposed order:
  ```rust
  let lb = s.lb.poll(now, tx);
  let skin = s.skin.poll(now, &s.lb, tx);
  skin || lb
  ```
- Workaround in place: none possible from `skin.rs` (it gets `&LightboxState` only); the skin is exact if the
  two calls are swapped. Everything else in the skin assumes the current frame's view.
- Affected packages: F-SIGNOFF (AT-H07/H12/H13 timing), T-HOME.

---

## Notes (no change requested)

0. **Wiring `skin_transitions()`.** UI-607/608's Content/Backdrop fades are declared by
   `gallery::skin::skin_transitions()` but nothing assigns it to `LightboxConfig.skin` yet (the fixtures use
   `LightboxConfig::default`, whose `skin` is all-`None`). D-FIXTURES / the integrator should set
   `config.skin = crate::gallery::skin::skin_transitions()` for the homepage fixture; core then owns the
   360 ms fades (PLAN §4.10), including the "no transition while pulling" and pull-snap overrides of UI-607.
1. **Persistence.** UI-616's key is preserved exactly: web writes `localStorage["ramka-docs-slides-layout"]`
   (`snug|bleed`, `web-sys` `Storage`, already a demo dependency); native writes the same key in
   `rune::prefs`' store for app id `ramka-docs` (`<config>/ramka-docs/prefs.json`). Reads validate the value
   (`snug|bleed` only) and fail to the default. Unit tests use an in-memory store (`open_store`) so a test
   run never reads or rewrites the developer's real settings; the encoding is covered against a temporary
   file. A gallery without `layoutToggle` ignores storage and uses its `slidesLayout` prop (bleed), matching
   the reference's `layoutToggle ? readStoredSlidesLayout() : null ?? slidesLayoutProp`.
2. **Easings.** Chrome recipe and neighbour fallback use CSS `ease` (`cubic-bezier(0.25,0.1,0.25,1)`), the
   strip fade uses `ease-out` (`0,0,0.2,1`), Content/Backdrop and the neighbour fallback use
   `cubic-bezier(0.16,1,0.3,1)` — all through `ramka_core::css::Transition`, so reversal/shortening and the
   `visibility` step follow CSS Transitions L1 (UI-700/701), not an approximation.
3. **First frame.** `Skin` inserts on the first `mounted` poll: chrome mounts at opacity 0 and fades to its
   target over 200 ms (`@starting-style`, UI-701); a strip already `positioned` paints at 1 on that first
   frame and only a later `positioned` flip fades in, per `thumbnail-strip-scroll-link.css:84-93`.
4. **Not covered here.** Input during the 250 ms crossfade (UI-710 marks it `[VERIFY-LIVE]`) belongs to the
   input arbiter; the `z-index` changes of UI-622/625 are D-VIEWER's; the backdrop's pull-snap duration swap
   (UI-607) is I-CORE's, since core runs the declared fades.
