//! Tests for pose: the cases of L/pose-controller.test.ts plus every row of SPEC-gestures.md Appendix B.9.
//! Owner: C-POSE.
//!
//! Reals are asserted with relative tolerance 1e-9 (absolute 1e-9 near zero, PLAN §1.1 rule 9); phases,
//! durations, paths and notify flags exactly. Where ramka's tests read el.style.transform and
//! getSnapshot(), these read the controller's private written transform and snapshot (same module tree).

#![allow(clippy::float_cmp)]

use super::*;
use crate::easing::EASE_IN_OUT;

#[track_caller]
fn close(actual: f64, expected: f64) {
    let scale = actual.abs().max(expected.abs());
    let tol = 1e-9_f64.max(1e-9 * scale);
    assert!(
        (actual - expected).abs() <= tol,
        "expected {expected}, got {actual} (tol {tol})"
    );
}

fn pose(zoom: f64, x: f64, y: f64) -> Pose {
    Pose::new(zoom, x, y)
}

/// A controller with the emulated transform host attached (ramka: new PoseController(...) + attach(el)).
fn attached(zoom: f64) -> PoseController {
    let mut controller = PoseController::new(zoom, false);
    controller.set_attached(true);
    controller
}

fn fc(frame: u64, now: f64) -> FrameClock {
    FrameClock { frame, now }
}

fn settle_spec(path: Vec<Pose>, offsets: Vec<f64>, to: Pose, duration_ms: f64) -> SettleSpec {
    SettleSpec {
        path,
        path_offsets: offsets,
        to,
        duration_ms,
        zoom_changes: None,
    }
}

fn discrete_spec(
    to: Pose,
    path: Option<Vec<Pose>>,
    path_offsets: Option<Vec<f64>>,
    duration_ms: Option<f64>,
) -> DiscreteSpec {
    DiscreteSpec {
        to,
        path,
        path_offsets,
        duration_ms,
    }
}

fn path_info(
    poses: Vec<Pose>,
    offsets: Option<Vec<f64>>,
    duration_ms: f64,
    matrix_interp: bool,
) -> RunningPathInfo {
    RunningPathInfo {
        poses,
        offsets,
        duration_ms,
        matrix_interp,
    }
}

// ---------------------------------------------------------------------------------------------
// L/pose-controller.test.ts
// ---------------------------------------------------------------------------------------------

/// L/pose-controller.test.ts:27-43.
#[test]
fn set_pose_pan_only_writes_transform_without_commit_notify() {
    let mut c = attached(2.0);
    c.take_notify();

    c.set_pose(pose(2.0, 10.0, 0.0), false);
    assert_eq!(c.written, pose_transform(pose(2.0, 10.0, 0.0)));
    assert_eq!(c.get_pose(), pose(2.0, 10.0, 0.0));
    assert_eq!(
        c.take_notify(),
        PoseNotify {
            committed: false,
            visual: true,
        }
    );
}

/// L/pose-controller.test.ts:45-55.
#[test]
fn set_pose_commits_when_zoom_changes_so_button_state_can_sync() {
    let mut c = attached(1.0);
    c.take_notify();

    c.set_pose(pose(2.0, 0.0, 0.0), false);
    assert_eq!(
        c.take_notify(),
        PoseNotify {
            committed: true,
            visual: true,
        }
    );
    assert_eq!(c.snapshot.pose.zoom, 2.0);
}

/// L/pose-controller.test.ts:57-118.
#[test]
fn settle_starts_from_the_exact_last_set_pose_and_finishes_at_rest() {
    let mut c = attached(2.0);
    c.set_pose(pose(2.0, 40.0, 0.0), false);
    let from_before = c.written.clone();

    let ok = c.settle(settle_spec(
        vec![pose(2.0, 60.0, 0.0)],
        vec![0.5],
        pose(2.0, 80.0, 0.0),
        100.0,
    ));
    assert!(ok);
    assert_eq!(c.phase(), PosePhase::Settling);
    // KF0 is the pose already on the element; settle does not rewrite it.
    assert_eq!(c.written, from_before);

    // keyframes [from @0, path[0] @0.5, to @1] and the equivalent sampler path.
    let anim = c.anim.as_ref().expect("settle starts a player");
    assert_eq!(
        anim.info.poses,
        vec![
            pose(2.0, 40.0, 0.0),
            pose(2.0, 60.0, 0.0),
            pose(2.0, 80.0, 0.0)
        ]
    );
    assert_eq!(anim.info.offsets.as_deref(), Some(&[0.0, 0.5, 1.0][..]));
    assert_eq!(anim.info.duration_ms, 100.0);
    assert!(!anim.info.matrix_interp);
    assert_eq!(anim.kind, PoseFinish::Settle);
    assert_eq!(from_before, pose_transform(pose(2.0, 40.0, 0.0)));

    // Live while settling (GES-404): t = 50 of 100 is exactly the 0.5 keyframe.
    c.set_frame_time(50.0);
    close(c.get_pose().offset_x, 60.0);

    assert_eq!(c.on_frame(fc(1, 100.0)), Some(PoseFinish::Settle));
    assert_eq!(c.phase(), PosePhase::Idle);
    assert_eq!(c.get_pose(), pose(2.0, 80.0, 0.0));
    assert_eq!(c.written, pose_transform(pose(2.0, 80.0, 0.0)));
    assert!(c.anim.is_none());
}

/// L/pose-controller.test.ts:120-172.
#[test]
fn settle_does_not_notify_commit_until_finish() {
    let mut c = attached(2.0);
    c.begin_tracking();
    c.set_pose(pose(2.0, 40.0, 0.0), false);
    c.take_notify();

    // Old (wrong) order: leave tracking before settle — must not dump the pan delta.
    c.end_tracking(false);
    assert!(
        !c.take_notify().committed,
        "endTracking(false) must not commit"
    );

    let ok = c.settle(settle_spec(
        vec![pose(2.0, 60.0, 0.0)],
        vec![0.5],
        pose(2.0, 80.0, 0.0),
        100.0,
    ));
    assert!(ok);
    assert_eq!(c.phase(), PosePhase::Settling);
    assert!(!c.take_notify().committed, "settle entry must not commit");

    assert_eq!(c.on_frame(fc(1, 100.0)), Some(PoseFinish::Settle));
    let notify = c.take_notify();
    assert!(notify.committed);
    assert!(notify.visual);
    // Chrome read the snapshot in the commit listener: pose at rest, phase idle.
    assert_eq!(c.snapshot.pose, pose(2.0, 80.0, 0.0));
    assert_eq!(c.snapshot.phase, PosePhase::Idle);
}

/// L/pose-controller.test.ts:174-198.
#[test]
fn end_tracking_defaults_to_no_commit_commit_snapshot_syncs_pan_only_at_rest() {
    let mut c = attached(2.0);
    c.begin_tracking();
    // Pan-only: no commit on setPose (zoom unchanged).
    c.set_pose(pose(2.0, 30.0, 0.0), false);
    c.take_notify();

    c.end_tracking(false);
    assert_eq!(c.phase(), PosePhase::Idle);
    assert!(!c.take_notify().committed);
    // Still the beginTracking snapshot.
    assert_eq!(c.snapshot.pose.offset_x, 0.0);

    c.commit_snapshot();
    assert!(c.take_notify().committed);
    assert_eq!(c.snapshot.pose.offset_x, 30.0);
}

/// L/pose-controller.test.ts:200-224.
#[test]
fn catch_recovers_the_mid_settle_pose_analytically() {
    let mut c = attached(2.0);
    c.set_pose(pose(2.0, 0.0, 0.0), false);
    c.settle(settle_spec(
        vec![pose(2.0, 100.0, 0.0)],
        vec![0.5],
        pose(2.0, 200.0, 0.0),
        100.0,
    ));
    c.set_frame_time(50.0);

    let caught = c.catch().expect("an animation was running");
    // t = 50 of 100 → halfway on the path → offsetX ≈ 100.
    close(caught.offset_x, 100.0);
    assert_eq!(c.phase(), PosePhase::Tracking);
    assert_eq!(c.written, pose_transform(caught));
    assert!(c.anim.is_none());
    assert!(!c.animates_zoom());
}

/// L/pose-controller.test.ts:226-258.
#[test]
fn discrete_sets_phase_and_blocks_until_finish() {
    let mut c = attached(1.0);
    c.take_notify();

    c.discrete(discrete_spec(pose(2.0, 0.0, 0.0), None, None, Some(200.0)));
    assert_eq!(c.phase(), PosePhase::Discrete);
    // Target is committed immediately for the public API; the visual still runs from→to.
    assert_eq!(c.get_pose().zoom, 2.0);
    assert_eq!(c.snapshot.pose.zoom, 2.0);
    assert!(c.animates_zoom());
    assert!(c.take_notify().committed);

    // Matrix keyframes so WAAPI matrix-lerps (focal-stable double-tap).
    let anim = c.anim.as_ref().expect("discrete starts a player");
    assert_eq!(
        anim.info.poses,
        vec![pose(1.0, 0.0, 0.0), pose(2.0, 0.0, 0.0)]
    );
    assert_eq!(anim.info.offsets.as_deref(), Some(&[0.0, 1.0][..]));
    assert_eq!(anim.info.duration_ms, 200.0);
    assert!(anim.info.matrix_interp);
    assert!(anim.eased_visual);
    assert_eq!(pose_matrix(anim.info.poses[0]), "matrix(1, 0, 0, 1, 0, 0)");
    assert_eq!(pose_matrix(anim.info.poses[1]), "matrix(2, 0, 0, 2, 0, 0)");

    assert_eq!(c.on_frame(fc(1, 200.0)), Some(PoseFinish::Discrete));
    assert_eq!(c.phase(), PosePhase::Idle);
    assert_eq!(c.get_pose().zoom, 2.0);
    assert!(!c.animates_zoom());
    assert_eq!(c.written, pose_transform(pose(2.0, 0.0, 0.0)));
}

/// L/pose-controller.test.ts:260-297.
#[test]
fn discrete_plays_a_baked_path_as_matrix_keyframes_and_samples_it_live() {
    let mut c = attached(1.0);
    c.discrete(discrete_spec(
        pose(2.0, 0.0, 0.0),
        Some(vec![pose(1.5, 0.0, 0.0)]),
        Some(vec![0.5]),
        Some(100.0),
    ));
    assert_eq!(c.phase(), PosePhase::Discrete);

    // from + path sample + to, all in matrix form (focal-stable lerp).
    let anim = c.anim.as_ref().expect("discrete starts a player");
    assert_eq!(
        anim.info.poses,
        vec![
            pose(1.0, 0.0, 0.0),
            pose(1.5, 0.0, 0.0),
            pose(2.0, 0.0, 0.0)
        ]
    );
    assert_eq!(anim.info.offsets.as_deref(), Some(&[0.0, 0.5, 1.0][..]));
    assert!(anim.info.matrix_interp);
    // Physics is baked into the samples — the visual is not the eased fallback.
    assert!(!anim.eased_visual);

    // Live sampling walks the multi-sample path (chrome zoom progress).
    c.set_frame_time(25.0); // halfway into the 1 → 1.5 segment
    close(c.get_live_animated_zoom().expect("animating"), 1.25);

    assert_eq!(c.on_frame(fc(1, 100.0)), Some(PoseFinish::Discrete));
    assert_eq!(c.phase(), PosePhase::Idle);
    assert_eq!(c.get_pose().zoom, 2.0);
}

/// L/pose-controller.test.ts:299-337.
#[test]
fn get_live_zoom_velocity_reads_the_path_slope_mid_flight_and_none_when_idle() {
    let mut c = attached(1.0);
    assert_eq!(c.get_live_zoom_velocity(), None);
    assert_eq!(c.get_live_animated_zoom(), None);

    c.discrete(discrete_spec(
        pose(2.0, 0.0, 0.0),
        Some(vec![pose(1.5, 0.0, 0.0)]),
        Some(vec![0.5]),
        Some(100.0),
    ));
    // First segment covers zoom 1 → 1.5 over 50 ms → 10 zoom units/s (dt = 8).
    c.set_frame_time(25.0);
    close(c.get_live_zoom_velocity().expect("animating"), 10.0);

    assert_eq!(c.on_frame(fc(1, 100.0)), Some(PoseFinish::Discrete));
    assert_eq!(c.get_live_zoom_velocity(), None);
}

/// L/pose-controller.test.ts:339-360.
#[test]
fn begin_tracking_catches_settle() {
    let mut c = attached(2.0);
    c.settle(settle_spec(
        vec![pose(2.0, 50.0, 0.0)],
        vec![0.5],
        pose(2.0, 100.0, 0.0),
        100.0,
    ));
    assert_eq!(c.phase(), PosePhase::Settling);
    c.begin_tracking();
    assert_eq!(c.phase(), PosePhase::Tracking);
    assert!(c.anim.is_none());
}

/// L/pose-controller.test.ts:362-385.
#[test]
fn live_pose_on_path_lerps_non_uniform_offsets() {
    let info = path_info(
        vec![
            pose(1.0, 0.0, 0.0),
            pose(1.0, 100.0, 0.0),
            pose(1.0, 200.0, 0.0),
        ],
        Some(vec![0.0, 0.25, 1.0]),
        100.0,
        false,
    );
    let at_25 = live_pose_on_path(&info, Some(25.0)).expect("a pose");
    close(at_25.offset_x, 100.0);
    let at_62_5 = live_pose_on_path(&info, Some(62.5)).expect("a pose");
    close(at_62_5.offset_x, 150.0);
}

/// L/pose-controller.test.ts:387-407 (GES-408/B.9): matrix lerp, not component lerp.
#[test]
fn live_pose_on_path_matrix_interp_mid_zoom_matches_focal_stable_matrix_lerp() {
    // Zoom 1→2 with end offset -50 (focal 100). Component lerp at t=0.5 is -25;
    // matrix lerp is -50/1.5 ≈ -33.33 (keeps the tap point fixed).
    let from = pose(1.0, 0.0, 0.0);
    let to = pose(2.0, -50.0, 0.0);
    let mid = live_pose_on_path(
        &path_info(vec![from, to], Some(vec![0.0, 1.0]), 100.0, true),
        Some(50.0),
    )
    .expect("a pose");
    close(mid.zoom, 1.5);
    close(mid.offset_x, -50.0 / 1.5);
    assert!(
        (mid.offset_x - (-25.0)).abs() > 1e-6,
        "must not be the component lerp"
    );
    close(lerp_pose_matrix(from, to, 0.5).offset_x, mid.offset_x);
}

// ---------------------------------------------------------------------------------------------
// SPEC-gestures.md Appendix B.9
// ---------------------------------------------------------------------------------------------

/// B.9: lerpPoseMatrix rows (GES-402).
#[test]
fn b9_lerp_pose_matrix_rows() {
    let half = lerp_pose_matrix(pose(1.0, 0.0, 0.0), pose(2.0, -50.0, 0.0), 0.5);
    close(half.zoom, 1.5);
    close(half.offset_x, -33.33333333);
    close(half.offset_y, 0.0);

    // z <= 0 → b (and t is not clamped).
    assert_eq!(
        lerp_pose_matrix(pose(1.0, 0.0, 0.0), pose(-1.0, 5.0, 0.0), 1.0),
        pose(-1.0, 5.0, 0.0)
    );
}

/// B.9: livePoseOnPath rows (GES-403) — offsets, zoom-only, matrix, duration 0, non-numeric time.
#[test]
fn b9_live_pose_on_path_rows() {
    // offsets [0, 0.25, 1], 100 ms: t 25 → path[1], t 62.5 → halfway path[1]→path[2].
    let offsets = path_info(
        vec![
            pose(1.0, 0.0, 0.0),
            pose(1.0, 100.0, 0.0),
            pose(1.0, 200.0, 0.0),
        ],
        Some(vec![0.0, 0.25, 1.0]),
        100.0,
        false,
    );
    assert_eq!(
        live_pose_on_path(&offsets, Some(25.0)),
        Some(pose(1.0, 100.0, 0.0))
    );
    assert_eq!(
        live_pose_on_path(&offsets, Some(62.5)),
        Some(pose(1.0, 150.0, 0.0))
    );

    // zoom 1 → 1.5, offsets [0, 0.5], 100 ms; t 25 (velocity test).
    let zoom_path = path_info(
        vec![pose(1.0, 0.0, 0.0), pose(1.5, 0.0, 0.0)],
        Some(vec![0.0, 0.5]),
        100.0,
        true,
    );
    assert_eq!(
        live_pose_on_path(&zoom_path, Some(25.0)),
        Some(pose(1.25, 0.0, 0.0))
    );

    // {1,0,0} → {2,-50,0}, [0,1], 300 ms, matrixInterp, t 150.
    let matrix = path_info(
        vec![pose(1.0, 0.0, 0.0), pose(2.0, -50.0, 0.0)],
        Some(vec![0.0, 1.0]),
        300.0,
        true,
    );
    let mid = live_pose_on_path(&matrix, Some(150.0)).expect("a pose");
    close(mid.zoom, 1.5);
    close(mid.offset_x, -33.33333333);
    close(mid.offset_y, 0.0);

    // duration 0 → last pose.
    let zero = path_info(
        vec![pose(1.0, 0.0, 0.0), pose(2.0, 0.0, 0.0)],
        None,
        0.0,
        false,
    );
    assert_eq!(
        live_pose_on_path(&zero, Some(50.0)),
        Some(pose(2.0, 0.0, 0.0))
    );

    // non-numeric time (None), no offsets → first pose.
    let uniform = path_info(
        vec![
            pose(1.0, 0.0, 0.0),
            pose(1.0, 100.0, 0.0),
            pose(1.0, 200.0, 0.0),
        ],
        None,
        100.0,
        false,
    );
    assert_eq!(live_pose_on_path(&uniform, None), Some(pose(1.0, 0.0, 0.0)));

    // empty → none; single pose → that pose; time past the end clamps to the last.
    assert_eq!(
        live_pose_on_path(&path_info(vec![], None, 100.0, false), Some(0.0)),
        None
    );
    assert_eq!(
        live_pose_on_path(
            &path_info(vec![pose(1.5, 2.0, 3.0)], None, 100.0, false),
            Some(50.0)
        ),
        Some(pose(1.5, 2.0, 3.0))
    );
    assert_eq!(
        live_pose_on_path(&uniform, Some(1000.0)),
        Some(pose(1.0, 200.0, 0.0))
    );
}

/// B.9: poseTransform / poseMatrix strings.
#[test]
fn b9_pose_transform_and_pose_matrix_strings() {
    assert_eq!(
        pose_transform(pose(2.0, -12.5, 3.0)),
        "scale(2) translate(-12.5px, 3px)"
    );
    assert_eq!(
        pose_matrix(pose(2.0, -12.5, 3.0)),
        "matrix(2, 0, 0, 2, -25, 6)"
    );
}

/// B.9: getLiveZoomVelocity, path 1 → 1.5 over 50 ms of a 100 ms animation, t 25 → 10 zoom/s.
#[test]
fn b9_live_zoom_velocity_is_ten_zoom_units_per_second() {
    let mut c = attached(1.0);
    c.discrete(discrete_spec(
        pose(2.0, 0.0, 0.0),
        Some(vec![pose(1.5, 0.0, 0.0)]),
        Some(vec![0.5]),
        Some(100.0),
    ));
    c.set_frame_time(25.0);
    close(c.get_live_zoom_velocity().expect("animating"), 10.0);
    // dt = 0 at t = 0 → 0 (not null).
    c.set_frame_time(0.0);
    assert_eq!(c.get_live_zoom_velocity(), Some(0.0));
}

// ---------------------------------------------------------------------------------------------
// GES-404/406/407/408 branches not covered by the TS test file
// ---------------------------------------------------------------------------------------------

/// GES-404: live while settling, target while discrete; the visual is the animation either way.
#[test]
fn get_zoom_is_live_while_settling_and_target_while_discrete() {
    let mut c = attached(1.0);
    c.settle(settle_spec(vec![], vec![], pose(2.0, 0.0, 0.0), 100.0));
    c.set_frame_time(50.0);
    close(c.get_zoom(), 1.5);
    close(c.visual_pose().zoom, 1.5);

    c.discrete(discrete_spec(pose(3.0, 0.0, 0.0), None, None, Some(100.0)));
    assert_eq!(c.get_zoom(), 3.0);
    c.set_frame_time(c.frame_time + 50.0);
    assert_eq!(c.get_zoom(), 3.0);
    assert!(c.visual_pose().zoom < 3.0, "the visual still runs from→to");
}

/// GES-408 quirk: the 2-keyframe fallback is visually ease-in-out, the sampler is linear.
#[test]
fn visual_pose_applies_ease_in_out_to_the_two_keyframe_fallback() {
    let mut c = attached(1.0);
    c.discrete(discrete_spec(
        pose(2.0, -50.0, 0.0),
        None,
        None,
        Some(200.0),
    ));
    c.set_frame_time(50.0);

    let eased = EASE_IN_OUT.eval(0.25);
    let visual = c.visual_pose();
    close(visual.zoom, 1.0 + (2.0 - 1.0) * eased);
    close(
        visual.offset_x,
        lerp_pose_matrix(pose(1.0, 0.0, 0.0), pose(2.0, -50.0, 0.0), eased).offset_x,
    );
    // The analytic sampler under-reports (linear progress) — GES-408.
    close(c.get_live_animated_zoom().expect("animating"), 1.25);
}

/// GES-406: settle/discrete without an attached element return false, doing nothing.
#[test]
fn settle_and_discrete_without_an_element_return_false() {
    let mut c = PoseController::new(2.0, false);
    assert!(!c.settle(settle_spec(vec![], vec![], pose(3.0, 0.0, 0.0), 100.0)));
    assert!(!c.discrete(discrete_spec(pose(3.0, 0.0, 0.0), None, None, Some(100.0))));
    assert_eq!(c.phase(), PosePhase::Idle);
    assert!(c.anim.is_none());
    assert_eq!(c.get_pose(), pose(2.0, 0.0, 0.0));
    assert_eq!(c.written, "", "no element, no transform write");
}

/// GES-407: from == to with an empty path lands at once and returns false (visual + commit).
#[test]
fn settle_identical_pose_lands_and_commits() {
    let mut c = attached(2.0);
    c.take_notify();
    let before = c.written.clone();

    assert!(!c.settle(settle_spec(vec![], vec![], pose(2.0, 0.0, 0.0), 100.0)));
    assert_eq!(c.phase(), PosePhase::Idle);
    assert!(c.anim.is_none());
    assert_eq!(c.written, before);
    assert_eq!(
        c.take_notify(),
        PoseNotify {
            committed: true,
            visual: true,
        }
    );
}

/// GES-407: reduced motion lands immediately and returns true.
#[test]
fn settle_reduced_motion_lands_immediately() {
    let mut c = PoseController::new(2.0, true);
    c.set_attached(true);
    c.take_notify();

    assert!(c.settle(settle_spec(
        vec![pose(2.0, 50.0, 0.0)],
        vec![0.5],
        pose(2.0, 100.0, 0.0),
        100.0,
    )));
    assert_eq!(c.phase(), PosePhase::Idle);
    assert!(c.anim.is_none());
    assert_eq!(c.get_pose(), pose(2.0, 100.0, 0.0));
    assert_eq!(c.written, pose_transform(pose(2.0, 100.0, 0.0)));
    assert_eq!(
        c.take_notify(),
        PoseNotify {
            committed: true,
            visual: true,
        }
    );
}

/// GES-408: from == to with no path is a silent no-op (no write, no notify, no animatesZoom change).
#[test]
fn discrete_identical_pose_is_a_silent_noop() {
    let mut c = attached(2.0);
    c.take_notify();
    let before = c.written.clone();

    assert!(!c.discrete(discrete_spec(pose(2.0, 0.0, 0.0), None, None, Some(100.0))));
    assert_eq!(c.phase(), PosePhase::Idle);
    assert!(c.anim.is_none());
    assert_eq!(c.written, before);
    assert_eq!(c.take_notify(), PoseNotify::default());
    assert!(!c.animates_zoom());
}

/// GES-408: reduced motion or duration 0 lands immediately and returns true.
#[test]
fn discrete_reduced_motion_and_zero_duration_land_immediately() {
    let mut reduced = PoseController::new(1.0, true);
    reduced.set_attached(true);
    reduced.take_notify();
    assert!(reduced.discrete(discrete_spec(
        pose(2.0, 0.0, 0.0),
        Some(vec![pose(1.5, 0.0, 0.0)]),
        Some(vec![0.5]),
        Some(0.0),
    )));
    assert_eq!(reduced.phase(), PosePhase::Idle);
    assert!(reduced.anim.is_none());
    assert_eq!(reduced.get_pose(), pose(2.0, 0.0, 0.0));
    assert_eq!(
        reduced.take_notify(),
        PoseNotify {
            committed: true,
            visual: true,
        }
    );

    let mut zero = attached(1.0);
    zero.take_notify();
    assert!(zero.discrete(discrete_spec(pose(2.0, 0.0, 0.0), None, None, Some(0.0))));
    assert_eq!(zero.phase(), PosePhase::Idle);
    assert!(zero.anim.is_none());
    assert_eq!(zero.get_pose(), pose(2.0, 0.0, 0.0));
}

/// GES-406: replacePose cancels any animation, sets the phase (default idle) and notifies both.
#[test]
fn replace_pose_cancels_the_animation_and_sets_the_phase() {
    let mut c = attached(1.0);
    c.settle(settle_spec(vec![], vec![], pose(2.0, 0.0, 0.0), 100.0));
    c.take_notify();

    c.replace_pose(pose(1.5, 5.0, 0.0), Some(PosePhase::Tracking));
    assert!(c.anim.is_none());
    assert_eq!(c.phase(), PosePhase::Tracking);
    assert!(!c.animates_zoom());
    assert_eq!(c.get_pose(), pose(1.5, 5.0, 0.0));
    assert_eq!(c.written, pose_transform(pose(1.5, 5.0, 0.0)));
    assert_eq!(
        c.take_notify(),
        PoseNotify {
            committed: true,
            visual: true,
        }
    );

    // Default phase is idle.
    c.replace_pose(pose(1.0, 0.0, 0.0), None);
    assert_eq!(c.phase(), PosePhase::Idle);
}

/// GES-406 quirk: taking over a discrete animation does not clear animatesZoom (oncancel detached).
#[test]
fn set_pose_during_discrete_takes_over_without_resetting_animates_zoom() {
    let mut c = attached(1.0);
    c.discrete(discrete_spec(pose(2.0, 0.0, 0.0), None, None, Some(200.0)));
    assert!(c.animates_zoom());
    c.set_frame_time(50.0);
    c.take_notify();

    c.set_pose(pose(1.5, 0.0, 0.0), false);
    assert!(c.anim.is_none());
    assert_eq!(c.phase(), PosePhase::Tracking);
    assert_eq!(c.get_pose(), pose(1.5, 0.0, 0.0));
    assert_eq!(c.written, pose_transform(pose(1.5, 0.0, 0.0)));
    assert!(
        c.animates_zoom(),
        "TS left animatesZoom set after cancelling"
    );
    // zoomChanged (1.5 !== target 2) commits.
    assert!(c.take_notify().committed);
}

/// GES-406: beginTracking is a no-op while a discrete animation owns the transform.
#[test]
fn begin_tracking_is_a_noop_while_discrete() {
    let mut c = attached(1.0);
    c.discrete(discrete_spec(pose(2.0, 0.0, 0.0), None, None, Some(200.0)));
    c.take_notify();

    let returned = c.begin_tracking();
    assert_eq!(returned, pose(2.0, 0.0, 0.0));
    assert_eq!(c.phase(), PosePhase::Discrete);
    assert!(!c.take_notify().committed);
}

/// GES-406: endTracking only acts from tracking.
#[test]
fn end_tracking_is_ignored_outside_tracking() {
    let mut c = attached(2.0);
    c.take_notify();
    c.end_tracking(true);
    assert_eq!(c.phase(), PosePhase::Idle);
    assert_eq!(c.take_notify(), PoseNotify::default());

    c.settle(settle_spec(vec![], vec![], pose(3.0, 0.0, 0.0), 100.0));
    c.take_notify();
    c.end_tracking(true);
    assert_eq!(c.phase(), PosePhase::Settling);
    assert!(!c.take_notify().committed);
}

/// GES-409: a finish is reported exactly once, at the frame that samples the end.
#[test]
fn on_frame_reports_a_finish_once_and_only_once() {
    let mut c = attached(1.0);
    c.discrete(discrete_spec(pose(2.0, 0.0, 0.0), None, None, Some(100.0)));
    c.take_notify();

    assert_eq!(c.on_frame(fc(1, 99.0)), None);
    assert_eq!(c.phase(), PosePhase::Discrete);
    assert_eq!(c.on_frame(fc(2, 100.0)), Some(PoseFinish::Discrete));
    assert_eq!(c.on_frame(fc(3, 116.0)), None);
    // Finish notified visual then commit, landed on the exact target.
    let notify = c.take_notify();
    assert!(notify.visual && notify.committed);
    assert_eq!(c.get_pose(), pose(2.0, 0.0, 0.0));
    assert_eq!(c.written, pose_transform(pose(2.0, 0.0, 0.0)));
}

/// GES-407: a 0 ms settle still starts a player and finishes on the next sampled frame.
#[test]
fn settle_zero_duration_finishes_on_the_next_sampled_frame() {
    let mut c = attached(1.0);
    c.settle(settle_spec(vec![], vec![], pose(2.0, 0.0, 0.0), 0.0));
    assert_eq!(c.phase(), PosePhase::Settling);
    assert!(c.anim.is_some());
    assert_eq!(c.on_frame(fc(1, 0.0)), Some(PoseFinish::Settle));
    assert_eq!(c.phase(), PosePhase::Idle);
    assert_eq!(c.get_pose(), pose(2.0, 0.0, 0.0));
}

/// GES-407: settle adopts an in-flight animation's live pose before starting (catchInternal).
#[test]
fn settle_catches_an_in_flight_animation_first() {
    let mut c = attached(1.0);
    c.discrete(discrete_spec(pose(2.0, 0.0, 0.0), None, None, Some(100.0)));
    c.set_frame_time(50.0);

    c.settle(settle_spec(vec![], vec![], pose(1.0, 0.0, 0.0), 100.0));
    assert_eq!(c.phase(), PosePhase::Settling);
    // from pose is the live (linear-sampled) discrete pose 1.5, then the settle path 1.5 → 1.
    let anim = c.anim.as_ref().expect("settle starts a player");
    close(anim.info.poses[0].zoom, 1.5);
    close(anim.info.poses[1].zoom, 1.0);
}

/// GES-406: catch/cancel return None when no animation runs.
#[test]
fn catch_and_cancel_return_none_when_idle() {
    let mut c = attached(2.0);
    assert_eq!(c.catch(), None);
    assert_eq!(c.cancel(), None);
    assert_eq!(c.phase(), PosePhase::Idle);
}
