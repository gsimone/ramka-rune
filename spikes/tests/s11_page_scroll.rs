//! Spike S11 page scrolling (PLAN §5.2). Owner: **W0-SPIKES**. Verdict → docs/SPIKES.md.
//!
//! The homepage is a Rune `scroll()` viewport (owner decision: full-window canvas, page scrolling
//! emulated inside Rune). Checks: `tx.scroll_to_instant(key, x, y)` (Effect::ScrollPageTo), reading the
//! page offset/max for STI-010 (`Measurements.page_scroll{,_max}`), the modal swallowing page wheels
//! while still allowing programmatic scrolls (LCK-001).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rune::{Cx, El, Env, Runtime, ScrollPos, ScrollSpec, Tx, WheelEvent, col, el};

type Pos = ([f32; 2], [f32; 2]);

struct S {
    open: bool,
    layer_wheel: bool,
    /// Binding-side mirror of the page scroll, written by `on_scroll_offset` (no `&mut S` there).
    pos: Rc<Cell<Pos>>,
    /// `cx.window_layout(tile) − cx.layout(tile)` as the view sees it.
    view_offset: RefCell<Vec<f32>>,
    wheels: u32,
}

fn view(s: &S, cx: &mut Cx<S>) -> El {
    if let (Some(l), Some(w)) = (cx.layout("tile"), cx.window_layout("tile")) {
        s.view_offset.borrow_mut().push(l[1] - w[1]);
    }
    let p = s.pos.clone();
    let mut root = col().key("root").size(400.0, 300.0).child(
        col()
            .key("page")
            .size(400.0, 300.0)
            .scroll(ScrollSpec::default())
            .on_scroll_offset(move |at: ScrollPos| p.set((at.offset, at.max)))
            .child(el().key("spacer").size(400.0, 500.0))
            .child(el().key("tile").size(100.0, 100.0))
            .child(el().key("tail").size(400.0, 400.0)),
    );
    if s.open {
        let mut layer = el()
            .key("layer")
            .absolute(0.0, 0.0)
            .size(400.0, 300.0)
            .focusable(true)
            .autofocus()
            .modal_tx(false, |s: &mut S, _: &mut Tx| s.open = false);
        if s.layer_wheel {
            layer = layer.on_wheel(|s: &mut S, _e: WheelEvent, _tx: &mut Tx| {
                s.wheels += 1;
                false
            });
        }
        root = root.child(layer);
    }
    root
}

fn rt() -> Runtime<S> {
    let s = S {
        open: false,
        layer_wheel: false,
        pos: Rc::new(Cell::new(([0.0; 2], [0.0; 2]))),
        view_offset: RefCell::new(vec![]),
        wheels: 0,
    };
    let mut r = Runtime::new(s, view, (400.0, 300.0), Env::new(false, 1.0));
    r.check_live_only(false);
    r.frame(0.0);
    r
}

fn wheel(r: &mut Runtime<S>, dy: f32) {
    r.wheel_event(WheelEvent::new(0.0, dy).at(200.0, 150.0).precise(true));
    for _ in 0..30 {
        r.frame(0.016);
    }
}

#[test]
fn s11_page_is_a_scroll_viewport_and_on_scroll_offset_reports_offset_and_max() {
    let mut r = rt();
    // Reported once laid out: offset 0, max = 1000 content − 300 viewport.
    assert_eq!(r.state.pos.get(), ([0.0, 0.0], [0.0, 700.0]));
    assert_eq!(r.presented("tile").unwrap().0, [0.0, 500.0, 100.0, 100.0]);
    // A precise (trackpad) wheel scrolls the page 1:1 in its own frame (Rune dy −50 = DOM deltaY +50).
    r.wheel_event(WheelEvent::new(0.0, -50.0).at(200.0, 150.0).precise(true));
    r.frame(0.016);
    assert_eq!(r.state.pos.get().0, [0.0, 50.0]);
    assert_eq!(r.presented("tile").unwrap().0, [0.0, 450.0, 100.0, 100.0]);
}

#[test]
fn s11_scroll_to_instant_lands_in_the_next_frame_and_is_clamped() {
    let mut r = rt();
    r.update(|_, tx| tx.scroll_to_instant("page", 0.0, 300.0));
    // Not applied inside the handler: core must track its own requested offset until the next frame.
    assert_eq!(r.state.pos.get().0, [0.0, 0.0]);
    r.frame(0.0);
    assert_eq!(r.state.pos.get().0, [0.0, 300.0]);
    assert_eq!(r.presented("tile").unwrap().0, [0.0, 200.0, 100.0, 100.0]);
    r.update(|_, tx| tx.scroll_to_instant("page", 0.0, 5000.0));
    r.frame(0.0);
    assert_eq!(r.state.pos.get().0, [0.0, 700.0]); // clamped to max (scrollTo semantics)
}

#[test]
fn s11_view_layout_difference_gives_the_offset_one_frame_late() {
    let mut r = rt();
    r.state.view_offset.borrow_mut().clear();
    r.update(|_, tx| tx.scroll_to_instant("page", 0.0, 300.0));
    r.frame(0.0);
    r.frame(0.016);
    let v = r.state.view_offset.borrow().clone();
    // First view run after the scroll still sees 0; the next sees 300 (cf. S6).
    assert_eq!(v, vec![0.0, 300.0], "{v:?}");
}

#[test]
fn s11_modal_swallows_page_wheel_but_allows_programmatic_scroll() {
    let mut r = rt();
    r.update(|_, tx| tx.scroll_to_instant("page", 0.0, 300.0));
    r.frame(0.0);
    r.update(|s, _| s.open = true);
    r.frame(0.016);
    wheel(&mut r, -50.0);
    assert_eq!(
        r.state.pos.get().0,
        [0.0, 300.0],
        "LCK-001: no user scroll while the modal is up"
    );
    // Even when the layer has an on_wheel that declines the event.
    r.update(|s, _| s.layer_wheel = true);
    r.frame(0.016);
    wheel(&mut r, -50.0);
    assert_eq!(r.state.wheels, 1);
    assert_eq!(r.state.pos.get().0, [0.0, 300.0]);
    // Programmatic scroll still works (STI moments while locked).
    r.update(|_, tx| tx.scroll_to_instant("page", 0.0, 100.0));
    r.frame(0.0);
    assert_eq!(r.state.pos.get().0, [0.0, 100.0]);
    // Closed again: wheels scroll.
    r.update(|s, _| s.open = false);
    r.frame(0.016);
    wheel(&mut r, -50.0);
    assert_eq!(r.state.pos.get().0, [0.0, 150.0]);
}
