//! JavaScript numeric semantics (GES-003, GES-010…012; L/gesture-shared.ts). **Implemented by W0.**
//!
//! Every core port MUST use these instead of the Rust std equivalents:
//! - `f64::round` rounds half away from zero; JS `Math.round` rounds half toward +∞ → [`js_round`].
//! - `f64::signum` returns ±1 for ±0; JS `Math.sign` returns ±0 → [`js_sign`].
//! - `f64::clamp` panics when `min > max`; JS `Math.min(Math.max(v, min), max)` returns `max` → [`clamp`].
//! - `f64::min/max` ignore NaN; JS `Math.min/max` propagate NaN and order `-0 < +0` → [`js_min`]/[`js_max`].
//! - `x || fallback` treats 0 and NaN as falsy → [`js_or`]; `x ?? fallback` is `Option::unwrap_or`.
//! - `Number(x.toFixed(d))` rounds the exact decimal expansion half-up → [`js_to_fixed`].

/// `Math.round(x)`: floor-based round half toward +∞; returns -0 for x in [-0.5, -0] (GES-003).
pub fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    if x == 0.0 {
        return x; // keeps the sign of zero
    }
    if (-0.5..0.0).contains(&x) {
        return -0.0;
    }
    let r = x.floor();
    if x - r >= 0.5 { r + 1.0 } else { r }
}

/// `Math.sign(x)`: 1 / -1, ±0 for ±0, NaN for NaN.
pub fn js_sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

/// `Math.min(a, b)`: NaN if either is NaN; `-0` is smaller than `+0`.
pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.is_sign_negative() { a } else { b };
    }
    if a < b { a } else { b }
}

/// `Math.max(a, b)`: NaN if either is NaN; `+0` is larger than `-0`.
pub fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.is_sign_positive() { a } else { b };
    }
    if a > b { a } else { b }
}

/// `Math.min(...values)` (`+Infinity` for an empty list).
pub fn js_min_all(values: &[f64]) -> f64 {
    values.iter().copied().fold(f64::INFINITY, js_min)
}

/// `Math.max(...values)` (`-Infinity` for an empty list).
pub fn js_max_all(values: &[f64]) -> f64 {
    values.iter().copied().fold(f64::NEG_INFINITY, js_max)
}

/// gesture-shared `clamp(v, min, max) = Math.min(Math.max(v, min), max)`; returns `max` when `min > max`
/// (GES-011, L/gesture-shared.ts:15-17).
pub fn clamp(v: f64, min: f64, max: f64) -> f64 {
    js_min(js_max(v, min), max)
}

/// The private clamp of L/lightbox-slides.tsx:172-174: `v < min ? min : v > max ? max : v`
/// (returns `min` when `min > max`). Use only for slide jump targets (GES-011).
pub fn clamp_slides(v: f64, min: f64, max: f64) -> f64 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// gesture-shared `round(value, decimals) = Math.round(value * 10 ** decimals) / 10 ** decimals`
/// (GES-012, L/gesture-shared.ts:20-22).
pub fn round_to(v: f64, decimals: i32) -> f64 {
    let factor = 10f64.powi(decimals);
    js_round(v * factor) / factor
}

/// `Math.hypot(x, y)`.
pub fn hypot(x: f64, y: f64) -> f64 {
    x.hypot(y)
}

/// gesture-shared `distance(ax, ay, bx, by) = Math.hypot(ax - bx, ay - by)` (GES-010).
pub fn distance(ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    hypot(ax - bx, ay - by)
}

/// `a + (b - a) * t` (the operation order every ramka `lerp` uses).
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Numeric `x || fallback`: `fallback` when `x` is `0`, `-0` or NaN, else `x`.
pub fn js_or(x: f64, fallback: f64) -> f64 {
    if x == 0.0 || x.is_nan() { fallback } else { x }
}

/// `Number(x.toFixed(digits))` for `digits <= 20`: rounds the exact binary value's decimal expansion
/// half-up (toward the larger magnitude), unlike `round_to` (which rounds `x * 10^d` after the
/// multiplication). Used by ramka's `fmt` helpers (vt-morph-radius.ts:20, vt-composited-morph.ts).
pub fn js_to_fixed(x: f64, digits: usize) -> f64 {
    if !x.is_finite() || x.abs() >= 1e21 {
        return x;
    }
    js_to_fixed_string(x, digits)
        .parse::<f64>()
        .unwrap_or(f64::NAN)
}

/// `x.toFixed(digits)` as a string (JS formatting rules for finite `|x| < 1e21`).
pub fn js_to_fixed_string(x: f64, digits: usize) -> String {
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
    let neg = x < 0.0;
    let a = x.abs();
    // Rust's fixed-precision formatting is exact; 30 guard digits are far below one ulp of any
    // value that can round to a non-zero `digits`-place result.
    let s = format!("{:.*}", digits + 30, a);
    let dot = s.find('.').unwrap_or(s.len());
    let int_part = &s[..dot];
    let frac_all = if dot < s.len() { &s[dot + 1..] } else { "" };
    let (keep_frac, dropped) = frac_all.split_at(digits.min(frac_all.len()));
    let round_up = dropped.as_bytes().first().is_some_and(|d| *d >= b'5');
    let mut ds: Vec<u8> = int_part.bytes().chain(keep_frac.bytes()).collect();
    if round_up {
        let mut i = ds.len();
        loop {
            if i == 0 {
                ds.insert(0, b'1');
                break;
            }
            i -= 1;
            if ds[i] == b'9' {
                ds[i] = b'0';
            } else {
                ds[i] += 1;
                break;
            }
        }
    }
    let int_len = ds.len() - keep_frac.len();
    let mut out = String::new();
    let is_zero = ds.iter().all(|d| *d == b'0');
    if neg && !(is_zero && a == 0.0) {
        // JS: (-0).toFixed(2) === "0.00", (-0.00001).toFixed(2) === "-0.00".
        out.push('-');
    }
    out.push_str(std::str::from_utf8(&ds[..int_len]).unwrap_or("0"));
    if digits > 0 {
        out.push('.');
        out.push_str(std::str::from_utf8(&ds[int_len..]).unwrap_or(""));
    }
    out
}

#[cfg(test)]
#[path = "js_tests.rs"]
mod tests;
