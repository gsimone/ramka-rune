//! Port of `L/use-zoom-gestures.ts`: pointer down/move/up order lists, tap/double-tap, pinch origin/engage,
//! wheel and trackpad-pinch session (120 ms), Safari gesture path, physical Control tracking, `data-zooming`
//! 350 ms, abort.
//!
//! Spec: GES-600…641, AT-E10/E13, GES-V8. Owner: **C-ZGEST** (integrator review mandatory). Focal coords per
//! GES-005 from `GestureCtx.host_rect`. Fields private; type stays `Clone + Debug`.

use super::session::{Deferred, ZoomSession, ZoomSessionDeps};
use crate::input::{MagnifyInput, PointerInput, WheelInput};
use crate::types::{FrameClock, Ms, Rect};

/// Facts the recogniser reads per event.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GestureCtx {
    /// Slides navigation lock.
    pub locked: bool,
    /// Pull gesture owns the pointer.
    pub pulling: bool,
    pub pull_active: bool,
    /// Zoom host rect (client px).
    pub host_rect: Rect,
    pub zoom_step: f64,
    /// ms.
    pub double_click_delay: f64,
    pub scroll_to_zoom: bool,
    pub wheel_sensitivity: f64,
    /// Platform delivers Safari GestureEvents (WebKit profile).
    pub has_gesture_events: bool,
    pub deps: ZoomSessionDeps,
}

/// What the handler did with the DOM event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Propagation {
    pub stop: bool,
    pub prevent_default: bool,
}

#[derive(Clone, Debug)]
pub struct ZoomGestures {
    _owned_by_c_zgest: (),
}

impl Default for ZoomGestures {
    fn default() -> Self {
        Self::new()
    }
}

impl ZoomGestures {
    pub fn new() -> Self {
        todo!("C-ZGEST")
    }
    pub fn pointer_down(
        &mut self,
        ev: &PointerInput,
        s: &mut ZoomSession,
        c: &GestureCtx,
    ) -> Propagation {
        let _ = (ev, s, c);
        todo!("C-ZGEST")
    }
    pub fn pointer_move(
        &mut self,
        ev: &PointerInput,
        s: &mut ZoomSession,
        c: &GestureCtx,
    ) -> Propagation {
        let _ = (ev, s, c);
        todo!("C-ZGEST")
    }
    /// Also handles `pointercancel` (GES-620).
    pub fn pointer_up(&mut self, ev: &PointerInput, s: &mut ZoomSession, c: &GestureCtx) {
        let _ = (ev, s, c);
        todo!("C-ZGEST")
    }
    pub fn wheel(&mut self, ev: &WheelInput, s: &mut ZoomSession, c: &GestureCtx) -> Propagation {
        let _ = (ev, s, c);
        todo!("C-ZGEST")
    }
    pub fn magnify(
        &mut self,
        ev: &MagnifyInput,
        s: &mut ZoomSession,
        c: &GestureCtx,
    ) -> Propagation {
        let _ = (ev, s, c);
        todo!("C-ZGEST")
    }
    /// Physical Control key down/up (GES-634).
    pub fn physical_ctrl(&mut self, down: bool) {
        let _ = down;
        todo!("C-ZGEST")
    }
    pub fn window_blur(&mut self) {
        todo!("C-ZGEST")
    }
    pub fn abort(&mut self, s: &mut ZoomSession, c: &GestureCtx) {
        let _ = (s, c);
        todo!("C-ZGEST")
    }
    pub fn run_deferred(&mut self, job: Deferred, s: &mut ZoomSession, c: &GestureCtx) {
        let _ = (job, s, c);
        todo!("C-ZGEST")
    }
    /// Timers: 350 ms `zooming` clear, 120 ms wheel-pinch end.
    pub fn on_frame(&mut self, fc: FrameClock, s: &mut ZoomSession, c: &GestureCtx) {
        let _ = (fc, s, c);
        todo!("C-ZGEST")
    }
    /// `data-zooming`.
    pub fn zooming(&self) -> bool {
        todo!("C-ZGEST")
    }
    pub fn next_deadline(&self) -> Option<Ms> {
        todo!("C-ZGEST")
    }
    pub fn detach(&mut self, s: &mut ZoomSession) {
        let _ = s;
        todo!("C-ZGEST")
    }
}

#[cfg(test)]
#[path = "gestures_tests.rs"]
mod tests;
