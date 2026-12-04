# ICR B-THUMBS-1: a part cannot publish to the strip's `Live` channel

- Package: B-THUMBS
- File/symbol: `crates/ramka/src/ctx.rs` :: `Lb` (needs access to I-BIND's `crate::live::Lives`; or a
  `LightboxState` accessor); `crates/ramka/src/live.rs` :: `Lives`
- Kind: add
- Why: PLAN §3.3 makes all motion `Live::snap`-published, and UI-504/UI-509.4 require the thumbnail
  track to follow `StripView.track_x` on **every** frame of the slides coupling and of the 450 ms scrub
  (0.5 px accuracy at 45/112.5/225/337.5 ms, AT-T03). The frozen `Lb` exposes no `Live` handles at all
  (`Lives` is I-BIND's private state), so a part can only read the numeric value out of `ViewState` and
  set a static `.offset(..)`/`.opacity(..)`/`.scale(..)`. That turns every animated value into a *view*
  input: the track only moves when I-BIND re-runs the view, i.e. when `poll` reports a structural change
  for a value that Rune would otherwise animate without a rebuild. It is also the same gap B-SLIDES
  (track translate, zoom pose), B-OVERLAY (layer/content/backdrop opacity) and I-FLIGHT (flight rects)
  hit.
- Proposed signature (either is enough):
  ```rust
  // ctx.rs
  impl<'a, S: 'static> Lb<'a, S> {
      /// The live channels I-BIND publishes `ViewState` to each poll (`Live::snap`).
      pub fn lives(&self) -> &'a crate::live::Lives;
  }
  // live.rs (I-BIND owns the fields; parts only read the handles)
  impl Lives {
      pub fn strip_track(&self) -> &rune::Live<[f32; 2]>;
  }
  ```
- Workaround in place: the track is `.offset(view.strip.track_x as f32, 0.0).pixel_snap(false)` from the
  published view (and the thumb images/`with_state` hooks are pure functions of it). Under
  `ramka/layer`'s `instant_changes()` (B-OVERLAY) a rebuild-driven offset lands at once, so the rendered
  result is correct whenever the view rebuilds. **I-BIND must therefore return `true` from `poll` while
  `StripView.track_x`/`scrubbing` changes** (i.e. treat the whole `ViewState` as view input, not only its
  structural fields), otherwise the strip is frozen during a scrub. A full-layer rebuild per scrub frame
  is the price until this ICR lands.
- Affected packages: I-BIND (owner of `Lives`/`poll`), I-CORE (StripView publication), B-SLIDES,
  B-OVERLAY, I-FLIGHT (same pattern).

# ICR B-THUMBS-2: a part cannot forward a gesture it captured (strip drag-through, UI-619)

- Package: B-THUMBS
- File/symbol: `crates/ramka/src/parts/thumbnails.rs` :: `Thumbnail::build` drag handler; needs a
  `LightboxState` entry point for DOM-shaped input (I-BIND/I-INPUT), e.g.
  `LightboxState::input(&mut self, ev: ramka_core::Input, t: Ms)` + a way to drain/forward queued inputs
- Kind: add
- Why: UI-619 requires that a touch drag starting on the docked strip scrolls the slides (the strip is a
  child of the Slides area; the dock itself is non-interactive). SPIKE S1 says thumbnails must not use
  `on_press`, and that taps/drags should live on one strip handler "with own tap detection". In Rune a
  press is captured by the innermost element with a handler for the whole gesture and cannot bubble, so
  a per-thumb `on_drag` (needed for the click rule "pointer up on the same thumb", UI-500) captures the
  gesture: the slides never see its Down/Move/Up, and a plain `[VERIFY-LIVE]` drag on the strip does not
  scroll. A part also cannot build `PointerInput` itself (the adapter is `crate::input::InputAdapter`,
  I-INPUT's, and its clock/anchor live in `LightboxState`), so it can neither forward the sequence nor
  synthesise it.
- Proposed signature (shape only):
  ```rust
  // state.rs (I-BIND may rename; the part only needs "send this DOM-shaped input now")
  impl LightboxState {
      /// Forward one DOM-shaped input at the current lightbox time (queued if there is no core yet).
      pub fn push_input(&mut self, ev: ramka_core::Input);
  }
  ```
  With it, the thumb's `on_drag` can emit `PointerDown/Move/Up` (plus `Touch` counts, via I-INPUT's
  adapter) after it has done its own tap detection, and the slides/pull machines see the drag exactly as
  if it had started on Content.
- Workaround in place: the thumb's `on_drag` only performs tap detection (`Phase::Up` + point inside the
  thumb ⇒ `Action::SelectThumb`, the DOM click rule) and ignores motion. Drags that start on the strip's
  padding/gaps still reach the ancestor gesture surface (which is why the handler is per-thumb rather
  than on the whole track, as SPIKE S1 suggested). UI-619's "touch-drag over the strip scrolls the
  slides" is therefore **not** implemented in this package; record it in `docs/DEVIATIONS.md` unless this
  ICR lands.
- Affected packages: I-BIND, I-INPUT, I-ARBITER (the forwarded gesture must go through the same hit
  target/arbitration path), D-VIEWER (UI-619 dock placement).