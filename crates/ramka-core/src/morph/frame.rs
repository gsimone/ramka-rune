//! `MorphRun`: one running composited morph, sampled per frame into a [`FlightFrame`] plus the root
//! crossfade factor `r` (MOR-005/006 keyframe interpolation, MOR-021 rects, MOR-033/034 opacities with the
//! "old at 1 under new at e" crossfade emulation, MOR-050 root fade).
//!
//! Spec: MOR-005…041, MOR-050, MOR-070/071. Owner: **C-MORPHMATH**. Time: `start`/`now` are lightbox-clock
//! ms; `start` is the morph's first frame (`t = now − start`).

use super::composited::{
    MorphKeyframe, build_keyframes, crossfade_opacities, interpolate_keyframes,
};
use super::timing::resolve_view_transition_timing;
use crate::easing::ROOT_FADE;
use crate::js::clamp;
use crate::types::{MorphPreset, Ms, Radii, Rect};
use crate::view::{FlightFrame, FlightImage, FlightSource, MorphPhase};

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
    pub keyframes: Vec<MorphKeyframe>,
    /// Morph duration D, ms.
    pub duration_ms: f64,
}

impl MorphRun {
    // L/vt-composited-morph.ts:624-626 (timing) + :741-813 (keyframes)
    pub fn new(plan: MorphPlan, start: Ms) -> Self {
        let spec = resolve_view_transition_timing(Some(plan.preset));
        let duration_ms = spec.duration;
        let keyframes = match (plan.can_morph, plan.from, plan.to) {
            (true, Some(from), Some(to)) => {
                build_keyframes(&from, &to, duration_ms, spec.ease, !plan.crossfade)
            }
            _ => Vec::new(),
        };
        MorphRun {
            plan,
            start,
            keyframes,
            duration_ms,
        }
    }

    /// Sample at `now`: `(flight frame or None when !can_morph, root fade r ∈ [0,1], done = now − start ≥ D)`
    /// (MOR-007: the frame with `t ≥ D` shows the live state).
    // L/use-view-transition-morph.ts (morph clock), CM:763-820, SS:112-121, pseudo-tree opacities
    pub fn sample(&self, now: Ms) -> (Option<FlightFrame>, f64, bool) {
        let t = now - self.start;
        let d = self.duration_ms;
        // MOR-006: p = clamp(t / D, 0, 1). MOR-050: r = cubic-bezier(0.16,1,0.3,1)(t / D).
        let p = clamp(t / d, 0.0, 1.0);
        let r = ROOT_FADE.eval(p);
        let done = t >= d;
        if !self.plan.can_morph {
            return (None, r, done);
        }
        let (Some(from), Some(to)) = (self.plan.from, self.plan.to) else {
            return (None, r, done);
        };

        let kf = interpolate_keyframes(&self.keyframes, p);
        let g = kf.group;
        // MOR-021: clip rect in viewport coordinates.
        let clip = Rect::new(g.tx, g.ty, to.w * g.sx, to.h * g.sy);
        // MOR-041: screen radii = (rH·group.sx, rV·group.sy) per corner.
        let (radii_h, radii_v) = match kf.radii {
            Some((r_h, r_v)) => (
                [r_h[0] * g.sx, r_h[1] * g.sx, r_h[2] * g.sx, r_h[3] * g.sx],
                [r_v[0] * g.sy, r_v[1] * g.sy, r_v[2] * g.sy, r_v[3] * g.sy],
            ),
            None => ([0.0; 4], [0.0; 4]),
        };

        // MOR-034: crossfade dissolve `e`; the renderer emulates `plus-lighter` of two opaque images by
        // drawing the old image at opacity 1 under the new image at opacity `e`.
        // MOR-033: hard cut — old 1, new 1 when opening, 0 when closing.
        let new_opacity = if self.plan.crossfade {
            let spec = resolve_view_transition_timing(Some(self.plan.preset));
            let easing = if self.plan.phase == MorphPhase::Closing {
                spec.css_crossfade_close_easing
            } else {
                spec.css_easing
            };
            crossfade_opacities(t, d, easing).1
        } else if self.plan.phase == MorphPhase::Opening {
            1.0
        } else {
            0.0
        };

        // `content_scale` is the horizontal natural→drawn factor of the endpoint content (the vertical
        // one is `rect.height / endpoint.h`; they differ only under `object-fit: fill`).
        let image = |source: FlightSource, endpoint: &Endpoint, c: super::composited::Xform| {
            if self.plan.crossfade {
                // MOR-034: `object-fit: fill` — the snapshot fills the clip rect.
                FlightImage {
                    source,
                    rect: clip,
                    opacity: 1.0,
                    content_scale: clip.width / endpoint.w,
                }
            } else {
                // MOR-021: image drawn at (group.tx + group.sx·c.tx, …) with size
                // (group.sx·c.sx·wi, group.sy·c.sy·hi) — the cover counter keeps the content undistorted.
                FlightImage {
                    source,
                    rect: Rect::new(
                        g.tx + g.sx * c.tx,
                        g.ty + g.sy * c.ty,
                        g.sx * c.sx * endpoint.w,
                        g.sy * c.sy * endpoint.h,
                    ),
                    opacity: 1.0,
                    content_scale: g.sx * c.sx,
                }
            }
        };

        let old = self
            .plan
            .old_source
            .map(|source| image(source, &from, kf.old));
        let new = self.plan.new_source.map(|source| FlightImage {
            opacity: new_opacity,
            ..image(source, &to, kf.new)
        });

        (
            Some(FlightFrame {
                clip,
                radii_h,
                radii_v,
                old,
                new,
            }),
            r,
            done,
        )
    }
}
