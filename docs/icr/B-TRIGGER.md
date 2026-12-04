# ICRs from B-TRIGGER

`crates/ramka/src/parts/trigger.rs` is complete against the frozen interfaces; these are the four places the
frozen surface cannot express what the ported `L/lightbox-trigger.tsx` needs, with the workarounds in place.
**B-TRIGGER-1** is shared by every part package that emits an `Action` (B-CHROME, B-THUMBS, B-OVERLAY).

# ICR B-TRIGGER-1: parts cannot submit an `Action`

- Package: B-TRIGGER (affects B-CHROME, B-THUMBS, B-OVERLAY; owner I-BIND)
- File/symbol: `crates/ramka/src/state.rs` :: `LightboxState`; consumers are the `on_press`/`on_key` handlers
  built in `crates/ramka/src/parts/*.rs`
- Kind: add
- Why: LIF-020 (`openFromTrigger`), UI-111 and UI-307 make a part's activation the semantic input to the core
  (`Action::ActivateTrigger`/`CloseButton`/`Previous`/`Next`/`SelectThumb`/…), with a known `Activation`. The
  shell exposes no way to hand an `Action` (plus its time) to `LightboxCore::action`. `Handle` is
  `&mut LightboxState` but its bodies are I-BIND's, and `core` is private; a part builds with `&LightboxState`
  only, so it must go through a `&mut` reachable from the handler lens.
- Proposed signature:
  ```rust
  impl LightboxState {
      /// Apply one semantic activation at the current lightbox time and run its effects/events.
      /// `tx` only for `Effect::Focus`/`ScrollPageTo`/wake scheduling; `now_ms` = `tx.clock() * 1000.0`.
      pub fn action(&mut self, action: ramka_core::Action, tx: &mut rune::Tx);
  }
  ```
- Workaround in place (`// ICR: B-TRIGGER-1` in `activate`): push onto the shell's `pending_actions` (its doc
  says these are "queued by handlers that ran without a core … forwarded on the next poll") and call
  `tx.request_poll()`. A non-`live_only` handler already gets a same-frame follow-up `poll` (RUNE-NOTES §3.1;
  SPIKES S3), so the action lands in the activation frame with the same clock, which is what OPN-020's
  synchronous prepare needs. What is lost: the timestamp used is the follow-up poll's clock rather than the
  event's `input_time`; without the (kept) `request_poll` a `live_only` handler would queue the action and
  never apply it; and ordering against other queued actions is "push order" rather than dispatch order. Once
  `action()` exists the helper is one line.
- Affected packages: I-BIND (implements), B-CHROME, B-THUMBS, B-OVERLAY (call sites identical).

# ICR B-TRIGGER-2: trigger morph radii and scroll margin have no publication slot

- Package: B-TRIGGER (affects I-BIND, C-ROOT, I-FLIGHT, C-STI)
- File/symbol: `crates/ramka/src/ctx.rs` :: `PassRegistry` / `Lb`; `crates/ramka-core/src/view.rs` ::
  `TriggerMeasure::morph_radii`, `TriggerMeasure::scroll_margin`
- Kind: add
- Why: the card assigns the Trigger part "measurement (morph rect, radii, scroll margin)" (TRG-010, MOR-040,
  UI-627/STI-027). `cx.layout` can supply the rect and the untransformed size, but corner radii and CSS
  `scroll-margin` are not layout and have no field in `TriggerSpec`/`TriggerVisual`/`PassRegistry`. The builder
  already receives both (`.radius(..)`, `.scroll_margin([top, right, bottom, left])`, UI-209's 8/12 px tiles and
  48 px block margin) and applies the radius to the element; core cannot see them, so `TriggerMeasure.morph_radii`
  and `.scroll_margin` stay zero and the flight's radius track (MOR-041) and `scrollTriggerIntoView`'s margin
  (STI-010) lose the trigger's contribution.
- Proposed signature:
  ```rust
  // ctx.rs
  #[derive(Clone, Copy, Debug, Default, PartialEq)]
  pub struct TriggerGeometry {
      pub id: TriggerId,
      /// Resolved corner radii `[tl, tr, br, bl]` in px (MOR-040 input, already overlap-clamped by the skin).
      pub radii: ramka_core::Radii,
      /// CSS `scroll-margin` `[top, right, bottom, left]` in px.
      pub scroll_margin: ramka_core::Insets,
  }
  pub struct PassRegistry { /* … */ pub trigger_geometry: Vec<TriggerGeometry> }
  impl Lb<'_, S> { pub fn register_trigger_geometry(&self, g: TriggerGeometry); }
  ```
  I-BIND then fills `TriggerMeasure::morph_radii` from `radii` (the trigger root **is** the morph element,
  TRG-010) and `.scroll_margin` from `scroll_margin`; `attached`/`morph_rect`/`morph_size` keep coming from the
  measured key's layout (`keys::trigger(id)`, as requested by `Lb::measure`).
- Workaround in place: radius is applied (`.radius(r).clip_rounded(r)`) and scroll margin is accepted and
  documented, but neither is published (`let _ = scroll_margin;`, marked `// ICR: B-TRIGGER-2`). Radii default
  to zero upstream, so every trigger's morph endpoint has square corners until this lands (MOR-041).
- Affected packages: I-BIND (assembly), C-ROOT (MOR-040/041 endpoint), I-FLIGHT (radius track), C-STI (UI-627).

# ICR B-TRIGGER-3: no per-trigger `Live` channel for the hide opacity

- Package: B-TRIGGER (affects I-BIND)
- File/symbol: `crates/ramka/src/live.rs` :: `Lives`; `crates/ramka/src/ctx.rs` :: `Lb`
- Kind: add
- Why: TRG-020…022 make `TriggerView::opacity` a per-frame animated value (core's 200 ms
  `cubic-bezier(0.16, 1, 0.3, 1)` fade), and PLAN §3.3 requires such values to be published with
  `Live::snap` + `live_opacity` so the view is not rebuilt every frame. `El::live_opacity` needs a
  `&rune::Live<f32>` (there is no `From<f32> for Binding<f32>`), and a part can reach neither `Lives` (private
  to I-BIND) nor any `Lb` accessor for a trigger's channel.
- Proposed signature:
  ```rust
  impl<'a, S: 'static> Lb<'a, S> {
      /// The hide-opacity channel of trigger `id`, created on first use and snapped by `LightboxState::poll`
      /// from `ViewState::triggers[..].opacity`.
      pub fn live_trigger_opacity(&self, id: TriggerId) -> Option<&'a rune::Live<f32>>;
  }
  ```
  (A `Lb::live_trigger(id) -> Option<&'a Live<f32>>` per trigger is the same request; `None` lets the part
  fall back to today's behaviour.)
- Workaround in place: the trigger paints `.opacity(view.opacity as f32)` with
  `.opacity_motion(rune::Anim::INSTANT)` and `.transition(Transition::none())`, so the value is exact and
  carries no second Rune curve **on every frame the view is rebuilt** (test:
  `trigger_paints_the_published_hide_opacity_exactly`). Until the channel exists, I-BIND must keep `poll`
  returning `true` (or otherwise force the build) while any `TriggerView::opacity` is mid-fade — a 200 ms
  per-frame rebuild of the page, which is exactly what the `Live` path exists to avoid.
- Affected packages: I-BIND (channel + snap), D-PAGE (nothing; the part keeps working without it).

# ICR B-TRIGGER-4: `aria-controls` cannot reach the web accessibility mirror (informational)

- Package: B-TRIGGER (affects W0-SKEL keys / I-BIND; no code change requested here)
- File/symbol: `crates/rune/src/runtime/web/a11y/tree.rs` :: `anchor_id` (Rune pin `cbe95190`), reached through
  `mirror_related_id`
- Kind: change (Rune-side constraint, or a key-naming decision)
- Why: UI-302/TRG-001 need `aria-controls` on the opening trigger. The part sets
  `.controls(keys::content())` and the AccessKit tree carries it (`"controls":["ramka/content"]`, asserted in
  `trigger_is_expanded_and_controls_the_dialog_only_while_it_opened_it`), but Rune's **web** mirror only emits
  `aria-controls` when the target's key is HTML-anchor safe (ASCII alnum, `-`, `_`). Every frozen key is
  `ramka/<name>`, so the slashed keys drop the relation on the web target only.
- Proposed: either relax `anchor_id` for `aria-controls` ids (they are DOM ids, not fragments, so
  `ramka/content` would need escaping), or have W0-SKEL key the dialog with an anchor-safe name
  (`ramka-content`) — a keys.rs change, so integrator-owned. Until then the web demo's DOM mirror lacks
  `aria-controls`; the native tree and every headless acceptance assertion are correct.
- Workaround in place: none needed in the part (the key comes from `keys::content()` as specified).
- Affected packages: W0-SKEL, I-BIND, B-OVERLAY (Content id).