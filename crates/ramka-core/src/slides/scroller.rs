//! [BROWSER-EMULATED] scroll-snap scroller replacing the browser's `scroll-snap-type: x mandatory` +
//! `scroll-snap-stop: always` track: 1:1 touch drag after slop, rubber band (WebKit) / clamp (Chromium),
//! one-snap-per-gesture release targeting, snap animations, trackpad wheel follow + momentum replacement, line
//! wheels, interruption, scroll-end detection.
//!
//! Spec: GES-150…161, AT-E02, AT-E24/E25/E28, GES-V3/V4/V5. Owner: **C-SCROLLER**. Position is the inline
//! position `p` (GES-103); touch coordinates are client px (physical x; RTL handled via `dir`). Time: event `t`
//! and frame `now` in lightbox ms. Fields private; type stays `Clone + Debug`.

use crate::input::ScrollPhase;
use crate::types::{Dir, FrameClock, Ms, ScrollProfile};

/// Snap positions `S_i = clamp(offsets[i], 0, pmax)` (GES-150).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SnapSet {
    pub snaps: Vec<f64>,
    pub pmax: f64,
    pub client_width: f64,
}

/// Result of offering a touch move to the scroller (GES-203 arbitration).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    /// Below slop: undecided.
    Pending,
    /// The carousel owns this touch (pull/zoom must yield; pointercancel semantics).
    Claimed,
    /// Vertical / not allowed: carousel will not scroll for this touch.
    Refused,
}

/// Scroll events raised in `on_frame` (GES-158).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollerEvent {
    /// "position changed" with the new inline position.
    Position(f64),
    ScrollEnd,
}

#[derive(Clone, Debug)]
pub struct Scroller {
    _owned_by_c_scroller: (),
}

impl Scroller {
    pub fn new(profile: ScrollProfile, dir: Dir) -> Self {
        let _ = (profile, dir);
        todo!("C-SCROLLER")
    }
    pub fn set_dir(&mut self, dir: Dir) {
        let _ = dir;
        todo!("C-SCROLLER")
    }
    pub fn set_snaps(&mut self, s: SnapSet) {
        let _ = s;
        todo!("C-SCROLLER")
    }
    pub fn position(&self) -> f64 {
        todo!("C-SCROLLER")
    }
    /// Instant programmatic write (raises `Position` in the next `on_frame`).
    pub fn jump_to(&mut self, p: f64) {
        let _ = p;
        todo!("C-SCROLLER")
    }
    pub fn touch_start(&mut self, id: u32, x: f64, y: f64, t: Ms) {
        let _ = (id, x, y, t);
        todo!("C-SCROLLER")
    }
    /// `may_claim` = arbitration allows the carousel to take this touch (GES-203).
    pub fn touch_move(&mut self, id: u32, x: f64, y: f64, t: Ms, may_claim: bool) -> Claim {
        let _ = (id, x, y, t, may_claim);
        todo!("C-SCROLLER")
    }
    pub fn touch_end(&mut self, id: u32, t: Ms) {
        let _ = (id, t);
        todo!("C-SCROLLER")
    }
    pub fn touch_cancel(&mut self, id: u32) {
        let _ = id;
        todo!("C-SCROLLER")
    }
    /// Horizontal wheel delta in inline px (DOM sign, already line-converted). Returns true if consumed.
    pub fn wheel(&mut self, inline_delta: f64, phase: ScrollPhase, t: Ms) -> bool {
        let _ = (inline_delta, phase, t);
        todo!("C-SCROLLER")
    }
    /// `touch-action` / `overflow` swap (pull disables carousel scroll).
    pub fn set_user_scroll_enabled(&mut self, on: bool) {
        let _ = on;
        todo!("C-SCROLLER")
    }
    pub fn user_scroll_enabled(&self) -> bool {
        todo!("C-SCROLLER")
    }
    /// Stop any animation at the current position.
    pub fn stop(&mut self) {
        todo!("C-SCROLLER")
    }
    pub fn has_contact(&self) -> bool {
        todo!("C-SCROLLER")
    }
    pub fn is_moving(&self) -> bool {
        todo!("C-SCROLLER")
    }
    /// Scroll steps (PLAN §3.2 b): advance animations, raise events.
    pub fn on_frame(&mut self, fc: FrameClock) -> Vec<ScrollerEvent> {
        let _ = fc;
        todo!("C-SCROLLER")
    }
    pub fn wants_frame(&self) -> bool {
        todo!("C-SCROLLER")
    }
}

#[cfg(test)]
#[path = "scroller_tests.rs"]
mod tests;
