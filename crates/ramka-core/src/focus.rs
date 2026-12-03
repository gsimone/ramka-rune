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
/// Shift+Tab → last; from a stop that is no longer tabbable, the next/previous tabbable in tree order
/// (native focus navigation from the focused element's position); wraps at the ends; no tabbables →
/// `FocusTarget::Content`.
pub fn tab_wrap(stops: &[FocusStop], current: FocusTarget, shift: bool) -> FocusTarget {
    // `getTabbableElements` (L/lightbox-content.tsx:70-76) is evaluated at the moment of wrapping:
    // selector match, not a focus guard, `tabIndex >= 0`, and able to take focus (UI-203).
    let tabbables: Vec<FocusTarget> = stops
        .iter()
        .filter(|stop| stop.tabbable)
        .map(|stop| stop.target)
        .collect();

    // `tabbables[tabbables.length - 1] ?? el` / `tabbables[0] ?? el` (:322-339): with nothing
    // tabbable both guards send focus back to Content itself.
    if tabbables.is_empty() {
        return FocusTarget::Content;
    }

    // The guards are Content's *siblings* (:408-410, :441-443), so native sequential navigation does
    // the walking; a guard only sees a handoff that leaves Content:
    // - Tab from the last tabbable → after-guard → first tabbable (:337-339);
    // - Shift+Tab from the first tabbable → before-guard → last tabbable (:329-331);
    // - Tab from the dialog container itself (`tabIndex={-1}`, :392) starts at its first tabbable
    //   descendant, Shift+Tab leaves it backwards → before-guard → last.
    //
    // A focused element *inside* Content that is no longer tabbable (a roving thumbnail that lost
    // `tabIndex={0}` when a swipe moved `activeIndex` away from it) is traversed from its own
    // position in tree order (UI-204), not from an end: `stops` is tree order, so scan from its
    // index. Only an unknown target (Content itself, or something outside `stops`) takes an
    // endpoint.
    match stops.iter().position(|stop| stop.target == current) {
        Some(index) => {
            if shift {
                // Previous tabbable before this stop; the before-guard takes over past the start.
                stops[..index]
                    .iter()
                    .rev()
                    .find(|stop| stop.tabbable)
                    .map_or(tabbables[tabbables.len() - 1], |stop| stop.target)
            } else {
                // Next tabbable after this stop; the after-guard takes over past the end.
                stops[index + 1..]
                    .iter()
                    .find(|stop| stop.tabbable)
                    .map_or(tabbables[0], |stop| stop.target)
            }
        }
        // Content itself (the dialog container) / a target outside the stop list: the guard that
        // the Tab reaches decides (UI-202).
        None => {
            if shift {
                tabbables[tabbables.len() - 1]
            } else {
                tabbables[0]
            }
        }
    }
}

/// UI-205: while `open`, focus moving to *nothing* (`FocusTarget::None`) means "refocus Content after the
/// current task"; moving to a real element outside Content leaves it.
pub fn should_reclaim_stranded_focus(open: bool, new_focus: FocusTarget) -> bool {
    // `handleFocusOut` (L/lightbox-content.tsx:209-228): only while `open`, and only when the new target
    // is stranded (`!node || node === body || node === documentElement`). A real element outside Content
    // (a portaled overlay) is left alone.
    open && new_focus == FocusTarget::None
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
    match cause {
        // Keyboard-driven close → restore a visible focus ring (KBD:66-70, LIF-022).
        CloseCause::Escape => Some(true),
        // `detail === 0` (CLS:25-31).
        CloseCause::CloseButtonKeyboard => Some(true),
        // Pointer close → no ring (BDP:99-104, CNT:305-320, CNT:244).
        CloseCause::CloseButtonPointer => Some(false),
        CloseCause::Backdrop => Some(false),
        CloseCause::ContentScrim => Some(false),
        CloseCause::Pull => Some(false),
        // `handle.close()` / controlled `open=false` → unset: defer to the platform heuristic
        // (R:1177-1183, UI-208).
        CloseCause::Programmatic => None,
    }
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
    // `focusReturnTarget` (R:667-695) sets `options.focusVisible` only when the hint is defined;
    // otherwise the browser's heuristic applies: keyboard interaction → ring, pointer → none
    // (UI-208).
    match hint {
        Some(visible) => visible,
        None => modality == Modality::Keyboard,
    }
}

#[cfg(test)]
#[path = "focus_tests.rs"]
mod tests;
