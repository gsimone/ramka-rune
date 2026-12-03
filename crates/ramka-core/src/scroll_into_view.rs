//! Port of `L/scroll-trigger.ts` (option resolution, `resolveTriggerIndex`) plus the CSSOM
//! `scrollIntoView` math (nearest/start/center/end with scroll-margin and scroll-padding) and the Chromium
//! programmatic smooth-scroll curve as a per-frame player.
//!
//! Spec: STI-001, STI-010, STI-011, CLS-020, CLS-021, UI-627, UI-713. Owner: **C-STI**. Scheduling (the
//! 120 ms `onChange` timer, moments) is C-ROOT's. `reveal` callbacks (virtualizer hook) are not supported in
//! v1: [`ScrollOption::reveal`] is carried for fidelity but core never calls out (documented deviation).

use crate::types::{Dir, Insets, MorphTo, Ms, Point, Rect};

/// `ScrollTriggerMoment` (L/scroll-trigger.ts:8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollMoment {
    OnChange,
    OnOpenComplete,
    OnClose,
}

/// `ScrollBehavior`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScrollBehavior {
    #[default]
    Smooth,
    Instant,
}

/// `ScrollLogicalPosition` (logical; mirrored for the inline axis under RTL).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScrollAlign {
    Start,
    Center,
    End,
    #[default]
    Nearest,
}

/// `ScrollTriggerOption` (L/scroll-trigger.ts:36-66). `behavior/block/inline` `None` = TS default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollOption {
    pub moment: ScrollMoment,
    pub behavior: Option<ScrollBehavior>,
    pub block: Option<ScrollAlign>,
    pub inline: Option<ScrollAlign>,
    /// A `reveal` callback was supplied (unsupported in v1; kept so resolution order matches).
    pub reveal: bool,
}

/// `ResolvedScrollTrigger` (L/scroll-trigger.ts:71-76).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedScrollTrigger {
    pub behavior: ScrollBehavior,
    pub block: ScrollAlign,
    pub inline: ScrollAlign,
    pub reveal: bool,
}

/// L/scroll-trigger.ts:85-99: first option with `moment == m`; defaults smooth/nearest/nearest. STI-001.
pub fn resolve_scroll_trigger_option(
    config: &[ScrollOption],
    moment: ScrollMoment,
) -> Option<ResolvedScrollTrigger> {
    let _ = (config, moment);
    todo!("C-STI")
}

/// L/scroll-trigger.ts:129-143 (`closest`: search outward, `i−d` before `i+d`). CLS-020, UI-207.
/// `opening_index` is the opening trigger's index (TS `-1` ⇒ `None`).
pub fn resolve_trigger_index(
    active_index: usize,
    morph_to: MorphTo,
    opening_index: Option<usize>,
    has_trigger: &dyn Fn(usize) -> bool,
    item_count: usize,
) -> usize {
    let _ = (
        active_index,
        morph_to,
        opening_index,
        has_trigger,
        item_count,
    );
    todo!("C-STI")
}

/// Inputs of one `scrollIntoView` on the page scroller.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollIntoViewInput {
    /// Element border box in client coords.
    pub element: Rect,
    /// Element `scroll-margin`.
    pub margin: Insets,
    /// Scrollport (viewport) in client coords.
    pub scrollport: Rect,
    /// Scroller `scroll-padding`.
    pub padding: Insets,
    /// Current scroll offset and maximum.
    pub scroll: Point,
    pub scroll_max: Point,
    pub dir: Dir,
}

/// CSSOM "determine the scroll-into-view position" for both axes (STI-010); result clamped to
/// `[0, scroll_max]`. Returns the target scroll offset (equal to `scroll` on axes that do not move).
pub fn scroll_into_view_target(
    input: &ScrollIntoViewInput,
    block: ScrollAlign,
    inline: ScrollAlign,
) -> Point {
    let _ = (input, block, inline);
    todo!("C-STI")
}

/// Chromium programmatic smooth scroll (STI-011): duration `min(sqrt(|Δ|), 42) / 60` s over the largest
/// axis distance, `EASE_IN_OUT`. Sampled per frame at lightbox-clock ms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmoothScroll {
    pub from: Point,
    pub to: Point,
    pub start: Ms,
    pub duration_ms: f64,
}

impl SmoothScroll {
    pub fn new(from: Point, to: Point, start: Ms) -> Self {
        let _ = (from, to, start);
        todo!("C-STI")
    }
    /// `(position, done)` at `now`.
    pub fn sample(&self, now: Ms) -> (Point, bool) {
        let _ = now;
        todo!("C-STI")
    }
}

#[cfg(test)]
#[path = "scroll_into_view_tests.rs"]
mod tests;
