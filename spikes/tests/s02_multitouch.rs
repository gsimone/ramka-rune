//! Spike S2 two-finger touch order (PLAN §5.2). Owner: **W0-SPIKES**. Verdict → docs/SPIKES.md.
//!
//! Questions: in which order do the first finger's drag cancel, `WheelEvent{touch}` and `MagnifyEvent`
//! arrive; is the centroid available; does returning `false` from `on_magnify` keep the drag; what
//! happens to the remaining finger after the pinch? Decides the virtual-pointer pinch synthesis (§3.4).

use rune::{
    Cx, Drag, El, Env, GesturePhase, MagnifyEvent, Phase, Runtime, TouchPhase, Tx, WheelEvent, col,
    el,
};

#[derive(Clone, Debug, PartialEq)]
enum Ev {
    Drag {
        f: u32,
        phase: Phase,
        dx: f32,
        cancelled: bool,
    },
    Wheel {
        f: u32,
        dx: f32,
        dy: f32,
        x: f32,
        y: f32,
        phase: GesturePhase,
        touch: bool,
    },
    Magnify {
        f: u32,
        delta: f32,
        x: f32,
        y: f32,
        phase: GesturePhase,
    },
}

#[derive(Default)]
struct S {
    gestures: bool,
    magnify_ret: bool,
    wheel_ret: bool,
    frame: u32,
    log: Vec<Ev>,
}

fn view(s: &S, _: &mut Cx<S>) -> El {
    let mut content = el()
        .key("content")
        .absolute(50.0, 50.0)
        .size(300.0, 200.0)
        .touch_drags_at_once()
        .on_drag(|s: &mut S, d: &mut Drag, _tx: &mut Tx| {
            let f = s.frame;
            s.log.push(Ev::Drag {
                f,
                phase: d.phase,
                dx: d.dx,
                cancelled: d.cancelled(),
            })
        });
    if s.gestures {
        content = content
            .on_wheel(|s: &mut S, e: WheelEvent, _tx: &mut Tx| {
                let f = s.frame;
                s.log.push(Ev::Wheel {
                    f,
                    dx: e.dx,
                    dy: e.dy,
                    x: e.x,
                    y: e.y,
                    phase: e.phase,
                    touch: e.touch,
                });
                s.wheel_ret
            })
            .on_magnify(|s: &mut S, e: MagnifyEvent, _tx: &mut Tx| {
                let f = s.frame;
                s.log.push(Ev::Magnify {
                    f,
                    delta: e.delta,
                    x: e.x,
                    y: e.y,
                    phase: e.phase,
                });
                s.magnify_ret
            });
    }
    col().size(400.0, 300.0).child(content)
}

fn rt(gestures: bool, magnify_ret: bool, wheel_ret: bool) -> Runtime<S> {
    let s = S {
        gestures,
        magnify_ret,
        wheel_ret,
        ..S::default()
    };
    let mut rt = Runtime::new(s, view, (400.0, 300.0), Env::new(false, 1.0));
    rt.check_live_only(false);
    rt.frame(0.0);
    rt
}

fn step(r: &mut Runtime<S>) {
    r.frame(0.016);
    r.state.frame += 1;
}

/// Finger 1 lands and drags 3 pt (f0, f1); finger 2 lands at f2 (span 37); both spread 3 pt per frame
/// for 10 frames (f3..f12; span 43, 49, 55, …); both pan +4/+4 for 5 frames (f13..f17); finger 2
/// lifts (f18); finger 1 drags on for 3 frames (f19..f21) and lifts (f22).
fn script(r: &mut Runtime<S>) {
    let mut t = 1.0;
    r.touch(1, TouchPhase::Started, 180.0, 150.0, t);
    step(r);
    r.touch(1, TouchPhase::Moved, 183.0, 150.0, t + 0.01);
    step(r);
    t += 0.02;
    r.touch(2, TouchPhase::Started, 220.0, 150.0, t);
    step(r);
    for i in 1..=10 {
        t += 0.016;
        let k = i as f32 * 3.0;
        r.touch(1, TouchPhase::Moved, 183.0 - k, 150.0, t);
        r.touch(2, TouchPhase::Moved, 220.0 + k, 150.0, t);
        step(r);
    }
    for i in 1..=5 {
        t += 0.016;
        let k = i as f32 * 4.0;
        r.touch(1, TouchPhase::Moved, 153.0 + k, 150.0 + k, t);
        r.touch(2, TouchPhase::Moved, 250.0 + k, 150.0 + k, t);
        step(r);
    }
    t += 0.016;
    r.touch(2, TouchPhase::Ended, 270.0, 170.0, t);
    step(r);
    for i in 1..=3 {
        t += 0.016;
        r.touch(1, TouchPhase::Moved, 173.0 + i as f32 * 5.0, 170.0, t);
        step(r);
    }
    r.touch(1, TouchPhase::Ended, 188.0, 170.0, t + 0.016);
    step(r);
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

#[test]
fn s2_second_finger_cancels_drag_then_wheel_before_magnify_after_16pt_span_slop() {
    let mut r = rt(true, true, true);
    script(&mut r);
    let log = &r.state.log;
    // 1. The first finger's drag is cancelled as soon as the second finger lands (f2), long before
    //    any pinch is recognised.
    assert_eq!(
        log[0],
        Ev::Drag {
            f: 0,
            phase: Phase::Down,
            dx: 0.0,
            cancelled: false
        }
    );
    assert_eq!(
        log[1],
        Ev::Drag {
            f: 1,
            phase: Phase::Move,
            dx: 3.0,
            cancelled: false
        }
    );
    assert_eq!(
        log[2],
        Ev::Drag {
            f: 2,
            phase: Phase::Up,
            dx: 3.0,
            cancelled: true
        }
    );
    // 2. Nothing until |span − 37| > 16 (span 55 at f5). Then wheel Began, magnify Began, and the
    //    first magnify Moved with the slop subtracted: 55 / (37 + 16) − 1.
    let centroid = (201.5 - 50.0, 150.0 - 50.0); // element-local midpoint of (174,150)-(229,150)
    assert_eq!(
        log[3],
        Ev::Wheel {
            f: 5,
            dx: 0.0,
            dy: 0.0,
            x: centroid.0,
            y: centroid.1,
            phase: GesturePhase::Began,
            touch: true
        }
    );
    assert_eq!(
        log[4],
        Ev::Magnify {
            f: 5,
            delta: 0.0,
            x: centroid.0,
            y: centroid.1,
            phase: GesturePhase::Began
        }
    );
    let Ev::Magnify {
        delta,
        phase: GesturePhase::Moved,
        ..
    } = log[5]
    else {
        panic!("{:?}", log[5])
    };
    assert!(close(delta, 55.0 / 53.0 - 1.0), "{delta}");
    // 3. Each finger's move is processed on its own: one frame with two finger moves yields two
    //    (wheel, magnify) pairs, wheel first, with the intermediate centroid/span.
    let Ev::Wheel { f: 6, dx, .. } = log[6] else {
        panic!("{:?}", log[6])
    };
    assert!(close(dx, -1.5));
    let Ev::Magnify { f: 6, delta, .. } = log[7] else {
        panic!("{:?}", log[7])
    };
    assert!(close(delta, 58.0 / 55.0 - 1.0), "{delta}");
    let Ev::Wheel { f: 6, dx, .. } = log[8] else {
        panic!("{:?}", log[8])
    };
    assert!(close(dx, 1.5));
    let Ev::Magnify { f: 6, delta, .. } = log[9] else {
        panic!("{:?}", log[9])
    };
    assert!(close(delta, 61.0 / 58.0 - 1.0), "{delta}");
    // 4. Product of magnify factors since Began = span_now / (initial_span + 16) — the cumulative scale
    //    a WebKit GestureEvent would report from the slop boundary, not from first contact.
    let prod: f64 = log
        .iter()
        .take_while(|e| !matches!(e, Ev::Magnify { f: 13, .. }))
        .filter_map(|e| {
            if let Ev::Magnify { delta, .. } = e {
                Some(1.0 + f64::from(*delta))
            } else {
                None
            }
        })
        .product();
    assert!((prod - 97.0 / 53.0).abs() < 1e-5, "{prod}"); // span at f12 = 37 + 2·30 = 97
    // 5. Lifting finger 2 ends both channels (f18)…
    let ends: Vec<_> = log
        .iter()
        .filter(|e| {
            matches!(
                e,
                Ev::Wheel {
                    phase: GesturePhase::Ended,
                    ..
                } | Ev::Magnify {
                    phase: GesturePhase::Ended,
                    ..
                }
            )
        })
        .collect();
    assert_eq!(ends.len(), 2);
    assert!(
        matches!(ends[0], Ev::Wheel { f: 18, .. }) && matches!(ends[1], Ev::Magnify { f: 18, .. })
    );
    // 6. …and the remaining finger is dead: no new drag Down, nothing after f18.
    assert!(log.iter().all(|e| match e {
        Ev::Drag { f, .. } | Ev::Wheel { f, .. } | Ev::Magnify { f, .. } => *f <= 18,
    }));
    assert_eq!(
        log.iter().filter(|e| matches!(e, Ev::Drag { .. })).count(),
        3
    );
}

#[test]
fn s2_declining_magnify_does_not_restore_the_drag() {
    let mut r = rt(true, false, true);
    script(&mut r);
    let log = &r.state.log;
    let drags = log.iter().filter(|e| matches!(e, Ev::Drag { .. })).count();
    assert_eq!(drags, 3, "{log:?}");
    // Magnify Began is offered once; declining it stops further magnify events. Wheel continues.
    let mags: Vec<_> = log
        .iter()
        .filter(|e| matches!(e, Ev::Magnify { .. }))
        .collect();
    assert_eq!(mags.len(), 1);
    assert!(matches!(
        mags[0],
        Ev::Magnify {
            phase: GesturePhase::Began,
            ..
        }
    ));
    assert!(log.iter().filter(|e| matches!(e, Ev::Wheel { .. })).count() > 10);
}

#[test]
fn s2_declining_wheel_keeps_magnify() {
    let mut r = rt(true, true, false);
    script(&mut r);
    let log = &r.state.log;
    let wheels: Vec<_> = log
        .iter()
        .filter(|e| matches!(e, Ev::Wheel { .. }))
        .collect();
    assert_eq!(wheels.len(), 1);
    assert!(
        log.iter()
            .filter(|e| matches!(e, Ev::Magnify { .. }))
            .count()
            > 10
    );
}

#[test]
fn s2_without_gesture_handlers_second_finger_is_ignored_and_drag_follows_finger_one() {
    // No on_wheel/on_magnify under the midpoint: Rune ignores the second finger
    // (`two_finger_targets` finds nothing) and the first finger keeps dragging, before, during and
    // after finger 2's contact — ramka's "second finger ignored mid-swipe at 1×" (GES-6xx) for free,
    // if the binding drops the gesture handlers while a swipe/pull is locked.
    let mut r = rt(false, false, false);
    script(&mut r);
    let log = &r.state.log;
    assert!(
        log.iter().all(|e| matches!(
            e,
            Ev::Drag {
                cancelled: false,
                ..
            }
        )),
        "{log:?}"
    );
    let dx: Vec<(u32, f32)> = log
        .iter()
        .filter_map(|e| match e {
            Ev::Drag {
                f,
                phase: Phase::Move,
                dx,
                ..
            } => Some((*f, *dx)),
            _ => None,
        })
        .collect();
    // Finger 1: 183 → 180 … 153 (f3..f12), 157 … 173 (f13..f17), 178, 183, 188 (f19..f21), dup at lift.
    let mut want: Vec<(u32, f32)> = vec![(1, 3.0)];
    want.extend((1..=10u32).map(|i| (2 + i, 3.0 - 3.0 * i as f32)));
    want.extend([
        (13, -23.0),
        (14, -19.0),
        (15, -15.0),
        (16, -11.0),
        (17, -7.0),
        (19, -2.0),
        (20, 3.0),
        (21, 8.0),
        (22, 8.0),
    ]);
    assert_eq!(dx, want);
    assert_eq!(
        log.last(),
        Some(&Ev::Drag {
            f: 22,
            phase: Phase::Up,
            dx: 8.0,
            cancelled: false
        })
    );
}
