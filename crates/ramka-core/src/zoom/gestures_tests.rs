//! Tests for `zoom::gestures`: ramka's own pointer/wheel/magnify sequences (L/lightbox.test.tsx
//! `describe('zoom')` / `elastic overscroll` cases and the `PullDismissLightbox` gesture cases), driven at
//! recogniser level with the same coordinates, timestamps and constants. Also the GES-V8 numbers.
//! Owner: **C-ZGEST**.
#![allow(clippy::float_cmp)]

use super::*;
use crate::input::{HitTarget, PointerPhase, ScrollPhase};
use crate::js::round_to;
use crate::types::{PointerKind, Pose};
use crate::zoom::session::{SessionEvent, StageLayout};

// ----- helpers -----

/// 400x400 stage/viewport over 400x400 content (the TS tests' `withViewport` stub).
fn layout400() -> StageLayout {
    let b = Rect::new(0.0, 0.0, 400.0, 400.0);
    StageLayout {
        stage: b,
        viewport: b,
        content_width: 400.0,
        content_height: 400.0,
    }
}

fn deps(max_zoom: f64) -> ZoomSessionDeps {
    ZoomSessionDeps {
        min_zoom: 1.0,
        max_zoom,
        reduced_motion: false,
        layout: Some(layout400()),
    }
}

fn hit() -> HitTarget {
    HitTarget {
        in_content: true,
        in_stage: true,
        has_stage: true,
        slides: true,
        zoom_wrapper: Some(0),
        zoom_host: Some(0),
        ..HitTarget::default()
    }
}

fn pointer(id: u32, kind: PointerKind, primary: bool, x: f64, y: f64, t: Ms) -> PointerInput {
    PointerInput {
        phase: PointerPhase::Down,
        id,
        kind,
        is_primary: primary,
        button: 0,
        x,
        y,
        t,
        target: hit(),
    }
}

fn wheel_input(dx: f64, dy: f64, ctrl: bool, x: f64, y: f64, t: Ms) -> WheelInput {
    WheelInput {
        delta_x: dx,
        delta_y: dy,
        delta_mode: 0,
        ctrl,
        meta: false,
        phase: ScrollPhase::Unknown,
        precise: true,
        x,
        y,
        t,
        target: hit(),
    }
}

/// One recogniser + session + ctx, driven like the hook's listeners + the core's frame loop.
struct Rig {
    g: ZoomGestures,
    s: ZoomSession,
    c: GestureCtx,
    frame: u64,
    now: Ms,
}

impl Rig {
    fn new() -> Self {
        Self::with_max_zoom(4.0)
    }

    fn with_max_zoom(max_zoom: f64) -> Self {
        Rig {
            g: ZoomGestures::new(),
            s: ZoomSession::new(1.0, false),
            c: GestureCtx {
                locked: false,
                pulling: false,
                pull_active: false,
                host_rect: Rect::new(0.0, 0.0, 400.0, 400.0),
                zoom_step: 2.0,
                double_click_delay: 300.0,
                scroll_to_zoom: false,
                wheel_sensitivity: 100.0,
                has_gesture_events: false,
                touch_double_tap_delay_frames: 0,
                deps: deps(max_zoom),
            },
            frame: 0,
            now: 0.0,
        }
    }

    fn zoom(&self) -> f64 {
        self.s.get_zoom()
    }

    fn pose(&self) -> Pose {
        self.s.get_pose()
    }

    /// `ref.current!.zoomTo(z, { rapid: true })`.
    fn zoom_rapid(&mut self, z: f64) {
        self.s.zoom_to(z, true, None, &self.c.deps);
    }

    fn down(
        &mut self,
        id: u32,
        kind: PointerKind,
        primary: bool,
        x: f64,
        y: f64,
        t: Ms,
    ) -> Propagation {
        let ev = pointer(id, kind, primary, x, y, t);
        self.g.pointer_down(&ev, &mut self.s, &self.c)
    }

    fn down_touch(&mut self, id: u32, primary: bool, x: f64, y: f64, t: Ms) -> Propagation {
        self.down(id, PointerKind::Touch, primary, x, y, t)
    }

    fn mv(&mut self, id: u32, kind: PointerKind, x: f64, y: f64, t: Ms) -> Propagation {
        let mut ev = pointer(id, kind, false, x, y, t);
        ev.phase = PointerPhase::Move;
        self.g.pointer_move(&ev, &mut self.s, &self.c)
    }

    fn mv_touch(&mut self, id: u32, x: f64, y: f64, t: Ms) -> Propagation {
        self.mv(id, PointerKind::Touch, x, y, t)
    }

    fn up(&mut self, id: u32, kind: PointerKind, x: f64, y: f64, t: Ms) {
        let mut ev = pointer(id, kind, false, x, y, t);
        ev.phase = PointerPhase::Up;
        self.g.pointer_up(&ev, &mut self.s, &self.c);
    }

    fn up_touch(&mut self, id: u32, x: f64, y: f64, t: Ms) {
        self.up(id, PointerKind::Touch, x, y, t);
    }

    fn wheel(&mut self, dx: f64, dy: f64, ctrl: bool, x: f64, y: f64, t: Ms) -> Propagation {
        let ev = wheel_input(dx, dy, ctrl, x, y, t);
        self.g.wheel(&ev, &mut self.s, &self.c)
    }

    fn magnify(
        &mut self,
        phase: MagnifyPhase,
        scale: Option<f64>,
        x: f64,
        y: f64,
        t: Ms,
    ) -> Propagation {
        let ev = MagnifyInput {
            phase,
            scale,
            x,
            y,
            t,
            target: hit(),
        };
        self.g.magnify(&ev, &mut self.s, &self.c)
    }

    /// One `frame()`: zoom session rAF/finish work, then the gestures' timers, then deferred jobs.
    fn tick(&mut self, dt: f64) {
        self.frame += 1;
        self.now += dt;
        let fc = FrameClock {
            frame: self.frame,
            now: self.now,
        };
        let events = self.s.on_frame(fc, &self.c.deps);
        self.g.on_frame(fc, &mut self.s, &self.c);
        for ev in events {
            if let SessionEvent::RunDeferred(job) = ev {
                self.g.run_deferred(job, &mut self.s, &self.c);
            }
        }
    }

    fn pump_to(&mut self, target: Ms) {
        let mut guard = 0;
        while self.now + 1e-9 < target {
            guard += 1;
            assert!(guard < 100_000, "frame pump did not reach {target}");
            let dt = if target - self.now > 16.0 {
                16.0
            } else {
                target - self.now
            };
            self.tick(dt);
        }
    }

    fn pump(&mut self, ms: f64) {
        let target = self.now + ms;
        self.pump_to(target);
    }
}

fn assert_close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "expected {a} ~= {b}");
}

// ----- GES-621 double-tap / double-click -----

/// L/lightbox.test.tsx:7298-7323 ("still double-tap-zooms when the second touch is a genuine tap"):
/// timeStamps 0 / 10 / 120 / 130, 2 px apart.
#[test]
fn ges_621_double_tap_commits_on_the_second_pointerup() {
    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.up_touch(1, 200.0, 200.0, 10.0);
    r.down_touch(2, true, 202.0, 201.0, 120.0);
    // Armed on the second down, not committed.
    assert!(r.g.pending_double_tap);
    assert_close(r.zoom(), 1.0);
    r.up_touch(2, 202.0, 201.0, 130.0);

    assert_close(r.zoom(), 2.0); // min(zoomStep 2, maxZoom 4)
    // Focal (2, 1) at 1x -> offsets (2/2 - 2/1, 1/2 - 1/1).
    assert_close(r.pose().offset_x, -1.0);
    assert_close(r.pose().offset_y, -0.5);
    // `data-zooming` in flight (GES-600).
    assert!(r.g.zooming());
}

/// L/lightbox.test.tsx:7273-7296 ("does not double-tap-zoom when the second touch is a swipe near the
/// first tap"): the armed second contact moves, so the up never commits.
#[test]
fn ges_621_second_contact_swipe_does_not_zoom() {
    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.up_touch(1, 200.0, 200.0, 10.0);
    r.down_touch(2, true, 210.0, 205.0, 120.0);
    r.mv_touch(2, 260.0, 305.0, 130.0);
    r.up_touch(2, 260.0, 305.0, 140.0);

    assert_close(r.zoom(), 1.0);
}

/// GES-621: the delay is `t − lastPointerDown < doubleClickDelay` (300 ms), strict.
#[test]
fn ges_621_double_click_delay_is_strict() {
    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.up_touch(1, 200.0, 200.0, 10.0);
    r.down_touch(2, true, 200.0, 200.0, 300.0);
    r.up_touch(2, 200.0, 200.0, 310.0);
    assert_close(r.zoom(), 1.0);

    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.up_touch(1, 200.0, 200.0, 10.0);
    r.down_touch(2, true, 200.0, 200.0, 299.0);
    r.up_touch(2, 200.0, 200.0, 300.0);
    assert_close(r.zoom(), 2.0);
}

/// GES-621: `tapDist < DOUBLE_TAP_DISTANCE` (50 px) from the first tap's **up** position.
#[test]
fn ges_621_double_tap_distance_is_strict() {
    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.up_touch(1, 200.0, 200.0, 10.0);
    r.down_touch(2, true, 250.0, 200.0, 120.0);
    r.up_touch(2, 250.0, 200.0, 130.0);
    assert_close(r.zoom(), 1.0);

    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.up_touch(1, 200.0, 200.0, 10.0);
    r.down_touch(2, true, 249.0, 200.0, 120.0);
    r.up_touch(2, 249.0, 200.0, 130.0);
    assert_close(r.zoom(), 2.0);
}

/// GES-621: a tap that was part of a pinch never counts (`wasPinch`).
#[test]
fn ges_621_pinch_disqualifies_the_second_tap() {
    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.up_touch(1, 200.0, 200.0, 10.0);
    // Second contact pairs with a third finger: a pinch, not a tap.
    r.down_touch(2, true, 210.0, 200.0, 120.0);
    r.down_touch(3, false, 300.0, 200.0, 130.0);
    r.mv_touch(2, 150.0, 200.0, 140.0);
    r.mv_touch(3, 350.0, 200.0, 150.0);
    r.up_touch(2, 150.0, 200.0, 160.0);
    r.up_touch(3, 350.0, 200.0, 170.0);
    // The pinch zoomed (span 90 -> 200), so the toggle did not fire.
    assert!(r.zoom() > 1.0);
    assert!(r.zoom() < 4.0);
}

/// L/lightbox.test.tsx:7325-7408 ("queues a follow-up double-tap until the in-flight zoom WAAPI
/// settles"): 0/10, 120/130, 180/190, 250/260.
#[test]
fn ges_621_queues_a_follow_up_double_tap_until_the_animation_settles() {
    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.up_touch(1, 200.0, 200.0, 10.0);
    r.down_touch(2, true, 202.0, 201.0, 120.0);
    r.up_touch(2, 202.0, 201.0, 130.0);
    let after_double_tap = r.zoom();
    assert_close(after_double_tap, 2.0);
    assert!(r.s.is_discrete());

    // Rapid third/fourth taps while the animation plays: queued, not applied.
    r.down_touch(3, true, 200.0, 200.0, 180.0);
    r.up_touch(3, 200.0, 200.0, 190.0);
    r.down_touch(4, true, 201.0, 200.0, 250.0);
    r.up_touch(4, 201.0, 200.0, 260.0);
    assert_close(r.zoom(), after_double_tap);

    // On settle the queued double-tap runs and zooms back out to minZoom.
    r.pump(400.0);
    assert_close(r.zoom(), 1.0);
}

/// L/lightbox.test.tsx:7517-7560 ("clears data-zooming after a double-tap reset so the next
/// pull-to-dismiss works"): the flag clears 350 ms after the commit.
#[test]
fn ges_600_data_zooming_clears_350ms_after_the_double_tap() {
    let mut r = Rig::new();
    r.zoom_rapid(2.0);
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.up_touch(1, 200.0, 200.0, 10.0);
    r.down_touch(2, true, 202.0, 201.0, 120.0);
    r.up_touch(2, 202.0, 201.0, 130.0);
    assert_close(r.zoom(), 1.0);
    assert!(r.g.zooming());
    // The removal is scheduled 350 ms after the commit (t = 130).
    assert_eq!(r.g.next_deadline(), Some(480.0));

    r.pump_to(479.0);
    assert!(r.g.zooming());
    r.pump_to(480.0);
    assert!(!r.g.zooming());
    assert_eq!(r.g.next_deadline(), None);
}

/// L/use-zoom-gestures.ts:270-279 quirk: the `active === false` branch does NOT `clearTimeout` —
/// it overwrites `zoomingTimerRef` — so a second scheduled removal never moves the first deadline.
#[test]
fn ges_600_second_set_zooming_false_does_not_postpone_the_first_clear() {
    let mut r = Rig::new();
    r.zoom_rapid(2.0);
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.up_touch(1, 200.0, 200.0, 10.0);
    r.down_touch(2, true, 202.0, 201.0, 120.0);
    r.up_touch(2, 202.0, 201.0, 130.0);
    // The double-tap reset commits at t=130 -> first removal due 480.
    assert_eq!(r.g.next_deadline(), Some(480.0));

    // A stationary tap released at t=260 arms a second removal (due 610) without moving the first.
    r.down_touch(3, true, 200.0, 200.0, 200.0);
    r.up_touch(3, 200.0, 200.0, 260.0);
    assert!(r.g.zooming());

    r.pump_to(479.0);
    assert!(r.g.zooming());
    r.pump_to(480.0);
    // The flag clears at the first deadline, not at 260 + 350.
    assert!(!r.g.zooming());
    // ramka keeps the overwritten timeout running; it fires at its own deadline.
    assert_eq!(r.g.next_deadline(), Some(610.0));
    r.pump_to(610.0);
    assert!(!r.g.zooming());
}

/// L/use-zoom-gestures.ts:273-276 second-order quirk: a stale clear still nulls `zoomingTimerRef`,
/// so the newer timeout can no longer be cancelled and removes `data-zooming` mid-zoom.
#[test]
fn ges_600_a_stale_clear_removes_data_zooming_mid_zoom() {
    let mut r = Rig::new();
    r.zoom_rapid(2.0);
    // Double-tap reset commits at t=130 (clear A due 480).
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.up_touch(1, 200.0, 200.0, 10.0);
    r.down_touch(2, true, 202.0, 201.0, 120.0);
    r.up_touch(2, 202.0, 201.0, 130.0);
    // A release at t=260 overwrites the ref with clear B (due 610).
    r.down_touch(3, true, 200.0, 200.0, 200.0);
    r.up_touch(3, 200.0, 200.0, 260.0);

    // A fires at 480 and nulls the ref, leaving B uncancellable.
    r.pump_to(480.0);
    assert!(!r.g.zooming());

    // A new double-tap commits a 300 ms discrete zoom at t=580 (clear C due 930).
    r.down_touch(4, true, 200.0, 200.0, 500.0);
    r.up_touch(4, 200.0, 200.0, 510.0);
    r.down_touch(5, true, 201.0, 200.0, 570.0);
    r.up_touch(5, 201.0, 200.0, 580.0);
    assert!(r.g.zooming());
    assert_eq!(r.g.next_deadline(), Some(610.0));

    // B removes `data-zooming` at 610 while the zoom animation (580..880) is still running.
    r.pump_to(610.0);
    assert!(!r.g.zooming());
    assert_close(r.zoom(), 2.0);
}

/// GES-V8: double-tap at a corner at 1x with maxZoom 6 -> target min(2, 6) = 2 about that point.
#[test]
fn ges_v8_corner_double_tap_zooms_2_about_the_tapped_point() {
    let mut r = Rig::with_max_zoom(6.0);
    r.down_touch(1, true, 350.0, 350.0, 0.0);
    r.up_touch(1, 350.0, 350.0, 10.0);
    r.down_touch(2, true, 350.0, 350.0, 120.0);
    r.up_touch(2, 350.0, 350.0, 130.0);

    assert_close(r.zoom(), 2.0);
    // focal (150, 150): 0 + 150/2 - 150/1 = -75, inside the +-100 range at 2x.
    assert_close(r.pose().offset_x, -75.0);
    assert_close(r.pose().offset_y, -75.0);
}

// ----- GES-610 / 611 / 612 pinch -----

/// L/lightbox.test.tsx:5608-5645 ("composes two-finger pan with pinch scale in one gesture"):
/// span 80 -> 160 with the midpoint +40 px right, at 2x -> zoom 4, offsetX 10.
#[test]
fn ges_611_612_pinch_composes_scale_and_centroid_pan() {
    let mut r = Rig::new();
    r.zoom_rapid(2.0);
    r.down_touch(1, true, 160.0, 200.0, 0.0);
    r.down_touch(2, false, 240.0, 200.0, 0.0);
    let origin = r.g.pinch_state.expect("pinch armed");
    assert_close(origin.initial_distance, 80.0);
    assert_close(origin.initial_zoom, 2.0);
    assert_close(origin.origin_cx, 0.0);
    assert_close(origin.origin_cy, 0.0);
    assert!(!origin.zoom_engaged);

    r.mv_touch(1, 160.0, 200.0, 10.0);
    r.mv_touch(2, 320.0, 200.0, 20.0);

    assert_close(r.zoom(), 4.0);
    // origin centroid 0 at 2x; current centroid +40 at 4x -> +10 offset.
    assert_close(r.pose().offset_x, 10.0);
    assert_close(r.pose().offset_y, 0.0);
    // A decisive pinch keeps the contact baseline (fast spreads are not discarded).
    assert_close(r.g.pinch_state.expect("still armed").initial_distance, 80.0);
}

/// L/lightbox.test.tsx:5672-5723 ("does not zoom from finger-span jitter during a two-finger pan"):
/// two fingers translating +8 px each per sample, span drifting 80 -> 92, must not scale.
#[test]
fn ges_612_finger_span_jitter_during_a_two_finger_pan_does_not_zoom() {
    let mut r = Rig::new();
    r.zoom_rapid(2.0);
    r.down_touch(1, true, 160.0, 200.0, 0.0);
    r.down_touch(2, false, 240.0, 200.0, 0.0);
    let mut t = 10.0;
    for (x1, x2) in [
        (168.0, 248.0),
        (176.0, 256.0),
        (184.0, 264.0),
        (192.0, 272.0),
        (200.0, 280.0),
        (208.0, 300.0),
    ] {
        r.mv_touch(1, x1, 200.0, t);
        r.mv_touch(2, x2, 200.0, t + 1.0);
        t += 10.0;
    }

    assert_close(r.zoom(), 2.0);
    assert!(r.pose().offset_x > 20.0);
}

/// L/lightbox.test.tsx:5421-5485 ("hands off to pan on the remaining finger after pinch 2→1
/// (rebase then pan)"). GES-620 / GES-510.
#[test]
fn ges_620_pinch_to_one_finger_rebases_then_pans() {
    let mut r = Rig::new();
    r.down_touch(1, true, 150.0, 200.0, 0.0);
    r.down_touch(2, false, 250.0, 200.0, 0.0);
    r.mv_touch(1, 100.0, 200.0, 10.0);
    r.mv_touch(2, 300.0, 200.0, 20.0);
    assert_close(r.zoom(), 2.0); // span 100 -> 200 at 1x
    let zoomed_offsets = r.pose();
    assert_close(zoomed_offsets.offset_x, 0.0);
    assert_close(zoomed_offsets.offset_y, 0.0);

    // Lift finger 1: the first remaining move rebases (no pan jump).
    r.up_touch(1, 100.0, 200.0, 30.0);
    assert!(r.g.rebase_pan_after_pinch);
    r.mv_touch(2, 310.0, 210.0, 40.0);
    assert_close(r.pose().offset_x, zoomed_offsets.offset_x);
    assert_close(r.pose().offset_y, zoomed_offsets.offset_y);
    assert!(!r.g.rebase_pan_after_pinch);

    // Further moves with the remaining finger pan: (310 - 360)/2, (210 - 240)/2.
    r.mv_touch(2, 360.0, 240.0, 50.0);
    assert_close(r.pose().offset_x, 25.0);
    assert_close(r.pose().offset_y, 15.0);
}

/// L/lightbox.test.tsx:7460-7515 ("data-zoomed stays off during under-min snap-back"): a two-finger
/// pinch-in to span 20 at 1x -> elastic 0.84, released back to 1.
#[test]
fn ges_620_two_finger_release_snaps_an_under_min_pinch_back() {
    let mut r = Rig::new();
    r.down_touch(1, true, 150.0, 200.0, 0.0);
    r.down_touch(2, false, 250.0, 200.0, 0.0);
    r.mv_touch(1, 190.0, 200.0, 10.0);
    r.mv_touch(2, 210.0, 200.0, 20.0);
    // 1 * 20/100 = 0.2, elastic 20 % -> 1 - 0.8*0.2.
    assert_close(r.zoom(), 0.84);
    assert!(r.zoom() < 1.0);

    r.up_touch(1, 190.0, 200.0, 30.0);
    r.up_touch(2, 210.0, 200.0, 40.0);
    r.pump(1000.0);
    assert_close(r.zoom(), 1.0);
}

/// GES-612: the pinch baseline is overwritten on the engaging frame, so the following spread is
/// measured from the gate-shifted baseline (no pop, no discarded motion).
#[test]
fn ges_612_pinch_engage_shifts_the_baseline_by_the_gate() {
    let mut r = Rig::new();
    r.zoom_rapid(2.0);
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.down_touch(2, false, 300.0, 200.0, 0.0);
    // +12 px spread engages (decisive pinch: gate 10, baseline 100).
    r.mv_touch(1, 194.0, 200.0, 10.0);
    r.mv_touch(2, 306.0, 200.0, 20.0);
    assert_close(r.zoom(), 2.0 * 112.0 / 100.0);
    // Now shrink the span to 106: measured from the 100 baseline, not from 112.
    r.mv_touch(2, 300.0, 200.0, 30.0);
    assert_close(r.zoom(), round_to(2.0 * 106.0 / 100.0, 5));
}

/// GES-612 step 3: at 1x a finger that travels > 10 px drops tracking, so a second finger can never
/// pair into a pinch mid-swipe. The 10 px boundary itself keeps the candidate.
#[test]
fn ges_612_one_x_swipe_drops_tracking_but_10px_keeps_the_tap() {
    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.mv_touch(1, 210.0, 200.0, 10.0);
    assert_eq!(r.g.pointers.len(), 1);
    assert!(r.g.tap_candidate);
    r.mv_touch(1, 210.5, 200.0, 20.0);
    assert!(r.g.pointers.is_empty());
    assert!(!r.g.tap_candidate);
    assert_eq!(r.zoom(), 1.0);

    // L/lightbox.test.tsx:7240-7271 ("does not zoom from a lone finger after a stale captured
    // pointer"): the ghost is dropped by the primary-touch rule, the flick never pinches.
    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.down_touch(2, true, 210.0, 210.0, 10.0);
    r.mv_touch(2, 280.0, 320.0, 20.0);
    assert_close(r.zoom(), 1.0);
    assert!(r.g.pinch_state.is_none());
}

/// GES-610 step 5: pointers older than 500 ms are ghosts; exactly 500 ms is not stale.
#[test]
fn ges_610_stale_tracked_pointers_are_dropped_after_500ms() {
    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.down_touch(2, false, 260.0, 200.0, 499.0);
    assert_eq!(r.g.pointers.len(), 2);
    assert!(r.g.pinch_state.is_some());

    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.down_touch(2, false, 260.0, 200.0, 501.0);
    assert_eq!(r.g.pointers.len(), 1);
    assert!(r.g.pinch_state.is_none());
}

/// GES-611: `initialDistance = max(distance(p0, p1), 1)` — coincident fingers still divide by 1.
#[test]
fn ges_611_pinch_origin_distance_is_floored_at_one() {
    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.down_touch(2, false, 200.0, 200.0, 0.0);
    let origin = r.g.pinch_state.expect("pinch armed");
    assert_close(origin.initial_distance, 1.0);
    assert_close(origin.initial_zoom, 1.0);
}

// ----- GES-610 / 640 gates -----

/// GES-610 step 1: locked aborts the interaction and tracks nothing.
#[test]
fn ges_610_locked_pointer_down_aborts() {
    let mut r = Rig::new();
    r.zoom_rapid(2.0);
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    assert_eq!(r.g.pointers.len(), 1);

    r.c.locked = true;
    let p = r.down_touch(2, true, 210.0, 200.0, 10.0);
    assert!(!p.stop);
    assert!(r.g.pointers.is_empty());
    assert!(r.g.pinch_state.is_none());
}

/// GES-610 step 2: a secondary mouse button, or a press outside the zoom wrapper, is ignored without
/// aborting anything.
#[test]
fn ges_610_secondary_mouse_button_and_outside_wrapper_are_ignored() {
    let mut r = Rig::new();
    let p = r.down(1, PointerKind::Mouse, true, 200.0, 200.0, 0.0);
    assert!(!p.stop && !p.prevent_default);
    assert_eq!(r.g.pointers.len(), 1);

    let mut ev = pointer(2, PointerKind::Mouse, true, 210.0, 210.0, 10.0);
    ev.button = 2;
    let p = r.g.pointer_down(&ev, &mut r.s, &r.c);
    assert!(!p.stop);
    assert_eq!(r.g.pointers.len(), 1);

    let mut ev = pointer(3, PointerKind::Touch, true, 210.0, 210.0, 20.0);
    ev.target.zoom_wrapper = None;
    let p = r.g.pointer_down(&ev, &mut r.s, &r.c);
    assert!(!p.stop);
    assert_eq!(r.g.pointers.len(), 1);
}

/// GES-610 step 3 / GES-601: `data-pulling` aborts and clears every tracking flag.
#[test]
fn ges_610_pulling_pointer_down_aborts() {
    let mut r = Rig::new();
    r.zoom_rapid(2.0);
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.g.last_was_tap = true;
    r.g.last_tap_pos = Some(Point::new(200.0, 200.0));

    r.c.pulling = true;
    r.down_touch(2, true, 200.0, 200.0, 10.0);
    assert!(r.g.pointers.is_empty());
    assert!(!r.g.last_was_tap);
    assert_eq!(r.g.last_tap_pos, None);
    assert_eq!(r.g.last_pointer_down, 0.0);
}

/// GES-640: the wheel is ignored while the carousel is locked.
#[test]
fn ges_640_locked_wheel_is_ignored() {
    let mut r = Rig::new();
    r.zoom_rapid(2.0);
    r.c.locked = true;
    let p = r.wheel(0.0, -100.0, true, 200.0, 200.0, 0.0);
    assert!(!p.stop && !p.prevent_default);
    assert_close(r.zoom(), 2.0);
}

/// GES-601: abort mid-overshoot clears the pinch, drops `data-zooming` and snaps the zoom home.
#[test]
fn ges_601_abort_snaps_an_out_of_bounds_pinch() {
    let mut r = Rig::new();
    r.zoom_rapid(4.0);
    r.down_touch(1, true, 150.0, 200.0, 0.0);
    r.down_touch(2, false, 250.0, 200.0, 0.0);
    assert!(r.g.zooming());
    // Span 100 -> 300 at 4x: 4 * 3 = 12, elastic 20 % past maxZoom -> 4 + 8*0.2.
    r.mv_touch(1, 50.0, 200.0, 10.0);
    r.mv_touch(2, 350.0, 200.0, 20.0);
    assert_close(r.zoom(), 5.6);

    r.c.locked = true;
    r.mv_touch(2, 311.0, 200.0, 30.0);
    assert!(r.g.pointers.is_empty());
    assert!(r.g.pinch_state.is_none());
    assert!(!r.s.dragging());
    // The 350 ms clear is armed from the abort time.
    assert_eq!(r.g.next_deadline(), Some(380.0));
    r.pump(1000.0);
    assert_close(r.zoom(), 4.0);
}

// ----- GES-620 dedupe -----

/// GES-620: an up for a pointer that is not tracked is ignored (element + document delivery).
#[test]
fn ges_620_untracked_pointer_up_is_ignored() {
    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.up_touch(99, 200.0, 200.0, 10.0);
    assert_eq!(r.g.pointers.len(), 1);
    assert!(r.g.tap_candidate);
}

// ----- GES-630 physical Control -----

/// L/lightbox.test.tsx:6400-6490: physical Ctrl+wheel hard-clamps; releasing Control restores the
/// trackpad rubber band; window blur clears the flag.
#[test]
fn ges_630_physical_ctrl_hard_clamps_and_blur_clears_it() {
    let mut r = Rig::new();
    r.zoom_rapid(4.0);
    r.g.physical_ctrl(true);
    r.wheel(0.0, -100.0, true, 200.0, 200.0, 0.0);
    assert_close(r.zoom(), 4.0); // scaleZoom(4, 100, 100) = 8 -> clamp
    assert_eq!(r.g.next_deadline(), None); // no wheel-pinch session, no snap timer

    r.g.physical_ctrl(false);
    r.wheel(0.0, -100.0, true, 200.0, 200.0, 10.0);
    assert_close(r.zoom(), 4.8); // elasticClamp(8, 1, 4)

    r.g.physical_ctrl(true);
    r.g.window_blur();
    r.wheel(0.0, -100.0, true, 200.0, 200.0, 20.0);
    assert!(r.zoom() > 4.0);
}

// ----- GES-631 wheel -----

/// L/lightbox.test.tsx:6242-6265 ("ctrl+wheel (Chrome/FF trackpad pinch) rubber-bands past maxZoom").
#[test]
fn ges_631_trackpad_pinch_rubber_bands_past_max_zoom() {
    let mut r = Rig::new();
    r.zoom_rapid(4.0);
    let p = r.wheel(0.0, -100.0, true, 200.0, 200.0, 0.0);

    assert!(p.stop && p.prevent_default);
    assert_close(r.zoom(), 4.8);
    // The 120 ms lift timer.
    assert_eq!(r.g.next_deadline(), Some(120.0));
}

/// L/lightbox.test.tsx:6267-6296 ("ctrl+wheel rubber-band accumulates unconstrained scale across
/// events"): 4 -> 6 -> 9 unconstrained, displayed 4.8 then 5.0.
#[test]
fn ges_631_trackpad_pinch_accumulates_unconstrained_scale() {
    let mut r = Rig::new();
    r.zoom_rapid(4.0);
    r.wheel(0.0, -50.0, true, 200.0, 200.0, 0.0);
    assert_close(r.zoom(), 4.4);
    r.wheel(0.0, -50.0, true, 200.0, 200.0, 20.0);
    assert_close(r.zoom(), 5.0);
    assert_eq!(r.g.next_deadline(), Some(140.0));
}

/// L/lightbox.test.tsx:6298-6328 ("ctrl+wheel snaps back to maxZoom after the pinch stream goes
/// idle"): WHEEL_PINCH_END_MS after the last sample.
#[test]
fn ges_631_trackpad_pinch_snaps_back_after_120ms_of_idle() {
    let mut r = Rig::new();
    r.zoom_rapid(4.0);
    r.wheel(0.0, -100.0, true, 200.0, 200.0, 0.0);
    assert!(r.zoom() > 4.0);

    r.pump_to(119.0);
    assert!(r.zoom() > 4.0);
    r.pump_to(120.0);
    r.pump(1000.0);
    assert_close(r.zoom(), 4.0);
}

/// L/lightbox.test.tsx:6368-6398 ("ctrl+wheel rubber-bands below minZoom and snaps back on idle").
#[test]
fn ges_631_trackpad_pinch_rubber_bands_below_min_zoom() {
    let mut r = Rig::new();
    r.wheel(0.0, 100.0, true, 200.0, 200.0, 0.0);
    assert_close(r.zoom(), 0.9); // elasticClamp(0.5, 1, 4)
    assert!(r.zoom() < 1.0);

    r.pump_to(120.0);
    r.pump(1000.0);
    assert_close(r.zoom(), 1.0);
}

/// L/lightbox.test.tsx:6108-6150 ("wheel pan is screen-space 1:1 — deltas divide by zoom").
#[test]
fn ges_631_wheel_pan_divides_deltas_by_zoom() {
    let mut r = Rig::new();
    r.zoom_rapid(2.0);
    let p = r.wheel(40.0, 30.0, false, 200.0, 200.0, 0.0);
    assert!(p.stop && p.prevent_default);
    assert_close(r.pose().offset_x, -20.0);
    assert_close(r.pose().offset_y, -15.0);

    r.zoom_rapid(4.0);
    r.wheel(40.0, 0.0, false, 200.0, 200.0, 10.0);
    assert_close(r.pose().offset_x, -30.0);
    assert_close(r.pose().offset_y, -15.0);
}

/// L/lightbox.test.tsx:6035-6105 ("swallows wheel zoom and wheel pan while a discrete zoom WAAPI is
/// in flight").
#[test]
fn ges_631_wheel_is_swallowed_during_a_discrete_zoom() {
    let mut r = Rig::new();
    r.zoom_rapid(2.0);
    r.s.zoom_to(4.0, false, None, &r.c.deps); // non-rapid -> discrete animation
    assert!(r.s.is_discrete());

    let p = r.wheel(0.0, 40.0, true, 200.0, 200.0, 0.0);
    assert!(p.stop && p.prevent_default);
    assert_close(r.zoom(), 4.0);

    let p = r.wheel(30.0, 30.0, true, 200.0, 200.0, 10.0);
    assert!(p.stop && p.prevent_default);
    assert_close(r.pose().offset_x, 0.0);
    assert_close(r.pose().offset_y, 0.0);
}

/// GES-632: with Safari gesture events the wheel listener is passive at 1x without `scrollToZoom`, so
/// a ctrl+wheel that zooms does not prevent the native scroll of that event.
#[test]
fn ges_632_passive_wheel_at_one_x_does_not_prevent_default() {
    let mut r = Rig::new();
    r.c.has_gesture_events = true;
    let p = r.wheel(0.0, -100.0, true, 200.0, 200.0, 0.0);
    assert!(!p.prevent_default);
    assert!(p.stop);
    assert_close(r.zoom(), 2.0);

    // Zoomed: the listener is non-passive, so the same wheel consumes natively too.
    r.zoom_rapid(2.0);
    let p = r.wheel(0.0, -100.0, true, 200.0, 200.0, 10.0);
    assert!(p.prevent_default);
}

/// GES-632: `scrollToZoom` makes the WebKit wheel listener non-passive at 1x, and a wheel that is not
/// vertical is left to the carousel.
#[test]
fn ges_632_scroll_to_zoom_is_non_passive_and_horizontal_wheels_fall_through() {
    let mut r = Rig::new();
    r.c.has_gesture_events = true;
    r.c.scroll_to_zoom = true;
    let p = r.wheel(0.0, -100.0, false, 200.0, 200.0, 0.0);
    assert!(p.stop && p.prevent_default);
    assert_close(r.zoom(), 2.0);

    r.zoom_rapid(2.0);
    r.c.scroll_to_zoom = false;
    let p = r.wheel(120.0, 40.0, false, 200.0, 200.0, 10.0);
    // Zoomed: swallowed (preventDefault) but no pan (|dx| >= |dy| skips the zoom branch, then
    // `zoom > 1` pans with the raw deltas / zoom).
    assert!(p.prevent_default);
    assert_close(r.pose().offset_x, -60.0);
}

// ----- GES-633 Safari magnify path -----

/// L/use-zoom-gestures.ts:1024-1078: begin seeds from the inverse elastic clamp, change applies
/// `initialZoom * scale` with overscroll, end snaps to bounds.
#[test]
fn ges_633_magnify_scales_from_the_inverse_elastic_seed() {
    let mut r = Rig::new();
    r.c.has_gesture_events = true;
    r.zoom_rapid(2.0);

    let p = r.magnify(MagnifyPhase::Begin, Some(1.0), 200.0, 200.0, 0.0);
    assert!(p.prevent_default);
    assert!(r.g.gesture_active);
    assert_close(r.g.initial_zoom, 2.0);

    let p = r.magnify(MagnifyPhase::Change, Some(2.0), 200.0, 200.0, 10.0);
    assert!(p.prevent_default);
    assert_close(r.zoom(), 4.0);

    let p = r.magnify(MagnifyPhase::End, Some(2.0), 200.0, 200.0, 20.0);
    assert!(p.prevent_default);
    assert!(!r.g.gesture_active);
    assert_close(r.zoom(), 4.0);
}

/// GES-633: the gesture is suppressed (but still prevented natively) while the carousel is locked.
#[test]
fn ges_633_locked_magnify_stays_inactive() {
    let mut r = Rig::new();
    r.c.has_gesture_events = true;
    r.c.locked = true;

    let p = r.magnify(MagnifyPhase::Begin, Some(1.0), 200.0, 200.0, 0.0);
    assert!(p.prevent_default);
    assert!(!r.g.gesture_active);

    let p = r.magnify(MagnifyPhase::Change, Some(2.0), 200.0, 200.0, 10.0);
    assert!(p.prevent_default);
    assert_close(r.zoom(), 1.0);

    let p = r.magnify(MagnifyPhase::End, Some(2.0), 200.0, 200.0, 20.0);
    assert!(p.prevent_default);
    assert_close(r.zoom(), 1.0);
}

/// GES-633: a pinch that starts during a discrete animation is deferred, ignores samples while it
/// runs, then rebases on the settled zoom so scaling continues seamlessly.
#[test]
fn ges_633_magnify_defers_and_rebases_after_a_discrete_zoom() {
    let mut r = Rig::new();
    r.c.has_gesture_events = true;
    r.s.zoom_to(2.0, false, None, &r.c.deps);
    assert!(r.s.is_discrete());

    r.magnify(MagnifyPhase::Begin, Some(1.0), 200.0, 200.0, 0.0);
    assert!(r.g.deferred_for_animation);
    assert_close(r.g.initial_zoom, 2.0);

    // Animation still owns the transform — the sample is ignored.
    r.magnify(MagnifyPhase::Change, Some(2.0), 200.0, 200.0, 10.0);
    assert_close(r.zoom(), 2.0);

    // Settled mid-gesture: rebase to invert(2) / max(scale, 1e-6) = 1, so 1 * 2 = 2 (no jump).
    r.pump(400.0);
    r.magnify(MagnifyPhase::Change, Some(2.0), 200.0, 200.0, 410.0);
    assert!(!r.g.deferred_for_animation);
    assert_close(r.zoom(), 2.0);

    // Continuing the same gesture scales from there.
    r.magnify(MagnifyPhase::Change, Some(3.0), 200.0, 200.0, 420.0);
    assert_close(r.zoom(), 3.0);
}

/// GES-633: a gesture whose animation outlives the pinch is never activated, so its end does not
/// sample the running animation for a snap.
#[test]
fn ges_633_magnify_end_while_deferred_does_not_snap() {
    let mut r = Rig::new();
    r.c.has_gesture_events = true;
    r.s.zoom_to(2.0, false, None, &r.c.deps);
    r.magnify(MagnifyPhase::Begin, Some(1.0), 200.0, 200.0, 0.0);
    assert!(r.g.deferred_for_animation);

    let p = r.magnify(MagnifyPhase::End, Some(1.0), 200.0, 200.0, 5.0);
    assert!(p.prevent_default);
    assert!(!r.g.gesture_active);
    assert!(!r.g.deferred_for_animation);
    // Nothing was snapped: the discrete animation still owns the pose.
    assert!(r.s.is_discrete());
    assert_close(r.zoom(), 2.0);
}

/// GES-633 / GES-634: a missing `scale` is ignored; no handler is attached off the WebKit route.
#[test]
fn ges_633_missing_scale_and_no_gesture_route_are_no_ops() {
    let mut r = Rig::new();
    r.c.has_gesture_events = true;
    r.zoom_rapid(2.0);
    r.magnify(MagnifyPhase::Begin, Some(1.0), 200.0, 200.0, 0.0);
    let p = r.magnify(MagnifyPhase::Change, None, 200.0, 200.0, 10.0);
    assert!(p.prevent_default);
    assert_close(r.zoom(), 2.0);

    let mut r = Rig::new();
    r.c.has_gesture_events = false;
    let p = r.magnify(MagnifyPhase::Begin, Some(1.0), 200.0, 200.0, 0.0);
    assert!(!p.prevent_default && !p.stop);
    assert!(!r.g.gesture_active);
}

// ----- cleanup -----

/// L/use-zoom-gestures.ts:1080-1103: detaching clears the tracking, the timers and `data-zooming`.
#[test]
fn detach_clears_tracking_and_the_zooming_attribute() {
    let mut r = Rig::new();
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    r.down_touch(2, false, 260.0, 200.0, 10.0);
    // Arming the pinch sets `data-zooming` and cancels any pending clear, so no timer is armed.
    assert!(r.g.zooming());
    assert_eq!(r.g.next_deadline(), None);

    r.g.detach(&mut r.s);
    assert!(r.g.pointers.is_empty());
    assert!(r.g.pinch_state.is_none());
    assert!(!r.g.zooming());
    assert_eq!(r.g.next_deadline(), None);
}

/// GES-630 / L/use-zoom-gestures.ts:912-917: the physical-Control effect's cleanup clears the flag,
/// so after a disable cycle a synthesized ctrl+wheel is a trackpad pinch again (elastic, not clamped).
#[test]
fn ges_630_detach_clears_physical_ctrl() {
    let mut r = Rig::new();
    r.g.physical_ctrl(true);
    assert!(r.g.physical_ctrl);

    r.g.detach(&mut r.s);
    assert!(!r.g.physical_ctrl);

    r.zoom_rapid(4.0);
    r.wheel(0.0, -100.0, true, 200.0, 200.0, 0.0);
    assert_close(r.zoom(), 4.8); // elasticClamp(8, 1, 4), not the Ctrl+scroll hard clamp at 4
}

/// GES-600 quirk: `setZooming(false)` only schedules the removal, so the flag survives an abort until
/// the timer fires even when nothing is animating.
#[test]
fn ges_600_zooming_flag_stays_on_until_the_timer_fires() {
    let mut r = Rig::new();
    r.zoom_rapid(2.0);
    r.down_touch(1, true, 200.0, 200.0, 0.0);
    assert!(r.g.zooming());
    r.up_touch(1, 200.0, 200.0, 10.0);
    assert!(r.g.zooming());
    r.pump_to(359.0);
    assert!(r.g.zooming());
    r.pump_to(360.0);
    assert!(!r.g.zooming());
}
