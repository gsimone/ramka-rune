//! Rune → core input adapter (PLAN §3.4): `Drag` → `Pointer{…}` (+ `Touch{…}` counts), `WheelEvent` → `Wheel`
//! (DOM signs, 40 px/line), `MagnifyEvent` → synthetic ctrl-wheel (Chromium profile, trackpad pinch) or
//! `Wheel{ctrl}` (Ctrl+wheel) or a virtual two-pointer pinch (touchscreen), `KeyEvent` → `KeyInput`. Uses the
//! S1/S2/S8 spike verdicts (docs/SPIKES.md). Owner: **I-INPUT**. Fields private.
//!
//! - **S1:** a Rune drag is pointer id 1. The kind is latched on Down (the caller samples `tx.hovered()`,
//!   which is `None` exactly for touch). Rune sends a zero-travel Move before a touch lift; a DOM tap has no
//!   `pointermove`, so a Move at the last delivered point is dropped. Chromium order: `pointer*` then `touch*`.
//! - **S8 / GES-161:** Rune's wheel `dx/dy` are points the content moves by (finger direction); DOM `deltaX/Y`
//!   are the scroll direction, so `delta = −rune_delta`. Rune already converts line notches at
//!   `wheel_line()` = 40 pt on macOS and web (= Chromium's 40 px/line), so `deltaMode` is always 0.
//! - **Phases (GES-160):** `momentum` → `Momentum`; `Began`/`Ended` and the `Moved`s between them →
//!   `Contact`; an unphased `Moved` (mouse wheel, every web wheel) → `Unknown`.
//! - **Ctrl+wheel (S8 inverse):** `MagnifyEvent{wheel}`: precise `deltaY = −200·δ` (Rune: `δ = dy/200`); a
//!   line notch `δ = 1.2^ticks − 1` → `deltaY = −40·ticks`. The web host never reports notches, so wasm always
//!   uses the precise inverse.
//! - **Trackpad pinch (Chromium profile, docs/DECISIONS.md):** `MagnifyEvent{wheel: false}` becomes Chrome's
//!   synthetic `wheel{ctrlKey}` with `deltaY = −100·ln(1+δ)` (Chrome: `deltaY = −100·ln(scale)` per update).
//! - **Touch pinch (S2, deviation R2):** Rune reports no fingers. A pinch that follows a two-finger
//!   `WheelEvent{touch, Began}` is synthesised as pointers 2 and 3 placed symmetrically about the magnify
//!   centroid on the x axis, span `d = d0·∏(1+δ)` (`d0 = 2·|centroid − last finger-1 point|`, min 16), moved by
//!   the touch-pan wheel deltas; touch counts 1 → 2 and back.

use ramka_core::{
    HitTarget, Input, Key, KeyInput, Ms, Point, PointerInput, PointerKind, PointerPhase,
    ScrollPhase, TouchInput, TouchPhase, WheelInput,
};
use rune::{Drag, GesturePhase, KeyEvent, MagnifyEvent, Phase, WheelEvent};

/// `rune::Key` → core `Key` (`Key::Left` → `ArrowLeft`, `Key::Text("+")` → `Char('+')`, …).
pub fn map_key(key: &rune::Key) -> Key {
    match key {
        rune::Key::Escape => Key::Escape,
        rune::Key::Left => Key::ArrowLeft,
        rune::Key::Right => Key::ArrowRight,
        rune::Key::Up => Key::ArrowUp,
        rune::Key::Down => Key::ArrowDown,
        rune::Key::Home => Key::Home,
        rune::Key::End => Key::End,
        rune::Key::Tab => Key::Tab,
        rune::Key::Enter => Key::Enter,
        rune::Key::Text(t) if t == " " => Key::Space,
        rune::Key::Text(t) => {
            let mut chars = t.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Key::Char(c),
                _ => Key::Other,
            }
        }
        rune::Key::Command(' ') => Key::Space,
        rune::Key::Command(c) => Key::Char(*c),
        rune::Key::Modifier {
            modifier: rune::Modifier::ControlLeft | rune::Modifier::ControlRight,
            ..
        } => Key::Control,
        _ => Key::Other,
    }
}

/// The pointer kind of a drag that is starting (S1): `tx.hovered()` is `None` exactly for touch input (a
/// mouse over an unkeyed surface may also report `None`, so the Content subtree is asked as well).
pub fn pointer_kind(tx: &rune::Tx) -> PointerKind {
    if tx.hovered().is_none() && !tx.is_hovered(crate::keys::content()) {
        PointerKind::Touch
    } else {
        PointerKind::Mouse
    }
}

/// How far past a frame's vsync time a key still reaches that frame's input (ms; negative = it must arrive that
/// much before it). ramka.dev: a key 0.5 ms after a vsync shows a frame later (UI-006-arrow-right), so does one
/// 0.7 ms before a vsync (GES-V8-plus-keys). Both lanes (headless replay, web `state_web`) use this value.
pub const KEY_FRAME_SLACK_MS: f64 = -1.0;

/// Web input timing: the latest input time (minus its slack) a queued input may be applied at now, or `None` to
/// keep every queued input for the next frame. Chrome handles an input that reached the main thread before a
/// frame's BeginMainFrame before that frame's rAF and rendering: a poll inside a frame whose core frame has not
/// run yet applies the inputs the frame's time reaches, at that time, before the core frame. After the frame's
/// core frame, and between frames (a discrete input task), the inputs wait for the next frame.
pub fn delivery_bound(framed: Option<Ms>, in_frame: bool, frame_now: Ms) -> Option<Ms> {
    match framed {
        _ if !in_frame => None,
        Some(f) if f >= frame_now => None,
        _ => Some(frame_now),
    }
}

/// The synthetic two-pointer touch pinch (S2).
#[derive(Clone, Copy, Debug, Default)]
struct Pinch {
    centroid: Point,
    span: f64,
    down: bool,
}

/// Stateful adapter (drag phases, synthesized pinch pointers, wheel contact runs).
#[derive(Clone, Debug, Default)]
pub struct InputAdapter {
    /// Kind latched on the current drag's Down.
    kind: PointerKind,
    /// Last delivered window point of pointer 1.
    last: Option<Point>,
    /// Where pointer 1 last lifted or was cancelled (S2: the second finger cancels the first; `d0` uses it).
    lift: Option<Point>,
    /// A trackpad wheel run between `Began` and `Ended`.
    wheel_contact: bool,
    /// A two-finger touchscreen pan is in progress (`WheelEvent{touch}`).
    touch_pan: bool,
    pinch: Option<Pinch>,
}

fn pointer(
    phase: PointerPhase,
    id: u32,
    kind: PointerKind,
    p: Point,
    t: Ms,
    target: HitTarget,
) -> Input {
    Input::Pointer(PointerInput {
        phase,
        id,
        kind,
        is_primary: id == 1,
        button: match phase {
            PointerPhase::Move => -1,
            _ => 0,
        },
        x: p.x,
        y: p.y,
        t,
        target,
    })
}

fn touch(phase: TouchPhase, touches: u32, p: Point, t: Ms, target: HitTarget) -> Input {
    Input::Touch(TouchInput {
        phase,
        touches,
        cancelable: true,
        x: p.x,
        y: p.y,
        t,
        target,
    })
}

impl InputAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// One Rune drag callback → DOM-shaped inputs (pointer + touch). `hit` = core hit test closure.
    pub fn on_drag(
        &mut self,
        d: &Drag,
        kind: PointerKind,
        t: Ms,
        hit: &dyn Fn(Point) -> HitTarget,
    ) -> Vec<Input> {
        let [wx, wy] = d.window_point();
        let p = Point::new(f64::from(wx), f64::from(wy));
        self.on_pointer(d.phase, d.cancelled(), p, kind, t, hit)
    }

    /// The last delivered point of the current drag.
    pub fn last_point(&self) -> Option<Point> {
        self.last
    }

    /// One drag phase at window point `p` (the web lane feeds every coalesced DOM sample through this).
    pub fn on_pointer(
        &mut self,
        phase: Phase,
        cancelled: bool,
        p: Point,
        kind: PointerKind,
        t: Ms,
        hit: &dyn Fn(Point) -> HitTarget,
    ) -> Vec<Input> {
        let target = hit(p);
        let mut out = Vec::new();
        match phase {
            Phase::Down => {
                self.kind = kind;
                self.last = Some(p);
                out.push(pointer(PointerPhase::Down, 1, kind, p, t, target));
                if kind == PointerKind::Touch {
                    out.push(touch(TouchPhase::Start, 1, p, t, target));
                }
            }
            Phase::Move => {
                // S1: the lift's zero-travel Move (and any repeat of the last point) is not a DOM pointermove.
                if self.last == Some(p) {
                    return out;
                }
                self.last = Some(p);
                out.push(pointer(PointerPhase::Move, 1, self.kind, p, t, target));
                if self.kind == PointerKind::Touch {
                    out.push(touch(TouchPhase::Move, 1, p, t, target));
                }
            }
            Phase::Up => {
                self.last = None;
                self.lift = Some(p);
                if cancelled {
                    out.push(pointer(PointerPhase::Cancel, 1, self.kind, p, t, target));
                    if self.kind == PointerKind::Touch {
                        out.push(touch(TouchPhase::Cancel, 0, p, t, target));
                    }
                } else {
                    out.push(pointer(PointerPhase::Up, 1, self.kind, p, t, target));
                    if self.kind == PointerKind::Touch {
                        out.push(touch(TouchPhase::End, 0, p, t, target));
                    }
                }
            }
        }
        out
    }

    /// `origin` = the handling element's window origin (wheel points are element-local).
    pub fn on_wheel(
        &mut self,
        e: &WheelEvent,
        origin: [f32; 2],
        t: Ms,
        hit: &dyn Fn(Point) -> HitTarget,
    ) -> Vec<Input> {
        let p = Point::new(f64::from(origin[0] + e.x), f64::from(origin[1] + e.y));
        if e.touch {
            // S2: a two-finger touchscreen pan; it moves the synthetic pinch pointers.
            match e.phase {
                GesturePhase::Began => self.touch_pan = true,
                GesturePhase::Ended => self.touch_pan = false,
                GesturePhase::Moved => {}
            }
            let mut out = Vec::new();
            if let Some(mut pinch) = self.pinch {
                pinch.centroid.x += f64::from(e.dx);
                pinch.centroid.y += f64::from(e.dy);
                self.pinch = Some(pinch);
                if e.phase == GesturePhase::Ended {
                    out.extend(self.pinch_end(t, hit));
                } else if e.dx != 0.0 || e.dy != 0.0 {
                    out.extend(self.pinch_move(t, hit));
                }
            }
            return out;
        }
        let phase = if e.momentum {
            self.wheel_contact = false;
            ScrollPhase::Momentum
        } else {
            match e.phase {
                GesturePhase::Began => {
                    self.wheel_contact = true;
                    ScrollPhase::Contact
                }
                GesturePhase::Ended => {
                    let was = self.wheel_contact;
                    self.wheel_contact = false;
                    if was {
                        ScrollPhase::Contact
                    } else {
                        ScrollPhase::Unknown
                    }
                }
                GesturePhase::Moved if self.wheel_contact => ScrollPhase::Contact,
                GesturePhase::Moved => ScrollPhase::Unknown,
            }
        };
        if e.dx == 0.0 && e.dy == 0.0 {
            // Phase markers carry no delta: the DOM has no wheel event for them.
            return Vec::new();
        }
        vec![Input::Wheel(WheelInput {
            delta_x: -f64::from(e.dx),
            delta_y: -f64::from(e.dy),
            delta_mode: 0,
            ctrl: e.mods.ctrl,
            meta: e.mods.logo,
            phase,
            precise: e.precise,
            x: p.x,
            y: p.y,
            t,
            target: hit(p),
        })]
    }

    pub fn on_magnify(
        &mut self,
        e: &MagnifyEvent,
        origin: [f32; 2],
        t: Ms,
        hit: &dyn Fn(Point) -> HitTarget,
    ) -> Vec<Input> {
        let p = Point::new(f64::from(origin[0] + e.x), f64::from(origin[1] + e.y));
        let delta = f64::from(e.delta);
        if e.wheel {
            // Ctrl + wheel (S8 inverse).
            if delta == 0.0 {
                return Vec::new();
            }
            let (delta_y, precise) = ctrl_wheel_delta(delta);
            return vec![ctrl_wheel(delta_y, precise, p, t, hit(p))];
        }
        if self.touch_pan || self.pinch.is_some() {
            return self.touch_pinch(e, p, t, hit);
        }
        // Trackpad pinch → Chromium's synthetic ctrl-wheel.
        if delta == 0.0 || 1.0 + delta <= 0.0 {
            return Vec::new();
        }
        vec![ctrl_wheel(-100.0 * (1.0 + delta).ln(), true, p, t, hit(p))]
    }

    fn touch_pinch(
        &mut self,
        e: &MagnifyEvent,
        p: Point,
        t: Ms,
        hit: &dyn Fn(Point) -> HitTarget,
    ) -> Vec<Input> {
        match e.phase {
            GesturePhase::Began => {
                let d0 = self.last.or(self.lift).map_or(0.0, |l| {
                    2.0 * ((l.x - p.x).powi(2) + (l.y - p.y).powi(2)).sqrt()
                });
                self.pinch = Some(Pinch {
                    centroid: p,
                    span: if d0 > 16.0 { d0 } else { 16.0 },
                    down: false,
                });
                let mut out = self.pinch_down(t, hit);
                if e.delta != 0.0 {
                    out.extend(self.pinch_scale(f64::from(e.delta), p, t, hit));
                }
                out
            }
            GesturePhase::Moved => {
                if self.pinch.is_none() {
                    self.pinch = Some(Pinch {
                        centroid: p,
                        span: 16.0,
                        down: false,
                    });
                    let mut out = self.pinch_down(t, hit);
                    out.extend(self.pinch_scale(f64::from(e.delta), p, t, hit));
                    return out;
                }
                self.pinch_scale(f64::from(e.delta), p, t, hit)
            }
            GesturePhase::Ended => self.pinch_end(t, hit),
        }
    }

    fn pinch_points(&self) -> Option<(Point, Point)> {
        let pinch = self.pinch?;
        let h = pinch.span / 2.0;
        Some((
            Point::new(pinch.centroid.x - h, pinch.centroid.y),
            Point::new(pinch.centroid.x + h, pinch.centroid.y),
        ))
    }

    fn pinch_down(&mut self, t: Ms, hit: &dyn Fn(Point) -> HitTarget) -> Vec<Input> {
        let Some((a, b)) = self.pinch_points() else {
            return Vec::new();
        };
        if let Some(pinch) = self.pinch.as_mut() {
            pinch.down = true;
        }
        let k = PointerKind::Touch;
        vec![
            pointer(PointerPhase::Down, 2, k, a, t, hit(a)),
            touch(TouchPhase::Start, 1, a, t, hit(a)),
            pointer(PointerPhase::Down, 3, k, b, t, hit(b)),
            touch(TouchPhase::Start, 2, b, t, hit(b)),
        ]
    }

    fn pinch_scale(
        &mut self,
        delta: f64,
        centroid: Point,
        t: Ms,
        hit: &dyn Fn(Point) -> HitTarget,
    ) -> Vec<Input> {
        if let Some(pinch) = self.pinch.as_mut() {
            pinch.span *= 1.0 + delta;
            pinch.centroid = centroid;
        }
        self.pinch_move(t, hit)
    }

    fn pinch_move(&mut self, t: Ms, hit: &dyn Fn(Point) -> HitTarget) -> Vec<Input> {
        let Some((a, b)) = self.pinch_points() else {
            return Vec::new();
        };
        let k = PointerKind::Touch;
        vec![
            pointer(PointerPhase::Move, 2, k, a, t, hit(a)),
            pointer(PointerPhase::Move, 3, k, b, t, hit(b)),
            touch(TouchPhase::Move, 2, b, t, hit(b)),
        ]
    }

    fn pinch_end(&mut self, t: Ms, hit: &dyn Fn(Point) -> HitTarget) -> Vec<Input> {
        let points = self.pinch_points();
        let down = self.pinch.is_some_and(|p| p.down);
        self.pinch = None;
        self.touch_pan = false;
        let (Some((a, b)), true) = (points, down) else {
            return Vec::new();
        };
        let k = PointerKind::Touch;
        vec![
            pointer(PointerPhase::Up, 3, k, b, t, hit(b)),
            touch(TouchPhase::End, 1, b, t, hit(b)),
            pointer(PointerPhase::Up, 2, k, a, t, hit(a)),
            touch(TouchPhase::End, 0, a, t, hit(a)),
        ]
    }

    /// `focus` = current core focus target; `repeat` is filled by the caller (`tx.key_repeat()`).
    pub fn on_key(
        &mut self,
        e: &KeyEvent,
        down: bool,
        focus: ramka_core::FocusTarget,
        focus_in_stage: bool,
        t: Ms,
    ) -> Option<KeyInput> {
        let _ = down;
        if matches!(e.key, rune::Key::Modifier { .. }) {
            return None;
        }
        Some(KeyInput {
            key: map_key(&e.key),
            shift: e.mods.shift,
            ctrl: e.mods.ctrl,
            meta: e.mods.logo,
            alt: e.mods.alt,
            repeat: false,
            t,
            focus,
            focus_in_stage,
            handled: false,
        })
    }
}

/// Ctrl+wheel `MagnifyEvent{wheel}` delta → DOM `(deltaY, precise)` (S8 inverse).
fn ctrl_wheel_delta(delta: f64) -> (f64, bool) {
    if !cfg!(target_arch = "wasm32") && 1.0 + delta > 0.0 {
        let ticks = (1.0 + delta).ln() / 1.2f64.ln();
        let whole = ticks.round();
        if whole != 0.0 && (ticks - whole).abs() < 1e-4 {
            return (-40.0 * whole, false);
        }
    }
    (-200.0 * delta, true)
}

fn ctrl_wheel(delta_y: f64, precise: bool, p: Point, t: Ms, target: HitTarget) -> Input {
    Input::Wheel(WheelInput {
        delta_x: 0.0,
        delta_y,
        delta_mode: 0,
        ctrl: true,
        meta: false,
        phase: ScrollPhase::Unknown,
        precise,
        x: p.x,
        y: p.y,
        t,
        target,
    })
}

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;
