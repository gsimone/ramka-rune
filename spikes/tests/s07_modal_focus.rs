//! Spike S7 modal and focus (PLAN §5.2). Owner: **W0-SPIKES**. Verdict → docs/SPIKES.md.
//!
//! `modal_tx` + `autofocus` + `on_key_preview`; Tab/Shift+Tab endpoints against UI-202 (Shift+Tab from the
//! dialog → last control; Tab from last → first; the dialog itself is not a Tab stop);
//! `set_tab_visits_controls(true)`; `tx.focus(key, ring)`; focus fix-up when the focused button is
//! disabled/hidden (UI-205/206); pointer focus without ring (UI-208); Escape routing and Rune's automatic
//! return focus (UI-207); default presence fades vs `instant_changes` (RUNE-NOTES §7.6).

use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, Transition, Tx, col, el};

#[derive(Clone, Copy, Default, PartialEq)]
enum TabMode {
    /// Rune's own trap, dialog focusable (a Tab stop).
    #[default]
    Rune,
    /// Dialog `tab_index(-1)`.
    SkipDialog,
    /// Dialog stays a Tab stop for Rune, but `on_key_preview` owns Tab with ramka's wrap logic.
    Owned,
}

#[derive(Default)]
struct S {
    open: bool,
    mode: TabMode,
    disable_b: bool,
    hide_b: bool,
    preview_takes_escape: bool,
    no_entrance: bool,
    log: Vec<String>,
}

const CONTROLS: [&str; 3] = ["a", "b", "c"];

fn btn(k: &'static str, disabled: bool) -> El {
    el().key(k)
        .size(40.0, 30.0)
        .focusable(!disabled)
        .disabled(disabled)
        .role("button")
        .label(k)
        .on_press_tx(move |s: &mut S, _tx: &mut Tx| s.log.push(format!("press {k}")))
}

/// ramka's focus-guard wrap (UI-202), as C-KEYS ports it: the tabbable list is read at wrap time.
fn owned_tab(s: &S, shift: bool, tx: &mut Tx) {
    let list: Vec<&str> = CONTROLS
        .iter()
        .copied()
        .filter(|k| !(*k == "b" && (s.disable_b || s.hide_b)))
        .collect();
    if list.is_empty() {
        tx.focus("ramka/layer", true);
        return;
    }
    let cur = tx.focused().and_then(|f| list.iter().position(|k| *k == f));
    let next = match (cur, shift) {
        (None, false) => list[0],
        (None, true) => list[list.len() - 1],
        (Some(i), false) => list[(i + 1) % list.len()],
        (Some(i), true) => list[(i + list.len() - 1) % list.len()],
    };
    tx.focus(next, true);
}

fn view(s: &S, _: &mut Cx<S>) -> El {
    let mut root = col()
        .key("root")
        .size(400.0, 300.0)
        .child(btn("tile", false));
    if s.open {
        let mut c = col()
            .key("ramka/layer")
            .absolute(0.0, 0.0)
            .size(400.0, 300.0)
            .role("dialog")
            .label("Lightbox")
            .focusable(true)
            .no_focus_ring()
            .autofocus()
            .instant_changes()
            .modal_tx(false, |s: &mut S, tx: &mut Tx| {
                s.log.push(format!("dismiss focused={:?}", tx.focused()));
                s.open = false;
            })
            .on_key_preview(|s: &mut S, e: &KeyEvent, tx: &mut Tx| {
                s.log.push(format!("preview {:?}", e.key));
                if s.mode == TabMode::Owned && e.key == Key::Tab {
                    owned_tab(s, e.mods.shift, tx);
                    return true;
                }
                s.preview_takes_escape && e.key == Key::Escape
            })
            .on_key(|s: &mut S, e: &KeyEvent, _tx: &mut Tx| {
                s.log.push(format!("on_key {:?}", e.key));
                false
            })
            .child(btn("a", false));
        if !s.hide_b {
            c = c.child(btn("b", s.disable_b));
        }
        c = c.child(btn("c", false));
        if s.mode == TabMode::SkipDialog {
            c = c.tab_index(-1);
        }
        if s.no_entrance {
            c = c.transition(Transition::none());
        }
        root = root.child(c);
    }
    root
}

fn focus(r: &Runtime<S>) -> Option<String> {
    r.presented_focus_key().map(str::to_owned)
}

fn tab(r: &mut Runtime<S>, shift: bool) -> Option<String> {
    r.key(KeyEvent {
        key: Key::Tab,
        mods: Mods {
            shift,
            ..Mods::default()
        },
    });
    r.frame(0.016);
    focus(r)
}

fn focus_visible(r: &Runtime<S>, k: &str) -> bool {
    r.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(k))
        .is_some_and(|e| e.focus_visible)
}

fn opacity(r: &Runtime<S>, k: &str) -> f32 {
    r.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(k))
        .map_or(-1.0, |e| e.opacity)
}

fn open(mode: TabMode) -> Runtime<S> {
    let mut r = Runtime::new(
        S {
            mode,
            no_entrance: true,
            ..S::default()
        },
        view,
        (400.0, 300.0),
        Env::new(false, 1.0),
    );
    r.check_live_only(false);
    r.set_tab_visits_controls(true);
    r.frame(0.0);
    assert_eq!(tab(&mut r, false).as_deref(), Some("tile")); // keyboard-focused opener
    r.update(|s, _| s.open = true);
    r.frame(0.0);
    r
}

fn set_focus(r: &mut Runtime<S>, k: &'static str) {
    r.update(move |_, tx| tx.focus(k, false));
    r.frame(0.0);
}

#[test]
fn s7_rune_trap_autofocuses_the_dialog_but_makes_it_a_tab_stop() {
    let mut r = open(TabMode::Rune);
    assert_eq!(focus(&r).as_deref(), Some("ramka/layer")); // UI-200 ✓ (same commit as the mount)
    assert_eq!(tab(&mut r, false).as_deref(), Some("a"));
    assert_eq!(tab(&mut r, false).as_deref(), Some("b"));
    assert_eq!(tab(&mut r, false).as_deref(), Some("c"));
    // ✗ UI-202: ramka wraps c → a; Rune visits the dialog container.
    assert_eq!(tab(&mut r, false).as_deref(), Some("ramka/layer"));
    // ✓ Shift+Tab from the dialog → last control.
    assert_eq!(tab(&mut r, true).as_deref(), Some("c"));
    // ✗ Shift+Tab from the first control → dialog (ramka: last control).
    set_focus(&mut r, "a");
    assert_eq!(tab(&mut r, true).as_deref(), Some("ramka/layer"));
}

#[test]
fn s7_tab_index_minus_one_fixes_the_cycle_but_breaks_initial_focus_and_fixup() {
    let mut r = open(TabMode::SkipDialog);
    // ✗ UI-200: autofocus skips the dialog and lands on its first control.
    assert_eq!(focus(&r).as_deref(), Some("a"));
    assert_eq!(tab(&mut r, false).as_deref(), Some("b"));
    assert_eq!(tab(&mut r, false).as_deref(), Some("c"));
    assert_eq!(tab(&mut r, false).as_deref(), Some("a")); // ✓ wrap
    set_focus(&mut r, "ramka/layer"); // tx.focus still reaches it
    assert_eq!(focus(&r).as_deref(), Some("ramka/layer"));
    assert_eq!(tab(&mut r, true).as_deref(), Some("c")); // ✓
    set_focus(&mut r, "a");
    assert_eq!(tab(&mut r, true).as_deref(), Some("c")); // ✓
    // ✗ UI-205/206: fix-up moves focus to the first control, not the dialog.
    set_focus(&mut r, "b");
    r.update(|s, _| s.disable_b = true);
    r.frame(0.0);
    assert_eq!(focus(&r).as_deref(), Some("a"));
}

#[test]
fn s7_on_key_preview_owning_tab_reproduces_every_ui_202_endpoint() {
    let mut r = open(TabMode::Owned);
    assert_eq!(focus(&r).as_deref(), Some("ramka/layer"));
    // From the dialog: Tab → first, Shift+Tab → last.
    assert_eq!(tab(&mut r, false).as_deref(), Some("a"));
    set_focus(&mut r, "ramka/layer");
    assert_eq!(tab(&mut r, true).as_deref(), Some("c"));
    // Wraps both ways.
    assert_eq!(tab(&mut r, false).as_deref(), Some("a"));
    assert_eq!(tab(&mut r, true).as_deref(), Some("c"));
    assert_eq!(tab(&mut r, false).as_deref(), Some("a"));
    assert_eq!(tab(&mut r, false).as_deref(), Some("b"));
    // Keyboard moves show the ring.
    assert!(focus_visible(&r, "b"));
    // Tab reaches on_key_preview before Rune's focus navigation (preview consumed it: no on_key).
    let n = r
        .state
        .log
        .iter()
        .filter(|l| l.as_str() == "on_key Tab")
        .count();
    assert_eq!(n, 0, "{:?}", r.state.log);
}

#[test]
fn s7_focus_fixup_on_disable_or_hide_lands_on_the_dialog_in_the_same_commit() {
    for hide in [false, true] {
        let mut r = open(TabMode::Owned);
        set_focus(&mut r, "b");
        r.update(move |s, _| {
            if hide {
                s.hide_b = true
            } else {
                s.disable_b = true
            }
        });
        r.frame(0.0);
        // Rune drops focus to the modal root at once = ramka's fix-up + UI-205 reclaim (Content), and
        // within the same frame.
        assert_eq!(focus(&r).as_deref(), Some("ramka/layer"), "hide={hide}");
    }
}

#[test]
fn s7_tx_focus_ring_flag_and_pointer_focus_without_ring() {
    let mut r = open(TabMode::Owned);
    r.update(|_, tx| tx.focus("b", true));
    r.frame(0.0);
    assert!(focus_visible(&r, "b"));
    r.update(|_, tx| tx.focus("b", false));
    r.frame(0.0);
    assert!(!focus_visible(&r, "b"));
    // UI-208 (Chromium): a click on a button focuses it, no ring.
    let (x, y) = r.find("a").unwrap();
    r.pointer_down(x, y);
    r.pointer_up(x, y);
    r.frame(0.016);
    assert_eq!(focus(&r).as_deref(), Some("a"));
    assert!(!focus_visible(&r, "a"));
    assert!(r.state.log.contains(&"press a".to_owned()));
}

#[test]
fn s7_escape_routes_preview_then_on_key_then_dismiss_and_rune_returns_focus_at_once() {
    let mut r = open(TabMode::Owned);
    set_focus(&mut r, "a");
    r.state.log.clear();
    r.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    r.frame(0.016);
    assert_eq!(
        r.state.log,
        vec![
            "preview Escape",
            "on_key Escape",
            "dismiss focused=Some(\"a\")"
        ]
    );
    assert!(!r.state.open);
    // Rune restores focus to the opener as the modal unmounts — immediately, without a ring. ramka
    // returns focus only after the close motion, with the UI-207 hint: the binding must override.
    assert_eq!(focus(&r).as_deref(), Some("tile"));
    assert!(!focus_visible(&r, "tile"));
    // on_key_preview returning true keeps the dialog open (Escape while zoomed etc.).
    r.update(|s, _| {
        s.open = true;
        s.preview_takes_escape = true;
    });
    r.frame(0.016);
    r.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    r.frame(0.016);
    assert!(r.state.open);
}

#[test]
fn s7_instant_changes_does_not_stop_the_dialogs_own_presence_fade() {
    let mut r = Runtime::new(S::default(), view, (400.0, 300.0), Env::new(false, 1.0));
    r.check_live_only(false);
    r.frame(0.0);
    r.update(|s, _| s.open = true);
    r.frame(0.016);
    // instant_changes alone: the dialog (and its subtree with it) still fades in over 0.3 s…
    assert!(
        opacity(&r, "ramka/layer") < 0.1,
        "{}",
        opacity(&r, "ramka/layer")
    );
    r.frame(1.0);
    r.update(|s, _| s.open = false);
    r.frame(0.016);
    // …and out over 0.24 s (still presented while exiting).
    assert!(
        r.presented("ramka/layer")
            .is_some_and(|(_, o)| o > 0.0 && o < 1.0)
    );
    r.frame(1.0);
    // + transition(Transition::none()): lands at once both ways.
    r.update(|s, _| {
        s.open = true;
        s.no_entrance = true;
    });
    r.frame(0.016);
    assert_eq!(opacity(&r, "ramka/layer"), 1.0);
    assert_eq!(opacity(&r, "a"), 1.0);
    r.update(|s, _| s.open = false);
    r.frame(0.016);
    assert!(r.presented("ramka/layer").is_none());
}
