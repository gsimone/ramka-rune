//! Tests for `keyboard`. Ports the matching ramka unit tests and spec appendix vectors
//! (PLAN §1.1 rule 9, §7.1): `L/lightbox.test.tsx` keyboard blocks (:900-1113, :1709-1749, :6150-6250),
//! `L/lightbox-slides.test.tsx` (:740-793, :1840-1900) and AT-K01…K17 of SPEC-ui §12.3.
#[allow(unused_imports)]
use super::*;

use crate::input::{FocusTarget, Key, KeyInput};

/// A key-down with no modifiers, target = Content (the default focus after open).
fn ev(key: Key) -> KeyInput {
    KeyInput {
        key,
        shift: false,
        ctrl: false,
        meta: false,
        alt: false,
        repeat: false,
        t: 0.0,
        focus: FocusTarget::Content,
        focus_in_stage: false,
        handled: false,
    }
}

/// Content's context for a 3-item, non-looping, unzoomed LTR gallery focused on Content.
fn ctx() -> ContentKeyCtx {
    ContentKeyCtx {
        mounted: true,
        target_in_content: true,
        has_stage: false,
        nav_locked: false,
        has_zoom: true,
        committed_zoom: 1.0,
        keyboard_pan_distance: 50.0,
        item_count: 3,
        active_index: 0,
        loop_: false,
        dir: Dir::Ltr,
    }
}

fn tablist_ctx() -> TablistKeyCtx {
    TablistKeyCtx {
        nav_locked: false,
        item_count: 3,
        active_index: 0,
        loop_: false,
        dir: Dir::Ltr,
    }
}

fn navigate(index: usize) -> KeyOutcome {
    KeyOutcome {
        handled: true,
        action: Some(KeyAction::Navigate(index)),
    }
}

// ---------------------------------------------------------------------------
// UI-101…108 — Content guard order and gallery keys
// ---------------------------------------------------------------------------

// `L/lightbox.test.tsx:899-903` — "ArrowRight in Content navigates forward".
#[test]
fn ui_107_arrow_right_in_content_navigates_forward() {
    let out = content_key_down(&ev(Key::ArrowRight), &ctx());
    assert_eq!(out, navigate(1));
}

// `L/lightbox.test.tsx:905-909` — "ArrowLeft in Content navigates backward".
#[test]
fn ui_107_arrow_left_in_content_navigates_backward() {
    let c = ContentKeyCtx {
        active_index: 1,
        ..ctx()
    };
    assert_eq!(content_key_down(&ev(Key::ArrowLeft), &c), navigate(0));
}

// AT-K01 (`L/lightbox.test.tsx:911-921`): End → 2 (handled), Home → 0.
#[test]
fn at_k01_home_end() {
    assert_eq!(content_key_down(&ev(Key::End), &ctx()), navigate(2));
    let c = ContentKeyCtx {
        active_index: 2,
        ..ctx()
    };
    assert_eq!(content_key_down(&ev(Key::Home), &c), navigate(0));
}

// AT-K02 (`L/lightbox.test.tsx:923-927`): at a non-loop boundary the key is **not** handled —
// it falls through to the platform, unlike the tablist (UI-107 vs UI-109).
#[test]
fn at_k02_boundary_without_loop_is_not_handled() {
    let out = content_key_down(&ev(Key::ArrowLeft), &ctx());
    assert_eq!(out, KeyOutcome::default());
    assert!(!out.handled);

    let c = ContentKeyCtx {
        active_index: 2,
        ..ctx()
    };
    assert_eq!(
        content_key_down(&ev(Key::ArrowRight), &c),
        KeyOutcome::default()
    );
}

// AT-K03: `loop=true` wraps both ways; Home/End stay absolute.
#[test]
fn at_k03_loop_wrap() {
    let c = ContentKeyCtx {
        loop_: true,
        ..ctx()
    };
    assert_eq!(content_key_down(&ev(Key::ArrowLeft), &c), navigate(2));

    let c = ContentKeyCtx {
        loop_: true,
        active_index: 2,
        ..ctx()
    };
    assert_eq!(content_key_down(&ev(Key::ArrowRight), &c), navigate(0));

    // Home at 2 → 0, End at 0 → 2 (never wrapped beyond).
    assert_eq!(content_key_down(&ev(Key::Home), &c), navigate(0));
    let c = ContentKeyCtx {
        loop_: true,
        ..ctx()
    };
    assert_eq!(content_key_down(&ev(Key::End), &c), navigate(2));
}

// AT-K04: vertical arrows follow index order in both reading directions.
#[test]
fn at_k04_vertical_arrows_follow_index_order_in_both_directions() {
    for dir in [Dir::Ltr, Dir::Rtl] {
        let c = ContentKeyCtx { dir, ..ctx() };
        assert_eq!(content_key_down(&ev(Key::ArrowDown), &c), navigate(1));

        let c = ContentKeyCtx {
            dir,
            active_index: 1,
            ..ctx()
        };
        assert_eq!(content_key_down(&ev(Key::ArrowUp), &c), navigate(0));
    }
}

// RTL-004: horizontal arrows mirror under RTL (ArrowRight advances an RTL gallery).
#[test]
fn rtl_004_horizontal_arrows_mirror_in_rtl() {
    let c = ContentKeyCtx {
        dir: Dir::Rtl,
        active_index: 1,
        ..ctx()
    };
    assert_eq!(content_key_down(&ev(Key::ArrowRight), &c), navigate(0));
    assert_eq!(content_key_down(&ev(Key::ArrowLeft), &c), navigate(2));
}

// AT-K05 (`L/lightbox.test.tsx:933-1006`): with a Stage mounted, media keys act only inside the Stage
// or on Content itself; Escape stays dialog-scoped.
#[test]
fn at_k05_stage_scoping() {
    // Focus on a sidebar inside Content but outside the Stage: arrows and "+" do nothing.
    let c = ContentKeyCtx {
        has_stage: true,
        ..ctx()
    };
    let sidebar = KeyInput {
        focus: FocusTarget::Other,
        ..ev(Key::ArrowRight)
    };
    assert_eq!(
        content_key_down(&sidebar, &c),
        KeyOutcome::default(),
        "arrow outside Stage must not be marked"
    );

    let plus = KeyInput {
        focus: FocusTarget::Other,
        ..ev(Key::Char('+'))
    };
    assert_eq!(
        content_key_down(&plus, &c),
        KeyOutcome {
            handled: true,
            action: None
        },
        "zoom key is swallowed (handled) but must not zoom"
    );

    let escape = KeyInput {
        focus: FocusTarget::Other,
        ..ev(Key::Escape)
    };
    assert_eq!(
        content_key_down(&escape, &c),
        KeyOutcome {
            handled: true,
            action: Some(KeyAction::Close)
        }
    );

    // Default dialog focus (Content itself) is inside the stage scope.
    assert_eq!(content_key_down(&ev(Key::ArrowRight), &c), navigate(1));

    // Focus inside the Stage.
    let in_stage = KeyInput {
        focus: FocusTarget::Other,
        focus_in_stage: true,
        ..ev(Key::ArrowRight)
    };
    assert_eq!(content_key_down(&in_stage, &c), navigate(1));
}

// AT-K06 (`L/lightbox.test.tsx:8092-8128`): ⌘/Ctrl/Alt combinations belong to the browser and the OS.
#[test]
fn at_k06_modifiers_ignored() {
    let c = ctx();
    let modified = [
        KeyInput {
            meta: true,
            ..ev(Key::Char('+'))
        },
        KeyInput {
            ctrl: true,
            ..ev(Key::Char('0'))
        },
        KeyInput {
            alt: true,
            ..ev(Key::ArrowRight)
        },
        KeyInput {
            meta: true,
            ..ev(Key::ArrowRight)
        },
        KeyInput {
            alt: true,
            ..ev(Key::Home)
        },
    ];
    for e in modified {
        assert_eq!(content_key_down(&e, &c), KeyOutcome::default());
        assert!(!content_key_down(&e, &c).handled, "must not preventDefault");
    }

    // Shift does **not** block: Shift+= produces "+" and zooms in.
    let shifted = KeyInput {
        shift: true,
        ..ev(Key::Char('+'))
    };
    assert_eq!(
        content_key_down(&shifted, &c),
        KeyOutcome {
            handled: true,
            action: Some(KeyAction::ZoomIn)
        }
    );
}

// AT-K07 (UI-112): a typing surface owns every key except Escape.
#[test]
fn at_k07_typing_surface_owns_every_key_but_escape() {
    let c = ctx();
    for key in [Key::Char('+'), Key::ArrowRight, Key::Char('0'), Key::End] {
        let e = KeyInput {
            focus: FocusTarget::TextField,
            ..ev(key)
        };
        assert_eq!(content_key_down(&e, &c), KeyOutcome::default());
    }

    // Escape still closes and asks for a visible focus ring (UI-207).
    let escape = KeyInput {
        focus: FocusTarget::TextField,
        ..ev(Key::Escape)
    };
    assert_eq!(
        content_key_down(&escape, &c),
        KeyOutcome {
            handled: true,
            action: Some(KeyAction::Close)
        }
    );
}

// UI-101 step 1 + step 2: parked content and events from other overlay layers are ignored.
#[test]
fn ui_101_parked_content_and_outside_targets_are_ignored() {
    let parked = ContentKeyCtx {
        mounted: false,
        ..ctx()
    };
    assert_eq!(
        content_key_down(&ev(Key::Escape), &parked),
        KeyOutcome::default()
    );
    assert_eq!(
        content_key_down(&ev(Key::ArrowRight), &parked),
        KeyOutcome::default()
    );

    let outside = ContentKeyCtx {
        target_in_content: false,
        ..ctx()
    };
    assert_eq!(
        content_key_down(&ev(Key::Escape), &outside),
        KeyOutcome::default()
    );
    assert_eq!(
        content_key_down(&ev(Key::ArrowRight), &outside),
        KeyOutcome::default()
    );
}

// UI-100 step 3 / `L/lightbox.test.tsx:1037-1068`: a descendant already handled the key — defer.
#[test]
fn ui_101_descendant_handled_key_is_deferred() {
    let e = KeyInput {
        handled: true,
        ..ev(Key::ArrowRight)
    };
    assert_eq!(content_key_down(&e, &ctx()), KeyOutcome::default());

    let e = KeyInput {
        handled: true,
        ..ev(Key::Escape)
    };
    assert_eq!(content_key_down(&e, &ctx()), KeyOutcome::default());
}

// UI-108: keys are processed whenever Content is mounted (including during the exit animation); the
// context has no `open` fact, so the same call navigates.
#[test]
fn ui_108_keys_processed_while_closing() {
    let c = ContentKeyCtx {
        mounted: true,
        ..ctx()
    };
    assert_eq!(content_key_down(&ev(Key::ArrowRight), &c), navigate(1));
}

// UI-107: a gallery of zero items ignores arrows (Home/End included); zoom keys above still consume.
#[test]
fn ui_107_zero_items_ignores_arrows() {
    let c = ContentKeyCtx {
        item_count: 0,
        ..ctx()
    };
    assert_eq!(
        content_key_down(&ev(Key::ArrowRight), &c),
        KeyOutcome::default()
    );
    assert_eq!(content_key_down(&ev(Key::End), &c), KeyOutcome::default());
    assert_eq!(
        content_key_down(&ev(Key::Char('+')), &c),
        KeyOutcome {
            handled: true,
            action: Some(KeyAction::ZoomIn)
        }
    );
}

// UI-107: navigation is subject to the scroll lock *inside navigation* (UI-003, GES-124) — Content's
// handler still marks the key and emits the navigate action.
#[test]
fn ui_107_navigation_while_locked_still_emits_navigate() {
    let c = ContentKeyCtx {
        nav_locked: true,
        ..ctx()
    };
    assert_eq!(content_key_down(&ev(Key::ArrowRight), &c), navigate(1));
    assert_eq!(content_key_down(&ev(Key::End), &c), navigate(2));
}

// UI-101 step 7 (Escape first): Escape is handled before the typing-surface and modifier guards.
#[test]
fn ui_101_escape_precedes_modifier_guard() {
    let e = KeyInput {
        ctrl: true,
        meta: true,
        alt: true,
        ..ev(Key::Escape)
    };
    assert_eq!(
        content_key_down(&e, &ctx()),
        KeyOutcome {
            handled: true,
            action: Some(KeyAction::Close)
        }
    );
}

// Non-gallery keys are never consumed by Content (Enter/Space belong to buttons, UI-111).
#[test]
fn ui_111_enter_space_and_other_keys_pass_through() {
    let c = ctx();
    for key in [
        Key::Enter,
        Key::Space,
        Key::Tab,
        Key::Other,
        Key::Char('a'),
        Key::Char('E'),
        Key::Control,
    ] {
        assert_eq!(
            content_key_down(&ev(key), &c),
            KeyOutcome::default(),
            "key {key:?} must pass through"
        );
    }
}

// UI-110: key auto-repeat is processed exactly like a fresh press.
#[test]
fn ui_110_repeat_is_processed_like_a_fresh_press() {
    let c = ctx();
    let fresh = content_key_down(&ev(Key::ArrowRight), &c);
    let repeat = content_key_down(
        &KeyInput {
            repeat: true,
            ..ev(Key::ArrowRight)
        },
        &c,
    );
    assert_eq!(fresh, repeat);
    assert_eq!(repeat, navigate(1));
}

// ---------------------------------------------------------------------------
// UI-103 / GES-901 — zoom keys
// ---------------------------------------------------------------------------

// `L/lightbox-slides.test.tsx:1717-1725` + GES-901: "+"/"=" zoom in, "-"/"_" zoom out, "0" resets;
// the key is always consumed even when it does nothing.
#[test]
fn ui_103_zoom_keys_are_always_consumed() {
    let c = ctx();
    let expected = [
        (Key::Char('+'), KeyAction::ZoomIn),
        (Key::Char('='), KeyAction::ZoomIn),
        (Key::Char('-'), KeyAction::ZoomOut),
        (Key::Char('_'), KeyAction::ZoomOut),
        (Key::Char('0'), KeyAction::ZoomReset),
    ];
    for (key, action) in expected {
        assert_eq!(
            content_key_down(&ev(key), &c),
            KeyOutcome {
                handled: true,
                action: Some(action)
            },
            "key {key:?}"
        );
    }

    // No zoom controller: swallowed and does nothing (UI-103).
    let no_zoom = ContentKeyCtx {
        has_zoom: false,
        ..ctx()
    };
    for key in [Key::Char('+'), Key::Char('-'), Key::Char('0')] {
        assert_eq!(
            content_key_down(&ev(key), &no_zoom),
            KeyOutcome {
                handled: true,
                action: None
            }
        );
    }
}

// UI-103 / AT-K09: a slide scroll in flight swallows the zoom key with no zoom.
#[test]
fn ui_103_zoom_key_dropped_while_scrolling() {
    let c = ContentKeyCtx {
        nav_locked: true,
        ..ctx()
    };
    for key in [
        Key::Char('+'),
        Key::Char('='),
        Key::Char('-'),
        Key::Char('_'),
        Key::Char('0'),
    ] {
        assert_eq!(
            content_key_down(&ev(key), &c),
            KeyOutcome {
                handled: true,
                action: None
            }
        );
    }
}

// ---------------------------------------------------------------------------
// UI-105 / GES-902 / GES-509 — arrows pan while zoomed
// ---------------------------------------------------------------------------

// AT-K10 (`L/lightbox.test.tsx:6150-6205`): a constant content-px step, physical both ways.
#[test]
fn at_k10_keyboard_pan_step_is_content_px() {
    let c = ContentKeyCtx {
        committed_zoom: 2.0,
        ..ctx()
    };
    assert_eq!(
        content_key_down(&ev(Key::ArrowRight), &c),
        KeyOutcome {
            handled: true,
            action: Some(KeyAction::Pan { dx: 50.0, dy: 0.0 })
        }
    );
    assert_eq!(
        content_key_down(&ev(Key::ArrowLeft), &c),
        KeyOutcome {
            handled: true,
            action: Some(KeyAction::Pan { dx: -50.0, dy: 0.0 })
        }
    );
    assert_eq!(
        content_key_down(&ev(Key::ArrowDown), &c),
        KeyOutcome {
            handled: true,
            action: Some(KeyAction::Pan { dx: 0.0, dy: 50.0 })
        }
    );
    assert_eq!(
        content_key_down(&ev(Key::ArrowUp), &c),
        KeyOutcome {
            handled: true,
            action: Some(KeyAction::Pan { dx: 0.0, dy: -50.0 })
        }
    );

    // The step is `keyboardPanDistance`, not a hard-coded 50.
    let c = ContentKeyCtx {
        committed_zoom: 4.0,
        keyboard_pan_distance: 25.0,
        ..ctx()
    };
    assert_eq!(
        content_key_down(&ev(Key::ArrowRight), &c),
        KeyOutcome {
            handled: true,
            action: Some(KeyAction::Pan { dx: 25.0, dy: 0.0 })
        },
        "the content-px step stays constant at any zoom"
    );
}

// UI-105 / RTL-004: pan is physical — never mirrored in RTL.
#[test]
fn ui_105_pan_is_not_mirrored_in_rtl() {
    let c = ContentKeyCtx {
        committed_zoom: 2.0,
        dir: Dir::Rtl,
        active_index: 1,
        ..ctx()
    };
    assert_eq!(
        content_key_down(&ev(Key::ArrowRight), &c),
        KeyOutcome {
            handled: true,
            action: Some(KeyAction::Pan { dx: 50.0, dy: 0.0 })
        }
    );
}

// UI-105: pan requires the *committed* zoom > 1 and a mounted controller; otherwise arrows navigate.
#[test]
fn ui_105_committed_zoom_at_or_below_one_navigates() {
    let c = ContentKeyCtx {
        committed_zoom: 1.0,
        ..ctx()
    };
    assert_eq!(content_key_down(&ev(Key::ArrowRight), &c), navigate(1));

    // `zoomCtl?.getZoom() ?? 1` — with no controller the comparison sees 1, whatever the fact says.
    let no_zoom = ContentKeyCtx {
        has_zoom: false,
        committed_zoom: 2.0,
        ..ctx()
    };
    assert_eq!(
        content_key_down(&ev(Key::ArrowRight), &no_zoom),
        navigate(1)
    );
}

// AT-K13 / UI-105: Home/End are not intercepted while zoomed — they navigate.
#[test]
fn at_k13_zoomed_home_end_navigate() {
    let c = ContentKeyCtx {
        committed_zoom: 2.0,
        active_index: 1,
        ..ctx()
    };
    assert_eq!(content_key_down(&ev(Key::Home), &c), navigate(0));
    assert_eq!(content_key_down(&ev(Key::End), &c), navigate(2));
}

// AT-K14 (a): during a discrete zoom-in the committed zoom is already the target, so the arrow is
// consumed as a pan (the zoom session drops it while discrete).
#[test]
fn at_k14a_arrows_pan_during_discrete_zoom_in() {
    let c = ContentKeyCtx {
        committed_zoom: 2.0,
        ..ctx()
    };
    assert_eq!(
        content_key_down(&ev(Key::ArrowRight), &c),
        KeyOutcome {
            handled: true,
            action: Some(KeyAction::Pan { dx: 50.0, dy: 0.0 })
        }
    );
}

// AT-K14 (b): committed zoom is 1 while a zoom-out still animates, so arrows navigate.
#[test]
fn at_k14b_arrows_navigate_during_discrete_zoom_out() {
    let c = ContentKeyCtx {
        committed_zoom: 1.0,
        ..ctx()
    };
    assert_eq!(content_key_down(&ev(Key::ArrowRight), &c), navigate(1));
}

// ---------------------------------------------------------------------------
// UI-109 — tablist keys (`L/lightbox-thumbnail-group.tsx:63-118`)
// ---------------------------------------------------------------------------

// AT-K15 (`L/lightbox.test.tsx:1709-1715`, :1727-1735): ArrowRight selects the next thumb; Home/End
// jump to the ends.
#[test]
fn at_k15_tablist_arrow_home_end() {
    assert_eq!(
        tablist_key_down(&ev(Key::ArrowRight), &tablist_ctx()),
        TablistOutcome {
            handled: true,
            select: Some(1)
        }
    );

    let c = TablistKeyCtx {
        active_index: 1,
        ..tablist_ctx()
    };
    assert_eq!(
        tablist_key_down(&ev(Key::End), &c),
        TablistOutcome {
            handled: true,
            select: Some(2)
        }
    );

    let c = TablistKeyCtx {
        active_index: 2,
        ..tablist_ctx()
    };
    assert_eq!(
        tablist_key_down(&ev(Key::Home), &c),
        TablistOutcome {
            handled: true,
            select: Some(0)
        }
    );
}

// UI-109: in the tablist a boundary arrow is **consumed** (no fall-through, contrast UI-107).
#[test]
fn ui_109_tablist_boundary_is_consumed() {
    let c = TablistKeyCtx {
        active_index: 2,
        ..tablist_ctx()
    };
    assert_eq!(
        tablist_key_down(&ev(Key::ArrowRight), &c),
        TablistOutcome {
            handled: true,
            select: None
        }
    );

    let c = TablistKeyCtx {
        active_index: 0,
        ..tablist_ctx()
    };
    assert_eq!(
        tablist_key_down(&ev(Key::ArrowLeft), &c),
        TablistOutcome {
            handled: true,
            select: None
        }
    );
}

// `L/lightbox.test.tsx:1737-1743` — "loop wrapping works in ThumbnailGroup".
#[test]
fn ui_109_tablist_loop_wrap() {
    let c = TablistKeyCtx {
        loop_: true,
        active_index: 2,
        ..tablist_ctx()
    };
    assert_eq!(
        tablist_key_down(&ev(Key::ArrowRight), &c),
        TablistOutcome {
            handled: true,
            select: Some(0)
        }
    );

    let c = TablistKeyCtx {
        loop_: true,
        active_index: 0,
        ..tablist_ctx()
    };
    assert_eq!(
        tablist_key_down(&ev(Key::ArrowLeft), &c),
        TablistOutcome {
            handled: true,
            select: Some(2)
        }
    );
}

// `L/lightbox-slides.test.tsx:1840-1856` — vertical arrows keep index order in the tablist.
#[test]
fn ui_109_tablist_vertical_arrows() {
    assert_eq!(
        tablist_key_down(&ev(Key::ArrowDown), &tablist_ctx()),
        TablistOutcome {
            handled: true,
            select: Some(1)
        }
    );
    let c = TablistKeyCtx {
        active_index: 1,
        ..tablist_ctx()
    };
    assert_eq!(
        tablist_key_down(&ev(Key::ArrowUp), &c),
        TablistOutcome {
            handled: true,
            select: Some(0)
        }
    );
}

// `L/lightbox-slides.test.tsx:1820-1838` — RTL mirrors the horizontal arrows.
#[test]
fn ui_109_tablist_rtl_mirrors_horizontal_arrows() {
    let c = TablistKeyCtx {
        dir: Dir::Rtl,
        active_index: 1,
        ..tablist_ctx()
    };
    assert_eq!(
        tablist_key_down(&ev(Key::ArrowRight), &c),
        TablistOutcome {
            handled: true,
            select: Some(0)
        }
    );
    assert_eq!(
        tablist_key_down(&ev(Key::ArrowLeft), &c),
        TablistOutcome {
            handled: true,
            select: Some(2)
        }
    );
}

// AT-K16 (`L/lightbox-slides.test.tsx:767-793`): while a fling is in flight the key is consumed but
// nothing moves — and no arrow is queued.
#[test]
fn at_k16_tablist_during_lock() {
    let c = TablistKeyCtx {
        nav_locked: true,
        ..tablist_ctx()
    };
    for _ in 0..3 {
        assert_eq!(
            tablist_key_down(&ev(Key::ArrowRight), &c),
            TablistOutcome {
                handled: true,
                select: None
            }
        );
    }

    // After the scroll settles, exactly one step from the settled index (no accumulation).
    let c = TablistKeyCtx {
        active_index: 3,
        item_count: 8,
        ..tablist_ctx()
    };
    assert_eq!(
        tablist_key_down(&ev(Key::ArrowRight), &c),
        TablistOutcome {
            handled: true,
            select: Some(4)
        }
    );
}

// UI-109: an empty gallery still consumes nav keys (nothing to select); End's `n − 1` is −1 in JS,
// never read.
#[test]
fn ui_109_tablist_empty_gallery() {
    let c = TablistKeyCtx {
        item_count: 0,
        ..tablist_ctx()
    };
    for key in [Key::ArrowRight, Key::ArrowLeft, Key::Home, Key::End] {
        assert_eq!(
            tablist_key_down(&ev(key), &c),
            TablistOutcome {
                handled: true,
                select: None
            },
            "key {key:?}"
        );
    }

    // Loop + empty: `(i + delta + 0) % 0` is NaN in JS, still consumed with no selection.
    let c = TablistKeyCtx {
        loop_: true,
        item_count: 0,
        ..tablist_ctx()
    };
    assert_eq!(
        tablist_key_down(&ev(Key::ArrowRight), &c),
        TablistOutcome {
            handled: true,
            select: None
        }
    );
}

// UI-109: other keys are left untouched so Escape, "+", "0" bubble to Content.
#[test]
fn ui_109_tablist_leaves_other_keys_untouched() {
    let c = tablist_ctx();
    for key in [
        Key::Escape,
        Key::Char('+'),
        Key::Char('0'),
        Key::Tab,
        Key::Enter,
        Key::Space,
        Key::Other,
    ] {
        assert_eq!(
            tablist_key_down(&ev(key), &c),
            TablistOutcome::default(),
            "key {key:?} must bubble to Content"
        );
    }
}

// UI-109: navigation is computed from the *active* index, not the focused tab (a swipe moves the
// index without moving focus) — `L/lightbox-slides.test.tsx:746-767`.
#[test]
fn ui_109_tablist_navigates_from_the_active_index() {
    let c = TablistKeyCtx {
        active_index: 4,
        item_count: 8,
        ..tablist_ctx()
    };
    assert_eq!(
        tablist_key_down(&ev(Key::ArrowRight), &c),
        TablistOutcome {
            handled: true,
            select: Some(5)
        }
    );
}

// ---------------------------------------------------------------------------
// UI-107 — the shared nav math
// ---------------------------------------------------------------------------

#[test]
fn ui_107_nav_target_table() {
    let c = |key| ev(key);
    // Non-nav keys → None.
    for key in [Key::Tab, Key::Char('+'), Key::Escape, Key::Other] {
        assert_eq!(nav_target(&c(key), 0, 3, false, Dir::Ltr), None);
    }

    // n = 0 → None, even for Home/End (JS would give -1).
    assert_eq!(nav_target(&ev(Key::End), 0, 0, false, Dir::Ltr), None);
    assert_eq!(nav_target(&ev(Key::ArrowLeft), 0, 0, true, Dir::Ltr), None);

    // Clamp vs loop.
    assert_eq!(
        nav_target(&ev(Key::ArrowLeft), 0, 3, false, Dir::Ltr),
        Some(0)
    );
    assert_eq!(
        nav_target(&ev(Key::ArrowLeft), 0, 3, true, Dir::Ltr),
        Some(2)
    );
    assert_eq!(
        nav_target(&ev(Key::ArrowRight), 2, 3, false, Dir::Ltr),
        Some(2)
    );
    assert_eq!(
        nav_target(&ev(Key::ArrowRight), 2, 3, true, Dir::Ltr),
        Some(0)
    );

    // Home/End are absolute and unmirrored.
    assert_eq!(nav_target(&ev(Key::Home), 1, 5, true, Dir::Rtl), Some(0));
    assert_eq!(nav_target(&ev(Key::End), 1, 5, true, Dir::Rtl), Some(4));

    // A single item wraps to itself.
    assert_eq!(
        nav_target(&ev(Key::ArrowRight), 0, 1, true, Dir::Ltr),
        Some(0)
    );
}
