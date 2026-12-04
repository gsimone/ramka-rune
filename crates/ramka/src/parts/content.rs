//! Content part (`L/lightbox-content.tsx`): the gesture surface (`on_drag` + `.touch_drags_at_once()`,
//! `on_wheel`, `on_magnify` delegating to `LightboxState` input methods), key handlers (`on_key_preview`/`on_key`
//! live on the Layer per PLAN §3.4), scrim click rule (UI-404 → `Action::ContentScrimClick`), label, skin
//! opacity (`ViewState.skin.content_opacity`), and the dialog's initial focus.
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
//! * UI-404: Content closes only when the press started on Content itself and did not drag.
//!   Rune already drops the press when the pointer moved past its slop (a drag from the image onto
//!   empty space therefore never closes) — `runtime/input/pointer/press.rs:321`. For a *click* on
//!   the image/letterbox, Rune's press routing falls through handler-less descendants to Content,
//!   so the DOM `target === currentTarget` test is mirrored with the laid-out boxes of the
//!   `ramka/slides` scrollport and `ramka/stage` (ramka: "the empty letterbox belongs to slides —
//!   taps there do not close"). Presses outside those boxes are the scrim.
//! * UI-405: `overflow: hidden` + `overscroll-behavior: contain` = `clip_soft(0.0)` (the modal
//!   swallows page wheels, S11) and `user-select: none` = `unselectable()`.
//! * UI-201: no focus ring on the dialog surface.
//! * ICR B-OVERLAY-1: the skin opacity must be a per-frame `live_opacity` channel; it is a static
//!   `.opacity(..)` until I-BIND lands. ICR B-OVERLAY-3: gestures go through `OverlayInput`.

use std::cell::Cell;
use std::rc::Rc;

use ramka_core::{Action, ContentView};
use rune::{Cx, Drag, El, MagnifyEvent, Tx, WheelEvent, el};

use crate::ctx::{Lb, Lens};
use crate::keys;
use crate::parts::portal::OverlayInput;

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

fn contains(r: [f32; 4], x: f32, y: f32) -> bool {
    x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]
}

/// UI-404 probe state: `(press x, press y, slides verdict, stage verdict)`; `None` = not read yet.
type ScrimProbe = Cell<(f32, f32, Option<bool>, Option<bool>)>;

/// One half of the UI-404 test: record whether the press point is inside the live box of
/// `ramka/slides` (slot 0) or `ramka/stage` (slot 1); once both are known, queue the scrim close
/// when the press is outside both.
fn scrim_callback<S: 'static>(
    lens: Lens<S>,
    probe: Rc<ScrimProbe>,
    slot: usize,
) -> impl FnOnce(&mut S, Option<[f32; 4]>, &mut Tx) + 'static {
    move |s: &mut S, rect: Option<[f32; 4]>, _tx: &mut Tx| {
        let (x, y, mut slides, mut stage) = probe.get();
        let hit = rect.is_some_and(|r| contains(r, x, y));
        if slot == 0 {
            slides = Some(hit);
        } else {
            stage = Some(hit);
        }
        probe.set((x, y, slides, stage));
        if slides == Some(false) && stage == Some(false) {
            lens(s).pending_actions.push(Action::ContentScrimClick);
        }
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
        // STY-018/025: the skin opacity, zero while preparing (Rune's `visibility: hidden`).
        let opacity = if view.preparing {
            0.0
        } else {
            view.skin.content_opacity as f32
        };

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
            .opacity(opacity);

        if let Some(label) = &self.label {
            el_content = el_content.label(label.clone());
        }

        let lens = lb.lens();
        let wheel = lens.clone();
        el_content = el_content
            .on_wheel(move |s: &mut S, e: WheelEvent, tx: &mut Tx| wheel(s).input_wheel(e, tx));
        let magnify = lens.clone();
        el_content = el_content.on_magnify(move |s: &mut S, e: MagnifyEvent, tx: &mut Tx| {
            magnify(s).input_magnify(e, tx)
        });

        // UI-404 scrim surface: a full-window, handler-only background child *under* the real
        // children. Rune's press routing picks the innermost element that takes a press, so this
        // child is only ever the target where no child above it (or, for a media click, no
        // descendant it falls through to) claimed the press; it is unkeyed and non-focusable, so
        // the accessibility tree omits it. Keeping the press off Content itself also keeps Content
        // a focusable *group* in Rune's accessibility mapping instead of a phantom button
        // (`a11y/roles.rs:270-277`: pressable + focusable group resolves to Button).
        //
        // A press on this surface closes only when it was released without travel (Rune already
        // rejects a moved press, `runtime/input/pointer/press.rs:321`). Rune's press routing falls
        // through handler-less descendants (the media, the Slides scrollport), so the DOM
        // `target === currentTarget` test is completed against the live laid-out boxes of the
        // `ramka/slides` scrollport and `ramka/stage`: a tap inside either belongs to that child
        // (ramka: "the empty letterbox belongs to slides — taps there do not close"). The boxes
        // are read with `Tx::read_layout` in the press handler itself, so they are the frame's
        // geometry, never a stale build-time snapshot.
        let press = lens.clone();
        let drag = lens.clone();
        let el_scrim = el()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| drag(s).input_drag(d, tx))
            .touch_drags_at_once()
            .on_background_press_tx(move |s: &mut S, tx: &mut Tx| {
                let Some(p) = tx.press_point() else {
                    press(s).pending_actions.push(Action::ContentScrimClick);
                    return;
                };
                let probe = Rc::new(Cell::new((p.window_x, p.window_y, None, None)));
                tx.read_layout(
                    keys::slides(),
                    scrim_callback(press.clone(), probe.clone(), 0),
                );
                tx.read_layout(
                    keys::stage(),
                    scrim_callback(press.clone(), probe.clone(), 1),
                );
            });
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
        lb.finish();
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
        lb.finish();
        el().key("root").w_full().h_full().child(layer)
    }

    fn base() -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            skin: SkinView {
                content_opacity: 1.0,
                backdrop_opacity: 1.0,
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
    fn scrim_click_queues_close_ui_404() {
        let mut rt = runtime(base());
        rt.pointer_down(400.0, 300.0);
        rt.pointer_up(400.0, 300.0);
        rt.frame(0.016);
        assert_eq!(rt.state.lb.pending_actions, vec![Action::ContentScrimClick]);
    }

    #[test]
    fn drag_that_starts_on_content_does_not_close_ui_404() {
        let mut rt = runtime(base());
        rt.pointer_down(400.0, 300.0);
        rt.pointer_move(500.0, 300.0);
        rt.pointer_up(500.0, 300.0);
        rt.frame(0.016);
        assert!(rt.state.lb.pending_actions.is_empty());
    }

    #[test]
    fn click_inside_slides_is_not_the_scrim_ui_404() {
        let mut rt = runtime_with_slides(base());
        rt.pointer_down(150.0, 150.0);
        rt.pointer_up(150.0, 150.0);
        rt.frame(0.016);
        assert!(
            rt.state.lb.pending_actions.is_empty(),
            "letterbox taps belong to Slides (UI-404)"
        );
        rt.pointer_down(50.0, 50.0);
        rt.pointer_up(50.0, 50.0);
        rt.frame(0.016);
        assert_eq!(rt.state.lb.pending_actions, vec![Action::ContentScrimClick]);
    }

    #[test]
    fn content_is_hidden_while_preparing_sty_025() {
        let mut v = base();
        v.preparing = true;
        let rt = runtime(v);
        assert!((rt.presented(keys::content()).unwrap().1 - 0.0).abs() < 1e-6);
    }
}
