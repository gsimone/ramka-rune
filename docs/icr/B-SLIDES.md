# ICR B-SLIDES-1: parts cannot reach the persistent `Live` channels I-BIND owns

- Package: B-SLIDES
- File/symbol: `crates/ramka/src/live.rs` :: `Lives`; `crates/ramka/src/ctx.rs` :: `Lb`
- Kind: add
- Why: the B-SLIDES card requires the track translate and the zoom/pull transforms to be bound with
  `live_offset`/`live_scale` so the core-published pose reaches the element every presented frame without a view
  rebuild (PLAN §3.3, §9.5; RUNE-NOTES §7/§9; SPIKES S4). `Lives` is I-BIND's, and a part only holds
  `&Lb` — which exposes no way to reach it. Without a persistent channel a part can only bind a per-build
  `Live` latched at the published value, so motion would require `poll` to report `structural` every frame.
- Proposed signature:
  ```rust
  // crates/ramka/src/live.rs
  pub struct Lives {
      pub track: Live<[f32; 2]>,
      // Per item index, created on demand and memoised so producer and consumer share one handle.
      pub fn zoom(&self, index: usize) -> (Live<f32>, Live<[f32; 2]>);   // wrapper scale, [z·ox, z·oy]
      pub fn pull(&self, index: usize) -> (Live<[f32; 2]>, Live<f32>);   // item offset, item scale
  }
  // crates/ramka/src/ctx.rs
  impl<'a, S: 'static> Lb<'a, S> {
      pub fn lives(&self) -> &Lives;
  }
  ```
  (Alternatively the integrator may hand the parts the channels through `LightboxState` and add a `Lb` accessor;
  the parts only need a way to obtain the same handles I-BIND publishes to.)
- Workaround in place: every part exposes additive bind setters — `Slides::live_offset(Live<[f32; 2]>)`,
  `Zoom::live_scale(Live<f32>)` / `Zoom::live_offset(Live<[f32; 2]>)`,
  `Item::live_offset(Live<[f32; 2]>)` / `Item::live_scale(Live<f32>)` — and otherwise binds
  `Live::new(published_value)` (`parts::slides::{latched_offset, latched_scale}`, the single switch point).
  That is exact per commit; motion needs a rebuild until the channels are wired.
- Affected packages: I-BIND, D-VIEWER (only if it wires channels itself).

# ICR B-SLIDES-2: `ItemVisual` cannot carry the morph radii

- Package: B-SLIDES
- File/symbol: `crates/ramka/src/ctx.rs` :: `ItemVisual`; consumer: `Measurements.items[].morph_radii`
- Kind: add (field)
- Why: MOR-040 needs the destination radii in resolved px. The renderer is the only place that knows them
  (`Media::radius`), but nothing publishes that: `ItemVisual` carries `index`, `image`, `placeholder`; `cx.layout`
  exposes rects, not radii.
- Proposed signature:
  ```rust
  pub struct ItemVisual {
      pub index: usize,
      pub image: Option<(Pixels, Size)>,
      pub placeholder: Option<Pixels>,
      pub radii: Radii,       // [tl, tr, br, bl] px, resolved from Media::radius (uniform in v1)
  }
  ```
  (`TriggerVisual` has the same gap for the source side — B-TRIGGER's call.)
- Workaround in place: `Media` registers the visual without radii; I-BIND must default `morph_radii` to
  `[0.0; 4]` until this lands.
- Affected packages: I-BIND, C-MORPHMATH/I-FLIGHT, B-TRIGGER.

# ICR B-SLIDES-3: notes for the integrator (no signature change requested)

- Package: B-SLIDES
- File/symbol: `crates/ramka/src/keys.rs` (doc line), `parts/{slides,item,media,zoom}.rs`
- Kind: notes

1. **`keys::zoom_host` says "(unscaled, clips)".** The port does **not** clip at the host: ramka's host is
   `overflow: visible` (`L/lightbox-zoom.tsx:388-409`) and UI-610 says zoomed media may paint into the Slide's
   letterbox padding under the (hidden-while-zoomed) chrome. The clip that matches the browser is
   `ramka/slides` (an unscaled ancestor — the requirement RUNE-NOTES §8 states; SPIKES S4; GES-159). Suggest
   fixing the doc line; `parts::zoom` documents the choice.
2. **`Slides::slide`'s callback gets no `Cx`** (the frozen alias is `Fn(usize, &ItemView) -> El`), while every
   part's builder takes one. Each B-SLIDES part therefore also has a cx-free `el()`, so a callback composes with
   `slide(lb, i).child(item(lb, i).child(zoom(lb, i).child(media(lb, i)…el()).el()).el()).el()`. D-VIEWER should
   use it; worth a line in the module docs/PLAN §9.5 so the demo package does not hit the borrow problem
   (`Slides::build` holds its `&mut Cx` while the callback runs).
3. **`Item::id` is optional but `ItemSpec.id` is not.** An item without an id registers
   `ItemId::new(index.to_string())` so the registry stays keyed and unique (ramka logs a dev error and leaves the
   item unregistered).
4. **`data-*` attributes have no Rune equivalent** (`data-orientation`, `data-active-index`, `data-zoom`,
   `data-skip-fade`, `data-placeholder`, `data-media-width/height`). Everything they carried is in `ViewState`
   (`ItemView.inert/placeholder/skip_fade/hidden_for_morph`, `ZoomView.committed/data_zoom`,
   `Media` registration); skin code must read the view instead of attributes.
5. **Additive API used by the demo copy requirements:** `Slides::{label, role_description}` (UI-303),
   `Item::{label, role_description, live_offset, live_scale}` (UI-304), `Media::alt` (UI-611 image alt).
6. **`.hit()` on the zoom host** (GES-751 cursor): Rune resolves a cursor only from a hit target, and `.hit()`
   does not add a handler — presses still reach the Content gesture surface and controls painted above keep
   theirs (both covered by tests in `parts::zoom`).
7. **Slide insets (UI-609/610) compose as padding on the Slide element.** `Slide::width` is the
   **border-box** width (Rune's `.w()` includes padding, like Tailwind's global `box-sizing: border-box` in
   ramka), so D-VIEWER can write `slide(lb, i).width(w).el().py(top).px(inline)` (or pad an inner wrapper):
   the Item then fills the content box exactly as `width/height: 100%` does in ramka. Trailing/leading snug
   spacers are track children, so return them from the `SlideFn` for the first/last index (a wrapper row
   inside that one slide) or compose them in the demo's own track; `Slides` only renders one box per index.
8. **ITM-006 / `morphRef` / Stage morph node:** Rune has no per-node morph registration (`El::matched` is the
   wrong mechanism at this layer, SPIKES S5). The port's destination is `Measurements.items[].media`
   (`morph_target`) and the source is a registered trigger; the Stage's own surface is measured as
   `Measurements.stage`. Worth an entry in DEVIATIONS.md at sign-off if any preset relies on the Stage-as-
   destination override (VM:1089 / MT:54-62).
9. **MED-005 image discovery cannot be reproduced.** A Rune `El` cannot be introspected for child `<img>` /
   `<video poster>` nodes, so `Media::image` (pixels + intrinsic size), `Media::alt` and `Media::placeholder`
   (the decoded trigger thumbnail / LQIP) are the explicit wiring points; a video's poster is supplied as
   `image`. Relatedly PLH-003's `object-fit`/`object-position` are fixed at the reference default (cover,
   centre) because computed style doesn't exist; PLH-006's CSS-background fallback is unreachable (the canvas
   path is emulated by an image layer under the destination), `UI-611`.
10. **Measurement keys** parts register for `Measurements`: `ramka/stage`, `ramka/slides`, `ramka/track`,
   `ramka/slide-{i}`, `ramka/item-{i}`, `ramka/zoom-host-{i}`, `ramka/media-{i}` (all `cx.layout`, unscrolled and
   untransformed, one pass behind — SPIKES S6). `SlidesMeasure.scroll_width` reads the track box.