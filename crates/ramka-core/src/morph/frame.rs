//! `MorphRun`: one running composited morph, sampled per frame into a [`FlightFrame`] plus the root
//! crossfade factor `r` (MOR-005/006 keyframe interpolation, MOR-021 rects, MOR-033/034 opacities with the
//! "old at 1 under new at e" crossfade emulation, MOR-050 root fade).
//!
//! Spec: MOR-005…041, MOR-050, MOR-070/071. Owner: **C-MORPHMATH**. Time: `start`/`now` are lightbox-clock
//! ms; `start` is the morph's first frame (`t = now − start`).

use crate::types::{MorphPreset, Ms, Radii};
use crate::view::{FlightFrame, FlightSource, MorphPhase};

/// A morph endpoint (MOR-010): untransformed size `w×h`, axis-aligned transform `(sx, sy, tx, ty)` about
/// the box centre, resolved radii (MOR-040).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Endpoint {
    pub w: f64,
    pub h: f64,
    pub sx: f64,
    pub sy: f64,
    pub tx: f64,
    pub ty: f64,
    pub radii: Radii,
}

/// Everything C-ROOT decides before a morph starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorphPlan {
    pub phase: MorphPhase,
    pub preset: MorphPreset,
    /// False ⇒ root crossfade only (MOR-070/071).
    pub can_morph: bool,
    pub crossfade: bool,
    pub from: Option<Endpoint>,
    pub to: Option<Endpoint>,
    pub old_source: Option<FlightSource>,
    pub new_source: Option<FlightSource>,
}

/// A running morph.
#[derive(Clone, Debug, PartialEq)]
pub struct MorphRun {
    pub plan: MorphPlan,
    pub start: Ms,
    /// Precomputed keyframes (empty when `!can_morph`).
    pub keyframes: Vec<super::composited::MorphKeyframe>,
    /// Morph duration D, ms.
    pub duration_ms: f64,
}

impl MorphRun {
    pub fn new(plan: MorphPlan, start: Ms) -> Self {
        let _ = (plan, start);
        todo!("C-MORPHMATH")
    }

    /// Sample at `now`: `(flight frame or None when !can_morph, root fade r ∈ [0,1], done = now − start ≥ D)`
    /// (MOR-007: the frame with `t ≥ D` shows the live state).
    pub fn sample(&self, now: Ms) -> (Option<FlightFrame>, f64, bool) {
        let _ = now;
        todo!("C-MORPHMATH")
    }
}
