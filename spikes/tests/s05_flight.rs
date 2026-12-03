//! Spike S5 owned morph flight cost and commits (PLAN §5.2). Owner: **W0-SPIKES**. Verdict → docs/SPIKES.md.
//!
//! Questions: does a `live_rect` box + `clip_corners` radius re-committed per frame from `poll` land
//! exactly (no spring) with `instant_changes`; what does `live_opacity` on the `ramka/layer` subtree
//! report and cost with 14 slides; how does `El::matched` compare (RUNE-NOTES §7.5 A vs B).

use rune::{Color, Curve, Cx, Drag, Easing, El, Env, Live, Runtime, Transition, Tx, col, el, row};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Variant {
    /// `instant_changes()` + `transition(Transition::none())`: the binding's recipe.
    Recipe,
    /// `instant_changes()` only: its own entrance still fades (0.3 s).
    InstantOnly,
    /// Neither: the per-frame radius commit springs.
    Plain,
}

struct S {
    variant: Variant,
    flying: bool,
    t0: f64,
    radius: f32,
    flight_box: Live<[f32; 4]>,
    img: Live<[f32; 4]>,
    layer_op: Live<f32>,
    drags: u32,
}

const DUR: f64 = 0.4;

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Stand-in for `MorphRun::sample`: box and radius at time `t` since start.
fn sample(t: f64) -> ([f32; 4], f32) {
    let q = (t / DUR).clamp(0.0, 1.0) as f32;
    (
        [
            lerp(40.0, 100.0, q),
            lerp(40.0, 60.0, q),
            lerp(80.0, 600.0, q),
            lerp(60.0, 400.0, q),
        ],
        lerp(12.0, 0.0, q),
    )
}

fn slides(p: &str) -> El {
    let mut r = row().key(format!("{p}-track"));
    for i in 0..14 {
        r = r.child(
            el().key(format!("{p}-slide-{i}"))
                .size(60.0, 60.0)
                .fill(Color::p3(0.2, 0.3, 0.4))
                .child(el().size(30.0, 30.0).fill(Color::WHITE)),
        );
    }
    r
}

fn view(s: &S, _: &mut Cx<S>) -> El {
    let mut flight = el()
        .key("flight")
        .absolute(0.0, 0.0)
        .size(10.0, 10.0)
        .live_rect(&s.flight_box)
        .corners([s.radius; 4])
        .clip_corners([s.radius; 4])
        .pixel_snap(false)
        .fill(Color::p3(1.0, 0.0, 0.0))
        .child(
            el().key("flight-img")
                .absolute(0.0, 0.0)
                .size(10.0, 10.0)
                .live_rect(&s.img)
                .fill(Color::p3(0.0, 1.0, 0.0)),
        );
    match s.variant {
        Variant::Recipe => flight = flight.instant_changes().transition(Transition::none()),
        Variant::InstantOnly => flight = flight.instant_changes(),
        Variant::Plain => {}
    }
    let mut root = col()
        .key("root")
        .size(800.0, 600.0)
        .on_drag(|s: &mut S, _d: &mut Drag, _tx: &mut Tx| s.drags += 1)
        .child(slides("page"))
        .child(
            el().key("layer")
                .absolute(0.0, 0.0)
                .size(800.0, 600.0)
                .instant_changes()
                .transition(Transition::none())
                .live_opacity(&s.layer_op)
                .child(slides("lb")),
        );
    if s.flying {
        root = root.child(flight);
    }
    root
}

fn poll(s: &mut S, now: f64, tx: &mut Tx) -> bool {
    if !s.flying {
        return false;
    }
    let (b, r) = sample(now - s.t0);
    s.flight_box.snap(b);
    s.img.snap([0.0, 0.0, b[2], b[3]]);
    s.layer_op.snap(((now - s.t0) / DUR).clamp(0.0, 1.0) as f32);
    tx.wake_after(std::time::Duration::ZERO);
    let changed = s.radius != r;
    s.radius = r;
    changed
}

struct Frame {
    rect: [f32; 4],
    want: [f32; 4],
    radius: f32,
    want_r: f32,
    opacity: f32,
    layer_opacity: f32,
}

/// Mount the flight from a caused commit (as a trigger click does), then 60 frames at 120 Hz with a
/// mouse drag over frames 20..30 (prompted commits mid-flight).
fn run(variant: Variant) -> (Vec<Frame>, u64, std::time::Duration) {
    let s = S {
        variant,
        flying: false,
        t0: 0.0,
        radius: 12.0,
        flight_box: Live::new([40.0, 40.0, 80.0, 60.0]),
        img: Live::new([0.0; 4]),
        layer_op: Live::new(0.0),
        drags: 0,
    };
    let mut r = Runtime::new(s, view, (800.0, 600.0), Env::new(false, 2.0));
    r.poll = Some(poll);
    r.check_live_only(false);
    r.frame(0.0);
    r.update(|s, tx| {
        s.flying = true;
        s.t0 = tx.clock();
    });
    let dt = 1.0 / 120.0;
    let c0 = r.stats.commits;
    let w0 = std::time::Instant::now();
    let mut t = 0.0;
    let mut out = Vec::new();
    for i in 0..60 {
        if i == 20 {
            r.pointer_down(400.0, 300.0);
        }
        if i > 20 && i < 30 {
            r.pointer_move(400.0 + i as f32, 300.0);
        }
        if i == 30 {
            r.pointer_up(430.0, 300.0);
        }
        r.frame(dt);
        t += dt;
        let els = r.elements();
        let info = els
            .iter()
            .find(|e| e.key.as_deref() == Some("flight"))
            .unwrap();
        let layer = els
            .iter()
            .find(|e| e.key.as_deref() == Some("layer"))
            .unwrap();
        let (want, want_r) = sample(t);
        out.push(Frame {
            rect: info.rect,
            want,
            radius: info.radius,
            want_r,
            opacity: info.opacity,
            layer_opacity: layer.opacity,
        });
    }
    assert!(r.state.drags > 0);
    (out, r.stats.commits - c0, w0.elapsed())
}

#[test]
fn s5_recipe_live_rect_and_per_frame_radius_land_exactly() {
    let (frames, commits, wall) = run(Variant::Recipe);
    for (i, f) in frames.iter().enumerate() {
        for k in 0..4 {
            assert!(
                (f.rect[k] - f.want[k]).abs() < 1e-3,
                "frame {i}: {:?} vs {:?}",
                f.rect,
                f.want
            );
        }
        // The radius commit from poll lands the same frame, including frames with input (20..30).
        assert_eq!(f.radius, f.want_r, "frame {i}");
        // No entrance fade on the flight itself.
        assert_eq!(f.opacity, 1.0, "frame {i}");
    }
    // The layer's live_opacity is the effective opacity of the subtree (an offscreen layer while < 1).
    assert!((frames[23].layer_opacity - 0.5).abs() < 1e-6);
    // Cost: one view commit per frame while the radius changes (48 frames until q = 1), headless.
    assert!(commits <= 60, "{commits}");
    eprintln!(
        "S5 recipe: {commits} commits over 60 frames, {wall:?} wall (debug, headless, 28 slides)"
    );
}

#[test]
fn s5_instant_changes_alone_keeps_the_elements_own_entrance_fade() {
    let (frames, ..) = run(Variant::InstantOnly);
    // "Its own entrance and exit keep their transition" (el/motion.rs:202): 0.3 s fade-in.
    assert!(frames[0].opacity < 0.05, "{}", frames[0].opacity);
    assert!(frames[23].opacity < 1.0 && frames[23].opacity > 0.9);
    // Radius is still exact.
    assert!(frames.iter().all(|f| f.radius == f.want_r));
}

#[test]
fn s5_without_instant_changes_the_radius_springs() {
    let (frames, ..) = run(Variant::Plain);
    // Poll commits retarget a radius spring that a caused commit started: it lags (11.6 vs 10.5 at
    // frame 5) and only lands during instant drag-move commits.
    assert!(
        frames[5].radius - frames[5].want_r > 1.0,
        "{} vs {}",
        frames[5].radius,
        frames[5].want_r
    );
    assert!(frames[55].radius > 0.5, "{}", frames[55].radius);
}

// --- Option A: El::matched -------------------------------------------------------------------------

#[derive(Default)]
struct M {
    open: bool,
    instant_parent: bool,
}

fn mview(s: &M, _: &mut Cx<M>) -> El {
    let curve = Curve::tween(0.4, Easing::LINEAR);
    let mut root = col().key("root").size(800.0, 600.0);
    if s.open {
        let mut host = el()
            .key("host")
            .absolute(0.0, 0.0)
            .size(800.0, 600.0)
            .child(
                el().key("dst")
                    .absolute(100.0, 60.0)
                    .size(600.0, 400.0)
                    .fill(Color::WHITE)
                    .matched("m")
                    .matched_motion(curve),
            );
        if s.instant_parent {
            host = host.instant_changes();
        }
        root = root.child(host);
    } else {
        root = root.child(
            el().key("src")
                .absolute(40.0, 40.0)
                .size(80.0, 60.0)
                .fill(Color::WHITE)
                .matched("m")
                .matched_motion(curve),
        );
    }
    root
}

fn matched_mid(instant_parent: bool) -> [f32; 4] {
    let mut r = Runtime::new(
        M {
            open: false,
            instant_parent,
        },
        mview,
        (800.0, 600.0),
        Env::new(false, 2.0),
    );
    r.check_live_only(false);
    r.frame(0.0);
    r.update(|s, _| s.open = true);
    r.frame(0.0);
    r.frame(0.2);
    r.presented("dst").unwrap().0
}

#[test]
fn s5_matched_flies_on_a_continuous_curve_even_under_instant_changes() {
    let mid = matched_mid(false);
    // Half-way on a linear tween: the rect is mid-flight (a continuous Rune curve, not ramka's
    // sampled keyframes; no elliptical radius, interruptible).
    assert!(mid[2] > 80.0 && mid[2] < 600.0, "{mid:?}");
    let mid_i = matched_mid(true);
    eprintln!("S5 matched mid: {mid:?}; under instant_changes parent: {mid_i:?}");
    assert!(mid_i[2] > 80.0 && mid_i[2] < 600.0, "{mid_i:?}");
}
