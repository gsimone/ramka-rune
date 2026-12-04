//! Tests for `ramka::input` (I-INPUT): S1 drag mapping and kind discrimination, wheel signs/phases, Ctrl+wheel
//! inverse mapping (S8, RUNE-NOTES §13 #8), trackpad pinch → Chromium ctrl-wheel, touch pinch synthesis (S2),
//! key mapping.
use super::*;
use ramka_core::FocusTarget;
use rune::{Cx, El, Env, Mods, Runtime, TouchPhase as RuneTouch, el};

struct App {
    adapter: InputAdapter,
    log: Vec<Input>,
}

fn no_hit(_: Point) -> HitTarget {
    HitTarget::default()
}

fn view(_: &App, _: &mut Cx<App>) -> El {
    el().key("root").w_full().h_full().child(
        el().key(crate::keys::content())
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .on_drag(|s: &mut App, d: &mut Drag, tx| {
                let kind = pointer_kind(tx);
                let out = s.adapter.on_drag(d, kind, tx.clock() * 1000.0, &no_hit);
                s.log.extend(out);
            })
            .touch_drags_at_once()
            .on_wheel(|s: &mut App, e: WheelEvent, tx| {
                let out = s
                    .adapter
                    .on_wheel(&e, [0.0, 0.0], tx.clock() * 1000.0, &no_hit);
                s.log.extend(out);
                true
            })
            .on_magnify(|s: &mut App, e: MagnifyEvent, tx| {
                let out = s
                    .adapter
                    .on_magnify(&e, [0.0, 0.0], tx.clock() * 1000.0, &no_hit);
                s.log.extend(out);
                true
            }),
    )
}

fn rt() -> Runtime<App> {
    let mut rt = Runtime::new(
        App {
            adapter: InputAdapter::new(),
            log: Vec::new(),
        },
        view,
        (400.0, 300.0),
        Env::new(false, 1.0),
    );
    rt.check_live_only(false);
    rt.frame(0.0);
    rt
}

fn pointers(log: &[Input]) -> Vec<(PointerPhase, u32, PointerKind, f64, f64)> {
    log.iter()
        .filter_map(|i| match i {
            Input::Pointer(p) => Some((p.phase, p.id, p.kind, p.x, p.y)),
            _ => None,
        })
        .collect()
}

fn touches(log: &[Input]) -> Vec<(TouchPhase, u32)> {
    log.iter()
        .filter_map(|i| match i {
            Input::Touch(t) => Some((t.phase, t.touches)),
            _ => None,
        })
        .collect()
}

fn wheels(log: &[Input]) -> Vec<WheelInput> {
    log.iter()
        .filter_map(|i| match i {
            Input::Wheel(w) => Some(*w),
            _ => None,
        })
        .collect()
}

#[test]
fn s1_touch_tap_is_down_up_without_the_zero_travel_move() {
    let mut rt = rt();
    rt.touch(1, RuneTouch::Started, 100.0, 100.0, 1.0);
    rt.frame(0.016);
    rt.touch(1, RuneTouch::Ended, 100.0, 100.0, 1.02);
    rt.frame(0.016);
    let p = pointers(&rt.state.log);
    assert_eq!(
        p,
        vec![
            (PointerPhase::Down, 1, PointerKind::Touch, 100.0, 100.0),
            (PointerPhase::Up, 1, PointerKind::Touch, 100.0, 100.0),
        ]
    );
    assert_eq!(
        touches(&rt.state.log),
        vec![(TouchPhase::Start, 1), (TouchPhase::End, 0)]
    );
    // Chromium order: pointer before touch.
    assert!(matches!(rt.state.log[0], Input::Pointer(_)));
    assert!(matches!(rt.state.log[1], Input::Touch(_)));
}

#[test]
fn s1_touch_drag_delivers_every_point_below_slop() {
    let mut rt = rt();
    rt.touch(1, RuneTouch::Started, 100.0, 100.0, 1.0);
    rt.frame(0.016);
    for i in 1..=3 {
        rt.touch(
            1,
            RuneTouch::Moved,
            100.0 + i as f32,
            100.0,
            1.0 + 0.016 * i as f64,
        );
        rt.frame(0.016);
    }
    rt.touch(1, RuneTouch::Ended, 103.0, 100.0, 1.1);
    rt.frame(0.016);
    let xs: Vec<f64> = pointers(&rt.state.log).iter().map(|p| p.3).collect();
    assert_eq!(xs, vec![100.0, 101.0, 102.0, 103.0, 103.0]);
    assert_eq!(
        touches(&rt.state.log)
            .iter()
            .map(|t| t.0)
            .collect::<Vec<_>>(),
        vec![
            TouchPhase::Start,
            TouchPhase::Move,
            TouchPhase::Move,
            TouchPhase::Move,
            TouchPhase::End
        ]
    );
}

#[test]
fn s1_mouse_drag_is_a_mouse_pointer_with_no_touch_events() {
    let mut rt = rt();
    rt.pointer_move(50.0, 50.0);
    rt.frame(0.016);
    rt.pointer_down(50.0, 50.0);
    rt.frame(0.016);
    rt.pointer_move(80.0, 50.0);
    rt.frame(0.016);
    rt.pointer_up(80.0, 50.0);
    rt.frame(0.016);
    let p = pointers(&rt.state.log);
    assert_eq!(p.first().unwrap().2, PointerKind::Mouse, "{p:?}");
    assert!(p.iter().all(|e| e.2 == PointerKind::Mouse));
    assert_eq!(p.last().unwrap().0, PointerPhase::Up);
    assert!(touches(&rt.state.log).is_empty());
}

#[test]
fn ges_160_wheel_signs_and_phases() {
    let mut rt = rt();
    rt.wheel_event(
        WheelEvent::new(0.0, -30.0)
            .at(10.0, 20.0)
            .precise(true)
            .phase(GesturePhase::Began),
    );
    rt.wheel_event(WheelEvent::new(5.0, -10.0).at(10.0, 20.0).precise(true));
    rt.wheel_event(
        WheelEvent::new(0.0, 0.0)
            .at(10.0, 20.0)
            .phase(GesturePhase::Ended),
    );
    rt.wheel_event(
        WheelEvent::new(0.0, -4.0)
            .at(10.0, 20.0)
            .precise(true)
            .momentum(true),
    );
    rt.wheel_event(WheelEvent::new(0.0, 40.0).at(10.0, 20.0));
    rt.frame(0.016);
    let w = wheels(&rt.state.log);
    assert_eq!(w.len(), 4, "the delta-less End marker is not a DOM wheel");
    assert_eq!((w[0].delta_x, w[0].delta_y), (0.0, 30.0));
    assert_eq!(w[0].phase, ScrollPhase::Contact);
    assert_eq!((w[1].delta_x, w[1].delta_y), (-5.0, 10.0));
    assert_eq!(w[1].phase, ScrollPhase::Contact);
    assert_eq!(w[2].phase, ScrollPhase::Momentum);
    assert_eq!(w[3].phase, ScrollPhase::Unknown);
    assert_eq!(w[3].delta_y, -40.0);
    assert!(!w[3].precise && w[0].precise);
    assert!(w.iter().all(|w| w.delta_mode == 0 && !w.ctrl));
    assert_eq!((w[0].x, w[0].y), (10.0, 20.0));
}

#[test]
fn s8_ctrl_wheel_inverse_precise_and_notch() {
    let mut rt = rt();
    rt.magnify_event(MagnifyEvent::new(0.15).at(5.0, 5.0).wheel(true));
    rt.magnify_event(
        MagnifyEvent::new(1.2f32.powi(2) - 1.0)
            .at(5.0, 5.0)
            .wheel(true),
    );
    rt.frame(0.016);
    let w = wheels(&rt.state.log);
    assert_eq!(w.len(), 2);
    assert!(w.iter().all(|w| w.ctrl));
    assert!((w[0].delta_y - -30.0).abs() < 1e-4 && w[0].precise);
    assert!((w[1].delta_y - -80.0).abs() < 1e-3 && !w[1].precise);
}

#[test]
fn ges_633_trackpad_pinch_is_chromium_synthetic_ctrl_wheel() {
    let mut rt = rt();
    rt.magnify_event(
        MagnifyEvent::new(0.0)
            .at(5.0, 5.0)
            .phase(GesturePhase::Began),
    );
    rt.magnify_event(MagnifyEvent::new(0.1).at(5.0, 5.0));
    rt.magnify_event(MagnifyEvent::new(-0.05).at(5.0, 5.0));
    rt.frame(0.016);
    let w = wheels(&rt.state.log);
    assert_eq!(w.len(), 2);
    assert!((w[0].delta_y - (-100.0 * 1.1f64.ln())).abs() < 1e-4);
    assert!((w[1].delta_y - (-100.0 * 0.95f64.ln())).abs() < 1e-4);
    assert!(w.iter().all(|w| w.ctrl && w.precise));
}

#[test]
fn s2_touch_pinch_synthesises_two_symmetric_pointers() {
    let mut a = InputAdapter::new();
    let pan = |phase| {
        let mut e = WheelEvent::new(0.0, 0.0).at(200.0, 150.0).touch(true);
        e.phase = phase;
        e
    };
    let mut out = a.on_wheel(&pan(GesturePhase::Began), [0.0, 0.0], 1.0, &no_hit);
    assert!(out.is_empty());
    out.extend(
        a.on_magnify(
            &MagnifyEvent::new(0.0)
                .at(200.0, 150.0)
                .phase(GesturePhase::Began),
            [0.0, 0.0],
            1.0,
            &no_hit,
        ),
    );
    out.extend(a.on_magnify(
        &MagnifyEvent::new(1.0).at(200.0, 150.0),
        [0.0, 0.0],
        2.0,
        &no_hit,
    ));
    out.extend(a.on_wheel(&pan(GesturePhase::Ended), [0.0, 0.0], 3.0, &no_hit));
    let p = pointers(&out);
    // Down at span 16 (no finger-1 point known), then the span doubles.
    assert_eq!(
        p[0],
        (PointerPhase::Down, 2, PointerKind::Touch, 192.0, 150.0)
    );
    assert_eq!(
        p[1],
        (PointerPhase::Down, 3, PointerKind::Touch, 208.0, 150.0)
    );
    assert_eq!(
        p[2],
        (PointerPhase::Move, 2, PointerKind::Touch, 184.0, 150.0)
    );
    assert_eq!(
        p[3],
        (PointerPhase::Move, 3, PointerKind::Touch, 216.0, 150.0)
    );
    assert_eq!(p[4].0, PointerPhase::Up);
    assert_eq!(p[5].0, PointerPhase::Up);
    assert_eq!(
        touches(&out),
        vec![
            (TouchPhase::Start, 1),
            (TouchPhase::Start, 2),
            (TouchPhase::Move, 2),
            (TouchPhase::End, 1),
            (TouchPhase::End, 0)
        ]
    );
}

#[test]
fn ui_100_key_mapping() {
    assert_eq!(map_key(&rune::Key::Left), Key::ArrowLeft);
    assert_eq!(map_key(&rune::Key::Escape), Key::Escape);
    assert_eq!(map_key(&rune::Key::Text("+".into())), Key::Char('+'));
    assert_eq!(map_key(&rune::Key::Text(" ".into())), Key::Space);
    assert_eq!(map_key(&rune::Key::Text("ab".into())), Key::Other);
    assert_eq!(map_key(&rune::Key::Command('0')), Key::Char('0'));
    assert_eq!(map_key(&rune::Key::PageUp), Key::Other);
    let mut a = InputAdapter::new();
    let ev = KeyEvent {
        key: rune::Key::Right,
        mods: Mods {
            shift: true,
            ..Mods::default()
        },
    };
    let k = a
        .on_key(&ev, true, FocusTarget::Content, false, 12.0)
        .unwrap();
    assert_eq!(k.key, Key::ArrowRight);
    assert!(k.shift && !k.ctrl && !k.handled);
    assert_eq!((k.t, k.focus), (12.0, FocusTarget::Content));
}

#[test]
fn web_delivery_bound_waits_for_the_next_frame_inside_a_framed_frame() {
    use crate::input::delivery_bound;
    // Before this frame's core frame: inputs the last core frame reached.
    assert_eq!(
        delivery_bound(Some(100.0), Some(83.3), true, 116.7),
        Some(100.0)
    );
    // After it, in the same frame: only the previous one (an input applied now must not show in this frame).
    assert_eq!(
        delivery_bound(Some(116.7), Some(100.0), true, 116.7),
        Some(100.0)
    );
    // Between frames (a discrete input task): the last core frame.
    assert_eq!(
        delivery_bound(Some(116.7), Some(100.0), false, 116.7),
        Some(116.7)
    );
    assert_eq!(delivery_bound(None, None, true, 5.0), None);
}
