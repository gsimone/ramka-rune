//! `InputClock`: maps `tx.input_time()` (`rune::time::Instant`) onto the lightbox clock (PLAN §3.2). Anchor
//! pair `(Instant, clock_ms)` captured in each `poll`; `t = anchor_ms + (input_time − anchor_instant)` clamped
//! to `≤ now_ms`; falls back to `now_ms` when `input_time()` is `None` (headless, synthetic). Owner: **I-INPUT**.

use ramka_core::Ms;
use rune::time::Instant;

#[derive(Clone, Copy, Debug, Default)]
pub struct InputClock {
    /// `(anchor instant, anchor lightbox ms)`.
    pub anchor: Option<(Instant, Ms)>,
}

impl InputClock {
    /// Capture the anchor in `poll` (`now_ms = now_s * 1000`).
    pub fn anchor(&mut self, now_ms: Ms) {
        let _ = now_ms;
        todo!("I-INPUT")
    }
    /// Event timestamp on the lightbox clock.
    pub fn map(&self, input_time: Option<Instant>, now_ms: Ms) -> Ms {
        let _ = (input_time, now_ms);
        todo!("I-INPUT")
    }
}
