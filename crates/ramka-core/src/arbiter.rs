//! Input arbiter: GES-200…209 dispatch order and consumption between pull, carousel and zoom, pointercancel
//! on claim, capture semantics, multi-touch gating, platform-default suppression flags, and geometric
//! `hit_target` (transformed zoom wrapper bounds, stage, strip, controls). Replaces DOM propagation.
//!
//! Spec: GES-200…209, 641, 860, UI-404. Owner: **I-ARBITER** (integrator). Fields private; `Clone + Debug`.

use crate::input::HitTarget;
use crate::types::{Point, Rect};
use crate::view::Measurements;

/// Visual (transformed) zoom wrapper rect per slide, client px (GES-207).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WrapperRect {
    pub index: usize,
    pub rect: Rect,
}

/// Geometric hit test of `p` (client px) against the last measurements.
pub fn hit_target(
    m: &Measurements,
    wrappers: &[WrapperRect],
    has_stage: bool,
    p: Point,
) -> HitTarget {
    let _ = (m, wrappers, has_stage, p);
    todo!("I-ARBITER")
}

/// Which recogniser owns the current pointer stream.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Owner {
    #[default]
    None,
    Pull,
    Carousel,
    Zoom,
}

#[derive(Clone, Debug)]
pub struct Arbiter {
    _owned_by_i_arbiter: (),
}

impl Default for Arbiter {
    fn default() -> Self {
        Self::new()
    }
}

impl Arbiter {
    pub fn new() -> Self {
        todo!("I-ARBITER")
    }
    pub fn owner(&self) -> Owner {
        todo!("I-ARBITER")
    }
}

#[cfg(test)]
#[path = "arbiter_tests.rs"]
mod tests;
