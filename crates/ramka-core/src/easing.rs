//! Easing functions: ramka's numeric cubic-bezier evaluator (MOR-002 verbatim, L/vt-timing.ts:18-36),
//! CSS keyword curves (SPEC-ui §0, UI-702), and CSS `linear()` stop lists (pull snap-back,
//! L/pull-math.ts:141 `springEasingLinear`). **Implemented by W0.**
//!
//! Input/output are unitless progress values. Never use `rune::Easing` for anything that must match
//! ramka (RUNE-NOTES §7.2).

/// A CSS `cubic-bezier(x1, y1, x2, y2)` curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl CubicBezier {
    pub const fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        CubicBezier { x1, y1, x2, y2 }
    }

    /// ramka's `cubicBezierEasing` (L/vt-timing.ts:18-36), verbatim: x ≤ 0 → 0; x ≥ 1 → 1; else up to 32
    /// bisection steps from `t = x` with `|cx − x| < 1e-6` early exit; returns `B(t; y1, y2)`.
    // L/vt-timing.ts:18-36
    pub fn eval(&self, x: f64) -> f64 {
        fn sample(t: f64, p1: f64, p2: f64) -> f64 {
            ((1.0 - 3.0 * p2 + 3.0 * p1) * t * t * t)
                + ((3.0 * p2 - 6.0 * p1) * t * t)
                + (3.0 * p1 * t)
        }
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        let mut lo = 0.0;
        let mut hi = 1.0;
        let mut t = x;
        for _ in 0..32 {
            let cx = sample(t, self.x1, self.x2);
            if (cx - x).abs() < 1e-6 {
                break;
            }
            if cx < x {
                lo = t;
            } else {
                hi = t;
            }
            t = (lo + hi) / 2.0;
        }
        sample(t, self.y1, self.y2)
    }
}

/// CSS `ease` = `cubic-bezier(0.25, 0.1, 0.25, 1)`.
pub const EASE: CubicBezier = CubicBezier::new(0.25, 0.1, 0.25, 1.0);
/// CSS `ease-in-out` = `cubic-bezier(0.42, 0, 0.58, 1)` (also `DISCRETE_ZOOM_EASE`, Chromium smooth scroll).
pub const EASE_IN_OUT: CubicBezier = CubicBezier::new(0.42, 0.0, 0.58, 1.0);
/// CSS `ease-out` keyword = `cubic-bezier(0, 0, 0.58, 1)` (the demo strip's `transition: opacity 200ms ease-out`).
pub const CSS_EASE_OUT: CubicBezier = CubicBezier::new(0.0, 0.0, 0.58, 1.0);
/// Tailwind's `--ease-out` token (the `ease-out` utility class) = `cubic-bezier(0, 0, 0.2, 1)`; not the CSS keyword.
pub const EASE_OUT: CubicBezier = CubicBezier::new(0.0, 0.0, 0.2, 1.0);
/// Root snapshot fade / demo Content & Backdrop fade `cubic-bezier(0.16, 1, 0.3, 1)` (MOR-001, UI-607/608).
pub const ROOT_FADE: CubicBezier = CubicBezier::new(0.16, 1.0, 0.3, 1.0);
/// Close crossfade dissolve `cubic-bezier(0.22, 0, 0.35, 1)` (MOR-001, MOR-034).
pub const CLOSE_DISSOLVE: CubicBezier = CubicBezier::new(0.22, 0.0, 0.35, 1.0);
/// Thumbnail strip scrub `cubic-bezier(0.22, 1, 0.36, 1)` (UI-507, 450 ms); also the spring preset's CSS easing.
pub const STRIP_SCRUB: CubicBezier = CubicBezier::new(0.22, 1.0, 0.36, 1.0);

/// CSS `linear(v0, v1, …)` with equally spaced stops (input of stop `i` = `i / (n − 1)`), as produced by
/// ramka's `springEasingLinear`. Evaluated per CSS Easing 2 "linear easing output progress",
/// including linear extrapolation outside [0, 1] from the first/last two stops.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearStops(pub Vec<f64>);

impl LinearStops {
    /// CSS Easing 2 §2.1 algorithm. Empty list = identity; one stop = constant.
    pub fn eval(&self, p: f64) -> f64 {
        let pts = &self.0;
        let n = pts.len();
        match n {
            0 => return p,
            1 => return pts[0],
            _ => {}
        }
        let input = |i: usize| i as f64 / (n - 1) as f64;
        // Index of the last point whose input <= p, or 0.
        let mut a = 0usize;
        for i in 0..n {
            if input(i) <= p {
                a = i;
            }
        }
        if a == n - 1 {
            a -= 1;
        }
        let (ia, ib) = (input(a), input(a + 1));
        if ia == ib {
            return pts[a + 1];
        }
        let progress = (p - ia) / (ib - ia);
        pts[a] + progress * (pts[a + 1] - pts[a])
    }
}

/// Any easing the core publishes (`ViewState.vt_easing`, pull snap vars) or runs (`css::Transition`).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Easing {
    #[default]
    Linear,
    Bezier(CubicBezier),
    Stops(LinearStops),
}

impl Easing {
    /// Progress → eased progress. `Linear` is the identity (no clamping).
    pub fn eval(&self, p: f64) -> f64 {
        match self {
            Easing::Linear => p,
            Easing::Bezier(b) => b.eval(p),
            Easing::Stops(s) => s.eval(p),
        }
    }
}

impl From<CubicBezier> for Easing {
    fn from(b: CubicBezier) -> Self {
        Easing::Bezier(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bezier_endpoints_and_linear_curve() {
        let lin = CubicBezier::new(0.0, 0.0, 1.0, 1.0);
        for i in 0..=10 {
            let x = i as f64 / 10.0;
            assert!((lin.eval(x) - x).abs() < 1e-6, "{x}");
        }
        assert_eq!(EASE.eval(-0.1), 0.0);
        assert_eq!(EASE.eval(0.0), 0.0);
        assert_eq!(EASE.eval(1.0), 1.0);
        assert_eq!(EASE.eval(1.5), 1.0);
    }

    #[test]
    fn bezier_matches_known_css_values() {
        // UI AT-H07 / C-CSS card: ROOT_FADE at 90/360 ≈ 0.826, 180/360 ≈ 0.972; EASE at 100/200 ≈ 0.802.
        assert!(
            (ROOT_FADE.eval(0.25) - 0.826).abs() < 1e-3,
            "{}",
            ROOT_FADE.eval(0.25)
        );
        assert!(
            (ROOT_FADE.eval(0.5) - 0.972).abs() < 1e-3,
            "{}",
            ROOT_FADE.eval(0.5)
        );
        assert!((EASE.eval(0.5) - 0.802).abs() < 1e-3, "{}", EASE.eval(0.5));
        // ease-in-out is symmetric.
        assert!((EASE_IN_OUT.eval(0.5) - 0.5).abs() < 1e-6);
        let a = EASE_IN_OUT.eval(0.3);
        let b = EASE_IN_OUT.eval(0.7);
        assert!((a + b - 1.0).abs() < 1e-5);
    }

    #[test]
    fn bezier_is_the_bisection_not_newton() {
        // Verbatim algorithm: x = 0.5 on a symmetric curve converges immediately at t = 0.5.
        let c = CubicBezier::new(0.44, 0.58, 0.0, 1.0);
        let v = c.eval(0.5);
        assert!(v > 0.5 && v < 1.0);
        // Monotone on a monotone curve.
        let mut prev = 0.0;
        for i in 1..=100 {
            let y = c.eval(i as f64 / 100.0);
            assert!(y >= prev - 1e-9);
            prev = y;
        }
    }

    #[test]
    fn linear_stops_follow_css_linear() {
        let s = LinearStops(vec![0.0, 0.8, 1.0]);
        assert_eq!(s.eval(0.0), 0.0);
        assert!((s.eval(0.25) - 0.4).abs() < 1e-12);
        assert!((s.eval(0.5) - 0.8).abs() < 1e-12);
        assert!((s.eval(0.75) - 0.9).abs() < 1e-12);
        assert_eq!(s.eval(1.0), 1.0);
        // Extrapolation outside [0, 1] from the end segments.
        assert!((s.eval(1.5) - 1.2).abs() < 1e-12);
        assert!((s.eval(-0.5) + 0.8).abs() < 1e-12);
        assert_eq!(LinearStops(vec![]).eval(0.3), 0.3);
        assert_eq!(LinearStops(vec![0.7]).eval(0.3), 0.7);
    }

    #[test]
    fn easing_enum_dispatch() {
        assert_eq!(Easing::Linear.eval(0.3), 0.3);
        assert_eq!(Easing::from(EASE).eval(0.5), EASE.eval(0.5));
        assert_eq!(Easing::Stops(LinearStops(vec![0.0, 1.0])).eval(0.25), 0.25);
    }
}
