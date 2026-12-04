//! Raw DOM input taps on the canvas (SPIKES S9: passive `web-sys` listeners on `canvas[data-rune-canvas]`
//! receive trusted PointerEvents and wheels while Rune's own listeners still run). They refine what Rune's
//! events cannot carry: the **pointer type** (`pointerType`, so a touch drag is `Touch` even when the hover
//! heuristic of S1 is unsure, and a pen is `Pen`) and the **event timestamp** (`event.timeStamp` mapped onto the
//! lightbox clock, GES-160/R3). Rune events stay the source of geometry and phases. Owner: **I-RAWINPUT**.
//! Compiled only on `wasm32`.
//!
//! The listeners sit on `window` in the **capture** phase (filtered to the canvas): Rune's own canvas listeners
//! handle pointer down/up synchronously, so a target-phase tap registered after them would still hold the
//! *previous* event when Rune's drag handler reads it (found by L-COMPARE: a stale `pointerup` timestamp made
//! the pull snap-back start seconds in the past and finish on its first frame).
//!
//! Time mapping: each `poll` anchors `(performance.now(), now_ms)`; a DOM `timeStamp` maps to
//! `now_ms_anchor + (timeStamp − perf_anchor)`, clamped to `≤ now_ms` (the same rule as `InputClock`).
//!
//! Not covered (no devices, docs/DECISIONS.md): touch PointerEvents were never recorded from hardware, and
//! Safari `gesture*` events are not tapped (Chrome desktop is the reference).

use std::cell::RefCell;
use std::rc::Rc;

use ramka_core::{Ms, PointerKind};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// One raw DOM event's facts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawEvent {
    pub kind: PointerKind,
    pub id: i32,
    /// `event.timeStamp` (ms on the performance clock).
    pub time_stamp: f64,
}

/// What the listeners recorded (shared with `LightboxState` through an `Rc`).
#[derive(Debug, Default)]
pub struct RawTap {
    pub down: Option<RawEvent>,
    pub moved: Option<RawEvent>,
    pub up: Option<RawEvent>,
    pub wheel: Option<f64>,
    /// `(performance.now(), lightbox ms)` captured by `anchor`.
    anchor: Option<(f64, Ms)>,
}

impl RawTap {
    /// Capture the clock anchor (called from `poll`).
    pub fn anchor(&mut self, now_ms: Ms) {
        if let Some(p) = web_sys::window().and_then(|w| w.performance()) {
            self.anchor = Some((p.now(), now_ms));
        }
    }

    /// A DOM `timeStamp` on the lightbox clock.
    pub fn map(&self, time_stamp: f64, now_ms: Ms) -> Option<Ms> {
        let (perf, ms) = self.anchor?;
        let t = ms + (time_stamp - perf);
        Some(if t > now_ms { now_ms } else { t })
    }
}

fn kind_of(pointer_type: &str) -> PointerKind {
    match pointer_type {
        "touch" => PointerKind::Touch,
        "pen" => PointerKind::Pen,
        _ => PointerKind::Mouse,
    }
}

/// Install the passive listeners once the Rune canvas exists. `None` when there is no canvas yet.
pub fn install() -> Option<Rc<RefCell<RawTap>>> {
    let document = web_sys::window()?.document()?;
    let canvas = document.query_selector("canvas[data-rune-canvas]").ok()??;
    let window = web_sys::window()?;
    let tap = Rc::new(RefCell::new(RawTap::default()));
    let opts = web_sys::AddEventListenerOptions::new();
    opts.set_passive(true);
    opts.set_capture(true);
    let canvas: web_sys::EventTarget = canvas.into();
    for name in ["pointerdown", "pointermove", "pointerup", "pointercancel"] {
        let tap = tap.clone();
        let target = canvas.clone();
        let cb =
            Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
                if e.target().as_ref() != Some(&target) {
                    return;
                }
                let ev = RawEvent {
                    kind: kind_of(&e.pointer_type()),
                    id: e.pointer_id(),
                    time_stamp: e.time_stamp(),
                };
                let mut t = tap.borrow_mut();
                match e.type_().as_str() {
                    "pointerdown" => t.down = Some(ev),
                    "pointermove" => t.moved = Some(ev),
                    _ => t.up = Some(ev),
                }
            });
        window
            .add_event_listener_with_callback_and_add_event_listener_options(
                name,
                cb.as_ref().unchecked_ref(),
                &opts,
            )
            .ok()?;
        // Lives as long as the page (one lightbox per canvas).
        cb.forget();
    }
    {
        let tap = tap.clone();
        let target = canvas.clone();
        let cb = Closure::<dyn FnMut(web_sys::WheelEvent)>::new(move |e: web_sys::WheelEvent| {
            if e.target().as_ref() == Some(&target) {
                tap.borrow_mut().wheel = Some(e.time_stamp());
            }
        });
        window
            .add_event_listener_with_callback_and_add_event_listener_options(
                "wheel",
                cb.as_ref().unchecked_ref(),
                &opts,
            )
            .ok()?;
        cb.forget();
    }
    Some(tap)
}
