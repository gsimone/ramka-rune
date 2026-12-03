//! Port of `L/use-content-keyboard.ts` (guard order, zoom keys, pan keys, nav keys → [`KeyAction`]) and the
//! tablist keys of `L/lightbox-thumbnail-group.tsx:63-118`, as pure functions.
//!
//! Spec: UI-100…112, GES-900…903, RTL-004, UI-401 nav math. Owner: **C-KEYS**. Uses
//! [`crate::direction::arrow_key_index_delta`].

use crate::input::KeyInput;
use crate::types::Dir;

/// Facts Content's key handler reads (UI-101…107).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ContentKeyCtx {
    /// Content mounted and not parked (UI-101 step 1).
    pub mounted: bool,
    /// The event target is inside Content (step 2).
    pub target_in_content: bool,
    pub has_stage: bool,
    /// Slides scroll in flight (navigation lock, UI-103).
    pub nav_locked: bool,
    /// An active zoom controller exists.
    pub has_zoom: bool,
    /// Committed zoom of the active slide (UI-104/105).
    pub committed_zoom: f64,
    /// Zoom `keyboardPanDistance` (content px, default 50).
    pub keyboard_pan_distance: f64,
    pub item_count: usize,
    pub active_index: usize,
    pub loop_: bool,
    pub dir: Dir,
}

/// What a key resolves to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyAction {
    /// Escape: close with `focusVisible: true`.
    Close,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    /// `panBy(dx, dy)` in content px (physical; never mirrored).
    Pan {
        dx: f64,
        dy: f64,
    },
    /// `navigate(index, 'keyboard')` (routed through the strip by the caller, UI-005).
    Navigate(usize),
}

/// Result: `handled` = `preventDefault` was called; `action` = what to do (None = nothing).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KeyOutcome {
    pub handled: bool,
    pub action: Option<KeyAction>,
}

/// L/use-content-keyboard.ts:50-188: UI-101 guard order then zoom (UI-103), pan (UI-105), nav (UI-107).
/// `focus_outside_stage` is derived from `ev.focus`/`ev.focus_in_stage` and `ctx.has_stage` (UI-102).
pub fn content_key_down(ev: &KeyInput, ctx: &ContentKeyCtx) -> KeyOutcome {
    let _ = (ev, ctx);
    todo!("C-KEYS")
}

/// Facts the tablist handler reads (UI-109).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TablistKeyCtx {
    pub nav_locked: bool,
    pub item_count: usize,
    pub active_index: usize,
    pub loop_: bool,
    pub dir: Dir,
}

/// Tablist outcome: nav keys are always `handled`; `select` = index to select (source `Thumbnail`) and
/// then focus (without scrolling ancestors).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TablistOutcome {
    pub handled: bool,
    pub select: Option<usize>,
}

/// L/lightbox-thumbnail-group.tsx:63-118. UI-109.
pub fn tablist_key_down(ev: &KeyInput, ctx: &TablistKeyCtx) -> TablistOutcome {
    let _ = (ev, ctx);
    todo!("C-KEYS")
}

/// The shared nav math (UI-107): `next = loop ? (i + delta + n) mod n : clamp(i + delta, 0, n−1)`; Home → 0,
/// End → n−1. `None` for non-nav keys or `n = 0`.
pub fn nav_target(
    ev: &KeyInput,
    active_index: usize,
    item_count: usize,
    loop_: bool,
    dir: Dir,
) -> Option<usize> {
    let _ = (ev, active_index, item_count, loop_, dir);
    todo!("C-KEYS")
}

#[cfg(test)]
#[path = "keyboard_tests.rs"]
mod tests;
