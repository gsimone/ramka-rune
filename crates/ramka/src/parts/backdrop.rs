//! Backdrop part (`L/lightbox-backdrop.tsx`): inside the modal layer, full-window fill, `a11y_hidden`,
//! `on_background_press_tx` → `Action::BackdropClick`, opacity = `ViewState.skin.backdrop_opacity`.
//!
//! Spec: UI-403…406, STY-015, 018, 025. Owner: **B-OVERLAY**. Key: `keys::backdrop()`.
//!
//! # Notes
//!
//! * UI-403: any pointer click while mounted closes, with `focusVisible: false`. Rune's press routing
//!   makes a press on this element mean the backdrop itself was the innermost press target, which
//!   is the DOM condition ramka tests; the action queues `Action::BackdropClick` for I-BIND.
//! * UI-301: `aria-hidden=true` always (`a11y_hidden`).
//! * STY-025: hidden while `preparing` (Rune: effective opacity 0 paints and hit-tests nothing;
//!   `runtime/input/hit.rs:561`). Otherwise the fill and `skin.backdrop_opacity` are applied.
//! * Occupying the full window and being a `Press`-only surface: a press falls through it to the
//!   Content scrim exactly as in ramka, and it never becomes a button or a Tab stop.
//! * ICR B-OVERLAY-1: `skin.backdrop_opacity` must be a `live_opacity` channel (the skin transition
//!   runs per frame); it is a static `.opacity(..)` until I-BIND lands.

use ramka_core::ContentView;
use rune::{Color, Cx, El, Tx, el};

use crate::ctx::Lb;
use crate::keys;

pub struct Backdrop<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) fill: Option<Color>,
    pub(crate) style: Option<super::StyleFn<'a, ContentView>>,
}

pub fn backdrop<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Backdrop<'a, S> {
    Backdrop {
        lb,
        fill: None,
        style: None,
    }
}

impl<'a, S: 'static> Backdrop<'a, S> {
    /// Backdrop fill (the demo uses opaque white in light mode, black in dark).
    pub fn fill(mut self, c: Color) -> Self {
        self.fill = Some(c);
        self
    }
    pub fn with_state(mut self, f: impl Fn(El, &ContentView) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = cx;
        let lb = self.lb;
        let view = lb.view();
        // STY-025: `visibility: hidden` while preparing; opacity 0 is Rune's equivalent (no
        // paints, no hits) and `a11y_hidden` keeps it out of the tree as `visibility` would.
        let opacity = if view.preparing {
            0.0
        } else {
            view.skin.backdrop_opacity as f32
        };

        let mut el_backdrop = el()
            .key(keys::backdrop())
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .a11y_hidden()
            .opacity(opacity);
        if let Some(fill) = self.fill {
            el_backdrop = el_backdrop.fill(fill);
        }

        let lens = lb.lens();
        el_backdrop = el_backdrop.on_background_press_tx(move |s: &mut S, _tx: &mut Tx| {
            lens(s)
                .pending_actions
                .push(ramka_core::Action::BackdropClick);
        });

        if let Some(style) = self.style {
            el_backdrop = style(el_backdrop, &view.content);
        }
        el_backdrop
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LightboxState;
    use crate::parts::layer;
    use ramka_core::{Action, SkinView, ViewState};
    use rune::{Env, Runtime};

    struct App {
        lb: LightboxState,
    }

    impl App {
        fn with(view: ViewState) -> Self {
            App {
                lb: LightboxState::for_test(view),
            }
        }
    }

    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
        let backdrop = backdrop(&lb).fill(Color::BLACK).build(cx);
        let layer = layer(&lb).label("Viewer").child(backdrop).build(cx);
        lb.finish();
        el().key("root").w_full().h_full().child(layer)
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

    fn info(rt: &Runtime<App>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{key} not found"))
    }

    #[test]
    fn backdrop_fills_the_window_and_paints_the_skin_opacity_ui_301_sty_018() {
        let mut v = base();
        v.skin.backdrop_opacity = 0.9;
        let rt = runtime(v);
        assert_eq!(
            rt.presented(keys::backdrop()).unwrap().0,
            [0.0, 0.0, 800.0, 600.0]
        );
        assert!((rt.presented(keys::backdrop()).unwrap().1 - 0.9).abs() < 1e-6);
        let backdrop = info(&rt, keys::backdrop());
        assert_eq!(backdrop.fill.a, 1.0);
        assert!(!backdrop.focusable, "UI-301: never a focus target");
    }

    #[test]
    fn backdrop_click_queues_close_ui_403() {
        let mut rt = runtime(base());
        rt.pointer_down(400.0, 300.0);
        rt.pointer_up(400.0, 300.0);
        rt.frame(0.016);
        assert_eq!(rt.state.lb.pending_actions, vec![Action::BackdropClick]);
    }

    #[test]
    fn backdrop_is_hidden_while_preparing_sty_025() {
        let mut v = base();
        v.preparing = true;
        v.skin.backdrop_opacity = 1.0;
        let rt = runtime(v);
        assert!((rt.presented(keys::backdrop()).unwrap().1 - 0.0).abs() < 1e-6);
    }
}
