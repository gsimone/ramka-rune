//! Tests for zoom::session: every case of L/zoom-session.test.ts (B.12) plus the GES-500...512
//! behaviours the tests exercise through the pose controller. Owner: **C-SESSION**.
#![allow(clippy::float_cmp)]

use super::*;

// ----- helpers -----

fn deps(reduced_motion: bool, layout: Option<StageLayout>) -> ZoomSessionDeps {
    ZoomSessionDeps {
        min_zoom: 1.0,
        max_zoom: 8.0,
        reduced_motion,
        layout,
    }
}

fn deps_max(max_zoom: f64, layout: Option<StageLayout>) -> ZoomSessionDeps {
    ZoomSessionDeps {
        min_zoom: 1.0,
        max_zoom,
        reduced_motion: false,
        layout,
    }
}

/// new PoseController(...); controller.attach(el) in ramka's tests.
fn session(min_zoom: f64, reduced_motion: bool) -> ZoomSession {
    let mut session = ZoomSession::new(min_zoom, reduced_motion);
    session.controller_mut().set_attached(true);
    session
}

fn fc(frame: u64, now: Ms) -> FrameClock {
    FrameClock { frame, now }
}

fn assert_close(a: f64, b: f64, eps: f64) {
    assert!((a - b).abs() < eps, "expected {a} ~= {b} (+-{eps})");
}

/// 400x400 stage/viewport over 400x400 content: pan range +-100 at 2x, letterboxed at 1x.
fn overflowing_layout() -> StageLayout {
    let b = Rect::new(0.0, 0.0, 400.0, 400.0);
    StageLayout {
        stage: b,
        viewport: b,
        content_width: 400.0,
        content_height: 400.0,
    }
}

/// Asymmetric chrome: viewport 0..400, stage centre Y at 180 (delta 20), content 200 (fit at 2x, home 10).
fn asymmetric_layout() -> StageLayout {
    StageLayout {
        stage: Rect::new(0.0, 0.0, 400.0, 360.0),
        viewport: Rect::new(0.0, 0.0, 400.0, 400.0),
        content_width: 200.0,
        content_height: 200.0,
    }
}

fn recorded_discrete(s: &ZoomSession) -> (Pose, Pose, f64, DiscreteSpec) {
    s.test
        .discrete
        .clone()
        .expect("startDiscreteZoom handed a spec to the controller")
}

// ----- discrete zoom retargeting (zoom-session.test.ts:46-152) -----

/// B.12: zoomIn() at 1 -> phase discrete, committed zoom 2, 33 keyframes (from + 31 + to), first
/// keyframe zoom 1, last 2.
#[test]
fn b12_zoom_in_at_one_bakes_a_multi_keyframe_matrix_path() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.zoom_in(2.0, &d);

    assert_eq!(s.controller().phase(), PosePhase::Discrete);
    assert_eq!(s.controller().get_pose().zoom, 2.0);

    let (from, to, v_zoom, spec) = recorded_discrete(&s);
    let path = spec.path.expect("eased bake path");
    let offsets = spec.path_offsets.expect("bake offsets");
    // 33 keyframes: from + 31 baked samples + to (Appendix C9 / B.12).
    assert_eq!(path.len(), 31);
    assert_eq!(offsets.len(), 31);
    assert!(path.len() + 2 > 3);
    assert_eq!(spec.duration_ms, Some(300.0));
    assert_eq!(from.zoom, 1.0);
    assert_eq!(to.zoom, 2.0);
    assert_eq!(v_zoom, 0.0);

    // The first sample sits strictly between the endpoints and the curve is monotone (eased 1 -> 2).
    assert!(path[0].zoom > 1.0 && path[0].zoom < 2.0);
    let mut prev = from.zoom;
    for p in &path {
        assert!(p.zoom >= prev, "cold bake must not go backwards");
        prev = p.zoom;
    }
    assert!(prev < to.zoom);
    // Offsets are fractional keyframe times inside (0, 1), strictly increasing.
    let mut prev_offset = 0.0;
    for offset in &offsets {
        assert!(*offset > prev_offset && *offset < 1.0);
        prev_offset = *offset;
    }
}

/// zoom-session.test.ts:70-107. B.12: second zoomIn() at 75 ms of the first -> committed zoom 4;
/// first keyframe = live zoom in (1, 2); first-step fraction larger than the cold curve's.
#[test]
fn b12_retargets_mid_flight_from_the_live_pose_carrying_velocity() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.zoom_in(2.0, &d);
    let (cold_from, _, _, cold_spec) = recorded_discrete(&s);
    let cold_path = cold_spec.path.expect("cold bake");

    // Interrupt a quarter of the way in, while velocity is still high.
    s.controller_mut().set_frame_time(75.0);
    let live_zoom = s
        .controller()
        .get_live_animated_zoom()
        .expect("live sampler");
    assert!(live_zoom > 1.0);
    assert!(live_zoom < 2.0);

    s.zoom_in(2.0, &d);

    // Target compounds from the committed zoom: 1 -> 2 -> 4.
    assert_eq!(s.controller().get_pose().zoom, 4.0);
    assert_eq!(s.controller().phase(), PosePhase::Discrete);

    // New animation starts at the live visual zoom - no restart from 1, no jump to the old target.
    let (from, to, _, spec) = recorded_discrete(&s);
    assert_close(from.zoom, live_zoom, 1e-4);
    let live_now = s
        .controller()
        .get_live_animated_zoom()
        .expect("new animation samples at currentTime 0");
    assert_close(live_now, live_zoom, 1e-4);
    assert_eq!(to.zoom, 4.0);

    // Carried velocity: the first spring step covers a larger fraction of the span than a cold start.
    let warm_path = spec.path.expect("warm bake");
    let warm_first_step = warm_path[0].zoom - from.zoom;
    let cold_first_step = cold_path[0].zoom - cold_from.zoom;
    let warm_span = 4.0 - live_zoom;
    let cold_span = 2.0 - cold_from.zoom;
    assert!(
        warm_first_step / warm_span > cold_first_step / cold_span,
        "warm {} vs cold {}",
        warm_first_step / warm_span,
        cold_first_step / cold_span
    );
}

/// zoom-session.test.ts:109-124. B.12: waiters across a mid-flight retarget are flushed exactly once, at
/// the final finish.
#[test]
fn b12_waiters_flush_only_after_the_final_retarget_lands() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(1.0, false);

    s.zoom_in(2.0, &d);
    assert_eq!(s.when_zoom_animation_settled(Deferred::ArmPinch), None);
    assert!(s.take_events().is_empty());

    // Retarget mid-flight - the waiter must survive the cancel.
    s.controller_mut().set_frame_time(150.0);
    s.zoom_in(2.0, &d);
    assert!(
        !s.take_events()
            .iter()
            .any(|e| matches!(e, SessionEvent::RunDeferred(_)))
    );

    // held[1].onfinish(): the second animation started at 150 ms and runs 300 ms.
    let events = s.on_frame(fc(1, 450.0), &d);
    let flushed: Vec<Deferred> = events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::RunDeferred(job) => Some(*job),
            _ => None,
        })
        .collect();
    assert_eq!(flushed, vec![Deferred::ArmPinch]);
    assert_eq!(s.test.flushes, 1);
    assert_eq!(s.controller().phase(), PosePhase::Idle);

    // ...and only once.
    let events = s.on_frame(fc(2, 466.0), &d);
    assert!(events.is_empty());
}

/// zoom-session.test.ts:126-141. B.12: zoomOut() mid-flight -> committed zoom 1, first keyframe ~ live.
#[test]
fn b12_zoom_out_retargets_in_flight_zoom_in_without_a_backward_jump() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.zoom_in(2.0, &d);
    s.controller_mut().set_frame_time(150.0);
    let live_zoom = s
        .controller()
        .get_live_animated_zoom()
        .expect("live sampler");

    s.zoom_out(2.0, &d);

    // Steps from the committed target (2 / 2 = 1); motion starts at the live visual zoom.
    assert_eq!(s.controller().get_pose().zoom, 1.0);
    let (from, to, _, _) = recorded_discrete(&s);
    assert_close(from.zoom, live_zoom, 1e-9);
    assert_eq!(to.zoom, 1.0);
    let live_now = s
        .controller()
        .get_live_animated_zoom()
        .expect("new animation");
    assert_close(live_now, live_zoom, 1e-4);
}

/// zoom-session.test.ts:143-152. B.12: reduced motion zoomIn() -> committed zoom 2, phase idle, no
/// animation (and no rAF work).
#[test]
fn b12_reduced_motion_keeps_discrete_zoom_instant() {
    let d = deps(true, Some(overflowing_layout()));
    let mut s = session(1.0, true);
    s.zoom_in(2.0, &d);

    assert_eq!(s.controller().get_pose().zoom, 2.0);
    assert_eq!(s.controller().phase(), PosePhase::Idle);
    // discrete() was reached (the spec is handed over) but short-circuits before any WAAPI animation.
    let (from, to, _, spec) = recorded_discrete(&s);
    assert_eq!((from.zoom, to.zoom), (1.0, 2.0));
    assert!(spec.path.is_none());
    assert!(s.controller().get_live_animated_zoom().is_none());
    assert!(!s.wants_frame());
}

// ----- two-finger pinch-pan (zoom-session.test.ts:156-244) -----

/// B.12 row 6: applyPinchPan(2, {2, 0, 0, cx 0}, {60, 0}, touch) -> {2, 30, 0}.
#[test]
fn b12_pinch_translates_with_the_centroid_when_zoom_is_unchanged() {
    let d = deps(true, Some(overflowing_layout()));
    let mut s = session(2.0, true);
    s.controller_mut()
        .replace_pose(Pose::new(2.0, 0.0, 0.0), None);
    s.apply_pinch_pan(
        2.0,
        PinchOrigin {
            zoom: 2.0,
            offset_x: 0.0,
            offset_y: 0.0,
            centroid: Point::ZERO,
        },
        Point::new(60.0, 0.0),
        true,
        &d,
    );
    let pose = s.get_pose();
    assert_eq!(pose.zoom, 2.0);
    assert_close(pose.offset_x, 30.0, 1e-9);
    assert_eq!(pose.offset_y, 0.0);
}

/// B.12 row 7: applyPinchPan(4, {2, 0, 0, cx 0}, {40, 0}, touch) -> {4, 10, 0}.
#[test]
fn b12_pinch_keeps_the_origin_point_under_the_moving_centroid() {
    let d = deps(true, Some(overflowing_layout()));
    let mut s = session(2.0, true);
    s.controller_mut()
        .replace_pose(Pose::new(2.0, 0.0, 0.0), None);
    s.apply_pinch_pan(
        4.0,
        PinchOrigin {
            zoom: 2.0,
            offset_x: 0.0,
            offset_y: 0.0,
            centroid: Point::ZERO,
        },
        Point::new(40.0, 0.0),
        true,
        &d,
    );
    let pose = s.get_pose();
    assert_eq!(pose.zoom, 4.0);
    assert_close(pose.offset_x, 10.0, 1e-9);
}

/// B.12 row 8: letterboxed both axes, applyPinchPan(1, ..., {80, 40}, touch) -> offsets {0, 0}.
#[test]
fn b12_pinch_does_not_pan_a_letterboxed_axis_on_touch() {
    let d = deps(true, Some(overflowing_layout()));
    let mut s = session(1.0, true);
    s.controller_mut()
        .replace_pose(Pose::new(1.0, 0.0, 0.0), None);
    s.apply_pinch_pan(
        1.0,
        PinchOrigin {
            zoom: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            centroid: Point::ZERO,
        },
        Point::new(80.0, 40.0),
        true,
        &d,
    );
    let pose = s.get_pose();
    assert_eq!(pose.offset_x, 0.0);
    assert_eq!(pose.offset_y, 0.0);
}

// ----- pinch cover-threshold continuity (zoom-session.test.ts:246-350) -----

fn unit_origin() -> PinchOrigin {
    PinchOrigin {
        zoom: 1.0,
        offset_x: 0.0,
        offset_y: 0.0,
        centroid: Point::ZERO,
    }
}

/// B.12 row 9: asymmetric y, pinch 1.5 -> 2 -> 2.5 with centroid y 0 -> offsetY 10, 10 (rebased, not 0).
#[test]
fn b12_pinch_does_not_jump_off_cover_home_when_a_centered_pinch_crosses_overflow() {
    let d = deps(true, Some(asymmetric_layout()));
    let mut s = session(1.0, true);
    s.controller_mut()
        .replace_pose(Pose::new(1.0, 0.0, 0.0), None);
    let origin = unit_origin();

    s.apply_pinch_pan(1.5, origin, Point::ZERO, true, &d);
    s.apply_pinch_pan(2.0, origin, Point::ZERO, true, &d);
    let at_fit = s.get_pose().offset_y;
    assert!(!s.pan_geometry(&d, 2.0).unwrap().y.overflows);
    assert_close(at_fit, 10.0, 1e-9);

    s.apply_pinch_pan(2.5, origin, Point::ZERO, true, &d);
    assert!(s.pan_geometry(&d, 2.5).unwrap().y.overflows);
    // Continues from the last home pose - not raw 0 (the old ~delta jump).
    assert_close(s.get_pose().offset_y, at_fit, 1e-9);
}

/// B.12 row 10: same with origin and centroid y = 40 -> 10 at 2x; 10 + 40/2.5 - 40/2 = 6 at 2.5x.
#[test]
fn b12_pinch_drops_discarded_off_center_tracking_when_the_axis_unlocks() {
    let d = deps(true, Some(asymmetric_layout()));
    let mut s = session(1.0, true);
    s.controller_mut()
        .replace_pose(Pose::new(1.0, 0.0, 0.0), None);
    let origin = PinchOrigin {
        centroid: Point::new(0.0, 40.0),
        ..unit_origin()
    };

    s.apply_pinch_pan(2.0, origin, Point::new(0.0, 40.0), true, &d);
    let at_fit = s.get_pose().offset_y;
    assert_close(at_fit, 10.0, 1e-9);

    s.apply_pinch_pan(2.5, origin, Point::new(0.0, 40.0), true, &d);
    // Raw origin math would be 40/2.5 - 40 = -24. Rebase continues from home.
    assert_close(
        s.get_pose().offset_y,
        at_fit + 40.0 / 2.5 - 40.0 / 2.0,
        1e-9,
    );
    assert_close(s.get_pose().offset_y, 6.0, 1e-9);
}

/// B.12 row 11: setDragging(true) then replacePose({2.5, 0, 0}) and applyPinchPan(2.5, ...) -> offsetY 0
/// (the letterbox rebase is cleared by a new drag, GES-500).
#[test]
fn b12_set_dragging_drops_the_letterbox_rebase() {
    let d = deps(true, Some(asymmetric_layout()));
    let mut s = session(1.0, true);
    s.controller_mut()
        .replace_pose(Pose::new(1.0, 0.0, 0.0), None);
    s.apply_pinch_pan(2.0, unit_origin(), Point::ZERO, true, &d);
    assert_close(s.get_pose().offset_y, 10.0, 1e-9);

    s.set_dragging(true, &d);
    s.controller_mut()
        .replace_pose(Pose::new(2.5, 0.0, 0.0), None);
    s.apply_pinch_pan(
        2.5,
        PinchOrigin {
            zoom: 2.5,
            ..unit_origin()
        },
        Point::ZERO,
        true,
        &d,
    );
    // New pinch is already overflowing - must use the fresh origin, not home.
    assert_close(s.get_pose().offset_y, 0.0, 1e-9);
}

// ----- GES-500 setDragging -----

/// GES-500: true -> tracking + dragging UI on; false -> idle via endTracking({commit: false}).
#[test]
fn ges_500_set_dragging_tracks_and_reports_the_ui_flag() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(1.0, false);

    s.set_dragging(true, &d);
    assert!(s.dragging());
    assert_eq!(s.controller().phase(), PosePhase::Tracking);
    assert_eq!(s.take_events(), vec![SessionEvent::Dragging(true)]);

    s.controller_mut()
        .set_pose(Pose::new(1.0, -30.0, 0.0), false);
    s.set_dragging(false, &d);
    assert!(!s.dragging());
    assert_eq!(s.controller().phase(), PosePhase::Idle);
    assert_eq!(s.take_events(), vec![SessionEvent::Dragging(false)]);
    // endTracking({commit:false}) keeps the hot write; the release bake owns the next commit.
    assert_eq!(s.get_pose().offset_x, -30.0);
}

/// GES-500: false returns early while settling or discrete (the dragging UI still clears).
#[test]
fn ges_500_set_dragging_false_keeps_a_running_animation() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.zoom_in(2.0, &d);
    assert_eq!(s.controller().phase(), PosePhase::Discrete);

    s.set_dragging(false, &d);
    assert!(!s.dragging());
    assert_eq!(s.controller().phase(), PosePhase::Discrete);
}

// ----- GES-501 catchSettle / cancelZoomAnimation / whenZoomAnimationSettled -----

/// GES-501: whenZoomAnimationSettled runs the job now when nothing discrete is animating.
#[test]
fn ges_501_when_settled_runs_immediately_when_idle() {
    let mut s = session(1.0, false);
    let job = Deferred::DoubleTap {
        target: 2.0,
        focal: None,
    };
    assert_eq!(s.when_zoom_animation_settled(job), Some(job));
}

/// GES-501: the waiter slot is a single slot, last one wins.
#[test]
fn ges_501_waiter_slot_last_wins_and_flushes_once() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.zoom_in(2.0, &d);
    assert_eq!(s.when_zoom_animation_settled(Deferred::ArmPinch), None);
    let last = Deferred::DoubleTap {
        target: 4.0,
        focal: Some(Point::new(3.0, 4.0)),
    };
    assert_eq!(s.when_zoom_animation_settled(last), None);
    let events = s.on_frame(fc(1, 300.0), &d);
    let flushed: Vec<Deferred> = events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::RunDeferred(job) => Some(*job),
            _ => None,
        })
        .collect();
    assert_eq!(flushed, vec![last]);
    assert!(
        !s.on_frame(fc(2, 316.0), &d)
            .iter()
            .any(|e| matches!(e, SessionEvent::RunDeferred(_)))
    );
}

/// GES-501: cancelZoomAnimation clears the pending waiters *before* cancelling the animation.
#[test]
fn ges_501_cancel_zoom_animation_drops_waiters() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.zoom_in(2.0, &d);
    s.controller_mut().set_frame_time(150.0);
    assert_eq!(s.when_zoom_animation_settled(Deferred::ArmPinch), None);

    s.cancel_zoom_animation();
    assert_eq!(s.controller().phase(), PosePhase::Tracking);
    // No onfinish: nothing to flush, ever.
    let events = s.on_frame(fc(1, 400.0), &d);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, SessionEvent::RunDeferred(_)))
    );
}

/// GES-501: catchSettle freezes a settle at the live pose and returns to tracking; a discrete zoom is
/// never caught by it.
#[test]
fn ges_501_catch_settle_catches_only_settles() {
    let d = deps_max(2.0, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.controller_mut()
        .replace_pose(Pose::new(2.5, 0.0, 0.0), None);
    s.snap_to_bounds(&d);
    assert_eq!(s.controller().phase(), PosePhase::Settling);
    s.controller_mut().set_frame_time(50.0);
    let live = s.get_pose().zoom;
    s.catch_settle();
    assert_eq!(s.controller().phase(), PosePhase::Tracking);
    assert_close(s.get_pose().zoom, live, 1e-12);

    // Discrete: untouched.
    let d8 = deps(false, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.zoom_in(2.0, &d8);
    s.catch_settle();
    assert_eq!(s.controller().phase(), PosePhase::Discrete);
}

// ----- GES-502 changeOffsets -----

/// GES-502: positive dx moves content toward -x; no overscroll = hard clamp.
#[test]
fn ges_502_change_offsets_hard_clamps_without_overscroll() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(2.0, false);
    s.controller_mut()
        .replace_pose(Pose::new(2.0, 0.0, 0.0), None);

    s.change_offsets(20.0, 0.0, false, false, &d);
    assert_close(s.get_pose().offset_x, -20.0, 1e-12);

    // Beyond the +-100 range: hard clamp.
    s.change_offsets(120.0, 0.0, false, false, &d);
    assert_close(s.get_pose().offset_x, -100.0, 1e-12);
}

/// GES-502 / GES-701: the rubber band resists the total raw overshoot, not each move.
#[test]
fn ges_502_change_offsets_rubber_bands_the_whole_overshoot() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(2.0, false);
    s.controller_mut()
        .replace_pose(Pose::new(2.0, -100.0, 0.0), None);

    // dim = 400 * 0.09 / 2 = 18 (mouse factor); 50 px past the edge = 100 + 252/32 = 107.875.
    s.change_offsets(50.0, 0.0, true, false, &d);
    assert_close(s.get_pose().offset_x, -107.875, 1e-12);

    // The raw accumulator survives the move: another 10 px resists from raw -160, not from -107.875.
    s.change_offsets(10.0, 0.0, true, false, &d);
    let expected = -(100.0 + (60.0 * 18.0 * 0.28) / (18.0 + 0.28 * 60.0));
    assert_close(s.get_pose().offset_x, expected, 1e-12);
    assert_close(s.get_pose().offset_x, -108.6896551724138, 1e-12);
}

/// GES-502: overflowAxesOnly skips a letterboxed axis and returns when neither overflows.
#[test]
fn ges_502_overflow_axes_only_ignores_letterboxed_axes() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.change_offsets(40.0, 40.0, true, true, &d);
    assert_eq!(s.get_pose(), Pose::new(1.0, 0.0, 0.0));
    // A plain overscroll drag on a letterboxed pose also does nothing.
    s.change_offsets(40.0, 40.0, false, false, &d);
    assert_eq!(s.get_pose(), Pose::new(1.0, 0.0, 0.0));
}

// ----- GES-503 changeZoom / GES-505 zoomIn/zoomOut/zoomTo/reset -----

/// GES-503: rapid + focal -> projectFocalZoom, instant write, no animation.
#[test]
fn ges_503_rapid_focal_zoom_projects_offsets_and_writes_immediately() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(2.0, false);
    s.controller_mut()
        .replace_pose(Pose::new(2.0, 0.0, 0.0), None);

    s.change_zoom(4.0, true, Some(Point::new(40.0, 0.0)), false, &d);
    let pose = s.get_pose();
    assert_eq!(pose.zoom, 4.0);
    // cur.o + f/next - f/cur.z = 0 + 40/4 - 40/2 = -10.
    assert_close(pose.offset_x, -10.0, 1e-12);
    assert_close(pose.offset_y, 0.0, 1e-12);
    assert_eq!(s.controller().phase(), PosePhase::Idle);
    assert!(!s.wants_frame());
}

/// GES-503/512: overscroll target is elastic-clamped then rounded to 5 decimals; non-rapid bakes a
/// discrete animation.
#[test]
fn ges_503_overscroll_zoom_is_elastic_clamped_and_rounded() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.change_zoom(9.0, false, None, true, &d);
    // 8 + (9 - 8) * 0.2 = 8.2 (ELASTIC_FACTOR).
    let (_, to, _, _) = recorded_discrete(&s);
    assert_eq!(to.zoom, 8.2);
    assert_eq!(s.get_pose().zoom, 8.2);
}

/// GES-505: steps compound from the committed target; the clamps keep a step straddling 1 at 1.
#[test]
fn ges_505_zoom_in_and_out_compound_from_the_committed_target() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.zoom_in(2.0, &d);
    assert_eq!(s.get_pose().zoom, 2.0);
    s.zoom_in(2.0, &d);
    assert_eq!(s.get_pose().zoom, 4.0);
    s.zoom_in(2.0, &d);
    assert_eq!(s.get_pose().zoom, 8.0);
    // Clamped by maxZoom 8.
    s.zoom_in(2.0, &d);
    assert_eq!(s.get_pose().zoom, 8.0);

    s.zoom_out(2.0, &d);
    assert_eq!(s.get_pose().zoom, 4.0);
    s.zoom_out(2.0, &d);
    assert_eq!(s.get_pose().zoom, 2.0);
    s.zoom_out(2.0, &d);
    assert_eq!(s.get_pose().zoom, 1.0);
    s.zoom_out(2.0, &d);
    assert_eq!(s.get_pose().zoom, 1.0);
}

/// GES-505: reset(rapid) replaces the pose, otherwise bakes the same discrete zoom to the origin.
#[test]
fn ges_505_reset_replaces_or_bakes_to_the_origin() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(2.0, false);
    s.controller_mut()
        .replace_pose(Pose::new(3.0, 42.0, -8.0), None);
    s.reset(true, &d);
    assert_eq!(s.get_pose(), Pose::new(1.0, 0.0, 0.0));
    assert_eq!(s.controller().phase(), PosePhase::Idle);

    s.controller_mut()
        .replace_pose(Pose::new(3.0, 42.0, -8.0), None);
    s.reset(false, &d);
    let (from, to, _, spec) = recorded_discrete(&s);
    assert_eq!(from, Pose::new(3.0, 42.0, -8.0));
    assert_eq!(to, Pose::new(1.0, 0.0, 0.0));
    assert!(spec.path.is_some());
    assert_eq!(s.controller().phase(), PosePhase::Discrete);
}

// ----- GES-507 startPanPhysics / GES-508 snap & momentum -----

/// GES-507/508: a pose at rest with no velocity does not start a settle or even a bake.
#[test]
fn ges_507_start_pan_physics_returns_false_at_rest() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(2.0, false);
    s.controller_mut()
        .replace_pose(Pose::new(2.0, 0.0, 0.0), None);
    assert!(!s.start_pan_physics(0.0, 0.0, PAN_PHYSICS_SPRING_MOUSE, PAN_PHYSICS_FRICTION, &d));
    assert!(!s.snap_offsets_to_bounds(&d));
    s.snap_to_bounds(&d);
    assert_eq!(s.controller().phase(), PosePhase::Idle);
    assert!(s.test.settle.is_none());
}

/// GES-507/760: an out-of-bounds zoom snaps back with a haptic for a fresh perceptible overshoot.
#[test]
fn ges_507_out_of_bounds_zoom_settles_with_a_haptic() {
    let d = deps_max(2.0, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.controller_mut()
        .replace_pose(Pose::new(2.5, 0.0, 0.0), None);
    s.take_events();

    s.snap_to_bounds(&d);
    assert_eq!(s.controller().phase(), PosePhase::Settling);
    assert_eq!(s.take_events(), vec![SessionEvent::Haptic]);

    let spec = s.test.settle.clone().expect("settle spec");
    assert_eq!(spec.to.zoom, 2.0);
    assert_eq!(spec.to.offset_x, 0.0);
    assert_eq!(spec.zoom_changes, Some(true));
    assert!(!spec.path.is_empty());
    assert_close(
        spec.duration_ms,
        (spec.path.len() + 1) as f64 * (1000.0 / 60.0),
        1e-9,
    );
}

/// GES-507: epsilon overshoot still snaps but silently (isPerceptibleZoomSnapback, GES-760).
#[test]
fn ges_507_epsilon_overshoot_snaps_without_a_haptic() {
    let d = deps_max(2.0, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.controller_mut()
        .replace_pose(Pose::new(2.005, 0.0, 0.0), None);
    s.take_events();
    s.snap_to_bounds(&d);
    assert!(
        !s.take_events()
            .iter()
            .any(|e| matches!(e, SessionEvent::Haptic))
    );
    assert_eq!(s.controller().phase(), PosePhase::Settling);
}

/// GES-507: reduced motion lands the bound instantly (replacePose, no animation).
#[test]
fn ges_507_reduced_motion_settle_replaces_the_pose() {
    let d = ZoomSessionDeps {
        min_zoom: 1.0,
        max_zoom: 2.0,
        reduced_motion: true,
        layout: Some(overflowing_layout()),
    };
    let mut s = session(1.0, true);
    s.controller_mut()
        .replace_pose(Pose::new(2.4, 130.0, 0.0), None);
    s.snap_to_bounds(&d);
    assert_eq!(s.controller().phase(), PosePhase::Idle);
    // Bound zoom, offsets clamped into the 2x range [-100, 100] (no glide without a focal).
    assert_eq!(s.get_pose(), Pose::new(2.0, 100.0, 0.0));
    assert!(!s.wants_frame());
}

/// GES-508: momentumPan with a touch profile starts a pan settle from the flick velocity.
#[test]
fn ges_508_momentum_pan_starts_a_settle_with_the_touch_spring() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(2.0, false);
    s.controller_mut()
        .replace_pose(Pose::new(2.0, 0.0, 0.0), None);
    assert!(s.momentum_pan(200.0, 0.0, true, &d));
    assert_eq!(s.controller().phase(), PosePhase::Settling);
    let spec = s.test.settle.clone().expect("settle spec");
    // Rest is inside the +-100 range, so the coast parks at the projection, not the edge.
    assert_eq!(spec.to.zoom, 2.0);
    assert!(spec.to.offset_x > 0.0);
    assert!(spec.to.offset_x < 100.0);
}

// ----- GES-509 keyboard pan -----

/// GES-509: reduced-motion keyboard pan is an instant hard-clamped changeOffsets.
#[test]
fn ges_509_pan_by_reduced_motion_is_an_instant_step() {
    let d = deps(true, Some(overflowing_layout()));
    let mut s = session(2.0, true);
    s.controller_mut()
        .replace_pose(Pose::new(2.0, 0.0, 0.0), None);
    s.pan_by(50.0, 0.0, &d);
    assert_close(s.get_pose().offset_x, -50.0, 1e-12);
    assert_eq!(s.controller().phase(), PosePhase::Idle);
}

/// GES-509 / Appendix B.7: the keyboard impulse is -(d*5 + sign(d)*12) and the friction-5 coast covers
/// the keyboard step (48.129 px for d = 50 at 2x, the B.7 pan-coast number with lambda = 5).
#[test]
fn ges_509_pan_by_coasts_through_the_physics_with_an_impulse() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(2.0, false);
    s.controller_mut()
        .replace_pose(Pose::new(2.0, 0.0, 0.0), None);

    s.pan_by(50.0, 0.0, &d);
    assert_eq!(s.controller().phase(), PosePhase::Settling);
    let spec = s.test.settle.clone().expect("settle spec");
    // impulse(50) = -(50*5 + 12) = -262 px/s, friction 5, 2x -> the coast travels the key step.
    assert_close(spec.to.offset_x, -48.129, 1e-3);
    assert_eq!(spec.to.zoom, 2.0);

    // Ignored while a discrete zoom owns the pose.
    let mut s2 = session(1.0, false);
    s2.zoom_in(2.0, &d);
    let before = s2.get_pose();
    s2.pan_by(50.0, 0.0, &d);
    assert_eq!(s2.get_pose(), before);
    assert_eq!(s2.controller().phase(), PosePhase::Discrete);
}

// ----- GES-510 startZoomSnap -----

/// GES-510: with no finger left, the zoom snap is the release bake, not the rAF spring.
#[test]
fn ges_510_zoom_snap_without_a_finger_uses_the_release_bake() {
    let d = deps_max(2.0, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.controller_mut()
        .replace_pose(Pose::new(2.4, 0.0, 0.0), None);
    assert!(s.start_zoom_snap(&d));
    assert_eq!(s.controller().phase(), PosePhase::Settling);
    assert!(!s.zoom_snap_rf.pending());
    let spec = s.test.settle.clone().expect("settle spec");
    assert_eq!(spec.to.zoom, 2.0);
}

/// GES-510: while a finger still owns the offsets the snap springs the zoom on rAF, never teleporting.
#[test]
fn ges_510_zoom_snap_springs_while_dragging() {
    let d = deps_max(2.0, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.set_dragging(true, &d);
    s.controller_mut()
        .replace_pose(Pose::new(2.5, -100.0, 0.0), None);
    s.take_events();

    assert!(s.start_zoom_snap(&d));
    assert!(s.wants_frame());
    assert!(s.zoom_snap_rf.pending());
    // Perceptible overshoot -> one haptic at the snap's start (GES-760).
    assert_eq!(s.take_events(), vec![SessionEvent::Haptic]);
    // The seed velocity is (target - from) * sqrt(600).
    assert_close(s.zoom_snap_vel, (2.0 - 2.5) * 600f64.sqrt(), 1e-9);

    let mut zoom_now = s.get_zoom();
    assert_eq!(zoom_now, 2.5);
    for i in 1..240u64 {
        s.on_frame(fc(i, i as f64 * (1000.0 / 60.0)), &d);
        let z = s.get_zoom();
        assert!(z <= zoom_now + 1e-12, "zoom snap must not overshoot upward");
        zoom_now = z;
        if !s.wants_frame() {
            break;
        }
    }
    assert_close(s.get_zoom(), 2.0, 1e-6);
    assert!(!s.zoom_snap_rf.pending());
    assert!(s.dragging());
}

/// GES-510: |target - from| < 1e-6 is not a snap at all.
#[test]
fn ges_510_zoom_snap_at_the_bound_returns_false() {
    let d = deps_max(2.0, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.controller_mut()
        .replace_pose(Pose::new(2.0, 0.0, 0.0), None);
    assert!(!s.start_zoom_snap(&d));
    assert!(!s.wants_frame());
}

// ----- events / wiring -----

/// on_frame drains command events and then detects the finish (PLAN 3.2 step c).
#[test]
fn on_frame_drains_command_events_and_detects_the_finish() {
    let d = deps(false, Some(overflowing_layout()));
    let mut s = session(1.0, false);
    s.set_dragging(false, &d);
    assert_eq!(s.take_events(), vec![SessionEvent::Dragging(false)]);

    s.zoom_in(2.0, &d);
    let events = s.on_frame(fc(1, 299.9), &d);
    assert!(events.is_empty());
    assert_eq!(s.controller().phase(), PosePhase::Discrete);

    let events = s.on_frame(fc(2, 300.0), &d);
    assert!(events.is_empty());
    assert_eq!(s.controller().phase(), PosePhase::Idle);
    assert_eq!(s.get_pose().zoom, 2.0);
}
