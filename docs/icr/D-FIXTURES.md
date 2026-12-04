# ICRs from D-FIXTURES

`demo/src/fixtures.rs` is complete against the frozen interfaces: every fixture (F-HOME, F-PHOTOS,
F-PHOTOS-RTL, F-RTL-HANDLE, Mini) publishes its item table, its `LightboxConfig` and its `LightboxGallery`
props exactly as the reference page passes them (sources quoted in the module doc), and
`cargo clippy -p ramka-demo --all-targets -- -D warnings` + `cargo test -p ramka-demo --lib` (77 tests) pass.
The requests and notes below are the seams the fixtures cannot close from their own file.

---

# ICR D-FIXTURES-1: the viewer must take item metadata from the fixture

- Package: D-FIXTURES (provider) → D-VIEWER (consumer); answers D-VIEWER-3
- File/symbol: `demo/src/gallery/viewer.rs` :: `item_meta(index)`, `viewer`'s `metas` build
- Kind: change (consume an added API; no frozen signature changes)
- Why: `Fixture`'s shape is frozen (PLAN §9.6: `{ kind, item_count, config, gallery }`), so the per-item
  table could not become a field. It is published as free functions instead:
  ```rust
  // demo/src/fixtures.rs
  pub struct ItemMeta { pub id: String, pub alt: String, pub caption: String, pub width: u32, pub height: u32 }
  pub fn item_count(kind: FixtureKind) -> usize;
  pub fn item_ids(kind: FixtureKind) -> Vec<ItemId>;
  pub fn item_meta(kind: FixtureKind, index: usize) -> ItemMeta;
  pub fn item_metas(kind: FixtureKind) -> Vec<ItemMeta>;
  ```
  `viewer::item_meta` is kind-blind: for the first 14 items of F-PHOTOS/F-PHOTOS-RTL/RTL-HANDLE/Mini it
  returns homepage metadata (`id` = `meadow`…`pisa`), while the triggers register `photo-0…photo-47` /
  `photo-1…photo-6` (from `RootConfig::item_ids`). `Item::id` then disagrees with the trigger's `itemId`,
  so trigger→item resolution and the morph target pick fail for those indices, and captions/sizes are
  wrong for the synthetic fixtures.
- Proposed change: replace the call with
  ```rust
  let metas: Vec<ItemMeta> = (0..count).map(|i| crate::fixtures::item_meta(s.fixture.kind, i)).collect();
  ```
  (or `item_metas(s.fixture.kind)[..count]`), deleting the local `SYNTHETIC_SIZES`/`item_meta`.
  `ItemMeta` here is `ramka_demo::fixtures::ItemMeta`; the viewer's private struct can be removed or its
  fields mapped from it.
- Workaround in place: the fixture table is implemented and tested but unused by the viewer, so the
  synthetic fixtures currently render homepage ids for the first 14 items. Homepage (F-HOME) is exact
  either way (`item_meta(Home, i)` returns the same `PHOTOS[i]` rows).
- Affected packages: D-VIEWER, T-ARIA/T-CAROUSEL content assertions (F-PHOTOS caption `July …`),
  I-BIND (registry ids must match).

---

# ICR D-FIXTURES-2: F-PHOTOS backdrop is solid, not the UI-804 "scrim 0.9" shorthand

- Package: D-FIXTURES (decision recorded for the integrator / F-SIGNOFF)
- File/symbol: `demo/src/fixtures.rs` :: `fixture(FixtureKind::Photos | PhotosRtl)`
- Kind: none (source-of-truth note)
- Why: UI-804's parenthetical ("the e2e fixtures (photos-app: bleed, desktop strip, scrim →
  `rgba(255,255,255,0.9)` / `rgba(0,0,0,0.9)`") and the D-FIXTURES package card ("scrim backdrop 0.9")
  describe the scrim option, but the reference page passes `backdrop="solid"`:
  `photos-app-view.tsx:222` and H-09/UI-484 both say `backdrop solid`. The scrim is the `LightboxGallery`
  *default*, which is what F-RTL-HANDLE (no `backdrop` prop, `rtl-demos.tsx:62-82`) gets.
- Decision: behaviour/visual parity with the reference wins — F-PHOTOS/F-PHOTOS-RTL use
  `BackdropKind::Solid`; F-RTL-HANDLE uses `BackdropKind::Scrim`. If the acceptance pixel gate really
  expects the 0.9 scrim on the photos fixture, flip that one field and say so; nothing else moves.
- Affected packages: T-ARIA/T-HOME pixel checks, L-COMPARE.

---

# ICR D-FIXTURES-3: Mini's `stage`/`text_field` need the demo Content to render them

- Package: D-FIXTURES (flags) → D-VIEWER (render); AT-K05/AT-K07/AT-B05
- File/symbol: `demo/src/fixtures.rs` :: `MiniSpec`; `demo/src/gallery/viewer.rs` :: `viewer`
- Kind: change (consume the fixture)
- Why: `MiniSpec` carries `stage` and `text_field` (PLAN §4.8/§9.6), and the fixture maps `stage` to
  `LightboxConfig.has_stage` (AT-K05's Stage wrapper). `text_field` has no core configuration: AT-K07
  requires a focusable text field **inside Content** (UI-112: every key but Escape goes to it), and AT-K05
  also needs a focusable sidebar *outside* the Stage but inside Content. Neither element exists in the
  demo tree today, so both library cases are untestable.
- Proposed change (D-VIEWER, no frozen signature): when `s.fixture.kind == FixtureKind::Mini(spec)`:
  - `spec.stage`: build the Stage part around the slides (`parts::stage`), with a focusable, keyed
    `Mini` sidebar row after it (`ramka/control-9`, `focusable(true)`; a custom control key makes the
    core treat it as inside Content, outside the Stage), per AT-K05;
  - `spec.text_field`: add a keyed, focusable text field in Content (`ramka/text-field`, role
    `textbox`; `keys::focus_target_of` maps it to `FocusTarget::TextField`) that receives typing
    (AT-K07), and leave Escape to Content.
- Implemented: the viewer mounts both, plus the library fixture's Previous/Next row (`viewer/mini-nav`,
  mirroring `<LightboxPrevious>`/`<LightboxNext>` in `L/lightbox.test.tsx:202-203`) and its default
  Counter/Caption fallback. `MiniSpec.inset` insets the Slides area inside Content for AT-B05's empty
  scrim band. AT-K05/K07/B01/B05/C01/C03 pass.
- Affected packages: D-VIEWER, T-KEYS (AT-K05/K07), T-ARIA (AT-B05 empty-area clicks on Mini).

---

# ICR D-FIXTURES-4: F-RTL-HANDLE's in-viewer overlay buttons belong to the viewer

- Package: D-FIXTURES (fixture identity) → D-VIEWER
- File/symbol: `demo/src/gallery/viewer.rs` :: `viewer` (RtlHandle content)
- Kind: add (demo chrome)
- Why: H-09/`rtl-demos.tsx:64-81` defines the fixture by an in-viewer overlay with three buttons that call
  `handle.goTo(items[0|3|5])`: "First", "Photo 4", "Last" (`data-rtl-goto` 0/3/5, in-viewer row pinned to
  Content's top, `dir="ltr"` inside the RTL viewer). `page.rs` renders the Hebrew open button; nothing
  renders the overlay, so AT-E41 can only press the page button.
- Proposed change: for `FixtureKind::RtlHandle`, add the overlay row inside Content (absolute, top 12,
  centred, z 40) with the three keyed buttons (`viewer/goto-0|3|5`) calling
  `s.lb.handle().go_to(item)` with `item_ids(RtlHandle)[0|3|5]`; labels exactly `First`, `Photo 4`,
  `Last`, `dir` LTR so the row's order is not mirrored.
- Workaround in place: none (the fixture's `item_ids` are ready for the calls).
- Affected packages: D-VIEWER, T-RTL (AT-E41), T-HOME.

---

# Notes (no change requested)

1. **Synthetic item assets.** The reference's 48 photos-app files and the 6 RTL demo files
   (`lb1…lb6.jpg`, all 1200 × 800) are not shipped; `page.rs` draws the 14 homepage assets cycled
   (`PHOTOS[i % 14]`). F-PHOTOS' item table keeps H-09's six intrinsic sizes (period 6) because that is the
   fixture spec; F-RTL-HANDLE/Mini report the intrinsic size of the asset the tile actually draws so the
   morph source and destination describe the same file. If real per-fixture assets are added later, only
   `item_meta`/`SYNTHETIC_SIZES` change.
2. **F-HOME item ids are all 14.** `RootConfig::item_ids` lists the viewer order of `landing-demo.tsx`'s
   `allImages` (`visibleImages` + `hiddenImages`), i.e. 14 ids while the page grid mounts 12 triggers
   (items 12–13 are the "+2" stack). `item_ids(Home)` is that same list; the page's fallback is never used
   for a fixture.
3. **Skin declaration.** Every fixture assigns `config.skin = gallery::skin::skin_transitions()` (not just
   F-HOME as D-SKIN's note suggested): all fixtures render the same `LightboxGallery` chrome, whose
   Content/Backdrop fades are what OPN-011/CLS-002/EXT-001 observe. Without it the synthetic fixtures would
   open without the reference's 360 ms fades.
4. **Mini's gallery options are a judgement call.** The library tests mount a bare lightbox, so Mini uses
   `preload 1`, no thumbnail strip (`Thumbnails::Never`) and the scrim backdrop — the empty Content area
   AT-B05 clicks, and no strip stealing focus in AT-K05/K07. Nothing in the spec pins them; say so if a T-*
   case needs different values, and only `fixture(Mini)` moves.
5. **Mini is open at mount.** `config.root.default_open = true` matches `TestLightbox defaultOpen` and is
   what AT-K05/K07/B05 assume (no trigger click in their Setup).
