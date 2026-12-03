//! Port of `L/pull-math.ts`: pull transform, release velocity, drag/wheel axis, dismiss rule and the
//! `springEasingLinear` CSS `linear()` generator.
//!
//! Spec: GES-803, 805, 807, 809a, Appendix B.10 (note Appendix C7/C8 corrections). Owner: **C-PULLMATH**.
//! Units: px, ms timestamps in velocity samples, velocity px/ms as the TS computes it.

use crate::easing::LinearStops;
use crate::types::Axis;

/// L/pull-math.ts:12
pub const PULL_DAMP_TRAVEL_RATIO: f64 = 1.2;
/// L/pull-math.ts:21
pub const PULL_DAMP_X_TRAVEL_RATIO: f64 = 0.5;

/// `PullTransform` (L/pull-math.ts:23-32).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PullTransform {
    /// Damped horizontal translation (px).
    pub x: f64,
    /// Damped vertical translation (px).
    pub y: f64,
    /// Shrink scale (1 at rest → `min_scale` at/after the threshold).
    pub scale: f64,
    /// 0 at rest → 1 at the dismiss threshold (clamped).
    pub progress: f64,
}

/// One velocity sample `{ y, t }` (t in ms).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PullSample {
    pub y: f64,
    pub t: f64,
}

/// L/pull-math.ts:45-69. GES-803, B.10.
pub fn compute_pull_transform(
    raw_delta_x: f64,
    raw_delta_y: f64,
    dismiss_distance: f64,
    min_scale: f64,
) -> PullTransform {
    let _ = (raw_delta_x, raw_delta_y, dismiss_distance, min_scale);
    todo!("C-PULLMATH")
}

/// L/pull-math.ts:71-82. GES-805, B.10.
pub fn compute_pull_velocity(samples: &[PullSample]) -> f64 {
    let _ = samples;
    todo!("C-PULLMATH")
}

/// L/pull-math.ts:84-91. GES-802.
pub fn resolve_drag_axis(delta_x: f64, delta_y: f64, lock_distance: f64) -> Axis {
    let _ = (delta_x, delta_y, lock_distance);
    todo!("C-PULLMATH")
}

/// L/pull-math.ts:93-105. GES-807.
pub fn should_dismiss_pull(
    delta_y: f64,
    velocity: f64,
    dismiss_distance: f64,
    dismiss_velocity: f64,
) -> bool {
    let _ = (delta_y, velocity, dismiss_distance, dismiss_velocity);
    todo!("C-PULLMATH")
}

/// L/pull-math.ts:107-110 (ties → vertical). GES-851.
pub fn wheel_axis(delta_x: f64, delta_y: f64) -> Axis {
    let _ = (delta_x, delta_y);
    todo!("C-PULLMATH")
}

/// L/pull-math.ts:141-187 with TS defaults `(0, 1, 6, 40)` made explicit. Returns the stop values
/// (as parsed numbers: `String(Math.min(round(1 − s(p), 4), 1))` round-trips exactly) **and** the exact
/// CSS string `linear(…)` the TS returns (JS `String(number)` formatting). GES-809a, B.10.
pub fn spring_easing_linear(
    initial_velocity: f64,
    damping: f64,
    settle: f64,
    samples: usize,
) -> (LinearStops, String) {
    let _ = (initial_velocity, damping, settle, samples);
    todo!("C-PULLMATH")
}

#[cfg(test)]
#[path = "pull_math_tests.rs"]
mod tests;
