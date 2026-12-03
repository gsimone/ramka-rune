//! Focus logic of `L/lightbox-content.tsx` (tab wrap 322-339, tabbables 39-76, stranded focus 209-228) and
//! return-focus hints (`L/lightbox-root.tsx` 656-695), as pure functions over an ordered list of focus stops.
//!
//! Spec: UI-202…208, FOC-001…004 (logic only; Rune wiring is B-OVERLAY/I-BIND). Owner: **C-KEYS**.

use crate::input::FocusTarget;

/// One candidate focus stop inside Content, in tree order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusStop {
    pub target: FocusTarget,
    /// Passes the UI-203 tabbable test now (enabled, visible, not inert, tabIndex ≥ 0).
    pub tabbable: bool,
}

/// Tab / Shift+Tab inside Content with the sentinel semantics of UI-202: from Content itself Tab → first,
/// Shift+Tab → last; wraps at the ends; no tabbables → `FocusTarget::Content`.
pub fn tab_wrap(stops: &[FocusStop], current: FocusTarget, shift: bool) -> FocusTarget {
    let _ = (stops, current, shift);
    todo!("C-KEYS")
}

/// UI-205: while `open`, focus moving to *nothing* (`FocusTarget::None`) means "refocus Content after the
/// current task"; moving to a real element outside Content leaves it.
pub fn should_reclaim_stranded_focus(open: bool, new_focus: FocusTarget) -> bool {
    let _ = (open, new_focus);
    todo!("C-KEYS")
}

/// How the close was requested (UI-207 focus-ring hint table).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseCause {
    Escape,
    CloseButtonKeyboard,
    CloseButtonPointer,
    Backdrop,
    ContentScrim,
    Pull,
    Programmatic,
}

/// UI-207: `Some(true)` ring on, `Some(false)` off, `None` = platform heuristic.
pub fn return_focus_visible_hint(cause: CloseCause) -> Option<bool> {
    let _ = cause;
    todo!("C-KEYS")
}

/// Last input modality (Chromium `:focus-visible` heuristic, UI-208).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Modality {
    #[default]
    Pointer,
    Keyboard,
}

/// UI-208: should a focus move show a ring? `hint` (UI-207) overrides the modality heuristic.
pub fn focus_ring_visible(modality: Modality, hint: Option<bool>) -> bool {
    let _ = (modality, hint);
    todo!("C-KEYS")
}

#[cfg(test)]
#[path = "focus_tests.rs"]
mod tests;
