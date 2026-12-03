//! Port of `L/vt-input-guard.ts` as a ref-counted guard object (holds, touch tails, 1000 ms wheel quiet,
//! 50 ms stream gap, close-tail, pass-through latch). The TS guard is module-global across Roots; the port
//! keeps one per `LightboxCore` (one Root per app in practice).
//!
//! Spec: OPN-040, OPN-041, EMU-018. Owner: **C-GUARD**. Time: event timestamps / lightbox-clock ms.

use crate::types::Ms;

/// L/vt-input-guard.ts:70
pub const WHEEL_QUIET_MS: f64 = 1000.0;
/// L/vt-input-guard.ts:72
pub const WHEEL_STREAM_GAP_MS: f64 = 50.0;

/// Which morph acquired a hold (`acquireVtInputGuard(morph)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardMorph {
    Open,
    Close,
}

/// An idempotent release token (the TS release closure).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuardHold {
    pub id: u64,
    pub epoch: u64,
}

/// Verdict for one wheel event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelVerdict {
    /// Guard not attached or passing through: deliver normally.
    Pass,
    /// `preventDefault` + `stopPropagation`: no lightbox handler sees it.
    Swallow,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputGuard {
    pub hold_count: u32,
    pub epoch: u64,
    pub attached: bool,
    pub touch_in_flight: bool,
    /// Wheel quiet timer deadline (`setTimeout(onWheelQuiet, 1000)`).
    pub wheel_quiet: crate::timers::Timer,
    pub wheel_passthrough: bool,
    /// `lastWheelTime` (−∞ initially ⇒ `None`).
    pub last_wheel_time: Option<Ms>,
    pub close_start_time: Option<Ms>,
    pub close_tail: bool,
    /// Released holds (idempotence), by id.
    pub released: Vec<u64>,
    pub next_id: u64,
}

impl InputGuard {
    pub fn new() -> Self {
        Self::default()
    }
    /// L/vt-input-guard.ts:185-209 (`now` = `performance.now()` at acquire).
    pub fn acquire(&mut self, morph: GuardMorph, now: Ms) -> GuardHold {
        let _ = (morph, now);
        todo!("C-GUARD")
    }
    /// The release closure (idempotent; stale epoch ⇒ no-op).
    pub fn release(&mut self, hold: GuardHold) {
        let _ = hold;
        todo!("C-GUARD")
    }
    /// `touchstart` (capture).
    pub fn on_touch_start(&mut self) {
        todo!("C-GUARD")
    }
    /// `touchmove`: true ⇒ preventDefault (swallow the pan) while attached.
    pub fn on_touch_move(&mut self) -> bool {
        todo!("C-GUARD")
    }
    /// `touchend`/`touchcancel` with `touches` remaining.
    pub fn on_touch_settled(&mut self, touches: u32) {
        let _ = touches;
        todo!("C-GUARD")
    }
    /// `wheel` at `t`; `targets_root` = the wheel stream's latched target is the root (stream started while
    /// the morph covered the screen, OPN-041).
    pub fn on_wheel(&mut self, t: Ms, targets_root: bool) -> WheelVerdict {
        let _ = (t, targets_root);
        todo!("C-GUARD")
    }
    /// Fire the wheel-quiet timer if due.
    pub fn on_timers(&mut self, now: Ms) {
        let _ = now;
        todo!("C-GUARD")
    }
    pub fn next_deadline(&self) -> Option<Ms> {
        self.wheel_quiet.due()
    }
    /// Guard listeners attached (touch pans swallowed while true).
    pub fn is_attached(&self) -> bool {
        self.attached
    }
    /// `resetVtInputGuardForTesting`.
    pub fn reset(&mut self) {
        todo!("C-GUARD")
    }
}

#[cfg(test)]
#[path = "input_guard_tests.rs"]
mod tests;
