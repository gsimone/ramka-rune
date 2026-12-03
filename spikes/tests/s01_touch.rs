//! Spike S1 touch vs mouse and drag routing (PLAN §5.2). Owner: **W0-SPIKES**. Verdict → docs/SPIKES.md.
//!
//! Questions: does `on_drag` + `.touch_drags_at_once()` deliver Down at contact, Up on a tap with no
//! Move, exact `dx` below the 8 pt slop? Is there a pointer-type discriminator inside `on_drag`
//! (`tx.pressing()`, `tx.touch_tap()`, …)? Does a touch drag that starts on a child with only
//! `on_press` reach the parent's `on_drag` (UI-619 thumbnail drag-through)?

use std::cell::Cell;

use rune::{Cx, Drag, El, Env, Phase, Runtime, TouchPhase, Tx, col, el};

#[derive(Clone, Debug, PartialEq)]
struct Ev {
    /// Frames completed before the handler ran (0 = first frame after the input).
    frame: u32,
    who: &'static str,
    phase: Option<Phase>,
    dx: f32,
    dy: f32,
    cancelled: bool,
    pressing: bool,
    touch_tap: bool,
    input_time: bool,
    hovered: Option<String>,
}

#[derive(Default)]
struct S {
    at_once: bool,
    frame: u32,
    log: Vec<Ev>,
    /// `(cx.hover_none(), cx.touch_controls())` seen by the last view run.
    seen_touch: Cell<(bool, bool)>,
}

fn rec(s: &mut S, d: &Drag, tx: &Tx) {
    s.log.push(Ev {
        frame: s.frame,
        who: "parent",
        phase: Some(d.phase),
        dx: d.dx,
        dy: d.dy,
        cancelled: d.cancelled(),
        pressing: tx.pressing(),
        touch_tap: tx.touch_tap(),
        input_time: tx.input_time().is_some(),
        hovered: tx.hovered().map(str::to_owned),
    });
}

fn view(s: &S, cx: &mut Cx<S>) -> El {
    s.seen_touch.set((cx.hover_none(), cx.touch_controls()));
    let mut parent = el()
        .key("parent")
        .size(300.0, 200.0)
        .on_drag(|s: &mut S, d: &mut Drag, tx: &mut Tx| rec(s, d, tx))
        .child(
            el().key("child")
                .absolute(10.0, 10.0)
                .size(60.0, 60.0)
                .on_press_tx(|s: &mut S, tx: &mut Tx| {
                    let frame = s.frame;
                    s.log.push(Ev {
                        frame,
                        who: "child-press",
                        phase: None,
                        dx: 0.0,
                        dy: 0.0,
                        cancelled: false,
                        pressing: tx.pressing(),
                        touch_tap: tx.touch_tap(),
                        input_time: tx.input_time().is_some(),
                        hovered: tx.hovered().map(str::to_owned),
                    });
                }),
        );
    if s.at_once {
        parent = parent.touch_drags_at_once();
    }
    col().size(400.0, 300.0).child(parent)
}

fn rt(at_once: bool) -> Runtime<S> {
    let mut rt = Runtime::new(
        S {
            at_once,
            ..S::default()
        },
        view,
        (400.0, 300.0),
        Env::new(false, 1.0),
    );
    rt.check_live_only(false);
    rt.frame(0.0);
    rt
}

fn step(r: &mut Runtime<S>) {
    r.frame(0.016);
    r.state.frame += 1;
}

fn phases(r: &Runtime<S>) -> Vec<(Phase, f32)> {
    r.state
        .log
        .iter()
        .filter_map(|e| e.phase.map(|p| (p, e.dx)))
        .collect()
}

fn take(r: &mut Runtime<S>) -> Vec<Ev> {
    r.state.frame = 0;
    std::mem::take(&mut r.state.log)
}

#[test]
fn s1_at_once_tap_is_down_then_zero_move_then_up() {
    let mut r = rt(true);
    r.touch(1, TouchPhase::Started, 150.0, 100.0, 1.0);
    step(&mut r);
    // Down at contact: delivered in the first frame after the finger lands.
    assert_eq!(phases(&r), vec![(Phase::Down, 0.0)]);
    assert_eq!(r.state.log[0].frame, 0);
    r.touch(1, TouchPhase::Ended, 150.0, 100.0, 1.05);
    step(&mut r);
    // Rune emits a zero-travel Move at the lift point before Up. A DOM tap has no pointermove, so the
    // adapter must drop a Move whose window point equals the last delivered one.
    assert_eq!(
        phases(&r),
        vec![(Phase::Down, 0.0), (Phase::Move, 0.0), (Phase::Up, 0.0)]
    );
    assert!(r.state.log.iter().all(|e| !e.cancelled));
}

#[test]
fn s1_at_once_delivers_exact_dx_below_8pt_slop() {
    let mut r = rt(true);
    r.touch(1, TouchPhase::Started, 150.0, 100.0, 2.0);
    step(&mut r);
    for i in 1..=7 {
        r.touch(
            1,
            TouchPhase::Moved,
            150.0 + i as f32,
            100.0,
            2.0 + 0.01 * i as f64,
        );
        step(&mut r);
    }
    r.touch(1, TouchPhase::Ended, 157.0, 100.0, 2.1);
    step(&mut r);
    let mut want = vec![(Phase::Down, 0.0)];
    want.extend((1..=7).map(|i| (Phase::Move, i as f32)));
    want.push((Phase::Move, 7.0)); // duplicate at the lift point (see the tap test)
    want.push((Phase::Up, 7.0));
    assert_eq!(phases(&r), want);
    // One Move per frame, each in the frame right after its touch event.
    for (i, e) in r.state.log.iter().enumerate().take(8) {
        assert_eq!(e.frame, i as u32);
    }
}

#[test]
fn s1_without_at_once_moves_hide_behind_slop() {
    let mut r = rt(false);
    r.touch(1, TouchPhase::Started, 150.0, 100.0, 1.0);
    step(&mut r);
    r.touch(1, TouchPhase::Ended, 150.0, 100.0, 1.05);
    step(&mut r);
    // Tap: no Move at all.
    assert_eq!(phases(&r), vec![(Phase::Down, 0.0), (Phase::Up, 0.0)]);
    take(&mut r);
    r.touch(1, TouchPhase::Started, 150.0, 100.0, 2.0);
    step(&mut r);
    for i in 1..=7 {
        r.touch(
            1,
            TouchPhase::Moved,
            150.0 + i as f32,
            100.0,
            2.0 + 0.01 * i as f64,
        );
        step(&mut r);
    }
    r.touch(1, TouchPhase::Ended, 157.0, 100.0, 2.1);
    step(&mut r);
    // Below the 8 pt slop nothing moves; Up carries the travel.
    assert_eq!(phases(&r), vec![(Phase::Down, 0.0), (Phase::Up, 7.0)]);
}

#[test]
fn s1_drag_tx_has_no_pointer_type_but_hover_snapshot_discriminates() {
    let mut r = rt(true);
    r.touch(1, TouchPhase::Started, 150.0, 100.0, 1.0);
    step(&mut r);
    r.touch(1, TouchPhase::Moved, 160.0, 100.0, 1.02);
    step(&mut r);
    r.touch(1, TouchPhase::Ended, 160.0, 100.0, 1.04);
    step(&mut r);
    let touch = take(&mut r);
    r.pointer_down(150.0, 100.0);
    step(&mut r);
    r.pointer_move(160.0, 100.0);
    step(&mut r);
    r.pointer_up(160.0, 100.0);
    step(&mut r);
    let mouse = take(&mut r);
    // Neither tx.pressing() nor tx.touch_tap() is set inside on_drag; input_time is None headless.
    for e in touch.iter().chain(mouse.iter()) {
        assert!(!e.pressing && !e.touch_tap && !e.input_time, "{e:?}");
    }
    // tx.hovered() is documented None "when driven by touch" (runtime/pick.rs hover_snapshot:
    // `pointer.is_touch_input()`), and Some(<innermost key>) for a mouse over the element.
    assert!(touch.iter().all(|e| e.hovered.is_none()), "{touch:?}");
    assert!(
        mouse.iter().all(|e| e.hovered.as_deref() == Some("parent")),
        "{mouse:?}"
    );
}

#[test]
fn s1_hover_discriminator_holds_for_a_tap_fully_inside_one_frame() {
    // Started + Ended before the frame runs: the Down handler runs after the finger lifted.
    let mut r = rt(true);
    r.touch(1, TouchPhase::Started, 150.0, 100.0, 1.0);
    r.touch(1, TouchPhase::Ended, 150.0, 100.0, 1.01);
    step(&mut r);
    let ev = take(&mut r);
    assert_eq!(
        ev.first().and_then(|e| e.phase),
        Some(Phase::Down),
        "{ev:?}"
    );
    // All three phases run in the same frame, and the hover snapshot is still empty for each.
    assert_eq!(
        ev.iter().map(|e| e.phase.unwrap()).collect::<Vec<_>>(),
        vec![Phase::Down, Phase::Move, Phase::Up]
    );
    assert!(
        ev.iter().all(|e| e.frame == 0 && e.hovered.is_none()),
        "{ev:?}"
    );
}

#[test]
fn s1_touch_controls_flips_before_handlers_but_view_sees_it_one_build_later() {
    let mut r = rt(true);
    assert_eq!(r.state.seen_touch.get(), (false, false));
    r.touch(1, TouchPhase::Started, 150.0, 100.0, 1.0);
    // Runtime state flips synchronously with the touch event…
    assert!(r.touch_controls());
    step(&mut r);
    // …and the view re-run after the Down handler sees it.
    assert_eq!(r.state.seen_touch.get(), (true, true));
    r.touch(1, TouchPhase::Ended, 150.0, 100.0, 1.05);
    step(&mut r);
    r.pointer_down(150.0, 100.0);
    assert!(!r.touch_controls());
    step(&mut r);
    assert_eq!(r.state.seen_touch.get(), (false, false));
    r.pointer_up(150.0, 100.0);
    step(&mut r);
}

#[test]
fn s1_touch_drag_from_on_press_child_never_reaches_parent_drag() {
    for at_once in [true, false] {
        let mut r = rt(at_once);
        r.touch(1, TouchPhase::Started, 40.0, 40.0, 3.0);
        step(&mut r);
        for i in 1..=20 {
            r.touch(
                1,
                TouchPhase::Moved,
                40.0 + i as f32,
                40.0,
                3.0 + 0.01 * i as f64,
            );
            step(&mut r);
        }
        r.touch(1, TouchPhase::Ended, 60.0, 40.0, 3.3);
        step(&mut r);
        let ev = take(&mut r);
        // The child takes the whole touch (and still fires its press after 20 pt of travel); the
        // parent's on_drag hears nothing.
        assert!(
            ev.iter().all(|e| e.who == "child-press"),
            "at_once={at_once} {ev:?}"
        );
        assert_eq!(ev.len(), 1);
        assert!(ev[0].touch_tap);
        // Mouse click on the child: press with touch_tap = false.
        r.pointer_down(40.0, 40.0);
        r.pointer_up(40.0, 40.0);
        step(&mut r);
        let ev = take(&mut r);
        assert_eq!(ev.len(), 1);
        assert!(!ev[0].touch_tap);
    }
}
