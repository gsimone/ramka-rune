//! Port of `L/vt-timing.ts`: the preset table, `protectedSpring`, `resolveViewTransitionTiming` and
//! `morphTiming`. The numeric cubic-bezier is [`crate::easing::CubicBezier::eval`] (MOR-002).
//!
//! Spec: MOR-001…004, STY-030. Owner: **C-MORPHMATH**.

use crate::easing::{CLOSE_DISSOLVE, CubicBezier, ROOT_FADE};
use crate::js::{js_max, js_min};
use crate::types::MorphPreset;

/// The exact numeric curve the composited morph samples (`EasingFn`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MorphEase {
    Bezier(CubicBezier),
    /// `protectedSpring(zeta, a, q)` (L/vt-timing.ts:58-85).
    ProtectedSpring {
        zeta: f64,
        a: f64,
        q: f64,
    },
}

impl MorphEase {
    /// Evaluate at progress `p` (MOR-002 / MOR-003).
    // L/vt-timing.ts:129-133 (bezier arm), L/vt-timing.ts:79-84 (spring arm)
    pub fn eval(&self, p: f64) -> f64 {
        match *self {
            MorphEase::Bezier(bezier) => bezier.eval(p),
            MorphEase::ProtectedSpring { zeta, a, q } => protected_spring(zeta, a, q, p),
        }
    }
}

/// `ViewTransitionTimingSpec` (L/vt-timing.ts:90-111). CSS easings are kept as curves, not strings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewTransitionTimingSpec {
    /// Total morph duration, ms.
    pub duration: f64,
    pub ease: MorphEase,
    /// Open dissolve / stock fallback easing (MOR-001 last column).
    pub css_easing: CubicBezier,
    /// Close dissolve easing `(0.22, 0, 0.35, 1)`.
    pub css_crossfade_close_easing: CubicBezier,
    /// Root snapshot fade easing `(0.16, 1, 0.3, 1)`.
    pub css_root_easing: CubicBezier,
}

/// `protectedSpring(zeta, a, q)(p)` (L/vt-timing.ts:58-85), MOR-003.
///
/// Damped spring with a protected launch: a quadratic wind-up of fraction `a` (travel `q`) hands its
/// exit velocity into the spring as initial velocity. `z` is the damping ratio (1 = critically damped);
/// the decay constant is fixed so the spring has visually settled at p = 1 and the output ends at 1.
// L/vt-timing.ts:58-85
pub fn protected_spring(zeta: f64, a: f64, q: f64, p: f64) -> f64 {
    // L/vt-timing.ts:59 `Math.min(Math.max(zeta, 0.2), 1)`
    let z = js_min(js_max(zeta, 0.2), 1.0);
    // Wind-up exit velocity (dy/du in spring-segment time units).
    let v_seg = ((2.0 * q) / a) * (1.0 - a);
    let v = v_seg / (1.0 - q);
    if p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    if p < a {
        return q * (p / a).powi(2);
    }
    let u = (p - a) / (1.0 - a);
    if z >= 1.0 {
        let a_const = 9.2;
        let c = a_const - v; // y'(0) continuity
        let f = |u: f64| (-a_const * u).exp() * (1.0 + c * u);
        let end = 1.0 - f(1.0);
        q + (1.0 - q) * ((1.0 - f(u)) / end)
    } else {
        let alpha = 6.9;
        let omega = alpha / z;
        let wd = omega * (1.0 - z * z).sqrt();
        let b = (alpha - v) / wd;
        let f = |u: f64| (-alpha * u).exp() * ((wd * u).cos() + b * (wd * u).sin());
        let end = 1.0 - f(1.0);
        q + (1.0 - q) * ((1.0 - f(u)) / end)
    }
}

/// `bezierSpec(duration, x1, y1, x2, y2)` (L/vt-timing.ts:122-137).
// L/vt-timing.ts:122-137
fn bezier_spec(duration: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> ViewTransitionTimingSpec {
    let css_easing = CubicBezier::new(x1, y1, x2, y2);
    ViewTransitionTimingSpec {
        duration,
        ease: MorphEase::Bezier(css_easing),
        css_easing,
        css_crossfade_close_easing: CLOSE_DISSOLVE,
        css_root_easing: ROOT_FADE,
    }
}

/// `VIEW_TRANSITION_PRESETS[preset]` (L/vt-timing.ts:151-167).
// L/vt-timing.ts:151-167
pub fn preset_timing(preset: MorphPreset) -> ViewTransitionTimingSpec {
    match preset {
        MorphPreset::Default => bezier_spec(360.0, 0.44, 0.58, 0.0, 1.0),
        MorphPreset::Snappy => bezier_spec(340.0, 0.38, 0.66, 0.0, 1.0),
        MorphPreset::Relaxed => bezier_spec(400.0, 0.48, 0.5, 0.0, 1.0),
        MorphPreset::Spring => ViewTransitionTimingSpec {
            duration: 450.0,
            ease: MorphEase::ProtectedSpring {
                zeta: 1.0,
                a: 0.22,
                q: 0.08,
            },
            // Nearest bezier to the visible (post-wind-up) spring settle.
            css_easing: CubicBezier::new(0.22, 1.0, 0.36, 1.0),
            css_crossfade_close_easing: CLOSE_DISSOLVE,
            css_root_easing: ROOT_FADE,
        },
    }
}

/// `resolveViewTransitionTiming` (L/vt-timing.ts:177-189): `None` (= `true`/undefined/unknown) → default.
// L/vt-timing.ts:169-189
pub fn resolve_view_transition_timing(preset: Option<MorphPreset>) -> ViewTransitionTimingSpec {
    match preset {
        Some(preset) => preset_timing(preset),
        None => preset_timing(MorphPreset::Default),
    }
}

/// `morphTiming()` (L/vt-timing.ts:191-200); the TS reads the preset from a document attribute, the port
/// takes it explicitly. Returns `(duration_ms, ease)`.
// L/vt-timing.ts:191-200
pub fn morph_timing(preset: MorphPreset) -> (f64, MorphEase) {
    let spec = resolve_view_transition_timing(Some(preset));
    (spec.duration, spec.ease)
}
