//! Raw DOM input taps on the canvas (SPIKES S9: passive `web-sys` listeners on `canvas[data-rune-canvas]`
//! receive trusted PointerEvents and wheels while Rune's own listeners still run). They carry what Rune's
//! events cannot: the **pointer type** (`pointerType`), every **coalesced pointer sample**
//! (`getCoalescedEvents()`: Chrome's compositor sees each device move, Rune merges them per frame), the
//! **event timestamps** (`event.timeStamp`) and the **frame time** (`document.timeline.currentTime`, the
//! rAF timestamp inside a frame). Owner: **I-RAWINPUT**. Compiled only on `wasm32`.
//!
//! The listeners sit on `window` in the **capture** phase (filtered to the canvas): Rune's own canvas listeners
//! handle pointer down/up synchronously, so a target-phase tap registered after them would still hold the
//! *previous* event when Rune's drag handler reads it (found by L-COMPARE).
//!
//! Clock: the web lightbox clock is `performance.now()` minus a fixed offset taken at the first poll (`off`), so
//! DOM timestamps and frame times map without per-poll anchors (the Rune poll runs ±1 ms after the frame time).
//!
//! Frame detection: inside a frame (rAF) the timeline time is the frame time; in a discrete input task between
//! frames (keys, pointer down/up: Rune handles them in an immediate zero-length frame) it is still the last
//! frame's time. A discrete listener records that time, so a poll in the same task is known to be outside a
//! frame (its result shows in the next frame).
//!
//! Not covered (no devices, docs/DECISIONS.md): touch PointerEvents were never recorded from hardware, and
//! Safari `gesture*` events are not tapped (Chrome desktop is the reference).

use std::cell::RefCell;
use std::rc::Rc;

use ramka_core::PointerKind;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// Phase of one raw pointer sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawPhase {
    Down,
    Move,
    Up,
    Cancel,
}

/// One raw pointer sample (a coalesced `pointermove` gives one per device move).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawPointer {
    pub phase: RawPhase,
    pub kind: PointerKind,
    pub id: i32,
    /// Client (= canvas, full window) point in CSS px.
    pub x: f64,
    pub y: f64,
    /// `event.timeStamp` (ms on the performance clock).
    pub time_stamp: f64,
}

/// `MouseEvent.clientX/Y` as the double Chrome reports (web-sys binds them as `i32`, which truncates the
/// fractional coordinates of touch and pen input).
fn client(e: &web_sys::MouseEvent, name: &str) -> f64 {
    js_sys::Reflect::get(e, &wasm_bindgen::JsValue::from_str(name))
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

/// One DOM wheel event as Chrome dispatched it (rAF-aligned, before the frame's rAF callbacks).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawWheel {
    pub time_stamp: f64,
    /// DOM `deltaX` / `deltaY` in px (line deltas × 40, page deltas × the viewport).
    pub dx: f64,
    pub dy: f64,
    pub precise: bool,
    /// Client (= canvas, full window) point.
    pub x: f64,
    pub y: f64,
    pub ctrl: bool,
    pub meta: bool,
    pub shift: bool,
}

/// The discrete input event (key, pointer down/up) whose task may be running.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Discrete {
    pub time_stamp: f64,
    /// `document.timeline.currentTime` when it was dispatched (the last frame's time).
    pub timeline: f64,
    pub key: bool,
}

/// What the listeners recorded (shared with `LightboxState` through an `Rc`).
#[derive(Default)]
pub struct RawTap {
    /// Pointer samples of pressed pointers, oldest first, not yet taken by a Rune drag.
    pub pointers: Vec<RawPointer>,
    /// Pointers currently down (moves of other pointers are hover, not drags).
    down: Vec<i32>,
    /// Timestamp of the last wheel (Rune's wheel path).
    pub wheel: Option<f64>,
    /// Wheel events not yet taken by `LightboxState::poll` (the raw wheel path).
    pub wheels: Vec<RawWheel>,
    pub discrete: Option<Discrete>,
    /// Wakes the host for a frame when a wheel arrives (an idle Rune web host otherwise first polls when it
    /// delivers the wheel itself, a frame or two later).
    pub waker: Option<rune::Waker>,
    /// `performance.now() − lightbox ms`, fixed at the first poll.
    pub off: Option<f64>,
}

/// `performance.now()`.
pub fn perf_now() -> Option<f64> {
    web_sys::window()?.performance().map(|p| p.now())
}

/// `document.timeline.currentTime` (performance clock ms): the frame time inside a frame, the last frame's time
/// (advanced in whole 16.67 ms steps when frames were skipped) between frames.
pub fn timeline_now() -> Option<f64> {
    let document = web_sys::window()?.document()?;
    let timeline: web_sys::AnimationTimeline = document.timeline().into();
    timeline.current_time()
}

impl RawTap {
    /// Fix the clock offset on the first poll (`rune_ms` = the Rune frame clock in ms).
    pub fn fix_offset(&mut self, rune_ms: f64) {
        if self.off.is_none()
            && let Some(p) = perf_now()
        {
            self.off = Some(p - rune_ms);
        }
    }

    /// A performance-clock time on the lightbox clock.
    pub fn ms(&self, perf: f64) -> Option<f64> {
        self.off.map(|off| perf - off)
    }

    /// The discrete input task running now, if any (its timeline time is still the current one).
    pub fn discrete_now(&self) -> Option<Discrete> {
        let t = timeline_now()?;
        self.discrete.filter(|d| d.timeline == t)
    }

    /// Take the samples of the pressed pointer up to and including the first sample of `phases`.
    pub fn take_until(&mut self, id: i32, last: &[RawPhase]) -> Vec<RawPointer> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.pointers.len() {
            let p = self.pointers[i];
            if p.id != id {
                i += 1;
                continue;
            }
            self.pointers.remove(i);
            out.push(p);
            if last.contains(&p.phase) {
                break;
            }
        }
        out
    }

    /// Take the moves of pointer `id` queued before its next up/cancel.
    pub fn take_moves(&mut self, id: i32) -> Vec<RawPointer> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.pointers.len() {
            let p = self.pointers[i];
            if p.id != id {
                i += 1;
                continue;
            }
            if p.phase != RawPhase::Move {
                break;
            }
            self.pointers.remove(i);
            out.push(p);
        }
        out
    }

    /// The last pointer-down sample: drops everything queued before it (a new drag starts there).
    pub fn take_down(&mut self) -> Option<RawPointer> {
        let at = self
            .pointers
            .iter()
            .rposition(|p| p.phase == RawPhase::Down)?;
        let down = self.pointers[at];
        self.pointers.drain(..=at);
        // Samples of other pointers that came after the down stay queued.
        Some(down)
    }
}

fn kind_of(pointer_type: &str) -> PointerKind {
    match pointer_type {
        "touch" => PointerKind::Touch,
        "pen" => PointerKind::Pen,
        _ => PointerKind::Mouse,
    }
}

fn discrete_mark(tap: &Rc<RefCell<RawTap>>, time_stamp: f64, key: bool) {
    if let Some(timeline) = timeline_now() {
        tap.borrow_mut().discrete = Some(Discrete {
            time_stamp,
            timeline,
            key,
        });
    }
}

fn listen<E: wasm_bindgen::convert::FromWasmAbi + 'static>(
    window: &web_sys::Window,
    names: &[&str],
    opts: &web_sys::AddEventListenerOptions,
    f: impl FnMut(E) + Clone + 'static,
) -> Option<()> {
    for name in names {
        let cb = Closure::<dyn FnMut(E)>::new(f.clone());
        window
            .add_event_listener_with_callback_and_add_event_listener_options(
                name,
                cb.as_ref().unchecked_ref(),
                opts,
            )
            .ok()?;
        // Lives as long as the page (one lightbox per canvas).
        cb.forget();
    }
    Some(())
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
    {
        let tap = tap.clone();
        let target = canvas.clone();
        listen(
            &window,
            &["pointerdown", "pointermove", "pointerup", "pointercancel"],
            &opts,
            move |e: web_sys::PointerEvent| {
                let ty = e.type_();
                if ty != "pointermove" {
                    // Discrete pointer events mark their task even off the canvas (Rune handles them at once).
                    discrete_mark(&tap, e.time_stamp(), false);
                }
                if e.target().as_ref() != Some(&target) {
                    return;
                }
                let kind = kind_of(&e.pointer_type());
                let id = e.pointer_id();
                let mut t = tap.borrow_mut();
                let sample = |phase, e: &web_sys::PointerEvent| RawPointer {
                    phase,
                    kind,
                    id,
                    x: client(e, "clientX"),
                    y: client(e, "clientY"),
                    time_stamp: e.time_stamp(),
                };
                match ty.as_str() {
                    "pointerdown" => {
                        if !t.down.contains(&id) {
                            t.down.push(id);
                        }
                        t.pointers.push(sample(RawPhase::Down, &e));
                    }
                    "pointermove" => {
                        if !t.down.contains(&id) {
                            return;
                        }
                        let list = e.get_coalesced_events();
                        let mut any = false;
                        for c in list.iter() {
                            if let Ok(c) = c.dyn_into::<web_sys::PointerEvent>() {
                                any = true;
                                t.pointers.push(sample(RawPhase::Move, &c));
                            }
                        }
                        if !any {
                            t.pointers.push(sample(RawPhase::Move, &e));
                        }
                    }
                    other => {
                        t.down.retain(|d| *d != id);
                        let phase = if other == "pointerup" {
                            RawPhase::Up
                        } else {
                            RawPhase::Cancel
                        };
                        t.pointers.push(sample(phase, &e));
                    }
                }
                // Bounded: a drag no Rune handler took is dropped at the next down.
                if t.pointers.len() > 512 {
                    t.pointers.drain(..256);
                }
            },
        )?;
    }
    {
        let tap = tap.clone();
        listen(
            &window,
            &["keydown", "keyup"],
            &opts,
            move |e: web_sys::Event| discrete_mark(&tap, e.time_stamp(), true),
        )?;
    }
    {
        let tap = tap.clone();
        let target = canvas.clone();
        listen(&window, &["wheel"], &opts, move |e: web_sys::WheelEvent| {
            if e.target().as_ref() != Some(&target) {
                return;
            }
            let (lx, ly) = match e.delta_mode() {
                1 => (40.0, 40.0),
                2 => {
                    let w = web_sys::window();
                    let iw = w
                        .as_ref()
                        .and_then(|w| w.inner_width().ok()?.as_f64())
                        .unwrap_or(800.0);
                    let ih = w
                        .as_ref()
                        .and_then(|w| w.inner_height().ok()?.as_f64())
                        .unwrap_or(600.0);
                    (iw, ih)
                }
                _ => (1.0, 1.0),
            };
            let mut t = tap.borrow_mut();
            t.wheel = Some(e.time_stamp());
            if t.wheels.len() < 64 {
                t.wheels.push(RawWheel {
                    time_stamp: e.time_stamp(),
                    dx: e.delta_x() * lx,
                    dy: e.delta_y() * ly,
                    precise: e.delta_mode() == 0,
                    x: client(&e, "clientX"),
                    y: client(&e, "clientY"),
                    ctrl: e.ctrl_key(),
                    meta: e.meta_key(),
                    shift: e.shift_key(),
                });
            }
            let waker = t.waker.clone();
            drop(t);
            if let Some(w) = waker {
                w();
            }
        })?;
    }
    Some(tap)
}
