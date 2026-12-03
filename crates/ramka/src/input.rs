//! Rune → core input adapter (PLAN §3.4): `Drag` → `Pointer{…}` (+ `Touch{…}` counts), `WheelEvent` → `Wheel`
//! (DOM signs, 40 px/line), `MagnifyEvent` → `Magnify` (WebKit) or synthetic ctrl-wheel (Chromium) or
//! `Wheel{ctrl}` (Ctrl+wheel), virtual two-pointer pinch synthesis, `KeyEvent` → `KeyInput`. Uses the S1/S2/S8
//! spike verdicts (docs/SPIKES.md). Owner: **I-INPUT**. Fields private.

use ramka_core::{Input, Key, KeyInput, Ms, PointerKind};
use rune::{Drag, KeyEvent, MagnifyEvent, WheelEvent};

/// `rune::Key` → core `Key` (`Key::Left` → `ArrowLeft`, `Key::Text("+")` → `Char('+')`, …).
pub fn map_key(key: &rune::Key) -> Key {
    let _ = key;
    todo!("I-INPUT")
}

/// Stateful adapter (drag phases, synthesized pinch pointers, magnify accumulation).
#[derive(Clone, Debug, Default)]
pub struct InputAdapter {
    _owned_by_i_input: (),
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
        hit: &dyn Fn(ramka_core::Point) -> ramka_core::HitTarget,
    ) -> Vec<Input> {
        let _ = (d, kind, t, hit);
        todo!("I-INPUT")
    }
    pub fn on_wheel(
        &mut self,
        e: &WheelEvent,
        origin: [f32; 2],
        t: Ms,
        hit: &dyn Fn(ramka_core::Point) -> ramka_core::HitTarget,
    ) -> Vec<Input> {
        let _ = (e, origin, t, hit);
        todo!("I-INPUT")
    }
    pub fn on_magnify(
        &mut self,
        e: &MagnifyEvent,
        origin: [f32; 2],
        t: Ms,
        hit: &dyn Fn(ramka_core::Point) -> ramka_core::HitTarget,
    ) -> Vec<Input> {
        let _ = (e, origin, t, hit);
        todo!("I-INPUT")
    }
    /// `focus` = current core focus target; `repeat` from the platform.
    pub fn on_key(
        &mut self,
        e: &KeyEvent,
        down: bool,
        focus: ramka_core::FocusTarget,
        focus_in_stage: bool,
        t: Ms,
    ) -> Option<KeyInput> {
        let _ = (e, down, focus, focus_in_stage, t);
        todo!("I-INPUT")
    }
}

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;
