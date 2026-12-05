//! `InputClock`: maps `tx.input_time()` (`rune::time::Instant`) onto the lightbox clock (PLAN §3.2). Anchor
//! pair `(Instant, clock_ms)` captured in each `poll`; `t = anchor_ms + (input_time − anchor_instant)` clamped
//! to `≤ now_ms`; falls back to `now_ms` when `input_time()` is `None` (headless, synthetic). Owner: **I-INPUT**.
//! Arithmetic verified by SPIKES S3 (`s3_input_clock_mapping_arithmetic_on_rune_instant`).

use std::cell::Cell;

use ramka_core::Ms;
use rune::time::Instant;

thread_local! {
    static REPLAY_TIME: Cell<Option<Ms>> = const { Cell::new(None) };
    static REPLAY_HOLD: Cell<bool> = const { Cell::new(false) };
}

/// Headless replays: the current Rune frame has started but its core frame is held until the inputs that reach
/// it are dispatched (Chrome handles an input before the frame's rAF and rendering). While held, `poll` runs no
/// core frame; the first poll after the hold is released runs it at the same frame time.
pub fn set_replay_hold_frame(on: bool) {
    REPLAY_HOLD.with(|c| c.set(on));
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn replay_hold_frame() -> bool {
    REPLAY_HOLD.with(Cell::get)
}

/// Headless replays (L-COMPARE lane, acceptance harness): the lightbox-clock time of the input about to be
/// delivered, used when Rune reports no `input_time()` (headless input has none). `None` restores the
/// frame-clock fallback. Live hosts never set it.
pub fn set_replay_input_time(ms: Option<Ms>) {
    REPLAY_TIME.with(|c| c.set(ms));
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InputClock {
    /// `(anchor instant, anchor lightbox ms)`.
    pub anchor: Option<(Instant, Ms)>,
}

impl InputClock {
    /// Capture the anchor in `poll` (`now_ms = now_s * 1000`).
    pub fn anchor(&mut self, now_ms: Ms) {
        self.anchor = Some((Instant::now(), now_ms));
    }
    /// Event timestamp on the lightbox clock.
    pub fn map(&self, input_time: Option<Instant>, now_ms: Ms) -> Ms {
        let (Some(i), Some((a, a_ms))) = (input_time, self.anchor) else {
            return match REPLAY_TIME.with(Cell::get) {
                Some(t) if t <= now_ms => t,
                _ => now_ms,
            };
        };
        let d = if i >= a {
            i.duration_since(a).as_secs_f64() * 1000.0
        } else {
            -(a.duration_since(i).as_secs_f64() * 1000.0)
        };
        let t = a_ms + d;
        if t > now_ms { now_ms } else { t }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn maps_relative_to_the_anchor_and_clamps_to_now() {
        let a = Instant::now();
        let c = InputClock {
            anchor: Some((a, 1000.0)),
        };
        assert!((c.map(Some(a + Duration::from_micros(4_500)), 1016.0) - 1004.5).abs() < 1e-9);
        let earlier = a.checked_sub(Duration::from_millis(3)).unwrap();
        assert!((c.map(Some(earlier), 1016.0) - 997.0).abs() < 1e-9);
        assert_eq!(c.map(Some(a + Duration::from_millis(40)), 1016.0), 1016.0);
        assert_eq!(c.map(None, 1016.0), 1016.0);
        assert_eq!(InputClock::default().map(Some(a), 5.0), 5.0);
    }
}
