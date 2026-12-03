//! Port of `L/pose-controller.ts` with a native keyframe player (component-wise interpolation for settle
//! paths, matrix interpolation for discrete zooms, ease-in-out two-keyframe fallback, catch/cancel at the
//! frame's sampled time). The WAAPI `currentTime` base is `set_frame_time(now)` (GES-409).
//!
//! Spec: GES-400…409, B.9. Owner: **C-POSE**. Time: lightbox-clock ms. "No element" guard = `set_attached`.
//! Struct fields are private and owned by C-POSE; the type must stay `Clone + Debug`.

use crate::types::{FrameClock, Pose};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PosePhase {
    #[default]
    Idle,
    Tracking,
    Settling,
    Discrete,
}

/// `settle(spec)` input (L/pose-controller.ts settle; path from `bake_settle_path`).
#[derive(Clone, Debug, PartialEq)]
pub struct SettleSpec {
    pub path: Vec<Pose>,
    pub path_offsets: Vec<f64>,
    pub to: Pose,
    pub duration_ms: f64,
    pub zoom_changes: Option<bool>,
}

/// `discrete(spec)` input.
#[derive(Clone, Debug, PartialEq)]
pub struct DiscreteSpec {
    pub to: Pose,
    pub path: Option<Vec<Pose>>,
    pub path_offsets: Option<Vec<f64>>,
    pub duration_ms: Option<f64>,
}

/// `RunningPathInfo` (L/pose-controller.ts).
#[derive(Clone, Debug, PartialEq)]
pub struct RunningPathInfo {
    pub poses: Vec<Pose>,
    pub offsets: Option<Vec<f64>>,
    pub duration_ms: f64,
    pub matrix_interp: bool,
}

/// Which animation finished in `on_frame` (≙ WAAPI `onfinish`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoseFinish {
    Settle,
    Discrete,
}

/// Pending notifications (≙ the controller's subscriber callbacks), drained by `take_notify`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PoseNotify {
    pub committed: bool,
    pub visual: bool,
}

/// L/pose-controller.ts:80-90. GES-405.
pub fn lerp_pose_matrix(a: Pose, b: Pose, t: f64) -> Pose {
    let _ = (a, b, t);
    todo!("C-POSE")
}

/// L/pose-controller.ts:92-120: the pose at `current_time` (ms) on a running path; `None` for TS `null`.
pub fn live_pose_on_path(info: &RunningPathInfo, current_time: Option<f64>) -> Option<Pose> {
    let _ = (info, current_time);
    todo!("C-POSE")
}

/// `createPoseController` (L/pose-controller.ts).
#[derive(Clone, Debug)]
pub struct PoseController {
    _owned_by_c_pose: (),
}

impl PoseController {
    pub fn new(min_zoom: f64, reduced_motion: bool) -> Self {
        let _ = (min_zoom, reduced_motion);
        todo!("C-POSE")
    }
    pub fn set_attached(&mut self, attached: bool) {
        let _ = attached;
        todo!("C-POSE")
    }
    /// WAAPI `currentTime` base: called by `LightboxCore::frame` at the start of every frame (GES-409).
    pub fn set_frame_time(&mut self, now: crate::types::Ms) {
        let _ = now;
        todo!("C-POSE")
    }
    pub fn phase(&self) -> PosePhase {
        todo!("C-POSE")
    }
    pub fn animates_zoom(&self) -> bool {
        todo!("C-POSE")
    }
    /// Committed pose: live while settling, target while discrete.
    pub fn get_pose(&self) -> Pose {
        todo!("C-POSE")
    }
    pub fn get_zoom(&self) -> f64 {
        todo!("C-POSE")
    }
    /// What the wrapper transform shows now.
    pub fn visual_pose(&self) -> Pose {
        todo!("C-POSE")
    }
    pub fn get_live_animated_zoom(&self) -> Option<f64> {
        todo!("C-POSE")
    }
    /// Zoom units per second.
    pub fn get_live_zoom_velocity(&self) -> Option<f64> {
        todo!("C-POSE")
    }
    pub fn begin_tracking(&mut self) -> Pose {
        todo!("C-POSE")
    }
    pub fn end_tracking(&mut self, commit: bool) {
        let _ = commit;
        todo!("C-POSE")
    }
    pub fn set_pose(&mut self, next: Pose, commit: bool) {
        let _ = (next, commit);
        todo!("C-POSE")
    }
    pub fn replace_pose(&mut self, next: Pose, phase: Option<PosePhase>) {
        let _ = (next, phase);
        todo!("C-POSE")
    }
    pub fn catch(&mut self) -> Option<Pose> {
        todo!("C-POSE")
    }
    pub fn cancel(&mut self) -> Option<Pose> {
        todo!("C-POSE")
    }
    pub fn settle(&mut self, spec: SettleSpec) -> bool {
        let _ = spec;
        todo!("C-POSE")
    }
    pub fn discrete(&mut self, spec: DiscreteSpec) -> bool {
        let _ = spec;
        todo!("C-POSE")
    }
    pub fn commit_snapshot(&mut self) {
        todo!("C-POSE")
    }
    /// Finish detection (rAF step c).
    pub fn on_frame(&mut self, fc: FrameClock) -> Option<PoseFinish> {
        let _ = fc;
        todo!("C-POSE")
    }
    pub fn take_notify(&mut self) -> PoseNotify {
        todo!("C-POSE")
    }
}

#[cfg(test)]
#[path = "pose_tests.rs"]
mod tests;
