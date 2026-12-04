//! Close / Previous / Next / ZoomIn / ZoomOut (`L/lightbox-close.tsx`, `L/lightbox-previous.tsx`,
//! `L/lightbox-next.tsx`, `L/lightbox-zoom-in.tsx`, `L/lightbox-zoom-out.tsx`): buttons that emit an
//! `Action` with its `Activation` (keyboard vs pointer, UI-111), take their disabled state from
//! `ViewState.controls` (UI-401, UI-402), register their rect for hit-testing `no_pull` (GES-801), and
//! expose `ButtonState` for styling.
//!
//! Spec: UI-306, UI-307, UI-400…402, UI-111. Owner: **B-CHROME**. Keys: `keys::control(ControlId::…)`.
//!
//! # Ported behaviour
//!
//! * `L/lightbox-close.tsx:25-33` — a click closes with `focusVisible = event.detail === 0`, i.e. a
//!   keyboard (or assistive) activation asks for the returned trigger's focus ring. Rune has no
//!   `detail`; `Tx::press_point` is `Some` for a pointer press and `None` for keyboard/AT
//!   activation, which is the same split, so `Activation::Keyboard` is exactly `detail === 0`.
//! * `L/lightbox-previous.tsx:32-38`, `L/lightbox-next.tsx:32-38` — `disabled = !loop && i <= 0`
//!   (`i >= n-1`) and the next-index computation belong to the core (`ControlsView` / LIF-013); the
//!   part only reports the disabled flag and emits `Action::Previous` / `Action::Next`.
//! * `L/lightbox-zoom-in.tsx:30-44`, `L/lightbox-zoom-out.tsx:30-44` — activation is dropped while a
//!   Slides swipe/fling is in flight (`navigationLockedRef.current`, UI-402). The part reproduces
//!   that branch from the live view (`ViewState.nav_locked`) before queueing the action.
//! * UI-307 — buttons ship **no** default label; the consumer passes `.label(…)`. A nameless button
//!   is a debug-build accessibility warning, exactly like ramka's `useAccessibleNameWarning`.
//!
//! # Activation (UI-111)
//!
//! A focused HTML button activates on **Return** at key-down (again on every auto-repeat) and on
//! **Space** at key-up. Rune presses a focused button on Space itself and, by default, sends Return
//! to the window's default button (AppKit model), so the part adds the Return branch in `on_key`
//! (repeats included) and leaves Space to Rune's press. Space therefore activates at key-down rather
//! than key-up — the only observable difference is the sub-frame timing before the release; the
//! activation itself, the `Activation::Keyboard` kind and the focus-ring hint match.
//!
//! Chromium focuses a button it is clicked on, without a ring (UI-208, S7); a pointer activation
//! therefore asks for focus with `tx.focus(key, false)`. Keyboard/AT activation never moves focus.
//!
//! # ButtonState
//!
//! `disabled` is exact. `hovered`, `pressed` and `focus_visible` cannot be sampled from Rune at build
//! time (no `Cx` query for the hovered/focused element: see `docs/icr/B-CHROME.md`), so they are
//! `false`; the skin applies those three with Rune's own paint tracks — `hover()`/`hover_fill()`,
//! `press()`/`press_fill()`/`press_scale()` and `focus_ring()` — which follow `:hover`, `:active` and
//! `:focus-visible` (UI-613, UI-208) without a view run.

use ramka_core::{Action, Activation, ControlId, ControlsView};
use rune::{Cx, El, Key, KeyEvent, Tx};

use crate::ctx::Lb;
use crate::keys;
use crate::state::LightboxState;

/// Styling state of a library button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonState {
    pub disabled: bool,
    /// `false` at build time; Rune's `press()`/`press_fill()`/`press_scale()` paint the press (see
    /// the module docs).
    pub pressed: bool,
    /// `false` at build time; Rune's `hover()`/`hover_fill()` paint the hover.
    pub hovered: bool,
    /// `false` at build time; Rune's `focus_ring()` follows `:focus-visible`.
    pub focus_visible: bool,
}

pub struct Button<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) control: ControlId,
    pub(crate) label: Option<String>,
    pub(crate) children: Vec<El>,
    pub(crate) style: Option<super::StyleFn<'a, ButtonState>>,
}

fn button<'a, S: 'static>(lb: &'a Lb<'a, S>, control: ControlId) -> Button<'a, S> {
    Button {
        lb,
        control,
        label: None,
        children: Vec::new(),
        style: None,
    }
}

pub fn close<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Button<'a, S> {
    button(lb, ControlId::Close)
}
pub fn previous<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Button<'a, S> {
    button(lb, ControlId::Previous)
}
pub fn next<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Button<'a, S> {
    button(lb, ControlId::Next)
}
pub fn zoom_in<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Button<'a, S> {
    button(lb, ControlId::ZoomIn)
}
pub fn zoom_out<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Button<'a, S> {
    button(lb, ControlId::ZoomOut)
}

/// `disabled` of each library button (UI-401, UI-402; STY-020). Close is never disabled;
/// Previous/Next/ZoomIn/ZoomOut read the bounds and committed zoom the core publishes.
fn disabled_for(control: ControlId, controls: &ControlsView) -> bool {
    match control {
        ControlId::Close => false,
        ControlId::Previous => controls.prev_disabled,
        ControlId::Next => controls.next_disabled,
        ControlId::ZoomIn => controls.zoom_in_disabled,
        ControlId::ZoomOut => controls.zoom_out_disabled,
        // Not built by this module (demo layout toggle / app controls).
        ControlId::LayoutToggle | ControlId::Custom(_) => false,
    }
}

/// The `Action` a library button emits (`L/lightbox-close.tsx:30`, `L/lightbox-previous.tsx:37`,
/// `L/lightbox-next.tsx:37`, `L/lightbox-zoom-in.tsx:43`, `L/lightbox-zoom-out.tsx:43`).
fn action_for(control: ControlId, how: Activation) -> Option<Action> {
    match control {
        ControlId::Close => Some(Action::CloseButton { how }),
        ControlId::Previous => Some(Action::Previous),
        ControlId::Next => Some(Action::Next),
        ControlId::ZoomIn => Some(Action::ZoomIn),
        ControlId::ZoomOut => Some(Action::ZoomOut),
        ControlId::LayoutToggle | ControlId::Custom(_) => None,
    }
}

/// Queue a button's `Action` (`L/lightbox-zoom-in.tsx:39-44`: a zoom activation is dropped while a
/// slide scroll is in flight, UI-402).
fn activate(st: &mut LightboxState, control: ControlId, how: Activation, tx: &mut Tx) {
    if matches!(control, ControlId::ZoomIn | ControlId::ZoomOut) && st.view().nav_locked {
        return;
    }
    if let Some(action) = action_for(control, how) {
        // ICR B-CHROME-2: applied now at the handler's clock (queued when there is no core).
        st.dispatch(action, tx);
    }
}

impl<'a, S: 'static> Button<'a, S> {
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    /// Restyle from state (hover/press/focus/disabled visuals belong to the skin).
    pub fn style(mut self, f: impl Fn(El, &ButtonState) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let Button {
            lb,
            control,
            label,
            children,
            style,
        } = self;
        let key = keys::control(control);
        // The control rect becomes `Measurements.controls` and keeps a press on a button out of the
        // pull/swipe arbiter (`HitTarget.no_pull`, GES-801; ramka's `PULL_IGNORED_TARGET_SELECTOR`).
        lb.register_control(control);
        lb.measure(key.clone());

        let disabled = disabled_for(control, &lb.view().controls);
        let state = ButtonState {
            disabled,
            ..ButtonState::default()
        };

        let mut e = rune::el().key(key.clone()).role("button");
        if let Some(label) = label {
            e = e.label(label);
        }
        // `disabled` (UI-307): exposed as disabled, out of the Tab order, no press. Rune also drops a
        // focused control that becomes disabled, which is UI-206's focus fix-up.
        e = e.disabled(disabled).focusable(!disabled);

        if !disabled {
            let press_lens = lb.lens();
            let key_lens = lb.lens();
            let press_key = key.clone();
            e = e.on_press_tx(move |s: &mut S, tx: &mut Tx| {
                let how = if tx.press_point().is_some() {
                    Activation::Pointer
                } else {
                    Activation::Keyboard
                };
                if let Activation::Pointer = how {
                    // Chromium focuses a button it is clicked on, without a ring (UI-208, S7).
                    tx.focus(press_key.clone(), false);
                }
                activate(press_lens(s), control, how, tx);
            });
            e = e.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                // Return activates an HTML button at key-down and on every auto-repeat (UI-111);
                // Rune's own press covers Space and assistive activation.
                if ev.key == Key::Enter {
                    activate(key_lens(s), control, Activation::Keyboard, tx);
                    true
                } else {
                    false
                }
            });
        }

        for child in children {
            e = e.child(child);
        }
        if let Some(f) = style {
            e = f(e, &state);
        }
        let _ = cx;
        e
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use ramka_core::{Action, Activation, ControlId, ControlsView, ViewState};
    use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, el};

    use crate::ctx::Lb;
    use crate::keys;
    use crate::state::LightboxState;

    use super::ButtonState;

    struct App {
        lb: LightboxState,
        which: ControlId,
        seen: Rc<Cell<Option<ButtonState>>>,
    }

    fn builder<'a>(lb: &'a Lb<'a, App>, which: ControlId) -> super::Button<'a, App> {
        match which {
            ControlId::Close => super::close(lb),
            ControlId::Previous => super::previous(lb),
            ControlId::Next => super::next(lb),
            ControlId::ZoomIn => super::zoom_in(lb),
            ControlId::ZoomOut => super::zoom_out(lb),
            other => panic!("not a library button: {other:?}"),
        }
    }

    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
        let seen = s.seen.clone();
        let e = builder(&lb, s.which)
            .label("Button")
            .style(move |e, state| {
                seen.set(Some(*state));
                e.size(60.0, 40.0)
            })
            .build(cx);
        lb.finish(cx);
        el().key("root").size(200.0, 100.0).child(e)
    }

    fn all_enabled_view() -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            item_count: 12,
            counter: (1, 12),
            controls: ControlsView::default(),
            ..ViewState::default()
        }
    }

    fn open_view() -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            item_count: 12,
            counter: (1, 12),
            controls: ControlsView {
                prev_disabled: true,
                next_disabled: false,
                zoom_in_disabled: false,
                zoom_out_disabled: true,
            },
            ..ViewState::default()
        }
    }

    fn rt(view_state: ViewState) -> Runtime<App> {
        rt_for(ControlId::Close, view_state)
    }

    fn rt_for(which: ControlId, view_state: ViewState) -> Runtime<App> {
        let mut rt = Runtime::new(
            App {
                lb: LightboxState::for_test(view_state),
                which,
                seen: Rc::new(Cell::new(None)),
            },
            view,
            (200.0, 100.0),
            Env::new(false, 1.0),
        );
        rt.check_live_only(false);
        rt.frame(0.0);
        rt
    }

    fn actions(rt: &Runtime<App>) -> Vec<Action> {
        rt.state.lb.pending_actions.clone()
    }

    fn ring_visible(rt: &Runtime<App>, key: &str) -> bool {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{key} missing"))
            .focus_visible
    }

    /// The accessibility tree's compact JSON around the node keyed `key`: the node's own role, key,
    /// name, value and states (children, if any, follow).
    fn a11y_node(rt: &Runtime<App>, key: &str) -> String {
        let json = rt.accessibility_json().to_string();
        let needle = format!("\"key\":\"{key}\"");
        let at = json
            .find(&needle)
            .unwrap_or_else(|| panic!("{key} missing from the a11y tree: {json}"));
        let start = json[..at].rfind('{').expect("node object start");
        let mut end = (start + 320).min(json.len());
        while !json.is_char_boundary(end) {
            end -= 1;
        }
        json[start..end].to_owned()
    }

    fn state_has(rt: &Runtime<App>, key: &str, state: &str) -> bool {
        a11y_node(rt, key).contains(&format!("\"{state}\""))
    }

    #[test]
    fn buttons_are_named_buttons_with_their_keys() {
        // UI-307 / UI-306: role button, consumer label, stable keys, focusable.
        for (control, key, name) in [
            (ControlId::Close, "ramka/close", "Button"),
            (ControlId::Previous, "ramka/previous", "Button"),
            (ControlId::Next, "ramka/next", "Button"),
            (ControlId::ZoomIn, "ramka/zoom-in", "Button"),
            (ControlId::ZoomOut, "ramka/zoom-out", "Button"),
        ] {
            let rt = rt_for(control, all_enabled_view());
            assert_eq!(keys::control(control), key);
            let node = a11y_node(&rt, key);
            assert!(node.contains("\"role\":\"button\""), "{key}: {node}");
            assert!(
                node.contains(&format!("\"name\":\"{name}\"")),
                "{key}: {node}"
            );
            let info = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap();
            assert_eq!(info.role, "button");
            assert!(info.focusable, "{key} is a Tab stop");
            assert_eq!(info.rect[2..], [60.0, 40.0], "{key} keeps the skin's rect");
        }
    }

    #[test]
    fn build_registers_each_control_and_requests_its_rect_for_no_pull() {
        // GES-801: `Measurements.controls` (a registered control plus its layout) is what keeps a
        // press on the chrome out of the pull/swipe arbiter.
        for control in [
            ControlId::Close,
            ControlId::Previous,
            ControlId::Next,
            ControlId::ZoomIn,
            ControlId::ZoomOut,
        ] {
            let rt = rt_for(control, open_view());
            let pass = rt.state.lb.published_pass();
            assert_eq!(pass.controls, vec![control]);
            assert!(
                pass.measure_keys.contains(&keys::control(control)),
                "{control:?} rect is measured"
            );
        }
    }

    #[test]
    fn disabled_controls_read_disabled_and_are_not_focusable_or_pressable() {
        // UI-401/UI-402: Previous disabled at the start of a non-looping gallery, ZoomOut at 1x.
        let mut rt = rt_for(ControlId::Previous, open_view());
        assert!(state_has(&rt, "ramka/previous", "disabled"));
        assert!(rt.find("ramka/previous").is_some(), "still laid out");
        rt.update(|_, tx| tx.focus("ramka/previous", true));
        rt.frame(0.0);
        assert_eq!(
            rt.presented_focus_key(),
            None,
            "a disabled control takes no focus"
        );
        let (x, y) = rt.find("ramka/previous").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(
            actions(&rt).is_empty(),
            "a disabled control presses nothing"
        );

        let rt = rt_for(ControlId::Next, open_view());
        assert!(!state_has(&rt, "ramka/next", "disabled"));
        assert!(!rt.state.seen.get().unwrap().disabled);
    }

    #[test]
    fn style_hook_sees_the_disabled_flag() {
        let rt = rt_for(ControlId::ZoomOut, open_view());
        assert_eq!(
            rt.state.seen.get(),
            Some(ButtonState {
                disabled: true,
                ..ButtonState::default()
            })
        );
        let rt = rt_for(ControlId::ZoomIn, open_view());
        assert_eq!(
            rt.state.seen.get(),
            Some(ButtonState {
                disabled: false,
                ..ButtonState::default()
            })
        );
    }

    #[test]
    fn pointer_press_emits_pointer_activation_and_focuses_without_a_ring() {
        // L/lightbox-close.tsx:25-33 + UI-208: a pointer close is `focusVisible: false`.
        let mut rt = rt(open_view());
        let (x, y) = rt.find("ramka/close").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(
            actions(&rt),
            vec![Action::CloseButton {
                how: Activation::Pointer
            }]
        );
        assert_eq!(rt.presented_focus_key(), Some("ramka/close"));
        assert!(
            !ring_visible(&rt, "ramka/close"),
            "a pointer focus draws no ring"
        );
    }

    #[test]
    fn next_press_emits_next_and_previous_emits_previous() {
        let mut rt = rt_for(ControlId::Next, open_view());
        let (x, y) = rt.find("ramka/next").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(actions(&rt), vec![Action::Next]);

        let mut rt = rt_for(
            ControlId::Previous,
            ViewState {
                controls: ControlsView {
                    prev_disabled: false,
                    ..ControlsView::default()
                },
                ..open_view()
            },
        );
        let (x, y) = rt.find("ramka/previous").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(actions(&rt), vec![Action::Previous]);
    }

    #[test]
    fn zoom_buttons_emit_zoom_actions() {
        for (which, key, action) in [
            (ControlId::ZoomIn, "ramka/zoom-in", Action::ZoomIn),
            (ControlId::ZoomOut, "ramka/zoom-out", Action::ZoomOut),
        ] {
            let mut rt = rt_for(
                which,
                ViewState {
                    controls: ControlsView {
                        zoom_in_disabled: false,
                        zoom_out_disabled: false,
                        ..ControlsView::default()
                    },
                    ..open_view()
                },
            );
            let (x, y) = rt.find(key).unwrap();
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.0);
            assert_eq!(actions(&rt), vec![action], "{key}");
        }
    }

    #[test]
    fn zoom_activation_is_dropped_while_a_slide_scroll_is_locked() {
        // UI-402 / L/lightbox-zoom-in.tsx:39-44: `if (navigationLockedRef.current) return`.
        let mut rt = rt_for(
            ControlId::ZoomIn,
            ViewState {
                nav_locked: true,
                controls: ControlsView {
                    zoom_in_disabled: false,
                    ..ControlsView::default()
                },
                ..open_view()
            },
        );
        let (x, y) = rt.find("ramka/zoom-in").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(actions(&rt).is_empty());
    }

    #[test]
    fn return_activates_at_key_down_and_on_every_repeat() {
        // UI-110/UI-111: keyboard activation is `Activation::Keyboard`, once per key-down and once
        // per auto-repeat.
        let mut rt = rt(open_view());
        rt.update(|_, tx| tx.focus("ramka/close", true));
        rt.frame(0.0);
        assert!(
            ring_visible(&rt, "ramka/close"),
            "keyboard focus shows the ring"
        );
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(0.0);
        assert_eq!(
            actions(&rt),
            vec![Action::CloseButton {
                how: Activation::Keyboard
            }]
        );
        rt.repeat_key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(0.0);
        assert_eq!(
            actions(&rt),
            vec![
                Action::CloseButton {
                    how: Activation::Keyboard
                },
                Action::CloseButton {
                    how: Activation::Keyboard
                }
            ]
        );
    }

    #[test]
    fn space_presses_the_focused_button() {
        // UI-111: Space activates the focused button (Rune presses on key-down; the activation kind
        // and the ring hint are ramka's).
        let mut rt = rt(open_view());
        rt.update(|_, tx| tx.focus("ramka/close", true));
        rt.frame(0.0);
        rt.key(KeyEvent {
            key: Key::Text(" ".into()),
            mods: Mods::default(),
        });
        rt.frame(0.0);
        assert_eq!(
            actions(&rt),
            vec![Action::CloseButton {
                how: Activation::Keyboard
            }]
        );
    }

    #[test]
    fn other_keys_do_not_activate_and_are_left_to_content() {
        let mut rt = rt(open_view());
        rt.update(|_, tx| tx.focus("ramka/close", true));
        rt.frame(0.0);
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(0.0);
        assert!(actions(&rt).is_empty());
    }

    #[test]
    fn children_render_inside_the_button() {
        // The consumer supplies the icon; the part only wraps it.
        struct IconApp {
            lb: LightboxState,
        }
        fn icon_view(s: &IconApp, cx: &mut Cx<IconApp>) -> El {
            let lb = Lb::begin(&s.lb, |s: &mut IconApp| &mut s.lb, cx);
            let icon = el().key("icon").size(18.0, 18.0);
            let e = super::close(&lb).label("Close").child(icon).build(cx);
            lb.finish(cx);
            el().key("root").size(200.0, 100.0).child(e)
        }
        let mut rt = Runtime::new(
            IconApp {
                lb: LightboxState::for_test(open_view()),
            },
            icon_view,
            (200.0, 100.0),
            Env::new(false, 1.0),
        );
        rt.check_live_only(false);
        rt.frame(0.0);
        assert!(rt.find("icon").is_some());
    }
}
