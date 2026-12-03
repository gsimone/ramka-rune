//! Spike S6 measurement freshness (PLAN §5.2). Owner: **W0-SPIKES**. Verdict → docs/SPIKES.md.
//!
//! Compares `cx.layout` / `cx.window_layout` (read in the view, as `Lb::begin` does), `on_layout_tx`,
//! `on_drawn_layout_tx`, `tx.read_layout` / `tx.read_presented` and `rt.presented` under page scroll,
//! live offsets and resizes; and checks that an overlay mounted at opacity 0 + `a11y_hidden`
//! (ramka's "preparing" phase) is laid out and measurable in the commit that mounts it.

use std::cell::RefCell;

use rune::{Cx, El, Env, Live, Runtime, ScrollSpec, Tx, col, el};

type R4 = Option<[f32; 4]>;

#[derive(Clone, Debug, PartialEq)]
enum Ev {
    View { layout: R4, window: R4, ov_box: R4 },
    OnLayout([f32; 4]),
    OnDrawn([f32; 4]),
    OvBoxLayout([f32; 4]),
    ReadLayout(R4),
    ReadPresented(R4),
}

struct S {
    off: Live<[f32; 2]>,
    w: f32,
    overlay: bool,
    views: RefCell<Vec<Ev>>,
    log: Vec<Ev>,
}

fn view(s: &S, cx: &mut Cx<S>) -> El {
    s.views.borrow_mut().push(Ev::View {
        layout: cx.layout("trigger"),
        window: cx.window_layout("trigger"),
        ov_box: cx.layout("ov-box"),
    });
    let mut root = col()
        .key("root")
        .size(400.0, 400.0)
        .instant_changes()
        .child(
            col()
                .key("page")
                .size(400.0, 400.0)
                .scroll(ScrollSpec::default())
                .child(el().key("spacer").size(400.0, 300.0))
                .child(
                    el().key("trigger")
                        .size(s.w, 100.0)
                        .live_offset(&s.off)
                        .on_layout_tx(|s: &mut S, r, tx: &mut Tx| {
                            s.log.push(Ev::OnLayout(r));
                            tx.live_only();
                        })
                        .on_drawn_layout_tx(|s: &mut S, r, tx: &mut Tx| {
                            s.log.push(Ev::OnDrawn(r));
                            tx.live_only();
                        }),
                )
                .child(el().key("tail").size(400.0, 600.0)),
        );
    if s.overlay {
        root = root.child(
            el().key("ov")
                .absolute(0.0, 0.0)
                .size(400.0, 400.0)
                .opacity(0.0)
                .a11y_hidden()
                .child(
                    el().key("ov-box")
                        .absolute(20.0, 30.0)
                        .size(50.0, 60.0)
                        .on_layout_tx(|s: &mut S, r, tx: &mut Tx| {
                            s.log.push(Ev::OvBoxLayout(r));
                            tx.live_only();
                        }),
                ),
        );
    }
    root
}

fn rt() -> Runtime<S> {
    let s = S {
        off: Live::new([0.0, 0.0]),
        w: 100.0,
        overlay: false,
        views: RefCell::new(vec![]),
        log: vec![],
    };
    let mut r = Runtime::new(s, view, (400.0, 400.0), Env::new(false, 1.0));
    r.check_live_only(false);
    r.frame(0.0);
    r
}

fn views(r: &mut Runtime<S>) -> Vec<Ev> {
    r.state.views.borrow_mut().drain(..).collect()
}

fn log(r: &mut Runtime<S>) -> Vec<Ev> {
    std::mem::take(&mut r.state.log)
}

fn presented(r: &Runtime<S>, k: &str) -> [f32; 4] {
    r.presented(k).unwrap().0
}

const AT: [f32; 4] = [0.0, 300.0, 100.0, 100.0];
const SCROLLED: [f32; 4] = [0.0, 180.0, 100.0, 100.0];

#[test]
fn s6_cx_layout_settles_in_the_first_commit_and_ignores_scroll_and_live_offsets() {
    let mut r = rt();
    // First commit: the view runs, layout lands, the view re-runs with the value (same frame).
    assert_eq!(
        views(&mut r),
        vec![
            Ev::View {
                layout: None,
                window: None,
                ov_box: None
            },
            Ev::View {
                layout: Some(AT),
                window: Some(AT),
                ov_box: None
            }
        ]
    );
    r.update(|_, tx| tx.scroll_to_instant("page", 0.0, 120.0));
    r.frame(0.0);
    r.state.off.snap([30.0, 5.0]);
    r.frame(0.016);
    r.frame(0.016);
    // cx.layout stays at the unscrolled, untransformed layout box.
    let v = views(&mut r);
    assert!(
        v.iter().all(|e| matches!(
            e,
            Ev::View {
                layout: Some(AT),
                ..
            }
        )),
        "{v:?}"
    );
}

#[test]
fn s6_window_layout_and_on_layout_lag_one_frame_behind_a_scroll() {
    let mut r = rt();
    views(&mut r);
    log(&mut r);
    r.update(|_, tx| tx.scroll_to_instant("page", 0.0, 120.0));
    r.frame(0.0);
    // The scroll lands in this frame (presented moved) but the view that ran saw the old window rect.
    assert_eq!(presented(&r, "trigger"), SCROLLED);
    assert_eq!(
        views(&mut r),
        vec![Ev::View {
            layout: Some(AT),
            window: Some(AT),
            ov_box: None
        }]
    );
    // on_layout/on_drawn report the first layout one frame late, too.
    assert_eq!(log(&mut r), vec![Ev::OnLayout(AT), Ev::OnDrawn(AT)]);
    r.frame(0.016);
    assert_eq!(
        views(&mut r),
        vec![Ev::View {
            layout: Some(AT),
            window: Some(SCROLLED),
            ov_box: None
        }]
    );
    assert_eq!(
        log(&mut r),
        vec![Ev::OnLayout(SCROLLED), Ev::OnDrawn(SCROLLED)]
    );
}

#[test]
fn s6_live_offsets_reach_presented_at_once_and_on_drawn_layout_a_frame_later() {
    let mut r = rt();
    r.update(|_, tx| tx.scroll_to_instant("page", 0.0, 120.0));
    r.frame(0.0);
    r.frame(0.016);
    views(&mut r);
    log(&mut r);
    r.state.off.snap([30.0, 5.0]);
    r.frame(0.016);
    let moved = [30.0, 185.0, 100.0, 100.0];
    assert_eq!(presented(&r, "trigger"), moved);
    // No view run, no on_layout (layout didn't change); on_drawn comes next frame.
    assert!(views(&mut r).is_empty());
    assert!(log(&mut r).is_empty());
    r.frame(0.016);
    assert_eq!(log(&mut r), vec![Ev::OnDrawn(moved)]);
}

#[test]
fn s6_read_layout_and_read_presented_answer_before_the_handlers_commit() {
    let mut r = rt();
    r.update(|_, tx| tx.scroll_to_instant("page", 0.0, 120.0));
    r.frame(0.0);
    r.frame(0.016);
    r.state.off.snap([30.0, 5.0]);
    r.frame(0.016);
    r.frame(0.016); // let the pending on_drawn report land
    views(&mut r);
    log(&mut r);
    r.update(|s, tx| {
        s.w = 150.0;
        tx.read_layout("trigger", |s: &mut S, rr, _| s.log.push(Ev::ReadLayout(rr)));
        tx.read_presented("trigger", |s: &mut S, rr, _| {
            s.log.push(Ev::ReadPresented(rr.map(|p| p.0)))
        });
    });
    r.frame(0.0);
    // The view re-runs inside the resize commit and sees the new width (settle loop)…
    assert_eq!(
        views(&mut r),
        vec![
            Ev::View {
                layout: Some(AT),
                window: Some(SCROLLED),
                ov_box: None
            },
            Ev::View {
                layout: Some([0.0, 300.0, 150.0, 100.0]),
                window: Some([0.0, 180.0, 150.0, 100.0]),
                ov_box: None
            },
        ]
    );
    // …while read_layout (window space) and read_presented answered with the pre-commit geometry.
    assert_eq!(
        log(&mut r),
        vec![
            Ev::ReadLayout(Some(SCROLLED)),
            Ev::ReadPresented(Some([30.0, 185.0, 100.0, 100.0]))
        ]
    );
    // instant_changes on the root: presented lands the new width in the same frame (no layout spring).
    assert_eq!(presented(&r, "trigger"), [30.0, 185.0, 150.0, 100.0]);
}

#[test]
fn s6_overlay_at_opacity_zero_and_a11y_hidden_is_laid_out_in_its_mount_commit() {
    let mut r = rt();
    views(&mut r);
    r.update(|s, _| s.overlay = true);
    r.frame(0.0);
    let v = views(&mut r);
    assert_eq!(
        v.last(),
        Some(&Ev::View {
            layout: Some(AT),
            window: Some(AT),
            ov_box: Some([20.0, 30.0, 50.0, 60.0])
        }),
        "{v:?}"
    );
    assert_eq!(r.presented("ov-box"), Some(([20.0, 30.0, 50.0, 60.0], 0.0)));
    assert!(
        r.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("ov-box"))
    );
    r.frame(0.016);
    assert!(log(&mut r).contains(&Ev::OvBoxLayout([20.0, 30.0, 50.0, 60.0])));
}
