//! `setTimeout` / `requestAnimationFrame` semantics on the lightbox clock (GES-004, PLAN §3.2).
//! **Implemented by W0.**
//!
//! - A [`Timer`] is one `setTimeout` slot: `start` re-arms (like `clearTimeout` + `setTimeout`), `fire`
//!   returns true exactly once when `due <= now`. Clearing is idempotent.
//! - A [`FrameRequest`] is one `requestAnimationFrame` slot. "Next frame" = the next
//!   `LightboxCore::frame` whose `FrameClock.frame` is greater than the frame the request was made in.
//!   Requests made during the scroll-steps phase (b) of a frame run in phase (c) of the *same* frame
//!   (HTML snapshots the rAF list after scroll steps): use [`FrameRequest::request_in_scroll_step`].
//! - Handlers that run between frames (input dispatch) pass `current_frame = last processed
//!   FrameClock.frame` so their request runs in the next frame.

use crate::types::{FrameClock, Ms};

/// One-shot millisecond timer (`setTimeout` slot).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Timer {
    due: Option<Ms>,
}

impl Timer {
    pub const fn new() -> Self {
        Timer { due: None }
    }
    /// `clearTimeout(id); id = setTimeout(cb, delay_ms)` at `now`. Negative/NaN delays count as 0
    /// (HTML timer initialisation steps).
    pub fn start(&mut self, now: Ms, delay_ms: f64) {
        let delay = if delay_ms > 0.0 { delay_ms } else { 0.0 };
        self.due = Some(now + delay);
    }
    /// `clearTimeout` (idempotent).
    pub fn clear(&mut self) {
        self.due = None;
    }
    /// Deadline, if armed.
    pub fn due(&self) -> Option<Ms> {
        self.due
    }
    pub fn is_armed(&self) -> bool {
        self.due.is_some()
    }
    /// True once when armed and `due <= now`; the timer is cleared before returning true, so the
    /// callback may re-arm it.
    pub fn fire(&mut self, now: Ms) -> bool {
        match self.due {
            Some(d) if d <= now => {
                self.due = None;
                true
            }
            _ => false,
        }
    }
}

/// One `requestAnimationFrame` slot. Requesting again while pending keeps the original request
/// (callers that need two callbacks use two slots).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameRequest {
    requested_in: Option<u64>,
}

impl FrameRequest {
    pub const fn new() -> Self {
        FrameRequest { requested_in: None }
    }
    /// `requestAnimationFrame` issued while processing frame `current_frame` (or, between frames,
    /// the last processed frame number). Runs in the first frame with a greater number.
    pub fn request(&mut self, current_frame: u64) {
        if self.requested_in.is_none() {
            self.requested_in = Some(current_frame);
        }
    }
    /// A request issued during the scroll steps of frame `fc` (PLAN §3.2 step b): runs in step (c)
    /// of the same frame.
    pub fn request_in_scroll_step(&mut self, fc: FrameClock) {
        if self.requested_in.is_none() {
            self.requested_in = Some(fc.frame.saturating_sub(1));
        }
    }
    /// `cancelAnimationFrame` (idempotent).
    pub fn cancel(&mut self) {
        self.requested_in = None;
    }
    pub fn pending(&self) -> bool {
        self.requested_in.is_some()
    }
    /// True (and clears) if a request is pending from a frame earlier than `fc.frame`.
    pub fn take(&mut self, fc: FrameClock) -> bool {
        match self.requested_in {
            Some(f) if f < fc.frame => {
                self.requested_in = None;
                true
            }
            _ => false,
        }
    }
}

/// Earliest of two optional deadlines.
pub fn earliest(a: Option<Ms>, b: Option<Ms>) -> Option<Ms> {
    match (a, b) {
        (Some(x), Some(y)) => Some(if y < x { y } else { x }),
        (x, None) => x,
        (None, y) => y,
    }
}

/// Earliest of any number of optional deadlines.
pub fn earliest_all(items: impl IntoIterator<Item = Option<Ms>>) -> Option<Ms> {
    items.into_iter().fold(None, earliest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_fires_once_at_or_after_due() {
        let mut t = Timer::new();
        assert!(!t.fire(0.0));
        t.start(100.0, 50.0);
        assert_eq!(t.due(), Some(150.0));
        assert!(!t.fire(149.9));
        assert!(t.fire(150.0));
        assert!(!t.fire(200.0));
        assert!(!t.is_armed());
    }

    #[test]
    fn timer_restart_and_clear() {
        let mut t = Timer::new();
        t.start(0.0, 50.0);
        t.start(10.0, 50.0);
        assert_eq!(t.due(), Some(60.0));
        t.clear();
        t.clear();
        assert!(!t.fire(1000.0));
        t.start(5.0, -3.0);
        assert_eq!(t.due(), Some(5.0));
        t.start(5.0, f64::NAN);
        assert_eq!(t.due(), Some(5.0));
    }

    #[test]
    fn frame_request_runs_next_frame_only() {
        let mut r = FrameRequest::new();
        r.request(3);
        assert!(!r.take(FrameClock { frame: 3, now: 0.0 }));
        assert!(r.take(FrameClock {
            frame: 4,
            now: 16.0
        }));
        assert!(!r.pending());
        assert!(!r.take(FrameClock {
            frame: 5,
            now: 32.0
        }));
    }

    #[test]
    fn frame_request_in_scroll_step_runs_same_frame() {
        let mut r = FrameRequest::new();
        let fc = FrameClock {
            frame: 7,
            now: 100.0,
        };
        r.request_in_scroll_step(fc);
        assert!(r.take(fc));
    }

    #[test]
    fn frame_request_keeps_first_and_cancels() {
        let mut r = FrameRequest::new();
        r.request(1);
        r.request(5);
        assert!(r.take(FrameClock { frame: 2, now: 0.0 }));
        r.request(2);
        r.cancel();
        assert!(!r.take(FrameClock { frame: 9, now: 0.0 }));
    }

    #[test]
    fn earliest_helpers() {
        assert_eq!(earliest(None, None), None);
        assert_eq!(earliest(Some(3.0), None), Some(3.0));
        assert_eq!(earliest(None, Some(2.0)), Some(2.0));
        assert_eq!(earliest(Some(3.0), Some(2.0)), Some(2.0));
        assert_eq!(earliest_all([None, Some(9.0), Some(4.0), None]), Some(4.0));
    }
}
