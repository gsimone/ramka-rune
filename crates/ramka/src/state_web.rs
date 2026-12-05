//! Web input timing (wasm only, I-RAWINPUT). The core runs on the **frame time** (`document.timeline`, the rAF
//! timestamp) instead of Rune's poll time, and pointer, wheel and semantic inputs reach it in the same order
//! relative to its frames as in the headless lane: an input of time `t` is applied before the first core frame
//! whose time is ≥ `t` (keys: ≥ `t + 1 ms`, `input::KEY_FRAME_SLACK_MS`), at that frame's time (Chrome handles input before
//! the frame's rAF and rendering). Every coalesced DOM pointer
//! sample is fed with its own position and timestamp (Chrome's compositor sees each device move; Rune merges
//! them per frame).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use ramka_core::{Action, Input, Point, PointerKind};
use rune::{Drag, Phase, Tx};

use super::LightboxState;
use crate::raw_web::{RawPhase, RawPointer, RawTap, RawWheel};

fn at_rune(d: &Drag) -> Point {
    let [x, y] = d.window_point();
    Point::new(f64::from(x), f64::from(y))
}

/// How far past a frame's time a keyboard activation still counts as that frame's input (shared with the
/// headless lane).
const KEY_SLACK_MS: f64 = crate::input::KEY_FRAME_SLACK_MS;

pub(super) enum Deferred {
    Pointer {
        phase: Phase,
        cancelled: bool,
        p: Point,
        kind: PointerKind,
    },
    Wheel(RawWheel),
    Action(Action),
    /// A key: applied like the other inputs; its handler answers from a dry run on a copy of the core.
    Input(Input),
}

pub(super) struct Pending {
    /// Event time (lightbox ms).
    t: f64,
    slack: f64,
    item: Deferred,
}

impl Pending {
    /// ramka's JS handles touch input and the wheels it owns (vertical: pull) after the frame's rAF on ramka.dev
    /// (probes: handled after the rAF, shown a frame later): they wait for the frame after the one their time
    /// reaches, like the headless lane's `after_frame` steps.
    fn after_frame(&self) -> bool {
        match &self.item {
            Deferred::Pointer { kind, .. } => *kind == PointerKind::Touch,
            Deferred::Wheel(w) => w.ctrl || w.dy.abs() > w.dx.abs(),
            _ => false,
        }
    }
}

#[derive(Default)]
pub(super) struct WebClock {
    pub(super) raw: Option<Rc<RefCell<RawTap>>>,
    pending: Vec<Pending>,
    /// Lightbox ms of the last core frame and of the one before it.
    pub(super) framed: Option<f64>,
    pub(super) framed_prev: Option<f64>,
    /// The current poll runs inside a frame (not in a discrete input task between frames).
    pub(super) in_frame: bool,
    /// The current poll's frame time on the performance clock.
    pub(super) raf: Option<f64>,
    /// Pointer id of the drag Rune routed to Content.
    drag_id: Option<i32>,
    /// The frame time a discrete input task applied inputs at (the predicted next frame): that frame runs at
    /// exactly this time, so its core frame does not run a fraction of a ms before the inputs it follows.
    ahead: Option<f64>,
}

impl LightboxState {
    fn adapter_last(&self) -> Option<Point> {
        self.adapter.last_point()
    }

    /// Install the tap, fix the clock offset and read the frame time: `(lightbox ms, inside a frame)`.
    pub(super) fn web_frame(&mut self, rune_ms: f64) -> (f64, bool) {
        if self.web.raw.is_none() {
            self.web.raw = crate::raw_web::install();
            if let (Some(raw), Some(w)) = (&self.web.raw, &self.waker) {
                raw.borrow_mut().waker = Some(w.clone());
            }
        }
        let Some(raw) = self.web.raw.clone() else {
            self.web.in_frame = true;
            self.web.raf = None;
            return (rune_ms, true);
        };
        raw.borrow_mut().fix_offset(rune_ms);
        let raw = raw.borrow();
        let (Some(t), Some(off)) = (crate::raw_web::timeline_now(), raw.off) else {
            self.web.in_frame = true;
            self.web.raf = None;
            return (rune_ms, true);
        };
        let in_frame = raw.discrete_now().is_none();
        self.web.in_frame = in_frame;
        self.web.raf = Some(t);
        let mut now = t - off;
        if let Some(f) = self.web.framed {
            now = now.max(f);
        }
        if !in_frame {
            // Inputs this task applied run at the next frame's time: so do its later polls (their measurements).
            if let Some(a) = self.web.ahead {
                now = now.max(a);
            }
        } else if let Some(a) = self.web.ahead.take()
            && (now - a).abs() < 2.0
        {
            now = a;
        }
        (now, in_frame)
    }

    /// The current frame's time on the lightbox clock (between frames: the last one's).
    fn web_frame_base(&self, tx: &Tx) -> f64 {
        let off = self.web.raw.as_ref().and_then(|r| r.borrow().off);
        let t = crate::raw_web::timeline_now()
            .zip(off)
            .map(|(t, off)| t - off);
        let now = t.unwrap_or(tx.clock() * 1000.0);
        self.web.framed.map_or(now, |f| now.max(f))
    }

    /// The lightbox time an input handler runs at: the current frame time (between frames: the last one's, or
    /// the next one's once this task applied inputs at it).
    pub(super) fn web_handler_now(&self, tx: &Tx) -> f64 {
        let now = self.web_frame_base(tx);
        self.web.ahead.map_or(now, |a| now.max(a))
    }

    /// `LightboxState::input_now` on the web: the frame time if the input's time is not past it, else the next
    /// frame's.
    pub(super) fn web_input_now(&self, tx: &Tx) -> f64 {
        let now = self.web_handler_now(tx);
        let (t, slack) = self.web_event_time(tx);
        if t - slack > now {
            now + 1000.0 / 60.0
        } else {
            now
        }
    }

    /// Performance-clock ms of `perf` on the lightbox clock.
    pub(super) fn web_ms(&self, perf: f64) -> Option<f64> {
        self.web.raw.as_ref()?.borrow().ms(perf)
    }

    /// `(event time, slack)` of the input whose handler runs now: the discrete event's own time inside its task,
    /// else the frame time.
    fn web_event_time(&self, tx: &Tx) -> (f64, f64) {
        let now = self.web_handler_now(tx);
        let d = self
            .web
            .raw
            .as_ref()
            .and_then(|r| r.borrow().discrete_now());
        match d.and_then(|d| Some((self.web_ms(d.time_stamp)?, d.key))) {
            Some((t, key)) => (t, if key { KEY_SLACK_MS } else { 0.0 }),
            None => (now, 0.0),
        }
    }

    /// Queue a semantic activation at its event time (applied after the next core frame unless one already
    /// passed it). True when the web path took it.
    pub(super) fn web_dispatch(&mut self, action: Action, tx: &mut Tx) -> bool {
        if self.web.raw.is_none() {
            return false;
        }
        let (t, slack) = self.web_event_time(tx);
        self.web.pending.push(Pending {
            t,
            slack,
            item: Deferred::Action(action),
        });
        self.web_deliver(tx);
        true
    }

    /// A key input on the web: queued like the other inputs (applied after the core frame its time reaches,
    /// with the key slack), so a key that lands before the frame's rAF ran shows one frame later, as in the
    /// headless lane. Rune needs the `preventDefault` answer now: a dry run on a copy of the core gives it.
    pub(super) fn web_key(&mut self, input: Input, tx: &mut Tx) -> Option<ramka_core::Consumed> {
        self.web.raw.as_ref()?;
        let now = self.web_handler_now(tx);
        let (t, _) = self.web_event_time(tx);
        let consumed = self.core.clone()?.input(input, now);
        self.web.pending.push(Pending {
            t,
            slack: KEY_SLACK_MS,
            item: Deferred::Input(input),
        });
        self.web_deliver(tx);
        Some(consumed)
    }

    /// Content's drag on the web: the raw samples of the routed pointer (all coalesced moves, their own times),
    /// queued for the core. False when there is no raw tap (Rune's merged event is used then).
    pub(super) fn web_drag(&mut self, d: &Drag, tx: &mut Tx) -> bool {
        let Some(raw) = self.web.raw.clone() else {
            return false;
        };
        let scale = self.css_scale();
        let at = |r: &RawPointer| Point::new(r.x * scale, r.y * scale);
        let fallback_t = self.web_handler_now(tx);
        let mut samples: Vec<(Phase, bool, Point, PointerKind, f64)> = Vec::new();
        match d.phase {
            Phase::Down => {
                let Some(down) = raw.borrow_mut().take_down() else {
                    return false;
                };
                self.web.drag_id = Some(down.id);
                let t = self.web_ms(down.time_stamp).unwrap_or(fallback_t);
                samples.push((Phase::Down, false, at(&down), down.kind, t));
            }
            Phase::Move | Phase::Up => {
                let Some(id) = self.web.drag_id else {
                    return false;
                };
                // Every DOM sample queued so far; a Rune move with none left (Rune splits or repeats the DOM
                // moves; the zero-travel move before a lift) adds nothing.
                let mut taken = if d.phase == Phase::Move {
                    raw.borrow_mut().take_moves(id)
                } else {
                    raw.borrow_mut()
                        .take_until(id, &[RawPhase::Up, RawPhase::Cancel])
                };
                let end = if d.phase == Phase::Up {
                    taken.pop_if(|e| matches!(e.phase, RawPhase::Up | RawPhase::Cancel))
                } else {
                    None
                };
                for r in &taken {
                    let t = self.web_ms(r.time_stamp).unwrap_or(fallback_t);
                    samples.push((Phase::Move, false, at(r), r.kind, t));
                }
                if d.phase == Phase::Up {
                    let t = end
                        .and_then(|e| self.web_ms(e.time_stamp))
                        .unwrap_or(fallback_t);
                    // The lift point is the last moved point (a DOM pointerup reports it too).
                    let p = taken
                        .last()
                        .or(end.as_ref())
                        .map_or_else(|| self.adapter_last().unwrap_or_else(|| at_rune(d)), at);
                    samples.push((Phase::Up, d.cancelled(), p, PointerKind::Mouse, t));
                    self.web.drag_id = None;
                }
            }
        }
        for (phase, cancelled, p, kind, t) in samples {
            self.web.pending.push(Pending {
                t,
                slack: 0.0,
                item: Deferred::Pointer {
                    phase,
                    cancelled,
                    p,
                    kind,
                },
            });
        }
        self.web_deliver(tx);
        true
    }

    /// CSS px → Rune logical px (the canvas is whole device pixels: 412.19 logical at DPR 2.625).
    fn css_scale(&self) -> f64 {
        self.sent_measurements
            .as_ref()
            .map(|m| m.viewport.width)
            .zip(
                web_sys::window()
                    .and_then(|w| w.inner_width().ok())
                    .and_then(|w| w.as_f64()),
            )
            .filter(|(_, css)| *css > 0.0)
            .map_or(1.0, |(rune, css)| rune / css)
    }

    /// The routed drag's moves as Chrome dispatched them (Rune hands a drag move over a frame after the DOM
    /// event): queued at every poll so they reach the core in the frame the headless lane applies them.
    pub(super) fn web_take_moves(&mut self) {
        let (Some(raw), Some(id)) = (self.web.raw.clone(), self.web.drag_id) else {
            return;
        };
        let moves = raw.borrow_mut().take_moves(id);
        if moves.is_empty() {
            return;
        }
        let scale = self.css_scale();
        for r in moves {
            let Some(t) = self.web_ms(r.time_stamp) else {
                continue;
            };
            self.web.pending.push(Pending {
                t,
                slack: 0.0,
                item: Deferred::Pointer {
                    phase: Phase::Move,
                    cancelled: false,
                    p: Point::new(r.x * scale, r.y * scale),
                    kind: r.kind,
                },
            });
        }
    }

    /// The raw wheel path: DOM wheels over Content, queued at their dispatch time (Rune's web host delivers them
    /// one or two frames later; `wheel` then skips them). Ctrl wheels (Ctrl+wheel and Chrome's trackpad pinch)
    /// reach the core as the DOM wheel ramka sees (`magnify` skips Rune's copy); Shift wheels keep Rune's path.
    pub(super) fn web_take_wheels(&mut self) {
        let Some(raw) = self.web.raw.clone() else {
            return;
        };
        let wheels = std::mem::take(&mut raw.borrow_mut().wheels);
        if !self.view().mounted {
            return;
        }
        let content = self.sent_measurements.as_ref().and_then(|m| m.content);
        let scale = self.css_scale();
        for mut w in wheels {
            if w.shift && !w.ctrl {
                continue;
            }
            w.x *= scale;
            w.y *= scale;
            let inside = content.is_some_and(|r| {
                w.x >= r.left && w.x <= r.left + r.width && w.y >= r.top && w.y <= r.top + r.height
            });
            if !inside || (w.dx == 0.0 && w.dy == 0.0) {
                continue;
            }
            self.raw_wheel_path = true;
            let Some(t) = self.web_ms(w.time_stamp) else {
                continue;
            };
            self.web.pending.push(Pending {
                t,
                slack: 0.0,
                item: Deferred::Wheel(w),
            });
        }
    }

    /// Apply every queued input whose time this frame reaches, at the frame's time, before its core frame (Chrome
    /// handles input before the frame's rAF and rendering). After the frame's core frame and between frames the
    /// inputs wait for the next frame.
    pub(super) fn web_deliver(&mut self, tx: &mut Tx) {
        if self.web.pending.is_empty() {
            return;
        }
        let in_frame = self
            .web
            .raw
            .as_ref()
            .is_none_or(|r| r.borrow().discrete_now().is_none());
        let frame_now = self.web_handler_now(tx);
        if let Some(bound) = crate::input::delivery_bound(self.web.framed, in_frame, frame_now) {
            let prev = self.web.framed;
            let touch_window = self.touch_dispatch_window();
            let n = self
                .web
                .pending
                .iter()
                .take_while(|p| {
                    if p.after_frame() {
                        // A wheel just past the frame's vsync is still dispatched with it.
                        let slack = match &p.item {
                            Deferred::Wheel(_) => ramka_core::input::WHEEL_DISPATCH_SLACK_MS,
                            _ => touch_window,
                        };
                        prev.is_some_and(|f| p.t - slack <= f)
                    } else {
                        p.t - p.slack <= bound
                    }
                })
                .count();
            if n > 0 {
                let items: Vec<Pending> = self.web.pending.drain(..n).collect();
                for p in items {
                    if js_sys::Reflect::get(&js_sys::global(), &"__ramkaDebug".into())
                        .ok()
                        .is_some_and(|v| v.is_truthy())
                    {
                        web_sys::console::log_1(
                            &format!(
                                "apply-in-frame t {:.2} at {frame_now:.2} prev {prev:?} window {touch_window} left {}",
                                p.t,
                                self.web.pending.len()
                            )
                            .into(),
                        );
                    }
                    self.web_apply(p, frame_now);
                }
                self.flush(tx);
            }
        } else if !in_frame {
            // A discrete input task between frames (click, key, mouse press/release): the inputs the next
            // frame's time reaches are applied now, at that frame's time, so Rune's immediate commit of this
            // task builds and lays out what they change (a mounted overlay) before the frame — the headless
            // lane dispatches them in zero-length frames before the frame's core frame, and ramka.dev renders
            // and lays out in the event task (flushSync). The core frame still runs in the next frame.
            let next = self.web_frame_base(tx) + 1000.0 / 60.0;
            let n = self
                .web
                .pending
                .iter()
                .take_while(|p| !p.after_frame() && p.t - p.slack <= next)
                .count();
            if n > 0 {
                let items: Vec<Pending> = self.web.pending.drain(..n).collect();
                for p in items {
                    if js_sys::Reflect::get(&js_sys::global(), &"__ramkaDebug".into())
                        .ok()
                        .is_some_and(|v| v.is_truthy())
                    {
                        web_sys::console::log_1(
                            &format!("apply-in-task t {:.2} at {next:.2}", p.t).into(),
                        );
                    }
                    self.web_apply(p, next);
                }
                self.web.ahead = Some(next);
                self.flush(tx);
            }
        }
        // Queued input needs a frame.
        tx.wake_after(Duration::ZERO);
    }

    fn web_apply(&mut self, p: Pending, now: f64) {
        let t = p.t.min(now);
        match p.item {
            Deferred::Input(mut ev) => {
                // The key's own time, at most the frame it is applied at (the headless replay's rule).
                if let Input::KeyDown(k) | Input::KeyUp(k) = &mut ev {
                    k.t = t;
                }
                if let Some(core) = self.core.as_mut() {
                    let _ = core.input(ev, now);
                }
            }
            Deferred::Action(a) => {
                if let Some(core) = self.core.as_mut() {
                    core.action(a, now);
                }
            }
            Deferred::Pointer {
                phase,
                cancelled,
                p: point,
                kind,
            } => {
                self.input_probe = Some(("drag", t, now));
                let mut adapter = std::mem::take(&mut self.adapter);
                let inputs = adapter.on_pointer(phase, cancelled, point, kind, t, &self.hit_fn());
                self.adapter = adapter;
                if let Some(core) = self.core.as_mut() {
                    for ev in inputs {
                        let _ = core.input(ev, now);
                    }
                }
            }
            Deferred::Wheel(w) => {
                let point = Point::new(w.x, w.y);
                self.input_probe = Some(("wheel", t, now));
                let input = Input::Wheel(ramka_core::WheelInput {
                    delta_x: w.dx,
                    delta_y: w.dy,
                    delta_mode: 0,
                    ctrl: w.ctrl,
                    meta: w.meta,
                    phase: ramka_core::ScrollPhase::Unknown,
                    precise: w.precise,
                    x: point.x,
                    y: point.y,
                    t,
                    target: self.hit_target(point),
                });
                if let Some(core) = self.core.as_mut() {
                    let _ = core.input(input, now);
                }
            }
        }
    }
}
