# ICRs from D-VIEWER (viewer layout)

Package: **D-VIEWER** (`demo/src/gallery/viewer.rs`). Everything below is a change in a file this package does
not own; the workarounds are in place, `cargo clippy -p ramka-demo --all-targets -- -D warnings`,
`cargo test -p ramka-demo --lib` and the wasm32 check pass with them.

---

## D-VIEWER-1: D-SKIN needs an accessor seam into the viewer it styles

- Package: D-VIEWER (consumer) → **D-SKIN** (provider, `demo/src/gallery/skin.rs`)
- File/symbol: `Skin` / `Prefs` (skin.rs); `GalleryOptions` (fixtures.rs); viewer's `slides_layout()`,
  `chrome_targets()`, `ThumbStrip::with_state`
- Kind: add (accessors), plus one frozen-shape gap
- Why: D-VIEWER composes the top row, the placard, the dock and the strip, so D-SKIN's [DEMO] rules have to be
  applied *by the viewer*: the 200 ms chrome hide recipe (UI-621…623), the `positioned` fade-in (UI-620), the
  snug neighbour dimming (UI-624) and the live snug/bleed layout (UI-616). Today `Skin` is opaque
  (`_owned_by_d_skin`) and `Skin::poll` only receives `&LightboxState`, so there is no way for the viewer to
  read the skin's current values, and no way for the skin to reach an element the viewer builds. `Prefs` only
  carries the value read at mount, and `GalleryOptions` (frozen shape, UI-804) has no `slidesLayout` prop at
  all.
- Proposed signature:
  ```rust
  // demo/src/gallery/skin.rs
  impl Skin {
      /// UI-616: the live layout (stored preference merged with the toggle).
      pub fn slides_layout(&self) -> SlidesLayout;
      /// UI-621…623: the current chrome opacity of the 200 ms recipe (0…1), applied to the top row,
      /// placard and dock.
      pub fn chrome_opacity(&self) -> f32;
      /// UI-620: the strip's 200 ms fade-in once `StripView.positioned`.
      pub fn strip_opacity(&self) -> f32;
      /// UI-621…623: `visibility: hidden` after the 200 ms delay — the viewer applies `.inert()`
      /// (the top row also takes this, and D-CHROME's layout toggle alongside it).
      pub fn chrome_hidden(&self) -> bool;
      /// UI-624: per-item dim while idle / pulling / zoomed (inactive snug cards only).
      pub fn item_dim(&self, index: usize) -> ItemDim;
  }
  pub struct ItemDim { pub opacity: f32, pub blur: f32 }   // opacity 1, blur 0 at rest

  // demo/src/fixtures.rs
  pub struct GalleryOptions { /* … */ pub slides_layout: SlidesLayout }  // UI-804 prop
  ```
  (Alternatively the integrator re-opens D-VIEWER once D-SKIN lands; the three call sites are already isolated:
  `slides_layout()`, `chrome_targets()` and the `with_state` closure of `ThumbStrip`.)
- Workaround in place: `slides_layout()` uses `s.prefs.slides_layout` when `layout_toggle` is on and defaults
  non-toggle galleries to `Bleed` (the UI-804 prop default / F-PHOTOS); `chrome_targets()` renders the
  recipe's **resting target** (0 or 1) from `ViewState.content`; the strip is gated on `StripView.positioned`;
  UI-624 neighbour dimming is not applied. `Item::with_state` is the obvious place for `ItemDim` (opacity +
  `.blur()`).
- Affected packages: D-SKIN (owner), D-VIEWER (re-open to consume), D-FIXTURES (prop), T-HOME (AT-H11/H12
  pixels), T-ARIA none.

---

## D-VIEWER-2: notes for the integrator (no signature change required)

1. **Strip dock mounting.** The dock is a Content child pinned to the scrollport's bottom (`pin(0, None, 0,
   16+safe)`, full width, 12 px inline padding), not a child of `ramka/slides`. It is out of flow, so slide
   geometry and snap offsets are untouched (UI-619's "zero net inline size"), and no element of the dock takes
   input, so a wheel/touch over it reaches Content exactly as it would inside the scrollport. Reason: Rune has
   no `position: sticky`, and `Slides::overlay` builds its full-size wrapper internally after the track, so the
   dock cannot be ordered *below* the zoomed slides — UI-622/625 require dock z 0 vs slides z 10 while zoomed.
   If the integrator prefers the reference's nesting, add
   `Slides::overlay_ordered(el: El, paint_order: i16)` (the wrapper's paint order is the missing piece) and
   D-VIEWER can move the dock inside with no other change.
2. **I-ARBITER / C-SLIDES (UI-619).** Wheel over the docked strip scrolls the slides; wheel over the *undocked*
   (RTL) strip must not. The strip box lies inside the slides box in both cases, so `HitTarget.strip` alone
   cannot decide it — the rule is "strip && dir == Rtl ⇒ do not forward wheel scrolling". The viewer does not
   forward input, so this is core/adapter work.
3. **Hidden desktop-only strip (UI-609).** Below `md` with `thumbnails="desktop"` the strip is mounted but
   `h(0)`, transparent, inert and a11y-hidden (the reference's `hidden md:block`), so Items stay
   `role="tabpanel"` and `Measurements.strip` exists as the reference's component still does. Its
   `root_client_width` is the dock width rather than the browser's 0 for a `display:none` element; C-STRIP
   should not treat that as a real layout (the strip is not painted).

---

## D-VIEWER-3: D-FIXTURES should own per-item metadata

- Package: D-VIEWER (consumer) → **D-FIXTURES** (`demo/src/fixtures.rs`)
- File/symbol: `Fixture`
- Kind: add (field)
- Why: the viewer renders the Item parts, so it needs each item's `id`, `alt`, `caption` and intrinsic size
  (UI-602/610; Item registration, caption/placeholder, snug width). `Fixture` carries only `item_count`, and
  `PHOTOS` covers the 14 homepage items only. F-PHOTOS' 48 items are specified (UI-484: ids `photo-0…47`, alt
  `"Photo {i+1}"`, caption `"July {(i mod 28)+1}, 2024"`, sizes cycling with period 6) but RTL/Mini fixture
  copy and ids are not; the viewer currently synthesizes the F-PHOTOS table for every index past the homepage
  table (which also makes RTL-HANDLE show homepage items).
- Proposed signature:
  ```rust
  // demo/src/fixtures.rs
  pub struct ItemMeta {
      pub id: String,
      pub alt: String,
      pub caption: Option<String>,
      pub width: u32,
      pub height: u32,
  }
  pub struct Fixture { /* … */ pub items: Vec<ItemMeta> }
  ```
  (or `Fixture::item_meta(&self, index: usize) -> ItemMeta` built by `fixture()`), with the viewer using it
  for `Item::id/caption`, `Media::size/alt/placeholder` and the thumbnails.
- Workaround in place: `viewer::item_meta(index)` — `PHOTOS[index]` when present, else the UI-484 F-PHOTOS
  rule (`photo-{i}`, `"Photo {i+1}"`, July caption, six cycling sizes). Homepage fixtures are exact; the
  synthetic ones match F-PHOTOS by construction.
- Affected packages: D-FIXTURES (owner), D-VIEWER (re-open to consume), T-ARIA/T-CAROUSEL content assertions,
  I-BIND (registry ids must match the fixture's trigger ids).

### Bootstrap (important for integration)

The frozen `Slides::el` renders `0..ViewState.item_count`, and Item parts are what register `ItemSpec`s; with a
bare `LightboxConfig::default()` the first mounted frame therefore has `item_count = 0`, no Item part mounts, and
nothing ever registers — a deadlock. The demo needs the item table *before* the first frame: D-FIXTURES should
also seed `RootConfig.item_ids` from the same table (`fixture().config.root.item_ids = Some(ids)`), which
C-ROOT's `effective_item_count` resolves to the count on frame 1 and which also keeps trigger/item ids in
agreement. D-VIEWER cannot do this from `viewer.rs` (the config belongs to the fixture). Alternatively the
integrator changes `Slides` to render `max(view.item_count, fixture/first-pass count)`, but the fixture ids are
still needed for the registry.