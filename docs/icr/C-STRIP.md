# ICR C-STRIP-1: `scrubOnSelect` has no runtime setter

- Package: C-STRIP
- File/symbol: crates/ramka-core/src/strip.rs :: `Strip`
- Kind: add
- Why: `LightboxConfig.scrub_on_select` is a runtime-configurable field (`LightboxCore::set_config`, PLAN §4.6)
  and maps 1:1 onto ramka's `scrubOnSelect` prop (`L/lightbox-thumbnail-strip.tsx:70`), which React re-reads on
  every render. The frozen `Strip` interface only exposes `new(scrub_on_select)`, so a config change cannot
  reach an existing strip without throwing away its position/padding/scrub state (UI-508/UI-509, UI-514).
- Proposed signature:
  ```rust
  /// `scrubOnSelect` prop change (L/lightbox-thumbnail-strip.tsx:70). Takes effect for the next `select_index`.
  pub fn set_scrub_on_select(&mut self, on: bool);
  ```
- Workaround in place: the flag is private and fixed at construction. `LightboxCore::set_config` must recreate
  the `Strip` when `scrub_on_select` differs (cheap: the next `measure` re-establishes padding, travels and the
  coupled position, and no scrub can be in flight across a config change in practice), or accept that a
  changed flag does not apply until remount. Documented on the field in `strip.rs`.
- Affected packages: I-CORE (owns `set_config` and the `Strip` instance).

# ICR C-STRIP-2: caller contract for `select_index` and `StripEffect::Commit`

- Package: C-STRIP
- File/symbol: crates/ramka-core/src/strip.rs :: `Strip::select_index` / `StripEffect::Commit`
- Kind: change (caller contract, no signature change)
- Why: two ramka behaviours depend on WAAPI/DOM timing that the frozen signature cannot express by itself:
  1. the scrub starts and the interrupted scrub is sampled from `Animation.currentTime` **at input dispatch
     time** (`readComputedTranslateX` + `scrubAnim.play()`), which is what makes AT-T03 land at
     −164.45/−313.59/−394.17/−408.73 at 45/112.5/225/337.5 ms and AT-T07 at −294.24 at 100 ms. `fc` must
     therefore be the event timestamp (`Input.t`) on the lightbox clock, never the last processed frame;
  2. `commit()` is `flushSync(applyIndex)` (`L/lightbox-thumbnail-strip.tsx:649-663`): index, slide cut,
     counter, caption and thumb `active` all change **before** the scrub's first frame, and a second click in
     the same dispatch already sees the new index (UI-509.3, UI-514). The core returns the commit as an
     effect, so I-CORE must apply it synchronously inside the dispatch that called `select_index`.
- Proposed signature: unchanged (`fc: FrameClock`, `-> Vec<StripEffect>`) — documented in the doc comments of
  `select_index` and the module.
- Workaround in place: the strip keeps its own `activeIndexRef` mirror (`committed`), so a second
  `select_index` in the same dispatch already guards against the un-applied commit; the mirror is reset at
  every `on_frame`, i.e. once the caller's state is authoritative. If I-CORE defers the commit past the frame
  boundary, the strip will re-commit from the caller's (stale) `active_index`.
- Affected packages: I-CORE, I-ARBITER.

# ICR C-STRIP-3: strip lifetime and unmount

- Package: C-STRIP
- File/symbol: crates/ramka-core/src/strip.rs :: `Strip`
- Kind: add (optional)
- Why: UI-514 requires "unmount mid-scrub: everything cancelled, no residue". There is no unmount entry point:
  `Strip::measure` is only called while the strip is mounted, so a scrub armed before unmount keeps
  `wants_frame()` true for up to 450 ms and `on_frame` samples a track that no longer exists.
- Proposed signature (only if I-CORE keeps one `Strip` across strip mounts):
  ```rust
  /// The ThumbnailStrip part unmounted: cancel any scrub/hold, keep padding/travels (UI-514).
  pub fn unmount(&mut self);
  ```
- Workaround in place: none needed if I-CORE scopes `Strip` to the mounted strip (the recommended reading of
  `Strip::new`); the residue is otherwise invisible (`StripView.track_x` is not rendered) and cleared by the
  next `measure`/`on_frame`.
- Affected packages: I-CORE, I-BIND.

## Note (no change requested): `wrapSelectCommit`

The TS `wrapSelectCommit` prop (`L/lightbox-thumbnail-strip.tsx:47-54`) lets a consumer arm its own WAAPI
(the demo's indicator scrub) *before* `commit` jumps Slides. It is a consumer-styling hook, not core
behaviour; the binding can derive the indicator from `StripView.track_x`/`scrubbing` each frame (the
indicator is a transform on a demo element, not a second timeline). No core API is needed.
