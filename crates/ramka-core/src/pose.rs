//! Port of `L/pose-controller.ts` with a native keyframe player (component-wise interpolation for settle
//! paths, matrix interpolation for discrete zooms, ease-in-out two-keyframe fallback, catch/cancel at the
//! frame's sampled time). The WAAPI `currentTime` base is `set_frame_time(now)` (GES-409).
//!
//! Spec: GES-400…409, B.9. Owner: **C-POSE**. Time: lightbox-clock ms. "No element" guard = `set_attached`.
//! Struct fields are private and owned by C-POSE; the type must stay `Clone + Debug`.
//!
//! Emulation notes (no DOM in core):
//! - GES-400: the controller is the only writer of the wrapper transform; it is `scale(z) translate(x, y)`
//!   about the wrapper centre and the controller never clamps.
//! - The only DOM state the controller owns is the transform wrapper's inline `style.transform`
//!   (`L/pose-controller.ts:162-166,:584-587`). It is emulated by [`PoseController`]'s private `written`
//!   string, updated exactly where the TS writes `el.style.transform`; tests assert on it by string, as
//!   ramka's do.
//! - `el.animate(keyframes, { fill: 'forwards' })` becomes a `RunningAnim` holding the equivalent
//!   [`RunningPathInfo`]; `onfinish` becomes [`PoseController::on_frame`] returning [`PoseFinish`] in
//!   step (c) of the frame whose sampled time reaches `duration` (GES-409).
//! - A discrete 2-keyframe tween is visually `ease-in-out` (`L/pose-controller.ts:477`) while
//!   [`live_pose_on_path`] samples it linearly — the GES-408 quirk. [`PoseController::visual_pose`]
//!   returns the eased visual; `get_live_animated_zoom`/`get_live_zoom_velocity`/catch keep the linear
//!   sampler.
//! - `spec.onFinish` has no closure in the frozen spec types; finishes are signalled by
//!   `on_frame -> Some(PoseFinish)` and, for the synchronous paths, by the phase after the call
//!   (see `docs/icr/C-POSE.md`).

// JS writes "not greater than" as `!(x > 0)` / `!(t >= duration)`, which also covers NaN
// (GES-003). Rewriting them as `x <= 0` / `t < duration` would change behaviour for NaN, so the
// negated partial-order comparisons stay (and are intended).
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::easing::EASE_IN_OUT;
use crate::js::{js_max, js_min};
use crate::types::{FrameClock, Ms, Pose};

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

/// `RunningPathInfo` (L/pose-controller.ts:44-55).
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

/// Default duration of a discrete zoom when the spec omits one (L/pose-controller.ts:156).
const DEFAULT_DISCRETE_DURATION: Ms = 300.0;

/// `String(x)` for the handful of finite values a transform string can hold (L/pose-controller.ts:64-78).
///
/// Only used to build/compare transform strings; equality of two formatted numbers is the same relation
/// as JS `===` on those numbers for the values ramka produces (`-0` → `"0"`, NaN → `"NaN"`, otherwise
/// the shortest round-trip digits, which Rust's `Display` also yields). Exponent formatting above 1e21 /
/// below 1e-6 differs from JS `String`, but such a value never reaches a pose transform in practice.
fn js_number_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x == f64::INFINITY {
        return "Infinity".to_string();
    }
    if x == f64::NEG_INFINITY {
        return "-Infinity".to_string();
    }
    if x == 0.0 {
        return "0".to_string();
    }
    format!("{x}")
}

/// `poseTransform(p)` (L/pose-controller.ts:64-66). B.9 (ICR C-POSE-3).
pub fn pose_transform(p: Pose) -> String {
    format!(
        "scale({}) translate({}px, {}px)",
        js_number_string(p.zoom),
        js_number_string(p.offset_x),
        js_number_string(p.offset_y)
    )
}

/// `poseMatrix(p)` (L/pose-controller.ts:74-77). B.9 (ICR C-POSE-3).
pub fn pose_matrix(p: Pose) -> String {
    let z = p.zoom;
    format!(
        "matrix({}, 0, 0, {}, {}, {})",
        js_number_string(z),
        js_number_string(z),
        js_number_string(z * p.offset_x),
        js_number_string(z * p.offset_y)
    )
}

/// L/pose-controller.ts:80-86. GES-402. B.9.
pub fn lerp_pose_matrix(a: Pose, b: Pose, t: f64) -> Pose {
    let z = a.zoom + (b.zoom - a.zoom) * t;
    // JS: `if (!(z > 0)) return { ...b };` — also covers NaN.
    if !(z > 0.0) {
        return b;
    }
    let e = a.zoom * a.offset_x + (b.zoom * b.offset_x - a.zoom * a.offset_x) * t;
    let f = a.zoom * a.offset_y + (b.zoom * b.offset_y - a.zoom * a.offset_y) * t;
    Pose {
        zoom: z,
        offset_x: e / z,
        offset_y: f / z,
    }
}

/// L/pose-controller.ts:92-120: the pose at `current_time` (ms) on a running path; `None` for TS `null`.
/// GES-403. B.9.
pub fn live_pose_on_path(info: &RunningPathInfo, current_time: Option<f64>) -> Option<Pose> {
    let n = info.poses.len();
    if n == 0 {
        return None;
    }
    if n == 1 || info.duration_ms <= 0.0 {
        return Some(info.poses[n - 1]);
    }
    // `typeof currentTime === 'number' ? currentTime : 0`
    let ct = current_time.unwrap_or(0.0);
    let p = js_min(1.0, js_max(0.0, ct / info.duration_ms));
    let (i, f) = if let Some(offsets) = info.offsets.as_ref() {
        let mut i = 0usize;
        while i < n - 2 {
            // `offsets[i + 1]! < p`; a missing entry is JS `undefined` (all comparisons false) — NaN
            // reproduces that in the comparisons below.
            let next = offsets.get(i + 1).copied().unwrap_or(f64::NAN);
            if next < p {
                i += 1;
            } else {
                break;
            }
        }
        let t0 = offsets.get(i).copied().unwrap_or(f64::NAN);
        let t1 = offsets.get(i + 1).copied().unwrap_or(f64::NAN);
        let f = if t1 > t0 {
            js_min(1.0, js_max(0.0, (p - t0) / (t1 - t0)))
        } else {
            1.0
        };
        (i, f)
    } else {
        let seg = p * (n as f64 - 1.0);
        let i_f = js_min((n - 2) as f64, seg.floor());
        // JS would index with NaN (undefined pose → throw); a non-finite index cannot happen for a
        // finite `current_time` and a positive duration, so pin it to the first segment.
        let i = if i_f.is_finite() && i_f >= 0.0 {
            i_f as usize
        } else {
            0
        };
        (i, seg - i_f)
    };
    let a = info.poses[i];
    let b = info.poses[i + 1];
    if info.matrix_interp {
        return Some(lerp_pose_matrix(a, b, f));
    }
    Some(Pose {
        zoom: a.zoom + (b.zoom - a.zoom) * f,
        offset_x: a.offset_x + (b.offset_x - a.offset_x) * f,
        offset_y: a.offset_y + (b.offset_y - a.offset_y) * f,
    })
}

/// The commit-store snapshot (L/pose-controller.ts:19-24, :589-596): the pose as of the last commit
/// notification, not the live write (`getSnapshot()`, GES-750; ICR C-POSE-3 / C-ZENGINE-1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PoseSnapshot {
    pub pose: Pose,
    pub phase: PosePhase,
    /// True while a WAAPI that changes scale is in flight (chrome sampling).
    pub animates_zoom: bool,
}

/// One running WAAPI animation: its sampled path, its `startTime` on the lightbox clock, its target,
/// and whether the visual (not the sampler) is eased (the discrete 2-keyframe fallback, GES-408).
#[derive(Clone, Debug)]
struct RunningAnim {
    kind: PoseFinish,
    start_ms: Ms,
    target: Pose,
    info: RunningPathInfo,
    eased_visual: bool,
}

/// `createPoseController` (L/pose-controller.ts:134-608).
#[derive(Clone, Debug)]
pub struct PoseController {
    /// `el !== null` (`set_attached` replaces `attach(el)`).
    attached: bool,
    /// Emulated `el.style.transform`.
    written: String,
    pose: Pose,
    phase: PosePhase,
    anim: Option<RunningAnim>,
    animates_zoom: bool,
    reduced_motion: bool,
    default_discrete_duration: Ms,
    /// Latest `FrameClock.now` (`set_frame_time`): the WAAPI timeline base (GES-409).
    frame_time: Ms,
    snapshot: PoseSnapshot,
    pending: PoseNotify,
}

impl PoseController {
    /// L/pose-controller.ts:151-160. GES-401: initial pose `{minZoom, 0, 0}`, phase `idle`, discrete
    /// duration 300; `reduced_motion` is sampled once by the caller and fixed for the controller's life.
    pub fn new(min_zoom: f64, reduced_motion: bool) -> Self {
        let mut controller = PoseController {
            attached: false,
            written: String::new(),
            pose: Pose::new(min_zoom, 0.0, 0.0),
            phase: PosePhase::Idle,
            anim: None,
            animates_zoom: false,
            reduced_motion,
            default_discrete_duration: DEFAULT_DISCRETE_DURATION,
            frame_time: 0.0,
            snapshot: PoseSnapshot::default(),
            pending: PoseNotify::default(),
        };
        controller.snapshot = controller.make_snapshot();
        controller
    }

    /// L/pose-controller.ts:162-166 (`attach(el)`): writes the current pose immediately.
    pub fn set_attached(&mut self, attached: bool) {
        self.attached = attached;
        if attached {
            self.write_transform();
        }
    }

    /// `el !== null`: separates "rejected: no element" from a synchronous finish of `settle`/`discrete`
    /// (ICR C-POSE-2).
    pub fn is_attached(&self) -> bool {
        self.attached
    }

    /// L/pose-controller.ts:187-189 (GES-401 default 300 ms; ICR C-POSE-1).
    pub fn get_default_discrete_duration(&self) -> f64 {
        self.default_discrete_duration
    }

    /// The `defaultDiscreteDuration` constructor option (L/pose-controller.ts:151-160; ICR C-POSE-1).
    pub fn set_default_discrete_duration(&mut self, ms: f64) {
        self.default_discrete_duration = ms;
    }

    /// `getSnapshot()` (L/pose-controller.ts:192): the commit-store snapshot (ICR C-POSE-3).
    pub fn get_snapshot(&self) -> PoseSnapshot {
        self.snapshot
    }

    /// WAAPI `currentTime` base: called by `LightboxCore::frame` at the start of every frame (GES-409).
    pub fn set_frame_time(&mut self, now: Ms) {
        self.frame_time = now;
    }

    /// L/pose-controller.ts:182-184.
    pub fn phase(&self) -> PosePhase {
        self.phase
    }

    /// L/pose-controller.ts:217-219.
    pub fn animates_zoom(&self) -> bool {
        self.animates_zoom
    }

    /// L/pose-controller.ts:174-180. GES-404: live while settling, target while discrete.
    pub fn get_pose(&self) -> Pose {
        if self.phase == PosePhase::Settling {
            let live = self
                .anim
                .as_ref()
                .and_then(|anim| live_pose_on_path(&anim.info, Some(self.anim_current_time(anim))));
            if let Some(live) = live {
                return live;
            }
        }
        self.pose
    }

    /// `getPose().zoom`.
    pub fn get_zoom(&self) -> f64 {
        self.get_pose().zoom
    }

    /// What the wrapper transform shows now: the running animation's visual pose (eased for the
    /// 2-keyframe discrete fallback), else the stored pose (L/pose-controller.ts:64-66, GES-408).
    pub fn visual_pose(&self) -> Pose {
        if let Some(anim) = self.anim.as_ref() {
            let t = self.anim_current_time(anim);
            if anim.eased_visual {
                let p = if anim.info.duration_ms > 0.0 {
                    js_min(1.0, js_max(0.0, t / anim.info.duration_ms))
                } else {
                    1.0
                };
                let from = anim.info.poses[0];
                return lerp_pose_matrix(from, anim.target, EASE_IN_OUT.eval(p));
            }
            if let Some(live) = live_pose_on_path(&anim.info, Some(t)) {
                return live;
            }
        }
        self.pose
    }

    /// L/pose-controller.ts:222-225. GES-405.
    pub fn get_live_animated_zoom(&self) -> Option<f64> {
        let anim = self.anim.as_ref()?;
        live_pose_on_path(&anim.info, Some(self.anim_current_time(anim))).map(|p| p.zoom)
    }

    /// L/pose-controller.ts:232-242. Zoom units per second. GES-405.
    pub fn get_live_zoom_velocity(&self) -> Option<f64> {
        let anim = self.anim.as_ref()?;
        // `const ct = this.anim.currentTime; const t1 = typeof ct === 'number' ? ct : 0;`
        let t1 = self.anim_current_time(anim);
        let dt = js_min(8.0, t1);
        if dt <= 0.0 {
            return Some(0.0);
        }
        let before = live_pose_on_path(&anim.info, Some(t1 - dt));
        let now = live_pose_on_path(&anim.info, Some(t1));
        match (before, now) {
            (Some(before), Some(now)) => Some(((now.zoom - before.zoom) / dt) * 1000.0),
            _ => None,
        }
    }

    /// L/pose-controller.ts:249-259. GES-406.
    pub fn begin_tracking(&mut self) -> Pose {
        if self.phase == PosePhase::Discrete {
            return self.get_pose();
        }
        if self.phase == PosePhase::Settling {
            self.catch_internal();
        }
        self.phase = PosePhase::Tracking;
        self.notify_commit();
        self.get_pose()
    }

    /// L/pose-controller.ts:262-267 (`endTracking({ commit })`). GES-406.
    pub fn end_tracking(&mut self, commit: bool) {
        if self.phase != PosePhase::Tracking {
            return;
        }
        self.phase = PosePhase::Idle;
        if commit {
            self.notify_commit();
        }
    }

    /// L/pose-controller.ts:269-271.
    pub fn commit_snapshot(&mut self) {
        self.notify_commit();
    }

    /// L/pose-controller.ts:279-301. GES-406.
    pub fn set_pose(&mut self, next: Pose, commit: bool) {
        if self.phase == PosePhase::Settling {
            self.catch_internal();
        }
        if self.phase == PosePhase::Discrete {
            // Taking over a discrete zoom mid-flight (should be gated; still safe). `cancelAnimation`
            // does not reset `animatesZoom` in the TS (its `oncancel` was detached) — keep the quirk.
            self.cancel_animation(None);
            self.phase = PosePhase::Tracking;
        }
        // Do NOT promote idle → tracking.
        let zoom_changed = next.zoom != self.pose.zoom;
        self.pose = Pose {
            zoom: next.zoom,
            offset_x: next.offset_x,
            offset_y: next.offset_y,
        };
        self.write_transform();
        self.notify_visual();
        if commit || zoom_changed {
            self.notify_commit();
        }
    }

    /// L/pose-controller.ts:303-313. GES-406.
    pub fn replace_pose(&mut self, next: Pose, phase: Option<PosePhase>) {
        self.cancel_animation(None);
        self.pose = next;
        self.phase = phase.unwrap_or(PosePhase::Idle);
        self.animates_zoom = false;
        self.write_transform();
        self.notify_visual();
        self.notify_commit();
    }

    /// L/pose-controller.ts:541-545. GES-406.
    pub fn catch(&mut self) -> Option<Pose> {
        self.anim.as_ref()?;
        Some(self.catch_internal())
    }

    /// L/pose-controller.ts:547-550 (identical to [`Self::catch`]).
    pub fn cancel(&mut self) -> Option<Pose> {
        self.anim.as_ref()?;
        Some(self.catch_internal())
    }

    /// L/pose-controller.ts:317-419. GES-407. Baked release playback, component-wise, linear.
    pub fn settle(&mut self, spec: SettleSpec) -> bool {
        if !self.attached {
            return false;
        }

        // Adopt any in-flight animation's live pose first.
        if self.anim.is_some() {
            self.catch_internal();
        }

        let from_pose = self.pose;
        let from = pose_transform(from_pose);
        let to = pose_transform(spec.to);
        if from == to && spec.path.is_empty() {
            self.pose = spec.to;
            self.phase = PosePhase::Idle;
            self.write_transform();
            self.notify_visual();
            self.notify_commit();
            return false;
        }

        if self.reduced_motion {
            self.pose = spec.to;
            self.phase = PosePhase::Idle;
            self.write_transform();
            self.notify_visual();
            self.notify_commit();
            return true;
        }

        let duration = js_max(0.0, spec.duration_ms);

        // KF0 must still equal the pose already on the element; write only when it differs.
        if self.written != from {
            self.written = from;
        }

        // keyframes = [from @0, path[i] @pathOffsets[i], to @1]; pathInfo mirrors the same offsets.
        let mut poses = Vec::with_capacity(spec.path.len() + 2);
        poses.push(from_pose);
        poses.extend(spec.path.iter().copied());
        poses.push(spec.to);
        let mut offsets = Vec::with_capacity(spec.path_offsets.len() + 2);
        offsets.push(0.0);
        offsets.extend(spec.path_offsets.iter().copied());
        offsets.push(1.0);

        self.anim = Some(RunningAnim {
            kind: PoseFinish::Settle,
            start_ms: self.frame_time,
            target: spec.to,
            info: RunningPathInfo {
                poses,
                offsets: Some(offsets),
                duration_ms: duration,
                matrix_interp: false,
            },
            eased_visual: false,
        });
        self.phase = PosePhase::Settling;
        self.animates_zoom = spec.zoom_changes.unwrap_or(false);
        // React commit store is NOT notified until finish — the release frame stays free.
        self.notify_visual();
        true
    }

    /// L/pose-controller.ts:426-534. GES-408. Discrete keyframed zoom (double-tap, buttons).
    pub fn discrete(&mut self, spec: DiscreteSpec) -> bool {
        if !self.attached {
            return false;
        }

        if self.anim.is_some() {
            self.catch_internal();
        }

        let from_pose = self.pose;
        // Matrix keyframes → WAAPI matrix-lerps (focal-stable).
        let from = pose_matrix(from_pose);
        let to = pose_matrix(spec.to);
        let path = spec.path.as_ref().filter(|path| !path.is_empty());
        if from == to && path.is_none() {
            self.phase = PosePhase::Idle;
            return false;
        }

        let duration = if self.reduced_motion {
            0.0
        } else {
            spec.duration_ms.unwrap_or(self.default_discrete_duration)
        };

        if self.reduced_motion || duration == 0.0 {
            self.pose = spec.to;
            self.phase = PosePhase::Idle;
            self.write_transform();
            self.notify_visual();
            self.notify_commit();
            return true;
        }

        if self.written != from {
            self.written = from;
        }

        let (poses, offsets) = match path {
            Some(path) => {
                let mut poses = Vec::with_capacity(path.len() + 2);
                poses.push(from_pose);
                poses.extend(path.iter().copied());
                poses.push(spec.to);
                // `pathOffsets ?? []`, then `[0, ...pathOffsets, 1]`.
                let mut offsets: Vec<f64> = Vec::new();
                offsets.push(0.0);
                if let Some(path_offsets) = spec.path_offsets.as_ref() {
                    offsets.extend(path_offsets.iter().copied());
                }
                offsets.push(1.0);
                (poses, offsets)
            }
            None => (vec![from_pose, spec.to], vec![0.0, 1.0]),
        };
        let eased_visual = path.is_none();

        self.anim = Some(RunningAnim {
            kind: PoseFinish::Discrete,
            start_ms: self.frame_time,
            target: spec.to,
            info: RunningPathInfo {
                poses,
                offsets: Some(offsets),
                duration_ms: duration,
                matrix_interp: true,
            },
            eased_visual,
        });
        self.phase = PosePhase::Discrete;
        self.animates_zoom = from_pose.zoom != spec.to.zoom;
        // Commit the target pose immediately for public API / canZoom gates.
        self.pose = spec.to;
        // Commit before visual so chrome reads a fresh animatesZoom snapshot.
        self.notify_commit();
        self.notify_visual();
        true
    }

    /// Finish detection (rAF step c). L/pose-controller.ts:357-418 / :457-533 (`onfinish`): the
    /// animation lands on its target, notifies visual then commit, and reports which one finished.
    /// GES-409. `fc.now` is the frame's clock — the same value the core passes to `set_frame_time` at
    /// the start of the frame — so it is the authoritative WAAPI timeline here.
    pub fn on_frame(&mut self, fc: FrameClock) -> Option<PoseFinish> {
        self.frame_time = fc.now;
        let anim = self.anim.as_ref()?;
        let t = self.anim_current_time(anim);
        // WAAPI `onfinish` fires when the animation time reaches its effect end.
        if !(t >= anim.info.duration_ms) {
            return None;
        }
        let kind = anim.kind;
        let target = anim.target;
        self.anim = None;
        self.animates_zoom = false;
        self.phase = PosePhase::Idle;
        // `land()`: el.style.transform = to (settle) / toInline (discrete) — same pose transform.
        self.written = pose_transform(target);
        self.pose = target;
        self.notify_visual();
        self.notify_commit();
        Some(kind)
    }

    /// Drain the pending subscriber notifications (≙ the listener sets).
    pub fn take_notify(&mut self) -> PoseNotify {
        let out = self.pending;
        self.pending = PoseNotify::default();
        out
    }

    /// `anim.currentTime` on the lightbox clock: frame time relative to the animation start (GES-409).
    fn anim_current_time(&self, anim: &RunningAnim) -> f64 {
        self.frame_time - anim.start_ms
    }

    /// L/pose-controller.ts:552-561.
    fn catch_internal(&mut self) -> Pose {
        let live = self.cancel_animation(Some(self.get_pose()));
        self.pose = live;
        self.phase = PosePhase::Tracking;
        self.animates_zoom = false;
        self.write_transform();
        self.notify_visual();
        self.notify_commit();
        live
    }

    /// L/pose-controller.ts:563-582. Cancels the animation and returns the live sampled pose (the
    /// `getComputedStyle` fallback is DOM-only; `pathInfo` always exists while an animation does).
    fn cancel_animation(&mut self, fallback: Option<Pose>) -> Pose {
        let anim = self.anim.take();
        let Some(anim) = anim else {
            return fallback.unwrap_or_else(|| self.get_pose());
        };
        let live = live_pose_on_path(&anim.info, Some(self.anim_current_time(&anim)));
        let pose = live.or(fallback).unwrap_or_else(|| self.get_pose());
        if self.attached {
            self.written = pose_transform(pose);
        }
        pose
    }

    /// L/pose-controller.ts:584-587.
    fn write_transform(&mut self) {
        if !self.attached {
            return;
        }
        self.written = pose_transform(self.pose);
    }

    /// L/pose-controller.ts:589-596.
    fn make_snapshot(&self) -> PoseSnapshot {
        PoseSnapshot {
            pose: self.pose,
            phase: self.phase,
            animates_zoom: self.animates_zoom,
        }
    }

    /// L/pose-controller.ts:599-601.
    fn notify_visual(&mut self) {
        self.pending.visual = true;
    }

    /// L/pose-controller.ts:603-607.
    fn notify_commit(&mut self) {
        self.snapshot = self.make_snapshot();
        self.pending.committed = true;
    }
}

#[cfg(test)]
#[path = "pose_tests.rs"]
mod tests;
