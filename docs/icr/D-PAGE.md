# ICRs from D-PAGE

`demo/src/page.rs` is complete against the frozen interfaces. Two small interface notes and one request;
the workarounds are in place.

# ICR D-PAGE-1: the page-scroll key is a convention, not a frozen key

- Package: D-PAGE (affects I-BIND, C-STI)
- File/symbol: `crates/ramka/src/keys.rs` :: (new) `page()`
- Kind: add
- Why: `Effect::ScrollPageTo { x, y }` (UI-627, STI-010, S11) means `tx.scroll_to_instant(<page key>, x, y)`,
  and the page viewport is the demo's element. The key `"page"` is written by D-PAGE (and by W0's stub) but
  nothing frozen names it: I-BIND has to hard-code a demo-owned string, and a future second page (a fixture
  surface, a docs page) would silently miss the scroll.
- Proposed signature:
  ```rust
  /// The demo page's scroll viewport, targeted by `Effect::ScrollPageTo`.
  pub fn page() -> &'static str { "page" }
  ```
  (Not `ramka/`-prefixed: it is app chrome, and `focus_target_of` must keep mapping it to `FocusTarget::Other`.)
- Workaround in place: `pub const PAGE_KEY: &str = "page"` in `demo/src/page.rs`, used by `page()`, and cited
  in its doc comment; I-BIND can keep the literal `"page"` until this lands.
- Affected packages: I-BIND (scroll effect), C-STI (instant scroll target), T-HOME.

# Note D-PAGE-2: fixture item ids come from `RootConfig::item_ids`

- Package: D-PAGE (contract with D-FIXTURES)
- Why: besides F-HOME (item ids from `photos::PHOTOS`), `page()` renders the trigger grids of every fixture:
  F-PHOTOS/F-PHOTOS-RTL (5 columns, square tiles, H-09), F-RTL-HANDLE (3 columns + the Hebrew page button) and
  Mini. Trigger registration is keyed by `ItemId`, so the page and the viewer (D-VIEWER/D-FIXTURES item
  registration) must agree on the ids.
- Contract implemented in `page.rs` (`fixture_item_ids`): take `s.fixture.config.root.item_ids` when it is
  non-empty, else fall back to H-09's `photo-{i}`. D-FIXTURES should set `item_ids` for every synthetic
  fixture (it is the identity-API field and its order is the viewer order); page tile indices then match the
  item list index, which is also the `TriggerId` and the AT expectation (`open trigger 0` = `keys::trigger(0)`).
- Also: the photos-app *toolbar* (grid-density buttons, sticky header) is not part of the fixture — H-09 lists
  only the 48-trigger grid — so page renders the grid alone. The page registers a tile's image visual with the
  **intrinsic size of the asset it draws** (`PHOTOS[i % 14]`), so F-PHOTOS/F-PHOTOS-RTL's viewer must use the
  same cycled asset per item for the morph's cover maths to line up (H-09's six-size cycle is D-FIXTURES' item
  metadata; the two must describe the same files).
- No frozen interface change requested; this is a data contract, recorded so the two packages cannot drift.

# Note D-PAGE-3: keys T-HOME can assert on

- Package: D-PAGE (for T-HOME)
- `page`, `page/section`, `page/hint`, `page/grid`, `page/col-{j}`, `page/img-{i}`, `page/plus-{i}`,
  `page/plus-text-{i}`, `page/hairline-{i}` are stable, documented in `page.rs`'s module doc; tiles use
  `keys::trigger(TriggerId(i))`. UI-630's rects are "relative to the grid origin": `rect(page/grid)` is that
  origin, `rect(page/section)` is the max-width box (width 1024 at 1280, 412 at 412), and
  `rect(page/plus-text-{i})` gives the "+2" line for the 36/30 px checks of AT-H01/H02.
- No change requested.

# Note D-PAGE-4: F-RTL-HANDLE's page button needs I-BIND's handle

- Package: D-PAGE (dependency on I-BIND)
- H-09/UI-802: the page button "פתיחת הגלריה" calls `handle.open(items[0])`. `page.rs` does exactly that
  (`s.lb.handle().open(item)` in the press handler), and `Handle::*` bodies are `todo!("I-BIND")` today, so the
  button is inert (and would panic if pressed) until I-BIND lands. Nothing to change: the call is the final
  shape. The in-viewer "First"/"Photo 4"/"Last" overlay buttons of the same fixture belong to the viewer
  surface (D-VIEWER), not the page.