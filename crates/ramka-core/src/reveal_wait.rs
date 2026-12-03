//! Port of `L/reveal-wait.ts` (`waitForStableTrigger`) as a frame-counting machine: wait for the close
//! target to mount and hold its rect for 2 consecutive frames, at most 8 frames.
//!
//! Spec: CLS-021, A10 settle bounds (3…8 frames). Owner: **C-STI**. Driven from `LightboxCore::frame` step
//! (c) (rAF callbacks): the first tick runs in the frame after [`RevealWait::new`] is created.
//!
//! CLS-022 (the viewer stays open and interactive while waiting; a new open aborts the wait) and INT-001 (the
//! generation check around the settle continuation) are the Root's (C-ROOT): this machine only owns the frame
//! counting of `RW:18-47`.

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
    // L/reveal-wait.ts:18-21 (the state), :45 (the initial `requestAnimationFrame(tick)`).
    pub fn new(current_frame: u64) -> Self {
        let mut tick = FrameRequest::new();
        tick.request(current_frame);
        RevealWait {
            frames: 0,
            stable_frames: 0,
            last_rect: None,
            aborted: false,
            tick,
        }
    }

    /// `signal.abort()` — the pending tick returns silently and never settles (L/reveal-wait.ts:23).
    pub fn abort(&mut self) {
        self.aborted = true;
    }

    /// One rAF tick if due this frame; `trigger_rect` = the close target's current client rect (None =
    /// not mounted). Returns `Settled` exactly once.
    // L/reveal-wait.ts:22-44 — the body of `tick`.
    pub fn on_frame(&mut self, fc: FrameClock, trigger_rect: Option<Rect>) -> RevealStatus {
        // The tick only runs when the frame it was requested in has passed.
        if !self.tick.take(fc) {
            return RevealStatus::Pending;
        }
        if self.aborted {
            // `if (signal.aborted) return;`
            return RevealStatus::Pending;
        }
        // `frames += 1;`
        self.frames += 1;
        // `const rect = getTrigger()?.getBoundingClientRect(); if (rect) { ... }` — a missing rect leaves
        // `stableFrames` and `lastRect` untouched (A10).
        if let Some(rect) = trigger_rect {
            let same = self.last_rect == Some(rect);
            self.stable_frames = if same { self.stable_frames + 1 } else { 0 };
            self.last_rect = Some(rect);
        }
        // `if (stableFrames >= REVEAL_TRIGGER_STABLE_FRAMES || frames >= REVEAL_TRIGGER_MAX_FRAMES)`
        if self.stable_frames >= REVEAL_TRIGGER_STABLE_FRAMES
            || self.frames >= REVEAL_TRIGGER_MAX_FRAMES
        {
            // `onSettled(); return;` — the tick slot was consumed above and is not re-requested, so
            // later calls report `Pending` and `Settled` is observed exactly once.
            return RevealStatus::Settled;
        }
        // `requestAnimationFrame(tick);`
        self.tick.request(fc.frame);
        RevealStatus::Pending
    }

    pub fn wants_frame(&self) -> bool {
        self.tick.pending()
    }
}

#[cfg(test)]
#[path = "reveal_wait_tests.rs"]
mod tests;
