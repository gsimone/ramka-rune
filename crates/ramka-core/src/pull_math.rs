//! Port of `L/pull-math.ts`: pull transform, release velocity, drag/wheel axis, dismiss rule and the
//! `springEasingLinear` CSS `linear()` generator.
//!
//! Spec: GES-803, 805, 807, 809a, Appendix B.10 (note Appendix C7/C8 corrections). Owner: **C-PULLMATH**.
//! Units: px, ms timestamps in velocity samples, velocity px/ms as the TS computes it.

use crate::easing::LinearStops;
use crate::js::{clamp, hypot, js_min, js_sign, round_to};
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
    // L/pull-math.ts:50-52
    let abs_y = raw_delta_y.abs();
    let max_travel = dismiss_distance * PULL_DAMP_TRAVEL_RATIO;
    let damped_abs_y = max_travel * (1.0 - (-abs_y / max_travel).exp());
    let damped_y = js_sign(raw_delta_y) * damped_abs_y;
    // L/pull-math.ts:53
    let damp_factor = if abs_y > 0.0 {
        damped_abs_y / abs_y
    } else {
        1.0
    };
    // L/pull-math.ts:56-59
    let max_travel_x = dismiss_distance * PULL_DAMP_X_TRAVEL_RATIO;
    let damped_x = js_sign(raw_delta_x)
        * max_travel_x
        * (1.0 - (-(raw_delta_x.abs() * damp_factor) / max_travel_x).exp());

    // L/pull-math.ts:61-62
    let progress = js_min(abs_y / dismiss_distance, 1.0);
    let scale = 1.0 - progress * (1.0 - min_scale);

    // L/pull-math.ts:64
    PullTransform {
        x: damped_x,
        y: damped_y,
        scale,
        progress,
    }
}

/// L/pull-math.ts:71-82. GES-805, B.10.
pub fn compute_pull_velocity(samples: &[PullSample]) -> f64 {
    // L/pull-math.ts:72
    if samples.len() < 2 {
        return 0.0;
    }
    let first = samples[0];
    let last = samples[samples.len() - 1];
    // L/pull-math.ts:75-76
    let dt = last.t - first.t;
    if dt == 0.0 {
        return 0.0;
    }
    // L/pull-math.ts:77
    ((last.y - first.y) / dt) * 1000.0
}

/// L/pull-math.ts:84-91 (GES-803 direction lock; ties → vertical).
pub fn resolve_drag_axis(delta_x: f64, delta_y: f64, lock_distance: f64) -> Axis {
    // L/pull-math.ts:85
    if hypot(delta_x, delta_y) < lock_distance {
        return Axis::None;
    }
    // L/pull-math.ts:86
    if delta_y.abs() >= delta_x.abs() {
        Axis::Vertical
    } else {
        Axis::Horizontal
    }
}

/// L/pull-math.ts:93-105 (GES-805 release rule).
pub fn should_dismiss_pull(
    delta_y: f64,
    velocity: f64,
    dismiss_distance: f64,
    dismiss_velocity: f64,
) -> bool {
    // L/pull-math.ts:99
    let same_direction = (delta_y > 0.0 && velocity > 0.0) || (delta_y < 0.0 && velocity < 0.0);
    // L/pull-math.ts:100
    delta_y.abs() >= dismiss_distance || (velocity.abs() >= dismiss_velocity && same_direction)
}

/// L/pull-math.ts:107-110 (GES-850 wheel pull; ties → vertical).
pub fn wheel_axis(delta_x: f64, delta_y: f64) -> Axis {
    // L/pull-math.ts:108
    if delta_x == 0.0 && delta_y == 0.0 {
        return Axis::None;
    }
    // L/pull-math.ts:109
    if delta_x.abs() > delta_y.abs() {
        Axis::Horizontal
    } else {
        Axis::Vertical
    }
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
    // L/pull-math.ts:148-149
    let zeta = clamp(damping, 0.05, 4.0);
    let omega = settle / zeta; // natural frequency (ζω = settle)
    let vn = initial_velocity;

    // L/pull-math.ts:153-172 — `s(p)` is the remaining-distance fraction: s(0) = 1, s(∞) = 0, s'(0) = vn.
    let s: Box<dyn Fn(f64) -> f64> = if zeta < 1.0 {
        // L/pull-math.ts:155-159 — under-damped, oscillates.
        let omega_d = omega * (1.0 - zeta * zeta).sqrt();
        let c = (vn + zeta * omega) / omega_d;
        Box::new(move |p: f64| {
            (-zeta * omega * p).exp() * ((omega_d * p).cos() + c * (omega_d * p).sin())
        })
    } else if zeta == 1.0 {
        // L/pull-math.ts:160-162 — critically damped.
        Box::new(move |p: f64| (-omega * p).exp() * (1.0 + (vn + omega) * p))
    } else {
        // L/pull-math.ts:163-170 — over-damped, two real roots.
        let rate = omega * (zeta * zeta - 1.0).sqrt();
        let r1 = -zeta * omega + rate;
        let r2 = -zeta * omega - rate;
        let a = (vn - r2) / (r1 - r2);
        let b = 1.0 - a;
        Box::new(move |p: f64| a * (r1 * p).exp() + b * (r2 * p).exp())
    };

    // L/pull-math.ts:174-185
    let mut points: Vec<String> = Vec::with_capacity(samples);
    for i in 0..samples {
        if i == samples - 1 {
            // Pin the final stop exactly at rest so the transform lands clean.
            points.push("1".to_string());
            break;
        }
        let p = i as f64 / (samples - 1) as f64;
        // Never allow a stop past rest; follow-through (values < 0) stays unclamped.
        let stop = js_min(round_to(1.0 - s(p), 4), 1.0);
        points.push(js_number_to_string(stop));
    }
    let joined = points.join(", ");
    // The port's stop values are the numbers the CSS string parses back to (the TS only returns the string).
    let stops = points
        .iter()
        .map(|p| p.parse::<f64>().unwrap_or(f64::NAN))
        .collect();
    (LinearStops(stops), format!("linear({joined})"))
}

/// JS `String(number)` for a finite number (ECMA-262 Number::toString, base 10): shortest round-trip
/// digits, fixed notation for `1e-6 ≤ |x| < 1e21`, exponent notation outside it; `-0` prints `"0"`.
fn js_number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    if x == 0.0 {
        return "0".to_string(); // String(-0) === "0"
    }
    let neg = x < 0.0;
    // Rust's LowerExp prints the shortest round-trip digit count, like ECMA's `k`. When two
    // same-length digit strings both round-trip, ECMA-262 picks the one closest to the exact value
    // and then the even one; re-render at that length with Rust's correctly-rounded fixed precision
    // (ties-to-even) so the tie-break matches JS `String(number)` instead of LowerExp's choice.
    let shortest = format!("{:e}", x.abs());
    let (shortest_mantissa, _) = shortest.split_once('e').unwrap_or((shortest.as_str(), "0"));
    let shortest_digits = shortest_mantissa.chars().filter(|c| *c != '.').count();
    let sci = format!("{:.*e}", shortest_digits - 1, x.abs());
    let (mantissa, exp_text) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let exp10: i32 = exp_text.parse().unwrap_or(0);
    let mut digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    // A carry can only add trailing zeros; dropping them keeps the same value and gives ECMA's
    // minimal `s` (the scientific exponent is unchanged: 1.000e2 and 1e2 are both 100).
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }
    let k = digits.len() as i32; // number of significant digits
    let n = exp10 + 1; // decimal point position: value = s × 10^(n−k)
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    if k <= n && n <= 21 {
        out.push_str(&digits);
        for _ in 0..(n - k) {
            out.push('0');
        }
    } else if 0 < n && n <= 21 {
        out.push_str(&digits[..n as usize]);
        out.push('.');
        out.push_str(&digits[n as usize..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        for _ in 0..(-n) {
            out.push('0');
        }
        out.push_str(&digits);
    } else {
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        let e = n - 1;
        if e >= 0 {
            out.push('+');
        }
        out.push_str(&e.to_string());
    }
    out
}

#[cfg(test)]
#[path = "pull_math_tests.rs"]
mod tests;
