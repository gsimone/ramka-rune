//! Port of `L/scroll-trigger.ts` (option resolution, `resolveTriggerIndex`) plus the CSSOM
//! `scrollIntoView` math (nearest/start/center/end with scroll-margin and scroll-padding) and the Chromium
//! programmatic smooth-scroll curve as a per-frame player.
//!
//! Spec: STI-001, STI-010, STI-011, CLS-020, CLS-021, UI-627, UI-713. Owner: **C-STI**. Scheduling (the
//! 120 ms `onChange` timer, moments) is C-ROOT's. `reveal` callbacks (virtualizer hook) are not supported in
//! v1: [`ScrollOption::reveal`] is carried for fidelity but core never calls out (documented deviation).
//!
//! This module owns exactly what `L/scroll-trigger.ts` contains:
//!
//! - [`resolve_scroll_trigger_option`] — `resolveScrollTriggerOption` (STI-001; ST:85-99);
//! - [`resolve_trigger_index`] — `resolveTriggerIndex` (CLS-020; ST:129-143);
//! - [`scroll_into_view_target`] — the CSSOM View "determine the scroll-into-view position" algorithm that
//!   `scrollTriggerEl` (ST:101-122) delegates to, for every scroll container ancestor (the page in practice):
//!   the "nearest" rules are quoted verbatim by STI-010, `start`/`center`/`end` align that edge/centre
//!   (STI-010, UI-627, UI-713, EMU-006);
//! - [`SmoothScroll`] — the Chromium programmatic smooth-scroll curve (`behavior: 'smooth'`, STI-011,
//!   EMU-007) sampled per frame on the lightbox clock.
//!
//! Scroll offsets here are **positive** (`0..=scroll_max`) on both axes, including the inline axis under
//! RTL: ramka's `inline` alignments are logical (ST:36-66) and the browser mirrors them, so
//! [`ScrollIntoViewInput::dir`] mirrors the inline axis instead of negating `scrollLeft` (EMU-017 and
//! RTL-002 own the slide scroller's physical `scrollLeft` convention, not this page helper).

use crate::easing::CubicBezier;
use crate::js::{clamp, js_max, js_min, lerp};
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

// L/scroll-trigger.ts:85-99 — `resolveScrollTriggerOption`. STI-001: one option or a list, the first option
// with `type === moment` wins, defaults smooth/nearest/nearest; the config is read at fire time by the caller.
pub fn resolve_scroll_trigger_option(
    config: &[ScrollOption],
    moment: ScrollMoment,
) -> Option<ResolvedScrollTrigger> {
    // `if (!config) return null` — the port's "disabled" form (`null`) is an empty list.
    if config.is_empty() {
        return None;
    }
    // `const options = Array.isArray(config) ? config : [config]; options.find(o => o.type === moment)`
    let found = config.iter().find(|option| option.moment == moment)?;
    Some(ResolvedScrollTrigger {
        // `match.behavior ?? 'smooth'`
        behavior: found.behavior.unwrap_or(ScrollBehavior::Smooth),
        // `match.block ?? 'nearest'`
        block: found.block.unwrap_or(ScrollAlign::Nearest),
        // `match.inline ?? 'nearest'`
        inline: found.inline.unwrap_or(ScrollAlign::Nearest),
        // `reveal: match.reveal`
        reveal: found.reveal,
    })
}

// L/scroll-trigger.ts:129-143 — `resolveTriggerIndex`. CLS-020, UI-207.
//
// `openingIndex` is a number in the TS (the Root's `openingTriggerIndexRef` starts at 0 and only ever holds
// resolved indexes, R:842/1459/1615), so `morphTo === 'origin'` always yields a real index (ICR C-POSE-4).
//
// `hasTrigger` takes a JS number: the loop asks about `activeIndex - d` and `activeIndex + d` before
// checking the bound on the other side, so the predicate also sees `-1` and `itemCount` (ICR C-STI-2).
pub fn resolve_trigger_index(
    active_index: usize,
    morph_to: MorphTo,
    opening_index: usize,
    has_trigger: &dyn Fn(i64) -> bool,
    item_count: usize,
) -> usize {
    if morph_to == MorphTo::Origin {
        // `if (morphTo === 'origin') return openingIndex;`
        return opening_index;
    }
    let active = active_index as i64;
    // `if (morphTo === 'active' || hasTrigger(activeIndex)) return activeIndex;`
    if morph_to == MorphTo::Active || has_trigger(active) {
        return active_index;
    }
    // `for (let d = 1; activeIndex - d >= 0 || activeIndex + d < itemCount; d += 1)`
    let count = item_count as i64;
    let mut d: i64 = 1;
    while active - d >= 0 || active + d < count {
        // `if (hasTrigger(activeIndex - d)) return activeIndex - d;`
        // A JS caller's predicate is false outside `0..itemCount`, so a negative hit cannot happen; the
        // guard keeps the `usize` conversion total.
        let before = active - d;
        if has_trigger(before) && before >= 0 {
            return before as usize;
        }
        // `if (hasTrigger(activeIndex + d)) return activeIndex + d;`
        let after = active + d;
        if has_trigger(after) && after >= 0 {
            return after as usize;
        }
        d += 1;
    }
    // `return activeIndex;`
    active_index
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

/// One axis of the CSSOM algorithm: the margin-inflated element box and the padding-deflated scrollport,
/// both in client coordinates, plus the current scroll offset.
#[derive(Clone, Copy, Debug)]
struct Axis {
    el_lo: f64,
    el_hi: f64,
    port_lo: f64,
    port_hi: f64,
    scroll: f64,
    scroll_max: f64,
    pad_lo: f64,
    pad_hi: f64,
    /// Inline axis under RTL: the logical "start" edge is the physical right edge.
    reversed: bool,
}

impl Axis {
    /// CSSOM View "determine the scroll-into-view position" for one axis (STI-010). Returns the current
    /// offset when the axis does not move.
    fn target(&self, align: ScrollAlign) -> f64 {
        // Content coordinates, measured from the scroller's logical start edge so that a growing `scroll`
        // moves the element the same way on both axes (the RTL inline axis counts from the right edge).
        let (a, b) = if self.reversed {
            (
                self.port_hi - self.el_hi + self.scroll,
                self.port_hi - self.el_lo + self.scroll,
            )
        } else {
            // The scroll origin is the scrollport's logical start (`port_lo`), so a client coordinate
            // becomes a content coordinate by subtracting it before adding the scroll offset (CSSOM).
            (
                self.el_lo - self.port_lo + self.scroll,
                self.el_hi - self.port_lo + self.scroll,
            )
        };
        let port_size = self.port_hi - self.port_lo;
        let (pad_lo, pad_hi) = (self.pad_lo, self.pad_hi);
        // Padding-deflated scrollport [A, B] (STI-010).
        let a_vis = self.scroll + pad_lo;
        let b_vis = self.scroll + port_size - pad_hi;
        let size = b - a;
        let visible_size = b_vis - a_vis;
        let target = match align {
            // `start`/`center`/`end` align that edge/centre (STI-010).
            ScrollAlign::Start => a - pad_lo,
            ScrollAlign::Center => (a + b) / 2.0 - (pad_lo + (port_size - pad_lo - pad_hi) / 2.0),
            ScrollAlign::End => b - (port_size - pad_hi),
            // `nearest`, verbatim from STI-010.
            ScrollAlign::Nearest => {
                // if `a < A` and `b > B` → no scroll on this axis
                if a < a_vis && b > b_vis {
                    return self.scroll;
                }
                // if (`a < A` and `|E| < |P|`) or (`b > B` and `|E| > |P|`) → align `a` with `A`
                if (a < a_vis && size < visible_size) || (b > b_vis && size > visible_size) {
                    a - pad_lo
                // if (`a < A` and `|E| > |P|`) or (`b > B` and `|E| < |P|`) → align `b` with `B`
                } else if (a < a_vis && size > visible_size) || (b > b_vis && size < visible_size) {
                    b - (port_size - pad_hi)
                } else {
                    // else no scroll
                    return self.scroll;
                }
            }
        };
        // "The target offset is clamped to the scroll range." (STI-010)
        clamp(target, 0.0, self.scroll_max)
    }
}

// CSSOM View, "scroll an element into view" (STI-010, UI-627, UI-713, EMU-006): both axes of one
// `scrollIntoView({block, inline})` call. Returns the target scroll offset; an axis that does not move keeps
// the current offset.
pub fn scroll_into_view_target(
    input: &ScrollIntoViewInput,
    block: ScrollAlign,
    inline: ScrollAlign,
) -> Point {
    // block axis = vertical.
    let vertical = Axis {
        el_lo: input.element.top - input.margin.top,
        el_hi: input.element.bottom() + input.margin.bottom,
        port_lo: input.scrollport.top,
        port_hi: input.scrollport.bottom(),
        scroll: input.scroll.y,
        scroll_max: input.scroll_max.y,
        pad_lo: input.padding.top,
        pad_hi: input.padding.bottom,
        reversed: false,
    };
    // inline axis = horizontal, mirrored under RTL (ST:36-66: logical, the browser mirrors it).
    let rtl = input.dir == Dir::Rtl;
    let horizontal = Axis {
        el_lo: input.element.left - input.margin.left,
        el_hi: input.element.right() + input.margin.right,
        port_lo: input.scrollport.left,
        port_hi: input.scrollport.right(),
        scroll: input.scroll.x,
        scroll_max: input.scroll_max.x,
        pad_lo: if rtl {
            input.padding.right
        } else {
            input.padding.left
        },
        pad_hi: if rtl {
            input.padding.left
        } else {
            input.padding.right
        },
        reversed: rtl,
    };
    Point::new(horizontal.target(inline), vertical.target(block))
}

/// Chrome desktop programmatic smooth-scroll easing: `cubic-bezier(0.4, 0, 0, 1)` (LIVE-MEASUREMENTS §1.9).
pub const SMOOTH_EASE: CubicBezier = CubicBezier {
    x1: 0.4,
    y1: 0.0,
    x2: 0.0,
    y2: 1.0,
};

/// Duration cap of the programmatic smooth scroll, in 60 Hz frames (`1.5 · 60`, LIVE-MEASUREMENTS §1.9).
pub const SMOOTH_MAX_FRAMES: f64 = 90.0;

/// Chrome desktop programmatic smooth scroll (STI-011, measured in docs/LIVE-MEASUREMENTS.md §1.9, ICR L-LIVE-2):
/// duration `min(sqrt(|Δ|), 90) / 60` s over the largest axis distance, [`SMOOTH_EASE`]. Sampled per frame at
/// lightbox-clock ms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmoothScroll {
    pub from: Point,
    pub to: Point,
    pub start: Ms,
    pub duration_ms: f64,
}

impl SmoothScroll {
    // STI-011 — Chromium `cc/animation/scroll_offset_animation_curve.cc`, DELTA_BASED, with desktop's
    // `kProgrammaticScrollAnimationOverride`: duration (s) = min(sqrt(|Δ|), 90) / 60 with |Δ| = largest axis
    // distance in px (EMU-007; the spec's 42-frame cap is Android's, LIVE-MEASUREMENTS §1.9).
    pub fn new(from: Point, to: Point, start: Ms) -> Self {
        let dx = (to.x - from.x).abs();
        let dy = (to.y - from.y).abs();
        let delta = js_max(dx, dy);
        // duration in seconds, kept in the spec's expression order.
        let seconds = js_min(delta.sqrt(), SMOOTH_MAX_FRAMES) / 60.0;
        SmoothScroll {
            from,
            to,
            start,
            duration_ms: seconds * 1000.0,
        }
    }

    /// `(position, done)` at `now`, eased with [`SMOOTH_EASE`] (STI-011).
    pub fn sample(&self, now: Ms) -> (Point, bool) {
        // A zero-length (or non-finite) animation is complete as soon as it starts: the scroller is already
        // at the target.
        if self.duration_ms.is_nan() || self.duration_ms <= 0.0 {
            return (self.to, true);
        }
        // p = clamp((now - start) / duration, 0, 1)
        let p = clamp((now - self.start) / self.duration_ms, 0.0, 1.0);
        // The final value is the target itself (WAAPI end value; no float drift through the curve).
        if p.is_nan() || p >= 1.0 {
            return (self.to, true);
        }
        if p <= 0.0 {
            return (self.from, false);
        }
        let eased = SMOOTH_EASE.eval(p);
        (
            Point::new(
                lerp(self.from.x, self.to.x, eased),
                lerp(self.from.y, self.to.y, eased),
            ),
            false,
        )
    }
}

#[cfg(test)]
#[path = "scroll_into_view_tests.rs"]
mod tests;
