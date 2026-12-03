# ICR C-MEDIA-1: `dimsFromImg` needs the raw `width`/`height` attribute strings

- Package: C-MEDIA
- File/symbol: crates/ramka-core/src/media.rs :: `dims_from_img`
- Kind: add
- Why: MED-001/MED-010 are defined on `const w = Number(img.getAttribute('width')) || img.naturalWidth` (MED:52-57). The frozen stub takes `attr: Option<Size>`, which cannot express the JS `Number` step: `"800px"` is NaN (→ natural), `""`/`null`/`"0"` are falsy (→ natural), `" 800 "` is 800, `"0x10"` is 16, `"Infinity"` is Infinity. Parsing the attribute in the binding with Rust's `f64::from_str` diverges on all of those.
- Proposed signature (add, do not replace the frozen one):
  ```rust
  /// `img.getAttribute('width'/'height')` (None when absent); JS `Number` applied.
  pub fn dims_from_img_attrs(
      attr_width: Option<&str>,
      attr_height: Option<&str>,
      natural: Option<Size>,
  ) -> Option<Size>;
  /// ECMAScript `Number(string)`; `None` = JS `null` → 0.
  pub fn js_number_string(s: Option<&str>) -> f64;
  ```
- Workaround in place: both functions are implemented and tested in `media.rs`; `dims_from_img` keeps its frozen numeric signature and is what `dims_from_img_attrs` delegates to. A caller with raw attributes must use `dims_from_img_attrs` (not `f64::from_str`).
- Affected packages: B-SLIDES (Media image discovery), I-CORE (if it reads `Measurements.image_natural` from HTML attrs).

# ICR C-MEDIA-2: `Placeholder::on_event` cannot report an event-driven removal

- Package: C-MEDIA
- File/symbol: crates/ramka-core/src/placeholder.rs :: `Placeholder::on_event`
- Kind: change (optional; only needed if the integrator wants a return flag)
- Why: PLH-010 removes the placeholder when the *last* of (a) painted and (b) open-settled lands. The settle arrives as `PlaceholderEvent::OpenSettled` (INT-004), and `Hidden` removes immediately — both inside `on_event`, whose frozen signature returns `()`. `on_frame -> bool` therefore only covers frame-driven removal.
- Proposed signature (alternative):
  ```rust
  pub fn on_event(&mut self, ev: PlaceholderEvent, fc: FrameClock) -> bool; // true = removed by this event
  ```
- Workaround in place: `showing` is the single source of truth. I-CORE/B-SLIDES must read `Placeholder::showing` after every event and every frame for `ItemView.placeholder` / Media's `data-placeholder` (STY-023); `on_frame`'s bool and `wants_frame()` only drive the frame scheduling.
- Usage requirement (not an interface change): send `Loaded` before `DecodeSettled`. ramka calls `img.decode()` from inside the image's `load` handler (ITM:425-431), so a settle implies the load; an image that never fires `load` (broken, PLH-011) must never settle, which is what keeps the placeholder up. A `DecodeSettled` before `Loaded` is ignored.
- Affected packages: I-CORE, B-SLIDES.

# ICR C-MEDIA-3: ITM-001/ITM-002 visibility maths had no home in the frozen stub

- Package: C-MEDIA
- File/symbol: crates/ramka-core/src/media.rs :: `item_distance`, `item_visible`
- Kind: add
- Why: PLAN Appendix A assigns ITM-001…012 to C-MEDIA, but the stub only declared MED/PLH items. ITM-002's distance formula carries a quirk that must not be re-derived: `Math.min(linearDist, itemCount − linearDist)` goes negative for an out-of-range index and the item then counts as visible.
- Proposed signature (add):
  ```rust
  /// d = |index − active|, wrapped by count when loop && count > 0 (may be negative: ramka quirk).
  pub fn item_distance(index: usize, active_index: usize, item_count: usize, loop_: bool) -> i64;
  /// distance <= preload (preload = ∞ outside Slides, 1 by default inside one).
  pub fn item_visible(distance: i64, preload: f64) -> bool;
  ```
- Workaround in place: implemented + tested (`itm_002_*`); ITM-001/004/006/010/012 are rendering/registry concerns left to I-CORE/B-SLIDES.
- Affected packages: I-CORE (assembles `ViewState.items[].visible`), C-VIRTUAL (VIR-010 preload), B-SLIDES.

# ICR C-MEDIA-4: PLH-004 numbers needed by the renderer

- Package: C-MEDIA
- File/symbol: crates/ramka-core/src/media.rs :: `placeholder_box_size`, `canvas_raster_size`; `js_parse_float`
- Kind: add
- Why: PLH-004 fixes `boxW = img.clientWidth || host.clientWidth` (PH:77-78) and the canvas backing store `max(1, round(box · min(DPR, 3)))` with `DPR = devicePixelRatio || 1` (PH:91-93). Both are pure and would otherwise be re-invented (and mis-rounded) by B-SLIDES. `js_parse_float` is the `Number.parseFloat` used by PLH-005's `N%` tokens.
- Proposed signature (add):
  ```rust
  pub fn placeholder_box_size(img: Size, host: Size) -> Size;
  pub fn canvas_raster_size(box_size: Size, device_pixel_ratio: f64) -> Size;
  pub fn js_parse_float(s: &str) -> f64;
  ```
- Workaround in place: implemented + tested; the canvas host/decoded-source predicates (`host !== img`, `source.complete && naturalW/H > 0`) stay in the renderer.
- Affected packages: B-SLIDES, I-FLIGHT (placeholder under the flight's new image).
