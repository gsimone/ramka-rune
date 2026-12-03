//! Port of `L/vt-timing.ts`: the preset table, `protectedSpring`, `resolveViewTransitionTiming` and
//! `morphTiming`. The numeric cubic-bezier is [`crate::easing::CubicBezier::eval`] (MOR-002).
//!
//! Spec: MOR-001…004, STY-030. Owner: **C-MORPHMATH**.

use crate::easing::CubicBezier;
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
    pub fn eval(&self, p: f64) -> f64 {
        let _ = p;
        todo!("C-MORPHMATH")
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
pub fn protected_spring(zeta: f64, a: f64, q: f64, p: f64) -> f64 {
    let _ = (zeta, a, q, p);
    todo!("C-MORPHMATH")
}

/// `VIEW_TRANSITION_PRESETS[preset]` (L/vt-timing.ts:151-167).
pub fn preset_timing(preset: MorphPreset) -> ViewTransitionTimingSpec {
    let _ = preset;
    todo!("C-MORPHMATH")
}

/// `resolveViewTransitionTiming` (L/vt-timing.ts:177-189): `None` (= `true`/undefined/unknown) → default.
pub fn resolve_view_transition_timing(preset: Option<MorphPreset>) -> ViewTransitionTimingSpec {
    let _ = preset;
    todo!("C-MORPHMATH")
}

/// `morphTiming()` (L/vt-timing.ts:191-200); the TS reads the preset from a document attribute, the port
/// takes it explicitly. Returns `(duration_ms, ease)`.
pub fn morph_timing(preset: MorphPreset) -> (f64, MorphEase) {
    let _ = preset;
    todo!("C-MORPHMATH")
}
