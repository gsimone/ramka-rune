//! Root state machine and morph flows of `L/lightbox-root.tsx` and `L/use-view-transition-morph.ts`:
//! `performOpen`/`setOpen`/`setOpenNow` prologue, plain and morph open/close, prepare/reveal at the frame
//! boundary, decode wait, `onBeforeOpen` (sync result API), generations and interruption table, controlled
//! `open`, scroll-lock bookkeeping, focus effects, STI moments and the 120 ms `onChange` timer, morph state
//! tokens, trigger hide transitions (via `css`), placeholder settle signal.
//!
//! Spec: LIF-001…030, OPN-001…041, CLS-001…023, INT-001…004, EXT-001…003, LCK-001…003, FOC-001…004,
//! STI-002…004, MOR-060…071, TRG-020…023, GEN-001…005. Owner: **C-ROOT**. Fields private; `Clone + Debug`.

use super::registry::Registry;
use crate::easing::Easing;
use crate::scroll_into_view::ScrollOption;
use crate::types::{
    Dir, FrameClock, ItemId, MorphPreset, MorphTo, Ms, NavDirection, NavSource, TriggerId,
};
use crate::view::{Effect, InputBlock, LightboxEvent, Measurements, MorphView};

/// Root props (UI-801).
#[derive(Clone, Debug, PartialEq)]
pub struct RootConfig {
    pub default_open: bool,
    /// Controlled `open` (None = uncontrolled).
    pub open: Option<bool>,
    pub loop_: bool,
    /// `viewTransition`: `None` = false (plain fade path); `Some(preset)` (true = `Default`).
    pub view_transition: Option<MorphPreset>,
    pub scroll_trigger_into_view: Vec<ScrollOption>,
    pub morph_to: MorphTo,
    /// `awaitImageDecode`: ms cap (true = 200, false = 0).
    pub decode_max_wait_ms: f64,
    /// `None` = no `dir` attribute (LTR behaviour).
    pub dir: Option<Dir>,
    pub default_value: Option<ItemId>,
    /// Controlled `value`.
    pub value: Option<ItemId>,
    pub item_ids: Option<Vec<ItemId>>,
}

impl Default for RootConfig {
    /// UI-801 defaults: closed, uncontrolled, no loop, `viewTransition: true`, no STI, `morphTo: active`,
    /// `awaitImageDecode: true` (200 ms).
    fn default() -> Self {
        RootConfig {
            default_open: false,
            open: None,
            loop_: false,
            view_transition: Some(MorphPreset::Default),
            scroll_trigger_into_view: Vec::new(),
            morph_to: MorphTo::Active,
            decode_max_wait_ms: 200.0,
            dir: None,
            default_value: None,
            value: None,
            item_ids: None,
        }
    }
}

/// Facts the root reads from measurements and other machines.
#[derive(Clone, Copy, Debug)]
pub struct RootFacts<'a> {
    pub m: &'a Measurements,
    pub reduced_motion: bool,
    pub low_end: bool,
    /// "Animations running on Content" (skin transitions; OPN-011, CLS-002/003, EXT-001).
    pub content_animating: bool,
    pub nav_locked: bool,
}

/// Root outputs, drained by `take_out` and applied by `LightboxCore`.
#[derive(Clone, Debug, PartialEq)]
pub enum RootOut {
    Effect(Effect),
    Event(LightboxEvent),
    IndexCommitted {
        prev: usize,
        next: usize,
        source: NavSource,
    },
    /// `open` flipped true (pull reset GES-810, guard, focus).
    OpenEdge,
    CloseStart,
    Unmounted,
    MorphStarted,
    MorphEnded,
}

/// Root observables for `ViewState` assembly.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RootView {
    pub mounted: bool,
    pub preparing: bool,
    pub open: bool,
    pub dir: Dir,
    pub active_index: usize,
    pub direction: NavDirection,
    pub item_count: usize,
    pub scroll_locked: bool,
    pub morph: MorphView,
    pub input_block: InputBlock,
    /// TRG-020…022 hide opacity per trigger.
    pub trigger_opacity: Vec<(TriggerId, f64)>,
    pub opening_trigger: Option<TriggerId>,
    /// Open transition settled (placeholder gate, INT-004).
    pub open_settled: bool,
    pub vt_duration_ms: f64,
    pub vt_easing: Easing,
}

#[derive(Clone, Debug)]
pub struct Root {
    _owned_by_c_root: (),
}

impl Root {
    pub fn new(cfg: RootConfig) -> Self {
        let _ = cfg;
        todo!("C-ROOT")
    }
    pub fn set_config(&mut self, cfg: RootConfig, f: &RootFacts, fc: FrameClock) {
        let _ = (cfg, f, fc);
        todo!("C-ROOT")
    }
    pub fn registry(&self) -> &Registry {
        todo!("C-ROOT")
    }
    pub fn registry_mut(&mut self) -> &mut Registry {
        todo!("C-ROOT")
    }
    pub fn perform_open(
        &mut self,
        item: Option<ItemId>,
        origin: Option<TriggerId>,
        f: &RootFacts,
        fc: FrameClock,
    ) {
        let _ = (item, origin, f, fc);
        todo!("C-ROOT")
    }
    /// `setOpen(next, { focusVisible })`.
    pub fn set_open(
        &mut self,
        next: bool,
        focus_visible: Option<bool>,
        f: &RootFacts,
        fc: FrameClock,
    ) {
        let _ = (next, focus_visible, f, fc);
        todo!("C-ROOT")
    }
    /// LIF-013 / UI-003 / UI-004. Returns true if committed.
    pub fn set_active_index(&mut self, i: usize, source: NavSource, f: &RootFacts) -> bool {
        let _ = (i, source, f);
        todo!("C-ROOT")
    }
    pub fn go_to(&mut self, item: &ItemId, f: &RootFacts) {
        let _ = (item, f);
        todo!("C-ROOT")
    }
    pub fn on_frame(&mut self, fc: FrameClock, f: &RootFacts) {
        let _ = (fc, f);
        todo!("C-ROOT")
    }
    pub fn view(&self) -> RootView {
        todo!("C-ROOT")
    }
    pub fn take_out(&mut self) -> Vec<RootOut> {
        todo!("C-ROOT")
    }
    pub fn next_deadline(&self) -> Option<Ms> {
        todo!("C-ROOT")
    }
    pub fn wants_frame(&self) -> bool {
        todo!("C-ROOT")
    }
}

#[cfg(test)]
#[path = "lifecycle_tests.rs"]
mod tests;
