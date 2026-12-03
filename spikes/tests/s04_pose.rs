//! Spike S4 zoom pose composition (PLAN §5.2). Owner: **W0-SPIKES**. Verdict → docs/SPIKES.md.
//!
//! ramka draws the zoom wrapper with `transform: scale(z) translate(ox, oy)` about the centre
//! (`L/pose-controller.ts:65`), so a point p (relative to the centre) lands at `c + z·p + z·o`. Rune's
//! `live_offset` is parent-space and not scaled by the element's own `live_scale` (about the centre), so
//! the binding must publish `live_scale(z)` + `live_offset([z·ox, z·oy])`. Checked here on a 100×100 box
//! inside a `clip_soft(0)` host, plus hit testing of the scaled wrapper.

use rune::{Cx, Drag, El, Env, Live, Runtime, Tx, col, el};

struct S {
    scale: Live<f32>,
    offset: Live<[f32; 2]>,
    log: Vec<(&'static str, f32, f32)>,
}

fn view(s: &S, _: &mut Cx<S>) -> El {
    col().size(400.0, 400.0).child(
        el().key("host")
            .absolute(100.0, 100.0)
            .size(200.0, 200.0)
            .clip_soft(0.0)
            .on_drag(|s: &mut S, d: &mut Drag, _: &mut Tx| {
                if d.phase == rune::Phase::Down {
                    s.log.push(("host", d.x, d.y))
                }
            })
            .child(
                el().key("wrap")
                    .absolute(50.0, 50.0)
                    .size(100.0, 100.0)
                    .live_scale(&s.scale)
                    .live_offset(&s.offset)
                    .pixel_snap(false)
                    .on_drag(|s: &mut S, d: &mut Drag, _: &mut Tx| {
                        if d.phase == rune::Phase::Down {
                            s.log.push(("wrap", d.x, d.y))
                        }
                    }),
            ),
    )
}

fn rt() -> Runtime<S> {
    let s = S {
        scale: Live::new(1.0),
        offset: Live::new([0.0, 0.0]),
        log: vec![],
    };
    let mut r = Runtime::new(s, view, (400.0, 400.0), Env::new(false, 2.0));
    r.check_live_only(false);
    r.frame(0.0);
    r
}

/// ramka's mapping of a wrapper-local point (from the layout box's top-left) to window points.
fn ramka_point(layout: [f64; 4], z: f64, o: [f64; 2], p: [f64; 2]) -> [f64; 2] {
    let c = [layout[0] + layout[2] / 2.0, layout[1] + layout[3] / 2.0];
    let rel = [p[0] - layout[2] / 2.0, p[1] - layout[3] / 2.0];
    [c[0] + z * (rel[0] + o[0]), c[1] + z * (rel[1] + o[1])]
}

fn click(r: &mut Runtime<S>, x: f32, y: f32) -> (&'static str, f32, f32) {
    r.state.log.clear();
    r.pointer_down(x, y);
    r.frame(0.0);
    r.pointer_up(x, y);
    r.frame(0.0);
    r.state.log[0]
}

#[test]
fn s4_scale_2_offset_20_presents_the_ramka_rect() {
    let mut r = rt();
    assert_eq!(
        r.presented("wrap"),
        Some(([150.0, 150.0, 100.0, 100.0], 1.0))
    );
    // ramka pose zoom 2, offset (10, 0) → binding publishes live_offset([z·ox, z·oy]) = [20, 0].
    r.state.scale.snap(2.0);
    r.state.offset.snap([20.0, 0.0]);
    r.frame(0.0);
    let (rect, _) = r.presented("wrap").unwrap();
    assert_eq!(rect, [120.0, 100.0, 200.0, 200.0]);
    let tl = ramka_point([150.0, 150.0, 100.0, 100.0], 2.0, [10.0, 0.0], [0.0, 0.0]);
    let br = ramka_point(
        [150.0, 150.0, 100.0, 100.0],
        2.0,
        [10.0, 0.0],
        [100.0, 100.0],
    );
    assert_eq!(
        [
            tl[0] as f32,
            tl[1] as f32,
            (br[0] - tl[0]) as f32,
            (br[1] - tl[1]) as f32
        ],
        rect
    );
    assert_eq!(r.presented_pose("wrap").unwrap().scale(), 2.0);
    // Layout is untouched (no reflow) and the parent clip trims the visible part.
    let info = r
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("wrap"))
        .unwrap();
    assert_eq!(info.target, [150.0, 150.0, 100.0, 100.0]);
    assert_eq!(info.visible, [120.0, 100.0, 180.0, 200.0]);
}

#[test]
fn s4_fractional_pose_matches_within_f32() {
    let mut r = rt();
    let (z, o) = (1.75_f64, [-13.3_f64, 7.9_f64]);
    r.state.scale.snap(z as f32);
    r.state.offset.snap([(z * o[0]) as f32, (z * o[1]) as f32]);
    r.frame(0.0);
    let (rect, _) = r.presented("wrap").unwrap();
    let tl = ramka_point([150.0, 150.0, 100.0, 100.0], z, o, [0.0, 0.0]);
    let br = ramka_point([150.0, 150.0, 100.0, 100.0], z, o, [100.0, 100.0]);
    let want = [tl[0], tl[1], br[0] - tl[0], br[1] - tl[1]];
    for i in 0..4 {
        assert!(
            (f64::from(rect[i]) - want[i]).abs() < 1e-3,
            "{rect:?} vs {want:?}"
        );
    }
}

#[test]
fn s4_hit_testing_follows_the_drawn_rect_and_the_parent_clip() {
    let mut r = rt();
    r.state.scale.snap(2.0);
    r.state.offset.snap([20.0, 0.0]);
    r.frame(0.0);
    // Inside the drawn rect but outside the layout box → the wrapper; Drag x/y are local layout
    // points divided by the drawn scale.
    assert_eq!(click(&mut r, 125.0, 110.0), ("wrap", 2.5, 5.0));
    assert_eq!(click(&mut r, 200.0, 200.0), ("wrap", 40.0, 50.0));
    assert_eq!(click(&mut r, 290.0, 250.0), ("wrap", 85.0, 75.0));
    // Left of the drawn rect (x < 120) → falls through to the host.
    assert_eq!(click(&mut r, 115.0, 105.0), ("host", 15.0, 5.0));
    // Drawn but clipped away by the host (x > 300): nothing under the pointer handles it.
    assert!(
        r.element_at(310.0, 200.0)
            .is_none_or(|p| p.key() != Some("wrap"))
    );
}
