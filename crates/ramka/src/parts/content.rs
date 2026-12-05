//! Content part (`L/lightbox-content.tsx`): the gesture surface (`on_drag` + `.touch_drags_at_once()`,
//! `on_wheel`, `on_magnify` delegating to `LightboxState` input methods), key handlers (`on_key_preview`/`on_key`
//! live on the Layer per PLAN §3.4), label, skin opacity (`ViewState.skin.content_opacity`), and the dialog's
//! initial focus. The UI-404 scrim click is detected by the core arbiter (PLAN §9.8).
//!
//! Spec: UI-200, 403…406, STY-018, FOC-001, RUNE-NOTES §4.1-4.3. Owner: **B-OVERLAY**. Key: `keys::content()`.
//!
//! # Notes
//!
//! * The gesture surface (PLAN §3.4, RUNE-NOTES §6.3): `on_wheel` and `on_magnify` on this element,
//!   and `on_drag` + `.touch_drags_at_once()` (S1: Down at contact, exact sub-8 pt deltas, no slop)
//!   on the full-window scrim child described under UI-404. Rune delivers a press to exactly one
//!   element (the innermost that takes one), so a press on chrome never reaches it, and a press on
//!   the media/Slides falls through their handler-less boxes to the scrim — one gesture machine,
//!   exactly as ramka's single Content listener sees pointer events from the whole subtree.
//! * FOC-001 / UI-200: this element is focusable and `autofocus()`; it is the control Rune's modal
//!   initial focus lands on at reveal (Layer attaches the modal only then). It is not a Tab stop
//!   (`tab_index(-1)`), it never shows a focus ring (UI-201), and with no tabbable inside Rune
//!   keeps focus here.
//! * UI-404: the core arbiter closes on a press that started and ended on Content itself without a drag,
//!   from the pointer inputs this surface forwards (PLAN §9.8, I-BIND).
//! * UI-405: `overflow: hidden` + `overscroll-behavior: contain` = `clip_soft(0.0)` (the modal
//!   swallows page wheels, S11) and `user-select: none` = `unselectable()`.
//! * UI-201: no focus ring on the dialog surface.
//! * ICR B-OVERLAY-1: the skin opacity is the binding's `live_opacity` channel. ICR B-OVERLAY-3: gestures go
//!   to `LightboxState::{drag, wheel, magnify}`.

use ramka_core::ContentView;
use rune::{Cx, Drag, El, KeyEvent, MagnifyEvent, Tx, WheelEvent, el};

use crate::ctx::Lb;
use crate::keys;

pub struct Content<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) label: Option<String>,
    pub(crate) children: Vec<El>,
    pub(crate) style: Option<super::StyleFn<'a, ContentView>>,
}

pub fn content<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Content<'a, S> {
    Content {
        lb,
        label: None,
        children: Vec::new(),
        style: None,
    }
}

impl<'a, S: 'static> Content<'a, S> {
    /// Accessible name. ICR B-OVERLAY-2: ramka puts `aria-label` on this element because it *is*
    /// the dialog; here the dialog is the Layer, which has its own `.label(..)`. Until the label
    /// can reach the Layer, pass the name to both.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    pub fn with_state(mut self, f: impl Fn(El, &ContentView) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = cx;
        let lb = self.lb;
        // Measurements.content (I-BIND).
        lb.measure(keys::content());
        let view = lb.view();
        // STY-018/025: the skin opacity (Live, 0 while preparing = Rune's `visibility: hidden`).

        let mut el_content = el()
            .key(keys::content())
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            // UI-405: scroll containment boundary (hard crop) and no text selection.
            .clip_soft(0.0)
            .unselectable()
            // FOC-001/UI-200/UI-201: programmatically focusable, not a Tab stop, no ring.
            .focusable(true)
            .tab_index(-1)
            .no_focus_ring()
            .autofocus()
            .live_opacity(lb.lives().content_opacity());

        if let Some(label) = &self.label {
            el_content = el_content.label(label.clone());
            lb.set_dialog_label(label.clone());
        }

        let lens = lb.lens();
        let wheel = lens.clone();
        el_content =
            el_content.on_wheel(move |s: &mut S, e: WheelEvent, tx: &mut Tx| wheel(s).wheel(e, tx));
        let magnify = lens.clone();
        el_content = el_content
            .on_magnify(move |s: &mut S, e: MagnifyEvent, tx: &mut Tx| magnify(s).magnify(e, tx));

        // The gesture surface: a full-window, handler-only background child *under* the real children.
        // Rune routes a press to the innermost element that takes one, so this child gets every pointer
        // gesture that no child above claimed (presses on the handler-less media/Slides fall through to it);
        // it is unkeyed and non-focusable, so the accessibility tree omits it, and Content stays a focusable
        // group (`a11y/roles.rs:270-277`). UI-404's scrim click is detected by the core from the pointer
        // down/up targets (I-ARBITER, PLAN §9.8), so this surface dispatches no `ContentScrimClick` (it would
        // close twice).
        let drag = lens.clone();
        let el_scrim = el()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| drag(s).drag(d, tx))
            .touch_drags_at_once();
        // UI-200: a mouse press on the media focuses Content, the nearest focusable ancestor, as in the
        // browser. Rune focuses the nearest ancestor that owns its keyboard (`on_key`), which would be the
        // dialog layer, so Content declares a pass-through key handler (the layer's still handles the keys).
        // It also owns Tab where ramka's focus guards differ from Rune's modal wrap (AT-F05).
        let tab = lens.clone();
        let el_content =
            el_content.on_key(move |s: &mut S, e: &KeyEvent, tx: &mut Tx| tab(s).tab_guard(e, tx));
        let mut el_content = el_content.child(el_scrim);

        for child in self.children {
            el_content = el_content.child(child);
        }
        if let Some(style) = self.style {
            el_content = style(el_content, &view.content);
        }
        el_content
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts::layer;
    use ramka_core::{SkinView, ViewState};
    use rune::{Env, Runtime};

    struct App {
        lb: crate::state::LightboxState,
    }

    impl App {
        fn with(view: ViewState) -> Self {
            App {
                lb: crate::state::LightboxState::for_test(view),
            }
        }
    }

    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
        let content = content(&lb).label("Viewer").build(cx);
        let layer = layer(&lb).label("Viewer").child(content).build(cx);
        lb.finish(cx);
        el().key("root").w_full().h_full().child(layer)
    }

    fn view_with_slides(s: &App, cx: &mut Cx<App>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
        let slides = el()
            .key(keys::slides())
            .absolute(100.0, 100.0)
            .size(200.0, 200.0);
        let content = content(&lb).label("Viewer").child(slides).build(cx);
        let layer = layer(&lb).label("Viewer").child(content).build(cx);
        lb.finish(cx);
        el().key("root").w_full().h_full().child(layer)
    }

    fn base() -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            skin: SkinView {
                content_opacity: 1.0,
                backdrop_opacity: 1.0,
                transitions_held: false,
            },
            ..ViewState::default()
        }
    }

    fn runtime(view_state: ViewState) -> Runtime<App> {
        let mut rt = Runtime::new(
            App::with(view_state),
            view,
            (800.0, 600.0),
            Env::new(false, 1.0),
        );
        rt.frame(0.0);
        rt.frame(0.0);
        rt
    }

    fn runtime_with_slides(view_state: ViewState) -> Runtime<App> {
        let mut rt = Runtime::new(
            App::with(view_state),
            view_with_slides,
            (800.0, 600.0),
            Env::new(false, 1.0),
        );
        rt.frame(0.0);
        rt.frame(0.0);
        rt
    }

    #[test]
    fn content_is_a_focusable_group_not_a_phantom_button_ui_300() {
        let rt = runtime(base());
        let content = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(keys::content()))
            .unwrap();
        assert_eq!(content.role, "group");
        assert!(content.focused);
        let a11y = rt.accessibility_json().to_string();
        assert!(!a11y.contains("\"role\":\"button\""), "{a11y}");
        assert!(a11y.contains("\"role\":\"dialog\""), "{a11y}");
    }
    #[test]
    fn content_is_the_full_window_gesture_surface_with_skin_opacity_sty_018() {
        let mut v = base();
        v.skin.content_opacity = 0.35;
        let rt = runtime(v);
        assert_eq!(
            rt.presented(keys::content()).unwrap().0,
            [0.0, 0.0, 800.0, 600.0]
        );
        assert!((rt.presented(keys::content()).unwrap().1 - 0.35).abs() < 1e-6);
        assert_eq!(rt.presented_focus_key(), Some(keys::content()));
    }

    #[test]
    fn scrim_press_dispatches_no_action_core_owns_ui_404() {
        // UI-404 moved to the core arbiter (PLAN §9.8): the part must not close a second time.
        let mut rt = runtime_with_slides(base());
        rt.pointer_down(50.0, 50.0);
        rt.pointer_up(50.0, 50.0);
        rt.frame(0.016);
        rt.pointer_down(400.0, 300.0);
        rt.pointer_move(500.0, 300.0);
        rt.pointer_up(500.0, 300.0);
        rt.frame(0.016);
        assert!(rt.state.lb.pending_actions.is_empty());
    }

    #[test]
    fn content_is_hidden_while_preparing_sty_025() {
        let mut v = base();
        v.preparing = true;
        let rt = runtime(v);
        assert!((rt.presented(keys::content()).unwrap().1 - 0.0).abs() < 1e-6);
    }
}
