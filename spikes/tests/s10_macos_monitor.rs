//! Spike S10 macOS NSEvent monitor (PLAN §5.2). Owner: **W0-SPIKES**. Verdict → docs/SPIKES.md.
//!
//! Question: can app code install `NSEvent addLocalMonitorForEventsMatchingMask` for scroll
//! (phase/momentumPhase), magnify and touches, and is it needed? Headless part: what Rune already
//! gives (phase + an inferred `momentum` flag). Native part: manual (ignored test).

use rune::{Cx, El, Env, GesturePhase, Runtime, Tx, WheelEvent, col, el};

#[derive(Default)]
struct S {
    log: Vec<(GesturePhase, bool, f32)>,
}

fn view(_: &S, _: &mut Cx<S>) -> El {
    col()
        .size(300.0, 200.0)
        .child(el().key("content").size(300.0, 200.0).on_wheel(
            |s: &mut S, e: WheelEvent, _: &mut Tx| {
                s.log.push((e.phase, e.momentum, e.dy));
                true
            },
        ))
}

fn ev(dy: f32, phase: GesturePhase) -> WheelEvent {
    WheelEvent::new(0.0, dy)
        .at(150.0, 100.0)
        .precise(true)
        .phase(phase)
}

fn run(seq: &[(f32, GesturePhase, f64)]) -> Vec<(GesturePhase, bool, f32)> {
    let mut r = Runtime::new(S::default(), view, (300.0, 200.0), Env::new(false, 1.0));
    r.check_live_only(false);
    r.frame(0.0);
    for &(dy, ph, dt) in seq {
        r.wheel_event(ev(dy, ph));
        r.frame(dt);
    }
    r.state.log.clone()
}

#[test]
fn s10_rune_infers_momentum_from_a_second_phased_run_right_after_the_contact_ends() {
    // winit (vendor/winit/src/platform_impl/macos/view.rs:664) folds NSEvent.momentumPhase into the same
    // TouchPhase as the contact phase: a trackpad flick arrives as two phased runs, contact
    // Began…Ended then momentum Began…Ended. Rune's WheelLock (runtime/scroll/x.rs:370) marks the second
    // run `momentum` when its Began comes within MOMENTUM_GAP of the first run's End.
    use GesturePhase::{Began, Ended, Moved};
    let log = run(&[
        (0.0, Began, 0.016),
        (-8.0, Moved, 0.016),
        (0.0, Ended, 0.016),
        (0.0, Began, 0.016),
        (-6.0, Moved, 0.016),
        (-3.0, Moved, 0.016),
        (0.0, Ended, 0.016),
    ]);
    assert_eq!(
        log,
        vec![
            (Began, false, 0.0),
            (Moved, false, -8.0),
            (Ended, false, 0.0),
            (Began, true, 0.0),
            (Moved, true, -6.0),
            (Moved, true, -3.0),
            (Ended, true, 0.0)
        ]
    );
    // Unflagged, unphased deltas after an End are not momentum (no inference without a Began).
    let log = run(&[
        (0.0, Began, 0.016),
        (-8.0, Moved, 0.016),
        (0.0, Ended, 0.016),
        (-6.0, Moved, 0.016),
    ]);
    assert_eq!(log[3], (Moved, false, -6.0));
    // A new Began long after the End is a new contact, not momentum.
    let log = run(&[
        (0.0, Began, 0.016),
        (-8.0, Moved, 0.016),
        (0.0, Ended, 1.0),
        (0.0, Began, 0.016),
        (-6.0, Moved, 0.016),
    ]);
    assert_eq!(&log[3..], &[(Began, false, 0.0), (Moved, false, -6.0)]);
}

/// Manual procedure (macOS only; needs `objc2`/`block2` + `unsafe`, which this workspace forbids —
/// see docs/icr/W0-SPIKES.md): in a scratch crate outside the workspace lint, install
/// `NSEvent::addLocalMonitorForEventsMatchingMask(ScrollWheel | Magnify | Gesture, block)` from
/// `AppSpec::setup` (main thread), log `phase`, `momentumPhase`, `scrollingDeltaY`,
/// `hasPreciseScrollingDeltas`, `magnification`, `timestamp` and return the event unchanged; run the
/// demo; compare with the `on_wheel`/`on_magnify` log of the same gesture. Rune itself installs the
/// same kind of local monitor (crates/rune/src/input/fn_key.rs:45, platform/macos/pointer.rs:299), so
/// coexistence with winit is established.
#[test]
#[ignore = "manual: native macOS + objc2 (forbidden by workspace unsafe_code lint), docs/SPIKES.md S10"]
fn s10_nsevent_local_monitor_manual() {
    assert_eq!(ev(1.0, GesturePhase::Moved).dy, 1.0);
}
