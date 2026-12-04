//! Tests for `zoom::engine`: the engine-level cases of `L/zoom-engine-swap.test.tsx` and
//! `L/lightbox.test.tsx:6142-6240, :6765-6887` ("global zoom controls"), plus the GES-130c, GES-300…303,
//! GES-750…755, UI-104, UI-402 and GES-760 vectors. Owner: **C-ZENGINE**.
#![allow(clippy::float_cmp)]

use super::*;

// ----- helpers -----

/// 1000/60 ms: the lightbox clock step of a 60 Hz frame.
const FRAME_MS: Ms = 1000.0 / 60.0;

fn fc(frame: u64, now: Ms) -> FrameClock {
    FrameClock { frame, now }
}

fn assert_close(a: f64, b: f64, eps: f64) {
    assert!((a - b).abs() < eps, "expected {a} ~= {b} (+-{eps})");
}

/// A 400×400 host/viewport over 400×400 content: ±100 px pan range at 2×, none at 1×.
fn overflow_measure() -> ZoomMeasure {
    let b = Rect::new(0.0, 0.0, 400.0, 400.0);
    ZoomMeasure {
        host: b,
        viewport: b,
        content: Size::new(400.0, 400.0),
        image_natural: None,
        image_changed: false,
    }
}

fn with_image(measure: ZoomMeasure, image: Size) -> ZoomMeasure {
    ZoomMeasure {
        image_natural: Some(image),
        image_changed: true,
        ..measure
    }
}

fn engine_with(props: ZoomProps, reduced_motion: bool) -> ZoomEngine {
    let mut engine = ZoomEngine::new(0, props, reduced_motion);
    engine.measure(&overflow_measure());
    engine
}

fn engine_max(max_zoom: f64) -> ZoomEngine {
    engine_with(
        ZoomProps {
            max_zoom: Some(max_zoom),
            ..ZoomProps::default()
        },
        false,
    )
}

fn zoom_in(engine: &mut ZoomEngine) {
    let step = engine.props().zoom_step;
    let deps = engine.deps();
    engine.session_mut().zoom_in(step, &deps);
}

fn zoom_out(engine: &mut ZoomEngine) {
    let step = engine.props().zoom_step;
    let deps = engine.deps();
    engine.session_mut().zoom_out(step, &deps);
}

/// `ref.current!.zoomTo(target, { rapid: true })` — an instant pose write, no tween.
fn zoom_to(engine: &mut ZoomEngine, target: f64) {
    let deps = engine.deps();
    engine.session_mut().zoom_to(target, true, None, &deps);
}

fn phase(engine: &mut ZoomEngine) -> PosePhase {
    engine.session_mut().controller().phase()
}

/// The harness's frame loop: one clock step per frame, then the engine's frame step.
struct Drive {
    engine: ZoomEngine,
    frame: u64,
    now: Ms,
}

impl Drive {
    fn new(engine: ZoomEngine) -> Self {
        Drive {
            engine,
            frame: 0,
            now: 0.0,
        }
    }

    fn tick(&mut self) -> Vec<EngineEvent> {
        self.frame += 1;
        self.now += FRAME_MS;
        let gctx = GestureCtx {
            deps: self.engine.deps(),
            ..GestureCtx::default()
        };
        self.engine.on_frame(fc(self.frame, self.now), &gctx)
    }

    /// Run frames until nothing wants one any more (600 frames = 10 s).
    fn until_idle(&mut self) -> Vec<EngineEvent> {
        let mut events = Vec::new();
        for _ in 0..600 {
            events.extend(self.tick());
            if !self.engine.wants_frame() {
                break;
            }
        }
        events
    }
}

// ----- props and auto maxZoom (GES-300, GES-301, GES-302) -----

/// GES-300: the homepage's `maxZoom = 6` is explicit; otherwise the auto fallback is 4 and the step 2.
#[test]
fn ges_300_props_defaults_reach_a_fresh_engine() {
    let props = ZoomProps::default();
    assert_eq!(props.min_zoom, 1.0);
    assert_eq!(props.max_zoom, None);
    assert_eq!(props.zoom_step, 2.0);
    assert!(!props.scroll_to_zoom);
    assert_eq!(props.wheel_sensitivity, 100.0);
    assert_eq!(props.keyboard_pan_distance, 50.0);
    assert_eq!(props.double_click_delay, 300.0);

    // Before the first measurement: `{zoom: minZoom, offsets 0}`, auto maxZoom = the fallback.
    let engine = ZoomEngine::new(0, props, false);
    let state = engine.state();
    assert_eq!(state.zoom, 1.0);
    assert_eq!(state.max_zoom, 4.0);
    assert_eq!(state.offset_x, 0.0);
    assert_eq!(state.offset_y, 0.0);
    assert!(state.can_zoom_in);
    assert!(!state.can_zoom_out);
    assert!(!state.dragging);
}

/// GES-301: `max(max(imgW/containerW, imgH/containerH), minZoom + 1)`.
#[test]
fn ges_301_auto_max_zoom_is_the_larger_natural_ratio() {
    let mut engine = ZoomEngine::new(0, ZoomProps::default(), false);
    engine.measure(&with_image(overflow_measure(), Size::new(2000.0, 1000.0)));
    // max(2000/400 = 5, 1000/400 = 2.5) = 5, and 5 > minZoom + 1 = 2.
    assert_eq!(engine.state().max_zoom, 5.0);

    // A tiny image cannot zoom below one extra step: max(0.25, minZoom + 1 = 2) = 2.
    let mut tiny = ZoomEngine::new(0, ZoomProps::default(), false);
    tiny.measure(&with_image(overflow_measure(), Size::new(100.0, 100.0)));
    assert_eq!(tiny.state().max_zoom, 2.0);

    // `maxZoom` given explicitly wins over any detection.
    let mut explicit = ZoomEngine::new(
        0,
        ZoomProps {
            max_zoom: Some(6.0),
            ..ZoomProps::default()
        },
        false,
    );
    explicit.measure(&with_image(overflow_measure(), Size::new(2000.0, 1000.0)));
    assert_eq!(explicit.state().max_zoom, 6.0);
}

/// GES-301: every "unknown" path falls back to 4, including a zero-sized container.
#[test]
fn ges_301_auto_max_zoom_falls_back_to_four() {
    // No image detected at all.
    assert_eq!(
        engine_with(ZoomProps::default(), false).state().max_zoom,
        4.0
    );

    // `detect()` needs `naturalWidth > 0`: a zero-width image leaves the dimensions unknown.
    let mut zero_width = ZoomEngine::new(0, ZoomProps::default(), false);
    zero_width.measure(&with_image(overflow_measure(), Size::new(0.0, 1000.0)));
    assert_eq!(zero_width.state().max_zoom, 4.0);

    // `computeMaxZoom` returns the fallback for a zero-sized container.
    let mut zero_host = ZoomEngine::new(0, ZoomProps::default(), false);
    zero_host.measure(&with_image(
        ZoomMeasure {
            host: Rect::new(0.0, 0.0, 0.0, 0.0),
            viewport: Rect::new(0.0, 0.0, 0.0, 0.0),
            ..overflow_measure()
        },
        Size::new(2000.0, 1000.0),
    ));
    assert_eq!(zero_host.state().max_zoom, 4.0);
}

/// GES-301 quirk (GES-V9): the slide reset runs after the detection effect and drops the image
/// dimensions, so the auto maxZoom is 4 after every active-index change until the next detection.
#[test]
fn ges_301_quirk_reset_drops_the_auto_max_zoom_to_four() {
    let mut engine = ZoomEngine::new(0, ZoomProps::default(), false);
    engine.measure(&with_image(overflow_measure(), Size::new(2000.0, 1000.0)));
    assert_eq!(engine.state().max_zoom, 5.0);

    engine.on_active_index_change(1);
    assert_eq!(engine.state().max_zoom, 4.0);

    // The next image detection (a load or a wrapper mutation) restores the natural ratio.
    engine.measure(&with_image(overflow_measure(), Size::new(2000.0, 1000.0)));
    assert_eq!(engine.state().max_zoom, 5.0);
    // `image_changed` false = nothing was detected this pass.
    engine.on_active_index_change(0);
    engine.measure(&overflow_measure());
    assert_eq!(engine.state().max_zoom, 4.0);
}

/// GES-302: `resolveContentSize` falls back to the host rect when the media size is unknown.
#[test]
fn ges_302_content_size_falls_back_to_the_host_rect() {
    let host = Rect::new(10.0, 20.0, 400.0, 300.0);
    let mut engine = ZoomEngine::new(0, ZoomProps::default(), false);
    engine.measure(&ZoomMeasure {
        host,
        viewport: Rect::new(0.0, 0.0, 800.0, 600.0),
        content: Size::new(0.0, 0.0),
        image_natural: None,
        image_changed: false,
    });
    let layout = engine
        .deps()
        .layout
        .expect("a mounted host always has a layout");
    assert_eq!(layout.content_width, 400.0);
    assert_eq!(layout.content_height, 300.0);

    let mut resolved = ZoomEngine::new(0, ZoomProps::default(), false);
    resolved.measure(&ZoomMeasure {
        host,
        viewport: Rect::new(0.0, 0.0, 800.0, 600.0),
        content: Size::new(300.0, 200.0),
        image_natural: None,
        image_changed: false,
    });
    let layout = resolved
        .deps()
        .layout
        .expect("a mounted host always has a layout");
    assert_eq!(layout.content_width, 300.0);
    assert_eq!(layout.content_height, 200.0);
}

/// GES-303: the layout is the host rect, the pan viewport and the resolved content size, cached for the
/// current frame and busted at the next one.
#[test]
fn ges_303_stage_layout_is_cached_for_one_frame() {
    let host = Rect::new(100.0, 50.0, 400.0, 300.0);
    let viewport = Rect::new(0.0, 0.0, 800.0, 600.0);
    let mut engine = ZoomEngine::new(0, ZoomProps::default(), false);
    engine.measure(&ZoomMeasure {
        host,
        viewport,
        content: Size::new(400.0, 300.0),
        image_natural: None,
        image_changed: false,
    });
    let first = engine.deps().layout.expect("layout");
    assert_eq!(
        first,
        StageLayout {
            stage: host,
            viewport,
            content_width: 400.0,
            content_height: 300.0,
        }
    );

    // New measurements inside the same frame keep the cached snapshot (`layoutCacheRafRef`).
    let moved = Rect::new(120.0, 70.0, 400.0, 300.0);
    engine.measure(&ZoomMeasure {
        host: moved,
        viewport,
        content: Size::new(400.0, 300.0),
        image_natural: None,
        image_changed: false,
    });
    assert_eq!(engine.deps().layout.expect("layout"), first);

    // The frame boundary busts it.
    let mut drive = Drive::new(engine);
    drive.tick();
    assert_eq!(drive.engine.deps().layout.expect("layout").stage, moved);
}

// ----- slide reset (GES-130c, GES-755) -----

/// GES-130c: every mounted engine resets instantly on every active-index change; GES-755: there is no
/// reset on close.
#[test]
fn ges_130c_every_mounted_engine_resets_on_an_active_index_change() {
    let mut first = engine_max(4.0);
    let mut second = engine_max(4.0);
    zoom_to(&mut first, 2.0);
    let deps = first.deps();
    first
        .session_mut()
        .change_offsets(40.0, 30.0, false, false, &deps);
    assert_eq!(first.state().zoom, 2.0);
    assert_eq!(first.session_mut().get_pose().offset_x, -40.0);
    assert_eq!(second.state().zoom, 1.0);

    first.on_active_index_change(1);
    second.on_active_index_change(1);

    // `replacePose` — instant, no animation, offsets zeroed.
    assert_eq!(first.state().zoom, 1.0);
    assert_eq!(first.state().offset_x, 0.0);
    assert_eq!(first.state().offset_y, 0.0);
    assert_eq!(first.view().visual, Pose::new(1.0, 0.0, 0.0));
    assert_eq!(phase(&mut first), PosePhase::Idle);
    assert_eq!(second.state().zoom, 1.0);
}

/// GES-130c also lists a `minZoom` change: the same reset, image dimensions included (GES-301 quirk).
#[test]
fn ges_130c_a_min_zoom_change_resets_the_pose_and_the_detected_image() {
    let mut engine = ZoomEngine::new(0, ZoomProps::default(), false);
    engine.measure(&with_image(overflow_measure(), Size::new(2000.0, 1000.0)));
    assert_eq!(engine.state().max_zoom, 5.0);
    zoom_to(&mut engine, 2.0);

    engine.set_props(ZoomProps {
        min_zoom: 1.5,
        ..ZoomProps::default()
    });
    assert_eq!(engine.state().zoom, 1.5);
    assert_eq!(engine.state().max_zoom, 4.0);
    assert!(!engine.state().can_zoom_out);
}

// ----- committed state (GES-750) -----

/// GES-750: the public state is the last commit. Pan-only writes do not commit, so the render-prop
/// offsets lag while the visual pose moves; a discrete step commits its target at the start.
#[test]
fn ges_750_state_is_the_committed_snapshot_not_the_live_pose() {
    let mut drive = Drive::new(engine_max(4.0));
    zoom_to(&mut drive.engine, 2.0);
    drive.tick();
    assert_eq!(drive.engine.state().zoom, 2.0);
    assert_eq!(drive.engine.state().offset_x, 0.0);

    // A drag: `setDragging(true)` begins tracking (a commit), every move is a pan-only write.
    let deps = drive.engine.deps();
    drive.engine.session_mut().set_dragging(true, &deps);
    let deps = drive.engine.deps();
    drive
        .engine
        .session_mut()
        .change_offsets(40.0, 30.0, false, false, &deps);

    // The pose moved…
    assert_eq!(drive.engine.session_mut().get_pose().offset_x, -40.0);
    assert_eq!(drive.engine.session_mut().get_pose().offset_y, -30.0);
    assert_eq!(drive.engine.view().visual.offset_x, -40.0);
    // …the commit store did not (a pan-only `setPose` neither notifies nor commits).
    assert_eq!(drive.engine.state().offset_x, 0.0);
    assert_eq!(drive.engine.state().offset_y, 0.0);
    assert_eq!(drive.engine.state().zoom, 2.0);
    assert!(drive.engine.state().dragging);

    // The release syncs the live pose into the commit store (`commitPose`, use-zoom-gestures.ts:756).
    drive.engine.session_mut().commit_pose();
    drive.tick();
    assert_eq!(drive.engine.state().offset_x, -40.0);
    assert_eq!(drive.engine.state().offset_y, -30.0);
}

/// GES-750: `canZoomIn/Out` flip on the committed zoom, i.e. at the *start* of a discrete animation, and
/// `getZoom` reads the live pose (the target during a discrete tween, GES-404/GES-753).
#[test]
fn ges_750_can_zoom_flips_at_the_start_of_a_discrete_step() {
    let mut engine = engine_max(2.0);
    assert!(engine.state().can_zoom_in);
    assert!(!engine.state().can_zoom_out);

    zoom_in(&mut engine);
    assert_eq!(engine.state().zoom, 2.0);
    assert!(!engine.state().can_zoom_in);
    assert!(engine.state().can_zoom_out);
    // `getZoom` = `getPose().zoom`: the target, while the wrapper is still at 1×.
    assert_eq!(engine.session_mut().get_zoom(), 2.0);
    assert_eq!(engine.view().visual.zoom, 1.0);
    assert_eq!(phase(&mut engine), PosePhase::Discrete);
}

/// GES-750: `onZoomChange` runs for the mount value and for every committed zoom value change — not for
/// pan-only writes and not once per frame of a tween.
#[test]
fn ges_750_on_zoom_change_reports_the_mount_value_and_each_commit() {
    let mut drive = Drive::new(engine_max(4.0));
    assert_eq!(drive.tick(), vec![EngineEvent::ZoomChange(1.0)]);
    assert!(drive.tick().is_empty());

    let deps = drive.engine.deps();
    drive
        .engine
        .session_mut()
        .change_offsets(40.0, 0.0, false, false, &deps);
    assert!(drive.tick().is_empty(), "a pan-only write does not commit");

    zoom_in(&mut drive.engine);
    assert_eq!(drive.tick(), vec![EngineEvent::ZoomChange(2.0)]);
    assert!(
        !drive
            .tick()
            .iter()
            .any(|event| matches!(event, EngineEvent::ZoomChange(_))),
        "no commit mid-tween"
    );

    // The finish commits the landing pose (same zoom) — still no repeat.
    drive.until_idle();
    assert!(drive.engine.state().can_zoom_out);
}

// ----- host attributes (GES-751) -----

/// GES-751: `data-zoom`/`cursor` follow the committed zoom; `data-dragging` and the grabbing cursor come
/// from the session's dragging flag.
#[test]
fn ges_751_host_attributes_follow_the_committed_zoom_and_dragging() {
    let mut engine = engine_max(4.0);
    let view = engine.view();
    assert!(!view.data_zoom);
    assert_eq!(view.cursor, ZoomCursor::Default);
    assert!(view.touch_pan_allowed);

    zoom_to(&mut engine, 2.0);
    let view = engine.view();
    assert!(view.data_zoom);
    assert_eq!(view.cursor, ZoomCursor::Grab);
    assert!(!view.touch_pan_allowed);

    let deps = engine.deps();
    engine.session_mut().set_dragging(true, &deps);
    let view = engine.view();
    assert!(view.committed.dragging);
    assert_eq!(view.cursor, ZoomCursor::Grabbing);

    let deps = engine.deps();
    engine.session_mut().set_dragging(false, &deps);
    assert_eq!(engine.view().cursor, ZoomCursor::Grab);
}

/// GES-751/GES-201 asymmetry: `data-zoom` keys on the literal 1, `touch-action` on `minZoom`.
#[test]
fn ges_751_data_zoom_uses_one_and_touch_action_uses_min_zoom() {
    let mut engine = engine_with(
        ZoomProps {
            min_zoom: 2.0,
            max_zoom: Some(4.0),
            ..ZoomProps::default()
        },
        false,
    );
    assert_eq!(engine.state().zoom, 2.0);
    assert!(
        engine.view().data_zoom,
        "2 > 1: data-zoom is present at minZoom"
    );
    assert!(
        engine.view().touch_pan_allowed,
        "at zoom == minZoom the host keeps 'pan-x pan-y'"
    );

    zoom_to(&mut engine, 3.0);
    assert!(engine.view().data_zoom);
    assert!(
        !engine.view().touch_pan_allowed,
        "above minZoom the host turns touch-action off"
    );
}

// ----- dialog chrome (GES-752) -----

/// L/zoom-chrome.ts:24-27: 0 at minZoom, 1 at `minZoom + 1` (capped by maxZoom), 0.01 floor on the range.
#[test]
fn ges_752_progress_hits_one_one_zoom_above_min() {
    assert_eq!(zoom_progress_from_scale(1.0, 1.0, 4.0), 0.0);
    assert_eq!(zoom_progress_from_scale(1.5, 1.0, 4.0), 0.5);
    assert_eq!(zoom_progress_from_scale(2.0, 1.0, 4.0), 1.0);
    assert_eq!(zoom_progress_from_scale(4.0, 1.0, 4.0), 1.0);
    assert_eq!(zoom_progress_from_scale(0.5, 1.0, 4.0), 0.0);
    // `maxZoom` above `minZoom + 1` does not change the range (the homepage's 6× still saturates at 2×).
    assert_eq!(zoom_progress_from_scale(2.0, 1.0, 6.0), 1.0);
    assert_eq!(zoom_progress_from_scale(2.5, 2.0, 4.0), 0.5);
    // `maxZoom == minZoom` → the 0.01 floor.
    assert_close(zoom_progress_from_scale(2.005, 2.0, 2.0), 0.5, 1e-9);
    assert_close(zoom_progress_from_scale(2.02, 2.0, 2.0), 1.0, 1e-9);
}

/// GES-752: at rest the first publish writes `data-zoomed` off (`writtenZoomed` starts `null`) and leaves
/// the progress var alone; the second publish has nothing to say.
#[test]
fn ges_752_chrome_at_rest_writes_once() {
    let mut engine = engine_max(4.0);
    let first = engine.chrome(true);
    assert_eq!(first.zoomed, Some(false));
    assert_eq!(first.progress, None);
    assert_eq!(engine.chrome(true), ChromeOut::default());
}

/// GES-752: an inactive engine has no binding (its cleanup only unsubscribes); the DOM it wrote persists.
#[test]
fn ges_752_an_inactive_engine_publishes_nothing() {
    let mut engine = engine_max(4.0);
    assert_eq!(engine.chrome(false), ChromeOut::default());
    zoom_to(&mut engine, 2.0);
    assert_eq!(engine.chrome(false), ChromeOut::default());
    // Re-activation re-creates the binding, so the attribute is rewritten even though it is already on.
    let out = engine.chrome(true);
    assert_eq!(out.zoomed, Some(true));
    assert_eq!(out.progress, Some(Some(1.0)));
}

/// GES-752: on a discrete zoom-in the committed progress (1 at 2×) arms `data-zoomed` immediately while the
/// animated progress climbs from 0; the attribute is never removed during the tween.
#[test]
fn ges_752_a_discrete_zoom_in_arms_and_holds_data_zoomed() {
    let mut engine = engine_max(4.0);
    assert_eq!(engine.chrome(true).zoomed, Some(false));

    zoom_in(&mut engine);
    // t = 0: live scale 1 → p = 0, but the committed zoom 2 → pc = 1.
    let first = engine.chrome(true);
    assert_eq!(first.zoomed, Some(true));
    assert_eq!(first.progress, Some(Some(0.0)));

    let mut drive = Drive::new(engine);
    let mut last_progress = 0.0;
    let mut zoomed_changes = Vec::new();
    for _ in 0..600 {
        drive.tick();
        let out = drive.engine.chrome(true);
        if let Some(zoomed) = out.zoomed {
            zoomed_changes.push(zoomed);
        }
        if let Some(progress) = out.progress {
            last_progress = progress.unwrap_or(-1.0);
            assert!(
                (0.0..=1.0).contains(&last_progress),
                "progress {last_progress} out of range"
            );
        }
        if !drive.engine.wants_frame() {
            break;
        }
    }
    assert!(
        zoomed_changes.is_empty(),
        "data-zoomed stays on for the whole tween"
    );
    assert_eq!(last_progress, 1.0);
    assert_eq!(drive.engine.state().zoom, 2.0);
}

/// GES-752: on a discrete zoom-out the committed zoom is already 1 (so the host's `data-zoom` is gone), yet
/// `data-zoomed` must survive until the tween finishes and then be removed together with the progress var.
#[test]
fn ges_752_a_discrete_zoom_out_holds_data_zoomed_until_it_finishes() {
    let mut engine = engine_max(4.0);
    zoom_to(&mut engine, 2.0);
    assert_eq!(
        engine.chrome(true),
        ChromeOut {
            zoomed: Some(true),
            progress: Some(Some(1.0)),
        }
    );
    assert_eq!(engine.chrome(true), ChromeOut::default());

    zoom_out(&mut engine);
    // Committed target 1 at the start: the host attribute is dropped now…
    assert_eq!(engine.state().zoom, 1.0);
    assert!(!engine.view().data_zoom);
    // …the binding is re-created (GES-752), so it rewrites data-zoomed on the very next publish.
    let rebound = engine.chrome(true);
    assert_eq!(rebound.zoomed, Some(true));
    assert_eq!(rebound.progress, None);

    let mut drive = Drive::new(engine);
    let mut final_out = ChromeOut::default();
    for _ in 0..600 {
        drive.tick();
        final_out = drive.engine.chrome(true);
        if !drive.engine.wants_frame() {
            break;
        }
    }
    assert_eq!(final_out.zoomed, Some(false));
    assert_eq!(final_out.progress, Some(None));
    assert_eq!(drive.engine.state().zoom, 1.0);
    assert_eq!(drive.engine.chrome(true), ChromeOut::default());
}

/// GES-752: sub-min elastic states never show `data-zoomed`.
#[test]
fn ges_752_sub_min_elastic_states_never_show_data_zoomed() {
    let mut engine = engine_max(4.0);
    assert_eq!(engine.chrome(true).zoomed, Some(false));

    // An elastic overshoot below minZoom (Ctrl+wheel past the floor).
    let deps = engine.deps();
    engine
        .session_mut()
        .change_zoom(0.9, true, None, true, &deps);
    assert!(engine.state().zoom < 1.0);
    let out = engine.chrome(true);
    assert_ne!(out.zoomed, Some(true));
    assert_eq!(out.progress, None);
}

/// GES-752: the binding is re-created on every committed zoom change, which resets `holdZoomed` and makes
/// the next publish rewrite `data-zoomed` even when its value did not change.
#[test]
fn ges_752_a_committed_zoom_change_rewrites_data_zoomed() {
    let mut engine = engine_max(4.0);
    zoom_to(&mut engine, 2.0);
    assert_eq!(engine.chrome(true).zoomed, Some(true));
    assert_eq!(engine.chrome(true), ChromeOut::default());

    // 2 → 3 stays zoomed, but the commit changes the binding's dependency.
    zoom_to(&mut engine, 3.0);
    let out = engine.chrome(true);
    assert_eq!(
        out.zoomed,
        Some(true),
        "the attribute is rewritten on rebind"
    );
    // The progress var is read back from the DOM and both zooms saturate it at 1, so nothing is written.
    assert_eq!(out.progress, None);
}

// ----- active bridge and buttons (GES-753, GES-754, UI-402, UI-104) -----

/// UI-402/GES-754: the ZoomIn/ZoomOut disabled flags are `!canZoomIn`/`!canZoomOut` of the active engine's
/// committed state; a fresh slide re-enables ZoomIn and disables ZoomOut.
#[test]
fn ui_402_global_buttons_reflect_the_active_slide_at_1x_and_at_max() {
    let mut engine = engine_max(2.0);
    // At 1×: ZoomIn enabled, ZoomOut disabled.
    assert!(engine.state().can_zoom_in);
    assert!(!engine.state().can_zoom_out);

    // One step from 1× reaches maxZoom 2× with the default step of 2.
    zoom_in(&mut engine);
    assert!(!engine.state().can_zoom_in, "ZoomIn disabled at maxZoom");
    assert!(engine.state().can_zoom_out);

    // The next slide starts fresh at 1×.
    engine.on_active_index_change(1);
    assert!(engine.state().can_zoom_in);
    assert!(!engine.state().can_zoom_out);
    assert!(!engine.view().data_zoom);
}

/// UI-104 (homepage maxZoom 6): in 1→2→4→6, out 6→3→1.5→1, chaining on committed targets.
#[test]
fn ui_104_zoom_steps_chain_on_the_committed_target() {
    let mut engine = engine_max(6.0);
    let mut zoomed_in = Vec::new();
    for _ in 0..4 {
        zoom_in(&mut engine);
        zoomed_in.push(engine.state().zoom);
    }
    assert_eq!(zoomed_in, vec![2.0, 4.0, 6.0, 6.0]);

    let mut zoomed_out = Vec::new();
    for _ in 0..4 {
        zoom_out(&mut engine);
        zoomed_out.push(engine.state().zoom);
    }
    assert_eq!(zoomed_out, vec![3.0, 1.5, 1.0, 1.0]);
}

/// UI-104: `zoomIn` from below 1× snaps to exactly 1× instead of overshooting (`z < 1 && t > 1 → t = 1`).
#[test]
fn ui_104_zoom_in_from_below_one_lands_on_one() {
    let mut engine = engine_max(4.0);
    let pose = Pose::new(0.75, 0.0, 0.0);
    engine
        .session_mut()
        .controller_mut()
        .replace_pose(pose, None);
    assert_eq!(engine.state().zoom, 0.75);

    zoom_in(&mut engine);
    assert_eq!(engine.state().zoom, 1.0);
}

/// UI-105/UI-106 with reduced motion: the arrow-pan step is an instant hard-clamped 50 content px.
#[test]
fn ui_105_keyboard_pan_is_an_instant_step_under_reduced_motion() {
    let mut engine = ZoomEngine::new(0, ZoomProps::default(), true);
    engine.measure(&overflow_measure());
    zoom_to(&mut engine, 2.0);

    // ArrowRight → panBy(+d, 0): offsets *decrease*.
    let deps = engine.deps();
    engine.session_mut().pan_by(50.0, 0.0, &deps);
    assert_eq!(engine.session_mut().get_pose().offset_x, -50.0);
    assert_eq!(engine.session_mut().get_pose().offset_y, 0.0);

    // ArrowDown → panBy(0, +d).
    let deps = engine.deps();
    engine.session_mut().pan_by(0.0, 50.0, &deps);
    assert_eq!(engine.session_mut().get_pose().offset_y, -50.0);
    // No settle animation was started (ramka asserts the `animate` call count is unchanged).
    assert_eq!(phase(&mut engine), PosePhase::Idle);
}

/// UI-106: without reduced motion the pan is a friction coast that lands one `keyboardPanDistance` away, the
/// other axis untouched — inside ramka's window.
#[test]
fn ui_106_keyboard_pan_glides_one_content_space_step() {
    let mut engine = engine_max(4.0);
    zoom_to(&mut engine, 2.0);
    let deps = engine.deps();
    engine.session_mut().pan_by(50.0, 0.0, &deps);
    assert_eq!(phase(&mut engine), PosePhase::Settling);

    let mut drive = Drive::new(engine);
    drive.until_idle();
    let landed = drive.engine.session_mut().get_pose();
    // ramka: `offsetX > -56 && offsetX < -44`, `offsetY ≈ 0`.
    assert!(
        landed.offset_x > -56.0 && landed.offset_x < -44.0,
        "offset_x = {}",
        landed.offset_x
    );
    assert_close(landed.offset_y, 0.0, 1e-9);
    // The settle finish commits the landing pose (GES-750).
    assert_close(drive.engine.state().offset_x, landed.offset_x, 1e-9);
}

/// UI-106: pressing into the pan bound rubber-bands and springs back to it instead of sticking past it.
#[test]
fn ui_106_keyboard_pan_into_the_edge_settles_at_the_bound() {
    let mut engine = engine_max(4.0);
    zoom_to(&mut engine, 2.0);
    // Park on the right edge through the hard-clamped pan path (400 @ 2× in 400 → ±100).
    let deps = engine.deps();
    engine
        .session_mut()
        .change_offsets(200.0, 0.0, false, false, &deps);
    assert_eq!(engine.session_mut().get_pose().offset_x, -100.0);

    let deps = engine.deps();
    engine.session_mut().pan_by(50.0, 0.0, &deps);
    let mut drive = Drive::new(engine);
    drive.until_idle();
    assert_close(drive.engine.session_mut().get_pose().offset_x, -100.0, 1e-6);
}

// ----- ported lightbox.test.tsx "global zoom controls" (L/lightbox.test.tsx:6765-6887) -----

/// `global ZoomIn zooms the active slide and enables ZoomOut` (:6798-6808): the Content's `data-zoomed`
/// appears with the commit and ZoomOut becomes enabled.
#[test]
fn lightbox_global_zoom_in_zooms_the_active_slide_and_enables_zoom_out() {
    let mut engine = engine_max(4.0);
    assert_eq!(engine.chrome(true).zoomed, Some(false));

    zoom_in(&mut engine);
    assert_eq!(engine.chrome(true).zoomed, Some(true));
    assert!(engine.state().zoom > 1.0);
    assert!(engine.state().can_zoom_out);
}

/// `controls drive the active slide, not preloaded siblings` (:6810-6820).
#[test]
fn lightbox_controls_drive_the_active_slide_not_preloaded_siblings() {
    let mut active = engine_max(4.0);
    let preloaded = engine_max(4.0);
    zoom_in(&mut active);
    assert!(active.state().zoom > 1.0);
    assert_eq!(preloaded.state().zoom, 1.0);
}

/// `controls follow the active slide after navigation` (:6822-6832).
#[test]
fn lightbox_controls_follow_the_active_slide_after_navigation() {
    let mut zero = engine_max(4.0);
    let mut one = engine_max(4.0);
    zoom_in(&mut zero);
    assert!(zero.state().zoom > 1.0);

    zero.on_active_index_change(1);
    one.on_active_index_change(1);
    zoom_in(&mut one);

    assert!(one.state().zoom > 1.0);
    assert_eq!(zero.state().zoom, 1.0);
}

/// `ZoomOut returns the active slide to 1x and disables again` (:6854-6866).
#[test]
fn lightbox_zoom_out_returns_the_active_slide_to_one_and_disables_again() {
    let mut engine = engine_max(4.0);
    zoom_in(&mut engine);
    assert!(engine.view().data_zoom);
    assert_eq!(engine.chrome(true).zoomed, Some(true));

    zoom_out(&mut engine);
    let mut drive = Drive::new(engine);
    drive.until_idle();

    assert!(!drive.engine.view().data_zoom);
    assert!(!drive.engine.state().can_zoom_out);
    assert_eq!(drive.engine.state().zoom, 1.0);
}

/// `has the engine live afterwards` (L/zoom-engine-swap.test.tsx): with the fixture's explicit
/// `maxZoom={3}` the live engine steps 1 → 2 → 3 and reports `data-zoom`. The file's other cases
/// (Media/img/canvas staying mounted through the chunk swap) are React-mounting concerns with no core
/// counterpart and are SKIP.
#[test]
fn zoom_engine_swap_engine_is_live_and_steps_through_the_explicit_max_zoom() {
    let mut engine = engine_with(
        ZoomProps {
            max_zoom: Some(3.0),
            ..ZoomProps::default()
        },
        false,
    );
    assert!(!engine.view().data_zoom);

    zoom_in(&mut engine);
    let mut drive = Drive::new(engine);
    drive.until_idle();
    assert!(drive.engine.view().data_zoom);
    assert_eq!(drive.engine.state().zoom, 2.0);

    zoom_in(&mut drive.engine);
    assert_eq!(drive.engine.state().zoom, 3.0);
    assert!(!drive.engine.state().can_zoom_in);
}

// ----- haptics (GES-760) -----

/// GES-760: the session's haptic events are forwarded by the engine's frame step (a fresh perceptible
/// zoom snap-back).
#[test]
fn ges_760_haptic_events_pass_through_the_engine() {
    let mut engine = engine_max(4.0);
    // Ctrl+wheel past maxZoom → an elastic displayed zoom above the bound.
    let deps = engine.deps();
    engine
        .session_mut()
        .change_zoom(5.0, true, None, true, &deps);
    assert!(engine.state().zoom > 4.0);
    let deps = engine.deps();
    engine.session_mut().snap_to_bounds(&deps);

    let mut drive = Drive::new(engine);
    let events = drive.tick();
    assert!(events.contains(&EngineEvent::Haptic));
}
