//! GES Appendix B.1 vectors + JS edge semantics (GES-003, GES-010…012).
use super::*;

fn same(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || (a == b && a.is_sign_negative() == b.is_sign_negative())
}

#[test]
fn ges_b1_round() {
    assert_eq!(round_to(1.23456, 2), 1.23);
    assert_eq!(round_to(1.23556, 3), 1.236);
    assert_eq!(round_to(0.3, 5), 0.3);
    assert_eq!(round_to(2.7, 0), 3.0);
    assert_eq!(round_to(2.5, 0), 3.0);
    assert_eq!(round_to(-2.5, 0), -2.0);
    assert!(same(round_to(-0.5, 0), -0.0), "round(-0.5, 0) is -0");
    assert_eq!(round_to(1.005, 2), 1.0);
    assert_eq!(round_to(4.199999999, 5), 4.2);
}

#[test]
fn ges_b1_clamp_and_distance() {
    assert_eq!(clamp(5.0, 0.0, 10.0), 5.0);
    assert_eq!(clamp(-3.0, 0.0, 10.0), 0.0);
    assert_eq!(clamp(42.0, 0.0, 10.0), 10.0);
    assert_eq!(
        clamp(5.0, 10.0, 0.0),
        0.0,
        "min > max returns max (GES-011)"
    );
    assert_eq!(distance(0.0, 0.0, 3.0, 4.0), 5.0);
}

#[test]
fn ges_011_clamp_slides_returns_min_when_inverted() {
    assert_eq!(clamp_slides(5.0, 10.0, 0.0), 10.0);
    assert_eq!(clamp_slides(-1.0, 0.0, 10.0), 0.0);
    assert_eq!(clamp_slides(11.0, 0.0, 10.0), 10.0);
    assert_eq!(clamp_slides(3.0, 0.0, 10.0), 3.0);
}

#[test]
fn ges_003_js_round() {
    assert_eq!(js_round(2.5), 3.0);
    assert_eq!(js_round(-2.5), -2.0);
    assert_eq!(js_round(-2.6), -3.0);
    assert_eq!(js_round(-2.4), -2.0);
    assert!(same(js_round(-0.5), -0.0));
    assert!(same(js_round(-0.2), -0.0));
    assert!(same(js_round(-0.0), -0.0));
    assert!(same(js_round(0.0), 0.0));
    assert!(same(js_round(0.49999999999999994), 0.0));
    assert_eq!(js_round(0.5), 1.0);
    assert!(js_round(f64::NAN).is_nan());
    assert_eq!(js_round(f64::INFINITY), f64::INFINITY);
    assert_eq!(js_round(4503599627370495.5), 4503599627370496.0);
}

#[test]
fn ges_003_js_sign() {
    assert_eq!(js_sign(3.0), 1.0);
    assert_eq!(js_sign(-0.1), -1.0);
    assert!(same(js_sign(0.0), 0.0));
    assert!(same(js_sign(-0.0), -0.0));
    assert!(js_sign(f64::NAN).is_nan());
}

#[test]
fn ges_003_min_max_nan_and_signed_zero() {
    assert!(js_min(f64::NAN, 1.0).is_nan());
    assert!(js_max(1.0, f64::NAN).is_nan());
    assert!(same(js_min(0.0, -0.0), -0.0));
    assert!(same(js_max(-0.0, 0.0), 0.0));
    assert!(clamp(f64::NAN, 0.0, 1.0).is_nan());
    assert_eq!(js_min_all(&[]), f64::INFINITY);
    assert_eq!(js_max_all(&[1.0, 3.0, 2.0]), 3.0);
}

#[test]
fn js_or_treats_zero_and_nan_as_falsy() {
    assert_eq!(js_or(0.0, 1.0), 1.0);
    assert_eq!(js_or(-0.0, 1.0), 1.0);
    assert_eq!(js_or(f64::NAN, 1.0), 1.0);
    assert_eq!(js_or(2.0, 1.0), 2.0);
}

#[test]
fn to_fixed_matches_js() {
    assert_eq!(js_to_fixed_string(1.005, 2), "1.00"); // 1.00499999999999989…
    assert_eq!(js_to_fixed_string(0.03125, 4), "0.0313"); // exact tie rounds up (Rust fmt gives 0.0312)
    assert_eq!(js_to_fixed_string(2.5, 0), "3");
    assert_eq!(js_to_fixed_string(-2.5, 0), "-3");
    assert_eq!(js_to_fixed_string(0.0, 2), "0.00");
    assert_eq!(js_to_fixed_string(-0.0, 2), "0.00");
    assert_eq!(js_to_fixed_string(-0.00001, 2), "-0.00");
    assert_eq!(js_to_fixed_string(9.99995, 4), "10.0000");
    assert_eq!(js_to_fixed_string(123.456, 0), "123");
    assert_eq!(js_to_fixed(0.123456789, 4), 0.1235);
    assert!(same(js_to_fixed(-0.00001, 4), -0.0));
    assert_eq!(js_to_fixed(1e21, 2), 1e21);
}

#[test]
fn lerp_and_hypot() {
    assert_eq!(lerp(10.0, 20.0, 0.25), 12.5);
    assert_eq!(hypot(3.0, 4.0), 5.0);
}
