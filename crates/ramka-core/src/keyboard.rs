//! Port of `L/use-content-keyboard.ts` (guard order, zoom keys, pan keys, nav keys → [`KeyAction`]) and the
//! tablist keys of `L/lightbox-thumbnail-group.tsx:63-118`, as pure functions.
//!
//! Spec: UI-100…112, GES-900…903, RTL-004, UI-401 nav math. Owner: **C-KEYS**. Uses
//! [`crate::direction::arrow_key_index_delta`].

use crate::input::{FocusTarget, Key, KeyInput};
use crate::js::{js_max, js_min};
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

/// `arrowKeyIndexDelta` (`L/lightbox-direction.ts:68-81`): ArrowRight = rtl ? −1 : +1,
/// ArrowLeft = rtl ? +1 : −1, ArrowDown = +1, ArrowUp = −1, anything else 0 (RTL-004).
///
/// Temporary local copy of `crate::direction::arrow_key_index_delta` (C-GEOM), whose stub body is
/// still unimplemented in wave 1 — calling it here would panic `cargo test -p ramka-core` until
/// C-GEOM lands. Replace the body with the call after integration (docs/icr/C-KEYS.md).
fn arrow_delta(key: Key, dir: Dir) -> i64 {
    match key {
        Key::ArrowRight => {
            if dir == Dir::Rtl {
                -1
            } else {
                1
            }
        }
        Key::ArrowLeft => {
            if dir == Dir::Rtl {
                1
            } else {
                -1
            }
        }
        Key::ArrowDown => 1,
        Key::ArrowUp => -1,
        _ => 0,
    }
}

/// `event.key.startsWith('Arrow')` (`L/use-content-keyboard.ts:129`).
fn is_arrow(key: Key) -> bool {
    matches!(
        key,
        Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown
    )
}

/// `isArrow || event.key === 'Home' || event.key === 'End'` (`L/use-content-keyboard.ts:130-131`).
fn is_gallery_nav_key(key: Key) -> bool {
    is_arrow(key) || key == Key::Home || key == Key::End
}

/// UI-107 / UI-109 nav math, shared by Content and the tablist:
/// `loop ? (i + delta + n) % n : Math.min(Math.max(i + delta, 0), n − 1)`.
/// `item_count` must be > 0 (both callers guard it; JS `% 0` would be `NaN`).
fn step_index(active_index: usize, delta: i64, item_count: usize, loop_: bool) -> i64 {
    let n = item_count as i64;
    let i = active_index as i64;
    if loop_ {
        (i + delta + n) % n
    } else {
        let next = (i + delta) as f64;
        js_min(js_max(next, 0.0), item_count as f64 - 1.0) as i64
    }
}

/// L/use-content-keyboard.ts:50-188: UI-101 guard order then zoom (UI-103), pan (UI-105), nav (UI-107).
/// `focus_outside_stage` is derived from `ev.focus`/`ev.focus_in_stage` and `ctx.has_stage` (UI-102).
pub fn content_key_down(ev: &KeyInput, ctx: &ContentKeyCtx) -> KeyOutcome {
    // Parked keepMounted content stays in the DOM but must not handle keys (UI-101 step 1, UI-210).
    if !ctx.mounted {
        return KeyOutcome::default();
    }

    // Keys whose DOM target is outside this host element (portaled overlays, UI-101 step 2): React
    // re-bubbles their events through the React tree, so ignore them here (UI-100).
    if !ctx.target_in_content {
        return KeyOutcome::default();
    }

    // A descendant (tablist, consumer) already called preventDefault (UI-101 step 3, UI-109).
    if ev.handled {
        return KeyOutcome::default();
    }

    // Close on Escape — dialog-scoped, checked before the typing-surface and modifier guards
    // (UI-101 step 4, UI-207: keyboard-driven close restores a visible focus ring).
    if ev.key == Key::Escape {
        return KeyOutcome {
            handled: true,
            action: Some(KeyAction::Close),
        };
    }

    // Typing surfaces own every key except Escape (UI-101 step 5, UI-112).
    if ev.focus == FocusTarget::TextField {
        return KeyOutcome::default();
    }

    // Modified shortcuts belong to the browser and the OS: ⌘/Ctrl +/−/0 is page zoom (WCAG 1.4.4)
    // and Alt/⌘ + arrows are history and caret navigation (UI-101 step 6, GES-900).
    if ev.meta || ev.ctrl || ev.alt {
        return KeyOutcome::default();
    }

    // `focusOutsideStage = stageMounted && target !== content && !stage.contains(target)` (UI-102).
    let focus_outside_stage =
        ctx.has_stage && ev.focus != FocusTarget::Content && !ev.focus_in_stage;

    // Image zoom rides the unmodified keys only. Bare `=` counts as zoom-in and bare `0` resets,
    // mirroring ⌘/Ctrl +/−/0 (UI-103, GES-901).
    let zoom_in_key = ev.key == Key::Char('+') || ev.key == Key::Char('=');
    let zoom_out_key = ev.key == Key::Char('-') || ev.key == Key::Char('_');
    let zoom_reset_key = ev.key == Key::Char('0');
    if zoom_in_key || zoom_out_key || zoom_reset_key {
        // Always consumed — even when it does nothing (GES-901).
        let action = if ctx.nav_locked {
            // Don't start image zoom until the scroller has settled (UI-103, GES-124).
            None
        } else if ctx.has_zoom && !focus_outside_stage {
            if zoom_in_key {
                Some(KeyAction::ZoomIn)
            } else if zoom_out_key {
                Some(KeyAction::ZoomOut)
            } else {
                Some(KeyAction::ZoomReset)
            }
        } else {
            None
        };
        return KeyOutcome {
            handled: true,
            action,
        };
    }

    // Media actions (arrows / Home / End, zoomed pan) run while focus is inside Stage — or on Content
    // itself. Escape stays dialog-scoped (UI-102, GES-900).
    if is_gallery_nav_key(ev.key) && focus_outside_stage {
        return KeyOutcome::default();
    }

    // While zoomed in, arrows pan the active slide instead of navigating. Panning stays physical in
    // both reading directions: direct manipulation of a 2D surface, never RTL-mirrored (UI-105,
    // GES-902, RTL-004).
    if is_arrow(ev.key) && ctx.committed_zoom > 1.0 && ctx.has_zoom {
        // The step is content px (screen travel scales with zoom), unlike drag/wheel (UI-105/106).
        let d = ctx.keyboard_pan_distance;
        let action = match ev.key {
            Key::ArrowRight => KeyAction::Pan { dx: d, dy: 0.0 },
            Key::ArrowLeft => KeyAction::Pan { dx: -d, dy: 0.0 },
            Key::ArrowDown => KeyAction::Pan { dx: 0.0, dy: d },
            Key::ArrowUp => KeyAction::Pan { dx: 0.0, dy: -d },
            _ => return KeyOutcome::default(),
        };
        return KeyOutcome {
            handled: true,
            action: Some(action),
        };
    }

    // UI-107: no items → nothing (the zoom keys above are still consumed).
    if ctx.item_count == 0 {
        return KeyOutcome::default();
    }

    // Horizontal arrows follow the reading direction; vertical arrows always follow index order
    // (UI-107, RTL-004).
    let Some(next_index) = nav_target(ev, ctx.active_index, ctx.item_count, ctx.loop_, ctx.dir)
    else {
        return KeyOutcome::default();
    };

    // Only a real change is consumed (a non-loop boundary key falls through to the platform,
    // UI-107). `navigate` routes through a mounted ThumbnailStrip (UI-005).
    if next_index != ctx.active_index {
        return KeyOutcome {
            handled: true,
            action: Some(KeyAction::Navigate(next_index)),
        };
    }
    KeyOutcome::default()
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
    // Same mapping as Content's handler (shared helper) so the tablist and the stage can never
    // disagree about which key advances (UI-109).
    let delta = arrow_delta(ev.key, ctx.dir);

    let next_index: Option<i64> = if delta != 0 {
        Some(if ctx.loop_ {
            // `(i + delta + n) % n`: with n = 0 JS yields NaN, and the `itemCount === 0` guard below
            // returns before it is read, so the placeholder is unobservable.
            if ctx.item_count == 0 {
                0
            } else {
                step_index(ctx.active_index, delta, ctx.item_count, ctx.loop_)
            }
        } else {
            step_index(ctx.active_index, delta, ctx.item_count, ctx.loop_)
        })
    } else if ev.key == Key::Home {
        Some(0)
    } else if ev.key == Key::End {
        // `itemCount − 1`: −1 when empty (JS number); the guard below returns first.
        Some(ctx.item_count as i64 - 1)
    } else {
        // Other keys are left untouched so Escape, `+`, `0` bubble to Content (UI-109).
        return TablistOutcome::default();
    };

    // We own these keys in the tablist: always block native scroll / signal Content's handler to
    // defer (single navigation authority, UI-109 — no boundary fall-through, unlike UI-107).
    let mut out = TablistOutcome {
        handled: true,
        select: None,
    };

    // A user scroll/fling is in flight — disregard entirely, including the focus rove, so focus can't
    // drift away from the active thumbnail while the scroll settles (UI-109, AT-K16).
    if ctx.nav_locked || ctx.item_count == 0 {
        return out;
    }

    // Navigate relative to the *active* index (the source of truth), not the currently-focused tab:
    // a swipe moves `activeIndex` without moving focus (UI-109).
    if next_index == Some(ctx.active_index as i64) {
        return out;
    }

    // `strip.selectIndex(next, { source: 'thumbnail' })` (or `setActiveIndex` outside a strip), then
    // focus thumb `next` without scrolling any ancestor (UI-109).
    out.select = next_index.map(|i| i as usize);
    out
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
    if item_count == 0 {
        return None;
    }
    let delta = arrow_delta(ev.key, dir);
    if delta != 0 {
        Some(step_index(active_index, delta, item_count, loop_) as usize)
    } else if ev.key == Key::Home {
        // Home/End are absolute: never wrapped, never mirrored (UI-107, RTL-004).
        Some(0)
    } else if ev.key == Key::End {
        Some(item_count - 1)
    } else {
        None
    }
}

#[cfg(test)]
#[path = "keyboard_tests.rs"]
mod tests;
