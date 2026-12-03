//! Port of `L/use-pull-to-dismiss.ts` (+ `L/lightbox-pull-runtime.tsx`): touch path (guards, 6 px lock +
//! re-anchor, 5-sample velocity, dismiss rule, 270 ms snap-back with spring `linear()` easing) and wheel path
//! (90/50 ms shared timer slot, ≥3 events, cross-axis filter, horizontal latch, tail), reset on open edge.
//!
//! Spec: GES-800…860, STY-016, STY-031, AT-E26/E27. Owner: **C-PULL**. Time: event `t` / lightbox ms.
//! Fields private (owned by C-PULL); type stays `Clone + Debug`.

use crate::easing::Easing;
use crate::input::{PointerInput, TouchInput, WheelInput};
use crate::types::{FrameClock, Ms};
use crate::view::PullTransformView;

/// Facts pull reads from other machines (GES-801 guards).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PullCtx {
    /// Content `pullToClose` and mounted/open.
    pub enabled: bool,
    /// Active slide committed zoom.
    pub zoom: f64,
    /// `data-zooming` (pinch in progress).
    pub zooming: bool,
    /// Slides navigation lock.
    pub locked: bool,
    pub has_stage: bool,
    /// Index of the active item (drag target).
    pub drag_target: Option<usize>,
    pub reduced_motion: bool,
}

/// Cross-machine writes requested by pull.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullEffect {
    /// `requestClose` (dismiss committed; focus hint off).
    RequestClose,
    /// Enable/disable carousel user scroll (`touch-action` swap).
    SetCarouselScroll(bool),
    /// `setPointerCapture(id)`.
    CapturePointer(u32),
    /// `preventDefault` the current touchmove.
    SuppressTouchMove,
}

/// Pull observables (data attributes + CSS vars).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PullView {
    pub pulling: bool,
    pub snapping: bool,
    pub dismissing: bool,
    pub progress: Option<f64>,
    /// `(--lightbox-pull-snap-duration ms, --lightbox-pull-snap-easing)`.
    pub snap_vars: Option<(f64, Easing)>,
    pub target: Option<usize>,
    pub transform: Option<PullTransformView>,
}

#[derive(Clone, Debug)]
pub struct Pull {
    _owned_by_c_pull: (),
}

impl Default for Pull {
    fn default() -> Self {
        Self::new()
    }
}

impl Pull {
    pub fn new() -> Self {
        todo!("C-PULL")
    }
    pub fn pointer_down(&mut self, ev: &PointerInput, c: &PullCtx) {
        let _ = (ev, c);
        todo!("C-PULL")
    }
    pub fn pointer_move(&mut self, ev: &PointerInput, c: &PullCtx) {
        let _ = (ev, c);
        todo!("C-PULL")
    }
    pub fn pointer_up(&mut self, ev: &PointerInput, c: &PullCtx) {
        let _ = (ev, c);
        todo!("C-PULL")
    }
    pub fn pointer_cancel(&mut self, ev: &PointerInput, c: &PullCtx) {
        let _ = (ev, c);
        todo!("C-PULL")
    }
    /// GES-806: true ⇒ preventDefault the touchmove.
    pub fn touch_move(&mut self, ev: &TouchInput) -> bool {
        let _ = ev;
        todo!("C-PULL")
    }
    pub fn wheel(&mut self, ev: &WheelInput, c: &PullCtx) {
        let _ = (ev, c);
        todo!("C-PULL")
    }
    /// GES-810: reset on the open edge.
    pub fn on_open_edge(&mut self) {
        todo!("C-PULL")
    }
    /// Timers (wheel 90/50 ms slot) then snap-back progress.
    pub fn on_frame(&mut self, fc: FrameClock, c: &PullCtx) {
        let _ = (fc, c);
        todo!("C-PULL")
    }
    pub fn view(&self) -> PullView {
        todo!("C-PULL")
    }
    pub fn take_effects(&mut self) -> Vec<PullEffect> {
        todo!("C-PULL")
    }
    pub fn next_deadline(&self) -> Option<Ms> {
        todo!("C-PULL")
    }
    pub fn wants_frame(&self) -> bool {
        todo!("C-PULL")
    }
}

#[cfg(test)]
#[path = "pull_tests.rs"]
mod tests;
