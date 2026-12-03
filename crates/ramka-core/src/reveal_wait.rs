//! Port of `L/reveal-wait.ts` (`waitForStableTrigger`) as a frame-counting machine: wait for the close
//! target to mount and hold its rect for 2 consecutive frames, at most 8 frames.
//!
//! Spec: CLS-021, A10 settle bounds (3…8 frames). Owner: **C-STI**. Driven from `LightboxCore::frame` step
//! (c) (rAF callbacks): the first tick runs in the frame after [`RevealWait::new`] is created.

use crate::timers::FrameRequest;
use crate::types::{FrameClock, Rect};

/// L/reveal-wait.ts:7
pub const REVEAL_TRIGGER_MAX_FRAMES: u32 = 8;
/// L/reveal-wait.ts:9
pub const REVEAL_TRIGGER_STABLE_FRAMES: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealStatus {
    Pending,
    /// `onSettled()` fires (trigger stable or frame budget exhausted).
    Settled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RevealWait {
    pub frames: u32,
    pub stable_frames: u32,
    pub last_rect: Option<Rect>,
    pub aborted: bool,
    pub tick: FrameRequest,
}

impl RevealWait {
    /// Starts the wait; `current_frame` = frame the request is issued in (first tick runs next frame).
    pub fn new(current_frame: u64) -> Self {
        let _ = current_frame;
        todo!("C-STI")
    }
    /// `signal.abort()`.
    pub fn abort(&mut self) {
        todo!("C-STI")
    }
    /// One rAF tick if due this frame; `trigger_rect` = the close target's current client rect (None =
    /// not mounted). Returns `Settled` exactly once.
    pub fn on_frame(&mut self, fc: FrameClock, trigger_rect: Option<Rect>) -> RevealStatus {
        let _ = (fc, trigger_rect);
        todo!("C-STI")
    }
    pub fn wants_frame(&self) -> bool {
        self.tick.pending()
    }
}

#[cfg(test)]
#[path = "reveal_wait_tests.rs"]
mod tests;
