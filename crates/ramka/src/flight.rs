//! Owned morph flight renderer (RUNE-NOTES §7.5 B, PLAN §3.3): renders `ViewState.morph.flight`
//! (`FlightFrame`: clip rect + per-corner radii, old/new endpoint images or decor at content scale `k`,
//! crossfade "old at 1 under new at e"), committed per frame with `instant_changes`; hides endpoints via
//! `ItemView.hidden_for_morph` / `TriggerView.opacity`. Uses `PassRegistry.trigger_visuals/item_visuals`.
//! Owner: **I-FLIGHT**. Called by the Layer part (`parts::portal`) as the sibling after `ramka/layer`.

use rune::{Cx, El};

use crate::ctx::Lb;

/// The `ramka/flight` element (empty, non-hit-testable when no morph runs).
pub fn flight<'a, S: 'static>(lb: &'a Lb<'a, S>, cx: &mut Cx<S>) -> El {
    let _ = (lb, cx);
    todo!("I-FLIGHT")
}
