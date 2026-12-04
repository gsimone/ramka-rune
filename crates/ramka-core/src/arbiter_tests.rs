//! Tests for `arbiter`: GES-200…209 dispatch order/consumption against a recording host, and the geometric
//! hit test. End-to-end arbitration through the real machines lives in `lightbox_tests.rs`.
use super::*;
use crate::input::{ControlId, Input, MagnifyInput, MagnifyPhase, TouchInput};
use crate::types::{Dir, Ms, Point, PointerKind, Rect};
use crate::view::Measurements;

/// Records every host call in order; scripted returns.
#[derive(Default)]
struct Rec {
    log: Vec<String>,
    zoom_slide: Option<usize>,
    zoom_blocks_touch_pan: bool,
    blocked: bool,
    vt_covers: bool,
    rtl: bool,
    zoom_down: Propagation,
    zoom_move: Propagation,
    zoom_wheel: Propagation,
    pull_captures: bool,
    pull_prevents_touch: bool,
    /// Claim the scroller returns once a move is past the slop and may_claim.
    claim_after: Option<usize>,
    moves: usize,
    guard_swallow: bool,
    guard_attached: bool,
    scroller_wheel_used: bool,
    last_targets_root: Option<bool>,
    last_may_claim: Option<bool>,
}

impl Rec {
    fn push(&mut self, s: impl Into<String>) {
        self.log.push(s.into());
    }
}

impl ArbiterHost for Rec {
    fn zoom_slide(&self) -> Option<usize> {
        self.zoom_slide
    }
    fn zoom_blocks_touch_pan(&self) -> bool {
        self.zoom_blocks_touch_pan
    }
    fn pointer_blocked(&self) -> bool {
        self.blocked
    }
    fn vt_covers(&self) -> bool {
        self.vt_covers
    }
    fn dir(&self) -> Dir {
        if self.rtl { Dir::Rtl } else { Dir::Ltr }
    }
    fn zoom_pointer_down(&mut self, ev: &PointerInput) -> Propagation {
        self.push(format!(
            "zoom.down({},w={:?})",
            ev.id, ev.target.zoom_wrapper
        ));
        self.zoom_down
    }
    fn zoom_pointer_move(&mut self, ev: &PointerInput) -> Propagation {
        self.push(format!("zoom.move({})", ev.id));
        self.zoom_move
    }
    fn zoom_pointer_up(&mut self, ev: &PointerInput) {
        self.push(format!("zoom.{:?}({})", ev.phase, ev.id).to_lowercase());
    }
    fn zoom_wheel(&mut self, _ev: &WheelInput) -> Propagation {
        self.push("zoom.wheel");
        self.zoom_wheel
    }
    fn zoom_magnify(&mut self, _ev: &MagnifyInput) -> Propagation {
        self.push("zoom.magnify");
        Propagation::default()
    }
    fn pull_pointer_down(&mut self, ev: &PointerInput) {
        self.push(format!("pull.down({})", ev.id));
    }
    fn pull_pointer_move(&mut self, ev: &PointerInput) -> bool {
        self.push(format!("pull.move({})", ev.id));
        self.pull_captures
    }
    fn pull_pointer_up(&mut self, ev: &PointerInput) {
        self.push(format!("pull.up({})", ev.id));
    }
    fn pull_pointer_cancel(&mut self, ev: &PointerInput) {
        self.push(format!("pull.cancel({})", ev.id));
    }
    fn pull_touch_move(&mut self, _ev: &TouchInput) -> bool {
        self.push("pull.touchmove");
        self.pull_prevents_touch
    }
    fn pull_wheel(&mut self, _ev: &WheelInput) {
        self.push("pull.wheel");
    }
    fn slides_touch(&mut self, ev: &TouchInput) {
        self.push(format!("slides.touch({:?},{})", ev.phase, ev.touches).to_lowercase());
    }
    fn slides_pinch_interrupt(&mut self, _t: Ms) {
        self.push("slides.pinch");
    }
    fn scroller_touch_start(&mut self, id: u32, _x: f64, _y: f64, _t: Ms) {
        self.push(format!("scroller.start({id})"));
    }
    fn scroller_touch_move(&mut self, id: u32, _x: f64, _y: f64, _t: Ms, may_claim: bool) -> Claim {
        self.push(format!("scroller.move({id},{may_claim})"));
        self.last_may_claim = Some(may_claim);
        self.moves += 1;
        match self.claim_after {
            Some(n) if self.moves >= n && may_claim => Claim::Claimed,
            Some(n) if self.moves >= n => Claim::Refused,
            _ => Claim::Pending,
        }
    }
    fn scroller_touch_end(&mut self, id: u32, _t: Ms) {
        self.push(format!("scroller.end({id})"));
    }
    fn scroller_touch_cancel(&mut self, id: u32) {
        self.push(format!("scroller.cancel({id})"));
    }
    fn scroller_wheel(&mut self, inline: f64, _p: ScrollPhase, _precise: bool, _t: Ms) -> bool {
        self.push(format!("scroller.wheel({inline})"));
        self.scroller_wheel_used
    }
    fn guard_touch_start(&mut self) {
        self.push("guard.touchstart");
    }
    fn guard_touch_move(&mut self, cancelable: bool) -> bool {
        self.push("guard.touchmove");
        self.guard_attached && cancelable
    }
    fn guard_touch_settled(&mut self, _touches: u32) {
        self.push("guard.settled");
    }
    fn guard_wheel(&mut self, _t: Ms, targets_root: bool) -> WheelVerdict {
        self.push("guard.wheel");
        self.last_targets_root = Some(targets_root);
        if self.guard_swallow {
            WheelVerdict::Swallow
        } else {
            WheelVerdict::Pass
        }
    }
    fn scrim_click(&mut self, _t: Ms) {
        self.push("scrim.click");
    }
}

fn media_target(i: usize) -> HitTarget {
    HitTarget {
        in_content: true,
        slides: true,
        zoom_host: Some(i),
        zoom_wrapper: Some(i),
        ..HitTarget::default()
    }
}

fn scrim() -> HitTarget {
    HitTarget {
        in_content: true,
        content_self: true,
        ..HitTarget::default()
    }
}

fn ptr(
    phase: PointerPhase,
    id: u32,
    kind: PointerKind,
    x: f64,
    y: f64,
    t: Ms,
    target: HitTarget,
) -> PointerInput {
    PointerInput {
        phase,
        id,
        kind,
        is_primary: id == 1,
        button: if phase == PointerPhase::Move { -1 } else { 0 },
        x,
        y,
        t,
        target,
    }
}

fn touch(phase: TouchPhase, touches: u32, x: f64, y: f64, t: Ms, target: HitTarget) -> TouchInput {
    TouchInput {
        phase,
        touches,
        cancelable: true,
        x,
        y,
        t,
        target,
    }
}

fn wheel_ev(dx: f64, dy: f64, ctrl: bool, t: Ms, target: HitTarget) -> WheelInput {
    WheelInput {
        delta_x: dx,
        delta_y: dy,
        delta_mode: 0,
        ctrl,
        meta: false,
        phase: ScrollPhase::Unknown,
        precise: true,
        x: 0.0,
        y: 0.0,
        t,
        target,
    }
}

/// One finger: pointerdown + touchstart, as the browser orders them.
fn finger_down(a: &mut Arbiter, h: &mut Rec, x: f64, y: f64, t: Ms, target: HitTarget) {
    a.pointer(
        &ptr(PointerPhase::Down, 1, PointerKind::Touch, x, y, t, target),
        h,
    );
    a.touch(&touch(TouchPhase::Start, 1, x, y, t, target), h);
}

fn finger_move(
    a: &mut Arbiter,
    h: &mut Rec,
    x: f64,
    y: f64,
    t: Ms,
    target: HitTarget,
) -> Propagation {
    a.pointer(
        &ptr(PointerPhase::Move, 1, PointerKind::Touch, x, y, t, target),
        h,
    );
    a.touch(&touch(TouchPhase::Move, 1, x, y, t, target), h)
}

fn finger_up(a: &mut Arbiter, h: &mut Rec, x: f64, y: f64, t: Ms, target: HitTarget) {
    a.pointer(
        &ptr(PointerPhase::Up, 1, PointerKind::Touch, x, y, t, target),
        h,
    );
    a.touch(&touch(TouchPhase::End, 0, x, y, t, target), h);
}

#[test]
fn ges_200_pointer_down_zoom_then_pull() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        zoom_slide: Some(0),
        ..Rec::default()
    };
    finger_down(&mut a, &mut h, 100.0, 100.0, 0.0, media_target(0));
    assert_eq!(
        h.log,
        [
            "zoom.down(1,w=Some(0))",
            "pull.down(1)",
            "guard.touchstart",
            "slides.touch(start,1)",
            "scroller.start(1)"
        ]
    );
}

#[test]
fn ges_200_zoom_stop_propagation_hides_the_event_from_pull() {
    let mut a = Arbiter::new();
    let stop = Propagation {
        stop: true,
        prevent_default: false,
    };
    let mut h = Rec {
        zoom_slide: Some(0),
        zoom_down: stop,
        zoom_move: stop,
        ..Rec::default()
    };
    a.pointer(
        &ptr(
            PointerPhase::Down,
            1,
            PointerKind::Touch,
            0.0,
            0.0,
            0.0,
            media_target(0),
        ),
        &mut h,
    );
    a.pointer(
        &ptr(
            PointerPhase::Move,
            1,
            PointerKind::Touch,
            5.0,
            0.0,
            8.0,
            media_target(0),
        ),
        &mut h,
    );
    assert_eq!(h.log, ["zoom.down(1,w=Some(0))", "zoom.move(1)"]);
    assert_eq!(a.owner(), Owner::Zoom);
    // Up: zoom (document capture), then pull (Content bubble) — up never stops.
    a.pointer(
        &ptr(
            PointerPhase::Up,
            1,
            PointerKind::Touch,
            5.0,
            0.0,
            16.0,
            media_target(0),
        ),
        &mut h,
    );
    assert_eq!(&h.log[2..], ["zoom.up(1)", "pull.up(1)"]);
}

#[test]
fn ges_209_inactive_slide_reaches_pull_and_carousel_only() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        zoom_slide: Some(0),
        ..Rec::default()
    };
    finger_down(&mut a, &mut h, 900.0, 100.0, 0.0, media_target(1));
    assert!(
        !h.log.iter().any(|l| l.starts_with("zoom.down")),
        "{:?}",
        h.log
    );
    assert!(h.log.contains(&"pull.down(1)".to_string()));
    assert!(h.log.contains(&"scroller.start(1)".to_string()));
}

#[test]
fn ges_207_zoom_sees_only_its_own_wrapper() {
    // Host hit but wrapper missed (zoom < 1 margin): zoom sees the event with no wrapper target.
    let mut a = Arbiter::new();
    let mut h = Rec {
        zoom_slide: Some(0),
        ..Rec::default()
    };
    let t = HitTarget {
        zoom_wrapper: None,
        ..media_target(0)
    };
    a.pointer(
        &ptr(PointerPhase::Down, 1, PointerKind::Mouse, 0.0, 0.0, 0.0, t),
        &mut h,
    );
    assert_eq!(h.log[0], "zoom.down(1,w=None)");
}

#[test]
fn ges_202_carousel_claim_cancels_zoom_and_pull_and_silences_the_pointer() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        zoom_slide: Some(0),
        claim_after: Some(2),
        ..Rec::default()
    };
    finger_down(&mut a, &mut h, 100.0, 100.0, 0.0, media_target(0));
    h.log.clear();
    finger_move(&mut a, &mut h, 95.0, 100.0, 8.0, media_target(0));
    assert_eq!(
        h.log,
        [
            "zoom.move(1)",
            "pull.move(1)",
            "guard.touchmove",
            "slides.touch(move,1)",
            "pull.touchmove",
            "scroller.move(1,true)"
        ]
    );
    h.log.clear();
    finger_move(&mut a, &mut h, 70.0, 100.0, 16.0, media_target(0));
    // pointermove reached the recognisers, then touchmove claimed → pointercancel to both.
    assert_eq!(
        h.log,
        [
            "zoom.move(1)",
            "pull.move(1)",
            "guard.touchmove",
            "slides.touch(move,1)",
            "pull.touchmove",
            "scroller.move(1,true)",
            "zoom.cancel(1)",
            "pull.cancel(1)"
        ]
    );
    assert_eq!(a.owner(), Owner::Carousel);
    h.log.clear();
    finger_move(&mut a, &mut h, 40.0, 100.0, 24.0, media_target(0));
    finger_up(&mut a, &mut h, 40.0, 100.0, 32.0, media_target(0));
    // No pointer events after pointercancel; touch events still flow to the carousel.
    assert!(
        !h.log.iter().any(|l| l.starts_with("zoom.")
            || l.starts_with("pull.move")
            || l.starts_with("pull.up")),
        "{:?}",
        h.log
    );
    assert!(h.log.contains(&"scroller.end(1)".to_string()));
}

#[test]
fn ges_203_pull_vertical_lock_prevents_the_carousel_claim() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        pull_prevents_touch: true,
        claim_after: Some(1),
        ..Rec::default()
    };
    finger_down(&mut a, &mut h, 100.0, 100.0, 0.0, media_target(0));
    let p = finger_move(&mut a, &mut h, 100.0, 140.0, 8.0, media_target(0));
    assert!(p.prevent_default);
    assert_eq!(h.last_may_claim, Some(false));
}

#[test]
fn ges_201_zoomed_host_blocks_native_pan_but_not_outside_it() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        zoom_slide: Some(0),
        zoom_blocks_touch_pan: true,
        ..Rec::default()
    };
    finger_down(&mut a, &mut h, 100.0, 100.0, 0.0, media_target(0));
    finger_move(&mut a, &mut h, 60.0, 100.0, 8.0, media_target(0));
    assert_eq!(h.last_may_claim, Some(false));
    finger_up(&mut a, &mut h, 60.0, 100.0, 16.0, media_target(0));
    // A touch that starts in the slide padding (outside the host) follows the at-rest rules.
    let padding = HitTarget {
        in_content: true,
        slides: true,
        ..HitTarget::default()
    };
    finger_down(&mut a, &mut h, 5.0, 100.0, 100.0, padding);
    finger_move(&mut a, &mut h, 60.0, 100.0, 108.0, padding);
    assert_eq!(h.last_may_claim, Some(true));
}

#[test]
fn ges_204_multi_touch_never_claims() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        zoom_slide: Some(0),
        ..Rec::default()
    };
    finger_down(&mut a, &mut h, 100.0, 100.0, 0.0, media_target(0));
    a.pointer(
        &ptr(
            PointerPhase::Down,
            2,
            PointerKind::Touch,
            200.0,
            100.0,
            4.0,
            media_target(0),
        ),
        &mut h,
    );
    a.touch(
        &touch(TouchPhase::Start, 2, 200.0, 100.0, 4.0, media_target(0)),
        &mut h,
    );
    assert!(
        h.log.contains(&"scroller.start(2)".to_string()),
        "{:?}",
        h.log
    );
    a.touch(
        &touch(TouchPhase::Move, 2, 150.0, 100.0, 8.0, media_target(0)),
        &mut h,
    );
    assert_eq!(h.last_may_claim, Some(false));
    // Leftover finger after the pinch: the pinch guard keeps preventing (L/use-native-pinch-guard.ts:34-40).
    a.pointer(
        &ptr(
            PointerPhase::Up,
            2,
            PointerKind::Touch,
            150.0,
            100.0,
            12.0,
            media_target(0),
        ),
        &mut h,
    );
    a.touch(
        &touch(TouchPhase::End, 1, 150.0, 100.0, 12.0, media_target(0)),
        &mut h,
    );
    let p = finger_move(&mut a, &mut h, 40.0, 100.0, 20.0, media_target(0));
    assert!(p.prevent_default);
    assert_eq!(h.last_may_claim, Some(false));
}

#[test]
fn ges_206_mouse_moves_reach_zoom_only_over_its_host() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        zoom_slide: Some(0),
        ..Rec::default()
    };
    a.pointer(
        &ptr(
            PointerPhase::Down,
            1,
            PointerKind::Mouse,
            100.0,
            100.0,
            0.0,
            media_target(0),
        ),
        &mut h,
    );
    let chrome = HitTarget {
        in_content: true,
        no_pull: true,
        ..HitTarget::default()
    };
    a.pointer(
        &ptr(
            PointerPhase::Move,
            1,
            PointerKind::Mouse,
            100.0,
            10.0,
            8.0,
            chrome,
        ),
        &mut h,
    );
    assert_eq!(
        h.log,
        ["zoom.down(1,w=Some(0))", "pull.down(1)", "pull.move(1)"]
    );
    // Mouse up anywhere finalises the zoom gesture (document capture).
    a.pointer(
        &ptr(
            PointerPhase::Up,
            1,
            PointerKind::Mouse,
            100.0,
            10.0,
            16.0,
            chrome,
        ),
        &mut h,
    );
    assert_eq!(&h.log[3..], ["zoom.up(1)", "pull.up(1)"]);
}

#[test]
fn ges_206_touch_keeps_its_down_target_and_pull_capture_retargets_to_content() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        zoom_slide: Some(0),
        ..Rec::default()
    };
    a.pointer(
        &ptr(
            PointerPhase::Down,
            1,
            PointerKind::Touch,
            100.0,
            100.0,
            0.0,
            media_target(0),
        ),
        &mut h,
    );
    // The finger leaves the host: implicit capture still routes it to the host.
    a.pointer(
        &ptr(
            PointerPhase::Move,
            1,
            PointerKind::Touch,
            100.0,
            300.0,
            8.0,
            HitTarget::default(),
        ),
        &mut h,
    );
    assert_eq!(&h.log[2..], ["zoom.move(1)", "pull.move(1)"]);
    h.pull_captures = true;
    a.pointer(
        &ptr(
            PointerPhase::Move,
            1,
            PointerKind::Touch,
            100.0,
            320.0,
            16.0,
            media_target(0),
        ),
        &mut h,
    );
    assert_eq!(a.owner(), Owner::Pull);
    h.log.clear();
    a.pointer(
        &ptr(
            PointerPhase::Move,
            1,
            PointerKind::Touch,
            100.0,
            340.0,
            24.0,
            media_target(0),
        ),
        &mut h,
    );
    assert_eq!(
        h.log,
        ["pull.move(1)"],
        "captured to Content: the host no longer sees moves"
    );
    a.pointer(
        &ptr(
            PointerPhase::Up,
            1,
            PointerKind::Touch,
            100.0,
            340.0,
            32.0,
            media_target(0),
        ),
        &mut h,
    );
    assert_eq!(&h.log[1..], ["zoom.up(1)", "pull.up(1)"]);
}

#[test]
fn opn_040_pointer_input_is_dropped_during_a_view_transition() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        zoom_slide: Some(0),
        blocked: true,
        ..Rec::default()
    };
    finger_down(&mut a, &mut h, 100.0, 100.0, 0.0, media_target(0));
    h.blocked = false;
    finger_move(&mut a, &mut h, 40.0, 100.0, 8.0, media_target(0));
    finger_up(&mut a, &mut h, 40.0, 100.0, 16.0, media_target(0));
    assert!(
        h.log.iter().all(|l| l.starts_with("guard.")),
        "only the document guard sees a root-targeted stream: {:?}",
        h.log
    );
}

#[test]
fn ges_200_wheel_order_and_stop() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        zoom_slide: Some(0),
        scroller_wheel_used: true,
        ..Rec::default()
    };
    let p = a.wheel(&wheel_ev(30.0, 2.0, false, 0.0, media_target(0)), &mut h);
    assert_eq!(
        h.log,
        [
            "guard.wheel",
            "zoom.wheel",
            "pull.wheel",
            "scroller.wheel(30)"
        ]
    );
    assert!(p.prevent_default);
    // Zoom stops propagation (zoomed pan): pull and native scrolling never see it.
    h.log.clear();
    h.zoom_wheel = Propagation {
        stop: true,
        prevent_default: true,
    };
    a.wheel(&wheel_ev(30.0, 2.0, false, 16.0, media_target(0)), &mut h);
    assert_eq!(h.log, ["guard.wheel", "zoom.wheel"]);
}

#[test]
fn ges_126_ctrl_wheel_reaches_the_pinch_observer_and_never_scrolls() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        zoom_slide: Some(0),
        scroller_wheel_used: true,
        ..Rec::default()
    };
    let p = a.wheel(&wheel_ev(0.0, -4.0, true, 0.0, media_target(0)), &mut h);
    assert_eq!(
        h.log,
        ["guard.wheel", "slides.pinch", "zoom.wheel", "pull.wheel"]
    );
    assert!(
        p.prevent_default,
        "GES-208: ctrl+wheel page zoom is prevented"
    );
}

#[test]
fn ges_156_rtl_wheel_inline_sign() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        rtl: true,
        ..Rec::default()
    };
    a.wheel(&wheel_ev(25.0, 0.0, false, 0.0, media_target(0)), &mut h);
    assert!(
        h.log.contains(&"scroller.wheel(-25)".to_string()),
        "{:?}",
        h.log
    );
}

#[test]
fn ui_619_wheel_over_controls_does_not_scroll_slides() {
    let mut a = Arbiter::new();
    let mut h = Rec::default();
    let chrome = HitTarget {
        in_content: true,
        no_pull: true,
        ..HitTarget::default()
    };
    a.wheel(&wheel_ev(25.0, 0.0, false, 0.0, chrome), &mut h);
    assert_eq!(h.log, ["guard.wheel", "pull.wheel"]);
}

#[test]
fn opn_041_guard_swallow_and_root_latch() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        guard_swallow: true,
        ..Rec::default()
    };
    let p = a.wheel(&wheel_ev(0.0, 10.0, false, 0.0, media_target(0)), &mut h);
    assert_eq!(h.log, ["guard.wheel"]);
    assert!(p.stop && p.prevent_default);
    // A stream that starts over the morph keeps targeting the root across gaps < 50 ms.
    let mut h = Rec {
        vt_covers: true,
        ..Rec::default()
    };
    a.wheel(&wheel_ev(0.0, 10.0, false, 100.0, media_target(0)), &mut h);
    assert_eq!(h.last_targets_root, Some(true));
    h.vt_covers = false;
    a.wheel(&wheel_ev(0.0, 10.0, false, 140.0, media_target(0)), &mut h);
    assert_eq!(h.last_targets_root, Some(true), "latched for the stream");
    assert!(!h.log.contains(&"pull.wheel".to_string()));
    a.wheel(&wheel_ev(0.0, 10.0, false, 200.0, media_target(0)), &mut h);
    assert_eq!(
        h.last_targets_root,
        Some(false),
        "a new stream (gap ≥ 50 ms) re-latches"
    );
    assert!(h.log.contains(&"pull.wheel".to_string()));
}

#[test]
fn opn_040_guard_swallows_touch_pans() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        guard_attached: true,
        claim_after: Some(1),
        ..Rec::default()
    };
    finger_down(&mut a, &mut h, 100.0, 100.0, 0.0, media_target(0));
    let p = finger_move(&mut a, &mut h, 40.0, 100.0, 8.0, media_target(0));
    assert!(p.prevent_default);
    assert_eq!(h.last_may_claim, Some(false));
}

#[test]
fn magnify_observer_then_zoom() {
    let mut a = Arbiter::new();
    let mut h = Rec {
        zoom_slide: Some(0),
        ..Rec::default()
    };
    let ev = MagnifyInput {
        phase: MagnifyPhase::Begin,
        scale: Some(1.0),
        x: 0.0,
        y: 0.0,
        t: 0.0,
        target: media_target(0),
    };
    let p = a.dispatch(&Input::Magnify(ev), &mut h);
    assert_eq!(h.log, ["slides.pinch", "zoom.magnify"]);
    assert!(p.prevent_default);
}

#[test]
fn ui_404_scrim_click_requires_down_and_up_on_content_itself() {
    let mut a = Arbiter::new();
    let mut h = Rec::default();
    a.pointer(
        &ptr(
            PointerPhase::Down,
            1,
            PointerKind::Mouse,
            5.0,
            5.0,
            0.0,
            scrim(),
        ),
        &mut h,
    );
    a.pointer(
        &ptr(
            PointerPhase::Up,
            1,
            PointerKind::Mouse,
            5.0,
            5.0,
            50.0,
            scrim(),
        ),
        &mut h,
    );
    assert_eq!(h.log.last().map(String::as_str), Some("scrim.click"));
    // A drag that starts on the image and ends on empty space does not close.
    h.log.clear();
    a.pointer(
        &ptr(
            PointerPhase::Down,
            1,
            PointerKind::Mouse,
            100.0,
            100.0,
            100.0,
            media_target(0),
        ),
        &mut h,
    );
    a.pointer(
        &ptr(
            PointerPhase::Up,
            1,
            PointerKind::Mouse,
            5.0,
            5.0,
            150.0,
            scrim(),
        ),
        &mut h,
    );
    assert!(!h.log.contains(&"scrim.click".to_string()));
    // Nor the reverse.
    a.pointer(
        &ptr(
            PointerPhase::Down,
            1,
            PointerKind::Mouse,
            5.0,
            5.0,
            200.0,
            scrim(),
        ),
        &mut h,
    );
    a.pointer(
        &ptr(
            PointerPhase::Up,
            1,
            PointerKind::Mouse,
            100.0,
            100.0,
            250.0,
            media_target(0),
        ),
        &mut h,
    );
    assert!(!h.log.contains(&"scrim.click".to_string()));
    // A touch pan is no click.
    a.pointer(
        &ptr(
            PointerPhase::Down,
            1,
            PointerKind::Touch,
            5.0,
            5.0,
            300.0,
            scrim(),
        ),
        &mut h,
    );
    a.pointer(
        &ptr(
            PointerPhase::Move,
            1,
            PointerKind::Touch,
            5.0,
            80.0,
            310.0,
            scrim(),
        ),
        &mut h,
    );
    a.pointer(
        &ptr(
            PointerPhase::Up,
            1,
            PointerKind::Touch,
            5.0,
            80.0,
            320.0,
            scrim(),
        ),
        &mut h,
    );
    assert!(!h.log.contains(&"scrim.click".to_string()));
}

// ---- hit_target --------------------------------------------------------------------------------------

fn homepage_measurements() -> Measurements {
    Measurements {
        content: Some(Rect::new(0.0, 0.0, 1280.0, 720.0)),
        slides_rect: Some(Rect::new(0.0, 0.0, 1280.0, 720.0)),
        strip_rect: Some(Rect::new(12.0, 622.0, 1256.0, 82.0)),
        controls: vec![(ControlId::Close, Rect::new(1232.0, 12.0, 36.0, 36.0))],
        ..Measurements::default()
    }
}

#[test]
fn ges_207_hit_uses_the_transformed_wrapper() {
    let m = homepage_measurements();
    let host = Rect::new(200.0, 100.0, 400.0, 300.0); // centre (400, 250)
    // zoom 0.5: wrapper (300,175)-(500,325); the shrunken margin is host but not wrapper.
    let w = [WrapperRect::from_pose(0, host, 0.5, 0.0, 0.0)];
    let margin = hit_target(&m, &w, false, Point::new(250.0, 250.0));
    assert_eq!((margin.zoom_host, margin.zoom_wrapper), (Some(0), None));
    let centre = hit_target(&m, &w, false, Point::new(400.0, 250.0));
    assert_eq!(centre.zoom_wrapper, Some(0));
    // zoom 2 with offset (50, 0): centre (400 + 2·50, 250), 800 × 600 → x 100…900, y −50…550.
    let w = [WrapperRect::from_pose(0, host, 2.0, 50.0, 0.0)];
    assert_eq!(w[0].rect, Rect::new(100.0, -50.0, 800.0, 600.0));
    let outside_host = hit_target(&m, &w, false, Point::new(850.0, 500.0));
    assert_eq!(
        outside_host.zoom_wrapper,
        Some(0),
        "the enlarged area is a target"
    );
    assert_eq!(
        outside_host.zoom_host,
        Some(0),
        "and inside the host subtree"
    );
}

#[test]
fn hit_layers_controls_strip_slides_scrim_backdrop() {
    let m = homepage_measurements();
    let close = hit_target(&m, &[], false, Point::new(1250.0, 30.0));
    assert!(close.in_content && close.no_pull && !close.slides && !close.content_self);
    let strip = hit_target(&m, &[], false, Point::new(640.0, 660.0));
    assert!(strip.strip && strip.slides && strip.no_pull);
    let slides = hit_target(&m, &[], false, Point::new(640.0, 300.0));
    assert!(slides.slides && !slides.content_self && slides.zoom_host.is_none());
    let mut narrow = m.clone();
    narrow.slides_rect = Some(Rect::new(0.0, 60.0, 1280.0, 600.0));
    let scrim = hit_target(&narrow, &[], false, Point::new(640.0, 30.0));
    assert!(scrim.content_self && !scrim.slides);
    let mut small = m.clone();
    small.content = Some(Rect::new(100.0, 100.0, 200.0, 200.0));
    let backdrop = hit_target(&small, &[], false, Point::new(10.0, 10.0));
    assert!(backdrop.backdrop && !backdrop.in_content);
    let unmounted = hit_target(&Measurements::default(), &[], false, Point::new(10.0, 10.0));
    assert_eq!(unmounted, HitTarget::default());
}

#[test]
fn hit_stage_flags() {
    let mut m = homepage_measurements();
    m.slides_rect = Some(Rect::new(100.0, 100.0, 400.0, 400.0));
    m.stage = Some(Rect::new(50.0, 50.0, 500.0, 500.0));
    let in_stage = hit_target(&m, &[], true, Point::new(60.0, 60.0));
    assert!(in_stage.has_stage && in_stage.in_stage && !in_stage.content_self);
    let outside = hit_target(&m, &[], true, Point::new(900.0, 60.0));
    assert!(outside.has_stage && !outside.in_stage && outside.content_self);
}

#[test]
fn hit_prefers_the_raised_zoomed_wrapper() {
    let m = homepage_measurements();
    let a = WrapperRect::from_pose(0, Rect::new(100.0, 100.0, 300.0, 300.0), 3.0, 0.0, 0.0);
    let b = WrapperRect::from_pose(1, Rect::new(420.0, 100.0, 300.0, 300.0), 1.0, 0.0, 0.0);
    let hit = hit_target(&m, &[a, b], false, Point::new(500.0, 200.0));
    assert_eq!(hit.zoom_wrapper, Some(0));
}

#[test]
fn reset_forgets_streams() {
    let mut a = Arbiter::new();
    let mut h = Rec::default();
    finger_down(&mut a, &mut h, 1.0, 1.0, 0.0, media_target(0));
    assert_eq!(a.active_pointers(), 1);
    a.reset();
    assert_eq!(a.active_pointers(), 0);
    assert_eq!(a.owner(), Owner::None);
    let _ = Point::default();
}
