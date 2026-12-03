//! Spike S3 frame driver, clock and input_time mapping (PLAN §5.2). Owner: **W0-SPIKES**. Verdict → docs/SPIKES.md.
//!
//! Questions: `poll` + `wake_after(ZERO)` cadence; `wake_at` precision; is `tx.clock()` equal in `poll`
//! and the handlers that follow; does "input pending → defer core frame() to the follow-up poll round"
//! work (PLAN §3.2 "Input-before-rAF ordering"); `input_time()` → clock mapping.

use std::time::Duration;

use rune::{Cx, Drag, El, Env, Runtime, Tx, col, el};

#[derive(Clone, Debug, PartialEq)]
enum Ev {
    Poll {
        now: f64,
        clock: f64,
        waiting: bool,
    },
    /// The binding's core `frame()` step ran at this time.
    CoreFrame {
        now: f64,
    },
    Drag {
        clock: f64,
        input_time: bool,
    },
}

#[derive(Default)]
struct S {
    log: Vec<Ev>,
    anim: bool,
    due: Option<f64>,
    /// Binding pattern under test: defer `frame()` to the follow-up poll when input is waiting.
    defer: bool,
    /// The guard: `now` of the poll that deferred (only one deferral per frame).
    deferred_at: Option<f64>,
    /// Naive pattern (no guard), to show why the guard is needed.
    defer_unguarded: bool,
    live: bool,
    req: bool,
}

fn view(_: &S, _: &mut Cx<S>) -> El {
    col()
        .size(200.0, 200.0)
        .child(el().key("box").size(100.0, 100.0).on_drag(
            |s: &mut S, _d: &mut Drag, tx: &mut Tx| {
                s.log.push(Ev::Drag {
                    clock: tx.clock(),
                    input_time: tx.input_time().is_some(),
                });
                if s.live {
                    tx.live_only();
                }
                if s.req {
                    tx.request_poll();
                }
            },
        ))
}

fn poll(s: &mut S, now: f64, tx: &mut Tx) -> bool {
    s.log.push(Ev::Poll {
        now,
        clock: tx.clock(),
        waiting: tx.input_waiting(),
    });
    if s.anim {
        tx.wake_after(Duration::ZERO);
    }
    if let Some(d) = s.due
        && now < d
    {
        tx.wake_at(d);
    }
    if s.defer_unguarded && tx.input_waiting() {
        tx.request_poll();
        return false;
    }
    if s.defer {
        if tx.input_waiting() && s.deferred_at != Some(now) {
            s.deferred_at = Some(now);
            tx.request_poll();
            return false;
        }
        s.log.push(Ev::CoreFrame { now });
    }
    false
}

fn rt() -> Runtime<S> {
    let mut r = Runtime::new(S::default(), view, (200.0, 200.0), Env::new(false, 1.0));
    r.poll = Some(poll);
    r.check_live_only(false);
    r.frame(0.0);
    r.state.log.clear();
    r
}

fn polls(r: &Runtime<S>) -> Vec<f64> {
    r.state
        .log
        .iter()
        .filter_map(|e| {
            if let Ev::Poll { now, .. } = e {
                Some(*now)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn s3_wake_after_zero_polls_once_per_frame_with_deadline_now() {
    let mut r = rt();
    r.state.anim = true;
    let dt = 1.0 / 120.0;
    let mut clock = 0.0;
    let mut want = Vec::new();
    for _ in 0..4 {
        r.frame(dt);
        clock += dt;
        want.push(clock);
        // The deadline a ZERO wake leaves is the current clock: "the next frame".
        assert_eq!(r.wake_deadline(), Some(clock));
    }
    assert_eq!(polls(&r), want);
    r.state.anim = false;
    r.frame(dt);
    assert_eq!(r.wake_deadline(), None, "no wake asked → idle");
    // No wake: further frames still poll (headless frame() always polls once), nothing more.
    let n = polls(&r).len();
    r.frame(dt);
    assert_eq!(polls(&r).len(), n + 1);
}

#[test]
fn s3_wake_at_lands_within_a_nanosecond_and_coarse_steps_stop_at_it() {
    let mut r = rt();
    r.state.due = Some(0.5);
    r.frame(0.0);
    let deadline = r.wake_deadline().unwrap();
    // Duration nanosecond rounding: due + ≤ 1 ns (0.5000000003333334 here).
    assert!(deadline >= 0.5 && deadline - 0.5 < 1e-9, "{deadline}");
    r.state.log.clear();
    r.frame(1.0); // one coarse headless step across the deadline
    let p = polls(&r);
    assert_eq!(p.len(), 2, "{p:?}");
    assert_eq!(p[0], deadline); // stopped at the timer
    assert!((p[1] - 1.0).abs() < 1e-12); // then the step's own poll
    // In lightbox ms the timer fires at 500.0000003 ms: `due ≤ now` holds, error ≪ 1 µs.
    assert!(p[0] * 1000.0 >= 500.0 && p[0] * 1000.0 - 500.0 < 1e-6);
}

#[test]
fn s3_handlers_see_the_poll_clock_and_a_follow_up_poll_runs_after_non_live_handlers() {
    let mut r = rt();
    r.pointer_down(50.0, 50.0);
    assert!(r.has_pending_input());
    r.frame(0.01);
    let t = 0.01;
    assert_eq!(
        r.state.log,
        vec![
            Ev::Poll {
                now: t,
                clock: t,
                waiting: true
            },
            Ev::Drag {
                clock: t,
                input_time: false
            }, // input_time() is None headless
            Ev::Poll {
                now: t,
                clock: t,
                waiting: true
            }, // follow-up round, same clock
        ]
    );
    r.state.log.clear();
    // A live_only handler gets no follow-up poll…
    r.state.live = true;
    r.pointer_move(55.0, 50.0);
    r.frame(0.01);
    assert_eq!(
        r.state.log,
        vec![
            Ev::Poll {
                now: 0.02,
                clock: 0.02,
                waiting: true
            },
            Ev::Drag {
                clock: 0.02,
                input_time: false
            }
        ]
    );
    r.state.log.clear();
    // …unless it calls tx.request_poll().
    r.state.req = true;
    r.pointer_move(60.0, 50.0);
    r.frame(0.01);
    assert_eq!(r.state.log.len(), 3);
    assert!(matches!(r.state.log[2], Ev::Poll { waiting: true, .. }));
}

#[test]
fn s3_defer_core_frame_to_follow_up_poll_when_input_waiting() {
    let mut r = rt();
    r.state.defer = true;
    r.state.live = true; // the binding's handlers are live-only most of the time
    r.pointer_down(50.0, 50.0);
    r.frame(0.01);
    let t = 0.01;
    // Chromium order: input handlers, then rAF callbacks. poll defers via request_poll; the follow-up
    // round runs after the handler, at the same clock, and runs the core frame there — exactly once.
    assert_eq!(
        r.state.log,
        vec![
            Ev::Poll {
                now: t,
                clock: t,
                waiting: true
            },
            Ev::Drag {
                clock: t,
                input_time: false
            },
            Ev::Poll {
                now: t,
                clock: t,
                waiting: true
            },
            Ev::CoreFrame { now: t },
        ]
    );
    r.state.log.clear();
    // A frame without input runs the core frame in the first poll.
    r.frame(0.01);
    assert_eq!(
        r.state.log,
        vec![
            Ev::Poll {
                now: 0.02,
                clock: 0.02,
                waiting: false
            },
            Ev::CoreFrame { now: 0.02 }
        ]
    );
}

#[test]
fn s3_unguarded_deferral_spins_to_max_poll_rounds() {
    // input_waiting() stays true in every follow-up round of an input frame, so a poll that defers
    // whenever it is true re-requests until MAX_POLL_ROUNDS (4) and Rune prints a debug warning.
    let mut r = rt();
    r.state.defer_unguarded = true;
    r.state.live = true;
    r.pointer_down(50.0, 50.0);
    r.frame(0.01);
    assert_eq!(polls(&r).len(), 5, "{:?}", r.state.log);
    assert!(
        r.state
            .log
            .iter()
            .all(|e| !matches!(e, Ev::Poll { waiting: false, .. }))
    );
}

#[test]
fn s3_update_runs_at_the_last_polled_clock() {
    let mut r = rt();
    r.frame(0.25);
    let mut seen = 0.0;
    r.update(|_, tx| seen = tx.clock());
    assert_eq!(seen, 0.25);
}

/// Reference for `ramka::clock::InputClock` (I-INPUT owns the real one): anchor `(Instant, now_ms)` in
/// poll; `t = anchor_ms + (input − anchor)` clamped to `≤ now_ms`; `None` → `now_ms`.
fn map(anchor: (rune::time::Instant, f64), input: Option<rune::time::Instant>, now_ms: f64) -> f64 {
    let Some(i) = input else { return now_ms };
    let d = if i >= anchor.0 {
        i.duration_since(anchor.0).as_secs_f64() * 1000.0
    } else {
        -(anchor.0.duration_since(i).as_secs_f64() * 1000.0)
    };
    let t = anchor.1 + d;
    if t > now_ms { now_ms } else { t }
}

#[test]
fn s3_input_clock_mapping_arithmetic_on_rune_instant() {
    let a = rune::time::Instant::now();
    let anchor = (a, 1000.0);
    let later = a + Duration::from_micros(4_500);
    // Input stamped 4.5 ms after the anchor, handled in a frame at 1016 ms → 1004.5 ms.
    assert!((map(anchor, Some(later), 1016.0) - 1004.5).abs() < 1e-9);
    // Coalesced input older than the anchor maps before it (previous frame interval).
    let earlier = a.checked_sub(Duration::from_millis(3)).unwrap();
    assert!((map(anchor, Some(earlier), 1016.0) - 997.0).abs() < 1e-9);
    // Clamped to now; headless None → now.
    assert_eq!(
        map(anchor, Some(a + Duration::from_millis(40)), 1016.0),
        1016.0
    );
    assert_eq!(map(anchor, None, 1016.0), 1016.0);
}

/// Manual procedure (native macOS and web): needs a real window and platform input, so it cannot run
/// headless. Steps (results recorded in docs/SPIKES.md S3):
/// 1. `cargo run -p ramka-demo -- --trace /tmp/s3.jsonl` (debug build) on macOS; on web
///    `scripts/web.sh` + `python3 -m http.server -d target/web`.
/// 2. Instrument a scratch copy of the demo's `poll` to log `(now, rune::time::Instant::now())` and the
///    content `on_drag`/`on_wheel` to log `(tx.clock(), tx.input_time())`.
/// 3. Drag and trackpad-scroll for 2 s at 120 Hz. Check: poll cadence = display rate while
///    `wake_after(ZERO)` is asked; `input_time` is Some on macOS (NSEvent timestamp) and on web
///    (PointerEvent.timeStamp mapped by the bridge); mapped `t` lies in `(prev_now, now]`.
#[test]
#[ignore = "manual: needs a native macOS window / browser (docs/SPIKES.md S3 procedure)"]
fn s3_native_and_web_input_time_mapping_manual() {
    let anchor = (rune::time::Instant::now(), 0.0);
    assert_eq!(map(anchor, None, 16.0), 16.0);
}
