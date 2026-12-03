//! Spike S8 wheel and magnify data (PLAN §5.2). Owner: **W0-SPIKES**. Verdict → docs/SPIKES.md.
//!
//! Headless: per-event delivery, phase/momentum/precise/notch fields, Ctrl+wheel → `MagnifyEvent{wheel}`
//! inverse (GES-631/633 adapter), line → px (GES-161), physical Control key routing (GES-630).
//! Native/web parts (macOS momentum phases, web rAF coalescing) are a manual procedure (ignored test).

use rune::{
    App, AppSpec, Cx, El, Env, GesturePhase, Key, KeyEvent, MagnifyEvent, Modifier, Mods,
    PhysicalInput, PhysicalKeyCode, Runtime, Tx, WheelEvent, col, el,
};

#[derive(Clone, Debug, PartialEq)]
enum Ev {
    Wheel {
        dy: f32,
        phase: GesturePhase,
        momentum: bool,
        precise: bool,
        notch: bool,
        ctrl: bool,
    },
    Magnify {
        delta: f32,
        phase: GesturePhase,
        wheel: bool,
    },
    Capture(Key),
    ElKey(Key),
    AppKey(Key, bool),
}

#[derive(Default)]
struct S {
    log: Vec<Ev>,
}

fn view(_: &S, _: &mut Cx<S>) -> El {
    col().size(400.0, 300.0).child(
        el().key("content")
            .size(400.0, 300.0)
            .focusable(true)
            .on_wheel(|s: &mut S, e: WheelEvent, _: &mut Tx| {
                s.log.push(Ev::Wheel {
                    dy: e.dy,
                    phase: e.phase,
                    momentum: e.momentum,
                    precise: e.precise,
                    notch: e.notch,
                    ctrl: e.mods.ctrl,
                });
                true
            })
            .on_magnify(|s: &mut S, e: MagnifyEvent, _: &mut Tx| {
                s.log.push(Ev::Magnify {
                    delta: e.delta,
                    phase: e.phase,
                    wheel: e.wheel,
                });
                true
            })
            .on_key(|s: &mut S, e: &KeyEvent, _: &mut Tx| {
                s.log.push(Ev::ElKey(e.key.clone()));
                false
            }),
    )
}

fn capture(s: &mut S, e: &KeyEvent, _: &mut Tx) -> bool {
    s.log.push(Ev::Capture(e.key.clone()));
    false
}

fn app_key(s: &mut S, e: &KeyEvent, _: &mut Tx) -> bool {
    s.log.push(Ev::AppKey(e.key.clone(), e.mods.ctrl));
    false
}

fn rt() -> Runtime<S> {
    let spec = AppSpec::new("s8", (400.0, 300.0), S::default, view);
    let mut r = App::new(spec)
        .on_key_capture(capture)
        .headless_runtime((400.0, 300.0), Env::new(false, 1.0));
    r.on_key = Some(app_key);
    r.check_live_only(false);
    r.frame(0.0);
    r
}

fn wheel(dy: f32) -> WheelEvent {
    WheelEvent::new(0.0, dy).at(200.0, 150.0).precise(true)
}

#[test]
fn s8_every_wheel_event_reaches_on_wheel_no_headless_coalescing() {
    let mut r = rt();
    for i in 0..3 {
        r.wheel_event(wheel(-10.0 - i as f32));
    }
    r.frame(0.016);
    let dys: Vec<f32> = r
        .state
        .log
        .iter()
        .map(|e| {
            if let Ev::Wheel { dy, .. } = e {
                *dy
            } else {
                f32::NAN
            }
        })
        .collect();
    assert_eq!(dys, vec![-10.0, -11.0, -12.0]);
}

#[test]
fn s8_phase_momentum_precise_reach_the_owner() {
    let mut r = rt();
    r.wheel_event(wheel(0.0).phase(GesturePhase::Began));
    r.frame(0.016);
    r.wheel_event(wheel(-5.0).phase(GesturePhase::Moved));
    r.frame(0.016);
    r.wheel_event(wheel(0.0).phase(GesturePhase::Ended));
    r.frame(0.016);
    r.wheel_event(wheel(-3.0).phase(GesturePhase::Moved).momentum(true));
    r.frame(0.016);
    let w = |dy, phase, momentum| Ev::Wheel {
        dy,
        phase,
        momentum,
        precise: true,
        notch: false,
        ctrl: false,
    };
    assert_eq!(
        r.state.log,
        vec![
            w(0.0, GesturePhase::Began, false),
            w(-5.0, GesturePhase::Moved, false),
            w(0.0, GesturePhase::Ended, false),
            w(-3.0, GesturePhase::Moved, true), // momentum after lift goes to the same owner (GES-160)
        ]
    );
}

#[test]
fn s8_notch_flag_is_decided_per_run_by_rune() {
    let notch_ev = Ev::Wheel {
        dy: -40.0,
        phase: GesturePhase::Moved,
        momentum: false,
        precise: false,
        notch: true,
        ctrl: false,
    };
    // A fresh run: the host's notch flag survives.
    let mut r = rt();
    r.wheel_event(WheelEvent::new(0.0, -40.0).at(200.0, 150.0).notch(true));
    r.frame(0.016);
    assert_eq!(r.state.log, vec![notch_ev.clone()]);
    // The same delta inside a run that started with precise deltas: Rune's run classifier
    // (`wheel_notched`) reports notch = false. `notch` is a property of the run, not of the event; the
    // adapter keys GES-161 off `precise` (deltaMode) instead.
    let mut r = rt();
    r.wheel_event(wheel(-10.0));
    r.frame(0.016);
    r.wheel_event(WheelEvent::new(0.0, -40.0).at(200.0, 150.0).notch(true));
    r.frame(0.016);
    assert_eq!(
        r.state.log[1],
        Ev::Wheel {
            dy: -40.0,
            phase: GesturePhase::Moved,
            momentum: false,
            precise: false,
            notch: false,
            ctrl: false
        }
    );
}

#[test]
fn s8_ctrl_wheel_headless_is_a_plain_wheel_conversion_lives_in_the_host_layer() {
    // `pinch_wheel` (Ctrl+wheel → MagnifyEvent{wheel}) is pub(crate) and only called from
    // `input::host_events` (native winit and web). Runtime::wheel_event with ctrl stays a wheel, so the
    // harness must inject MagnifyEvent{wheel: true} itself to model Ctrl+wheel.
    let mut r = rt();
    r.wheel_event(wheel(-40.0).mods(Mods {
        ctrl: true,
        ..Mods::default()
    }));
    r.frame(0.016);
    r.magnify_event(
        MagnifyEvent::new(0.0)
            .at(200.0, 150.0)
            .phase(GesturePhase::Began),
    );
    r.frame(0.016);
    r.magnify_event(MagnifyEvent::new(0.1).at(200.0, 150.0));
    r.frame(0.016);
    r.magnify_event(
        MagnifyEvent::new(0.0)
            .at(200.0, 150.0)
            .phase(GesturePhase::Ended),
    );
    r.frame(0.016);
    r.magnify_event(MagnifyEvent::new(0.2).at(200.0, 150.0).wheel(true));
    r.frame(0.016);
    assert_eq!(
        r.state.log,
        vec![
            Ev::Wheel {
                dy: -40.0,
                phase: GesturePhase::Moved,
                momentum: false,
                precise: true,
                notch: false,
                ctrl: true
            },
            Ev::Magnify {
                delta: 0.0,
                phase: GesturePhase::Began,
                wheel: false
            },
            Ev::Magnify {
                delta: 0.1,
                phase: GesturePhase::Moved,
                wheel: false
            },
            Ev::Magnify {
                delta: 0.0,
                phase: GesturePhase::Ended,
                wheel: false
            },
            Ev::Magnify {
                delta: 0.2,
                phase: GesturePhase::Moved,
                wheel: true
            },
        ]
    );
}

/// Rune `runtime/input/gesture.rs`: `PINCH_WHEEL = 200.0`, `PINCH_WHEEL_STEP = 1.2` (f32).
fn rune_pinch_wheel(dy: f32, ticks: Option<f32>) -> f32 {
    match ticks {
        Some(t) => 1.2_f32.powf(t) - 1.0,
        None => dy / 200.0,
    }
}

#[test]
fn s8_ctrl_wheel_magnify_inverse_recovers_dom_delta() {
    // Precise (every web Ctrl+wheel — the web host always passes ticks: None — and native pixel deltas):
    // DOM deltaY = −dy = −200·delta. Exact for dyadic values, else within f32 rounding.
    for dom in [
        -120.0_f64, -100.0, -53.0, -4.0, -1.0, 0.5, 3.0, 7.25, 100.0, 240.0,
    ] {
        let dy = (-dom) as f32; // Rune dy = content motion = −DOM deltaY
        let delta = rune_pinch_wheel(dy, None);
        let back = -200.0 * f64::from(delta);
        assert!(
            (back - dom).abs() <= dom.abs() * 1e-6 + 1e-9,
            "{dom} → {back}"
        );
    }
    // Notched (native line deltas): delta = 1.2^ticks − 1 → ticks = ln(1+δ)/ln 1.2, then
    // DOM deltaY = −ticks · LINE_POINTS(40) (GES-161: 40 px per line, deltaMode 0).
    for ticks in [-3.0_f32, -1.0, 1.0, 2.0, 0.5] {
        let delta = rune_pinch_wheel(0.0, Some(ticks));
        let t = (1.0 + f64::from(delta)).ln() / 1.2_f64.ln();
        assert!((t - f64::from(ticks)).abs() < 1e-5, "{ticks} → {t}");
        let dom = -t * 40.0;
        assert!((dom + f64::from(ticks) * 40.0).abs() < 1e-3);
    }
}

#[test]
fn s8_line_points_default_is_platform_and_overridable() {
    let mut r = rt();
    // None = platform default: 40 pt on macOS and web (`runtime::LINE_POINTS`), 120 on Linux, SPI on
    // Windows. GES-161 wants 40 px everywhere → the demo sets it explicitly.
    assert_eq!(r.wheel_line(), None);
    r.set_wheel_line(Some(40.0));
    assert_eq!(r.wheel_line(), Some(40.0));
}

fn ctrl_key(r: &mut Runtime<S>, pressed: bool) {
    let mods = Mods {
        ctrl: pressed,
        ..Mods::default()
    };
    r.physical_input(PhysicalInput::Key {
        key: PhysicalKeyCode::ControlLeft,
        mods,
        pressed,
        repeat: false,
        text: None,
        consumed_mods: Mods::default(),
    });
    r.physical_input(PhysicalInput::Modifiers(mods));
    r.frame(0.016);
}

#[test]
fn s8_physical_control_reaches_only_app_on_key_and_only_with_modifier_keys() {
    let mut r = rt();
    r.update(|_, tx| tx.focus("content", false));
    r.frame(0.0);
    // Default: a bare Control press/release reaches no handler at all.
    ctrl_key(&mut r, true);
    ctrl_key(&mut r, false);
    assert!(r.state.log.is_empty(), "{:?}", r.state.log);
    // With App::modifier_keys / set_modifier_keys(true): Key::Modifier reaches AppSpec::on_key (and a
    // focused text input) — not on_key_capture, not the focused element's on_key.
    r.set_modifier_keys(true);
    ctrl_key(&mut r, true);
    ctrl_key(&mut r, false);
    assert_eq!(
        r.state.log,
        vec![
            Ev::AppKey(
                Key::Modifier {
                    modifier: Modifier::ControlLeft,
                    pressed: true
                },
                true
            ),
            Ev::AppKey(
                Key::Modifier {
                    modifier: Modifier::ControlLeft,
                    pressed: false
                },
                false
            ),
        ]
    );
    r.state.log.clear();
    // Ordinary keys go capture → element → app.
    r.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    r.frame(0.016);
    assert_eq!(
        r.state.log,
        vec![
            Ev::Capture(Key::Escape),
            Ev::ElKey(Key::Escape),
            Ev::AppKey(Key::Escape, false)
        ]
    );
}

/// Manual procedure (native macOS + Chrome/Safari): log every `on_wheel` / `on_magnify` with
/// `tx.input_time()` in a scratch build of the demo; on macOS do a slow and a fast two-finger swipe and
/// a pinch; on web open the same build next to a DOM logging page (`wheel` listener recording
/// `deltaY, deltaMode, ctrlKey, timeStamp`) and repeat. Record: event counts per swipe (web
/// coalescing per rAF), phases Began/Moved/Ended + momentum on macOS, phase always Moved and
/// momentum false on web, Ctrl+wheel and trackpad-pinch arriving as `MagnifyEvent{wheel: true}` on
/// web, and physical Control keydown on web reaching AppSpec::on_key.
#[test]
#[ignore = "manual: needs native macOS trackpad / browser (docs/SPIKES.md S8 procedure)"]
fn s8_native_and_web_wheel_logging_manual() {
    assert_eq!(rune_pinch_wheel(-200.0, None), -1.0);
}
