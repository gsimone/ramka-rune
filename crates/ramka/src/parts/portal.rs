//! Layer part (Portal, `L/lightbox-portal.tsx`): returns `ramka/portal` = an unpadded full-window host whose
//! children are `ramka/layer` (full-window modal: `modal_tx`, `role("dialog")`, root-fade opacity, `dir`,
//! hidden + non-hit-testable while `preparing`) and the morph flight (`crate::flight::flight`). Mount it as
//! the last child of an unpadded root, only while `LightboxState::is_mounted()`.
//!
//! Spec: UI-200, 201, 300, 301, STY-015, 018, 025, RTL-001, FOC-001, LCK-001 (via modal). Owner: **B-OVERLAY**.
//!
//! # Implementation notes (verified against Rune cbe95190)
//!
//! * Geometry: `absolute(0, 0).w_full().h_full()` on the host and on the layer inside it. There is
//!   no portal or `position: fixed` in Rune; the overlay is the last child of an unpadded,
//!   window-sized root (RUNE-NOTES §4.1).
//! * Focus (UI-200/202, FOC-001, S7): the modal host is focusable but **not** a Tab stop
//!   (`tab_index(-1)`); the Content part carries `autofocus()` (see `parts/content.rs`). Rune's
//!   modal initial focus therefore lands on Content itself, and because Tab from an element
//!   outside the Tab order continues from that element's place in tree order, Rune's native trap
//!   reproduces every UI-202 endpoint (Tab from Content → first control, Shift+Tab from Content →
//!   last, wrap both ways). With no tabbable inside, Tab is consumed and focus stays on Content.
//!   This is the "only redirect when a guard receives focus" shape of the C-KEYS ICR note, with
//!   Rune's trap as the guard.
//! * The modal (`modal_tx` is Rune's only source of an inert background, the Tab trap and the
//!   page scroll lock, S7/S11) is attached only when `!preparing`: during the morph pre-mount
//!   phase the overlay is laid out but must not paint, hit-test or move focus (FOC-001/UI-200),
//!   and page pointer input still reaches the page (OPN-040). Attaching it at reveal also makes
//!   the modal initial focus run exactly on the reveal commit.
//! * STY-025 "hidden": Rune has no `visibility`. Effective opacity 0 neither paints nor
//!   hit-tests (`runtime/input/hit.rs:561`) and `a11y_hidden()` removes the subtree from the
//!   accessibility tree. Same recipe as the flight (S5): `instant_changes()` +
//!   `transition(Transition::none())`, so a prompted commit can neither fade nor spring the layer.
//! * Escape routing is `on_key_preview` → `on_key` (both forwarded to the core key path) →
//!   Rune's modal dismiss (S7). The dismiss fallback queues
//!   `Action::CloseButton { how: Activation::Keyboard }` (UI-400: close with `focusVisible:
//!   true`), which I-BIND drains; when the core handles Escape itself (zoom reset, UI-101 step
//!   4) the forwarded handler consumes it and the fallback never runs.
//! * LCK-001: the page scroll lock comes from the modal. During the one preparing frame it is
//!   absent; see ICR B-OVERLAY-4 (the core's morph input guard must own the page there).
//!
//! # ICRs (docs/icr/B-OVERLAY.md)
//!
//! * **B-OVERLAY-1** `Lb` exposes no `Live` handles: the root crossfade factor (MOR-050/051) and
//!   the skin opacities are bound as static `.opacity(..)` values and must become
//!   `live_opacity` channels owned by I-BIND.
//! * **B-OVERLAY-2** `Content::label` names the dialog in ramka, but the dialog element is the
//!   Layer and there is no frozen channel for one part to hand a label to another.
//! * **B-OVERLAY-3** the `OverlayInput` forwarding seam below (Rune events → core `Input`s) has
//!   no frozen `LightboxState` method yet; the impl is inert.
//! * **B-OVERLAY-4** page wheel/touch swallowing during the `preparing` phase.

use ramka_core::{Action, Activation, Dir};
use rune::{Cx, Direction, Drag, El, KeyEvent, MagnifyEvent, Transition, Tx, WheelEvent, el};

use crate::ctx::Lb;
use crate::keys;
use crate::state::LightboxState;

pub struct Layer<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) dir: Option<Dir>,
    pub(crate) label: Option<String>,
    pub(crate) children: Vec<El>,
}

pub fn layer<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Layer<'a, S> {
    Layer {
        lb,
        dir: None,
        label: None,
        children: Vec::new(),
    }
}

/// The Rune→core forwarding seam for the overlay's event handlers.
///
/// **ICR B-OVERLAY-3.** PLAN §3.4 puts one `on_drag`/`on_wheel`/`on_magnify` on Content and
/// `on_key_preview`/`on_key` on the Layer, each turning the Rune event into DOM-shaped `Input`s
/// through `crate::input::InputAdapter` (I-INPUT) and handing them to `LightboxCore::input`
/// (I-BIND). The frozen `LightboxState` shell has no such methods yet, so this trait is the local
/// workaround: parts call it, the implementation is inert, and the integrator replaces the calls
/// with the I-BIND methods (`drag`, `wheel`, `magnify`, `key_preview`, `key`) when they land.
/// Each method returns whether the event was consumed, matching `on_wheel`/`on_magnify`/`on_key`.
pub(crate) trait OverlayInput {
    /// One `Drag` callback (Down/Move/Up) → pointer (+ touch) inputs.
    fn input_drag(&mut self, _d: &mut Drag, _tx: &mut Tx) {}
    fn input_wheel(&mut self, _e: WheelEvent, _tx: &mut Tx) -> bool {
        false
    }
    fn input_magnify(&mut self, _e: MagnifyEvent, _tx: &mut Tx) -> bool {
        false
    }
    /// Capture-phase key. Tab routing stays Rune's (see the module notes); Escape, zoom keys, pan
    /// keys and navigation keys go to C-KEYS `content_key_down`.
    fn input_key_preview(&mut self, _e: &KeyEvent, _tx: &mut Tx) -> bool {
        false
    }
    fn input_key(&mut self, _e: &KeyEvent, _tx: &mut Tx) -> bool {
        false
    }
}

impl OverlayInput for LightboxState {}

fn direction(dir: Dir) -> Direction {
    match dir {
        Dir::Ltr => Direction::Ltr,
        Dir::Rtl => Direction::Rtl,
    }
}

impl<'a, S: 'static> Layer<'a, S> {
    pub fn dir(mut self, dir: Dir) -> Self {
        self.dir = Some(dir);
        self
    }
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let lb = self.lb;
        let view = lb.view();
        let preparing = view.preparing;
        // MOR-050/051: the layer carries the root crossfade factor; 1 when no morph runs.
        // ICR B-OVERLAY-1: this must be a per-frame `live_opacity` channel, not a static
        // per-build opacity. While `preparing` the overlay paints nothing and takes no hits.
        let layer_opacity = if preparing {
            0.0
        } else {
            view.morph.layer_opacity as f32
        };

        let mut el_layer = el()
            .key(keys::layer())
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .role("dialog")
            .focusable(true)
            .no_focus_ring()
            // UI-200/202: programmatically focusable, never a Tab stop.
            .tab_index(-1)
            .instant_changes()
            .transition(Transition::none())
            .opacity(layer_opacity);
        if let Some(label) = &self.label {
            el_layer = el_layer.label(label.clone());
        }
        if preparing {
            // FOC-001 / UI-200: laid out but hidden from AT and unfocusable while preparing.
            el_layer = el_layer.a11y_hidden();
        }

        let lens = lb.lens();
        let preview = lens.clone();
        el_layer = el_layer.on_key_preview(move |s: &mut S, e: &KeyEvent, tx: &mut Tx| {
            preview(s).input_key_preview(e, tx)
        });
        let key = lens.clone();
        el_layer =
            el_layer.on_key(move |s: &mut S, e: &KeyEvent, tx: &mut Tx| key(s).input_key(e, tx));

        if !preparing {
            // Attach the modal at reveal (FOC-001). Escape's fallback route: ramka closes with
            // `focusVisible: true` (UI-101 step 4, UI-400); I-BIND drains the queued action on
            // the follow-up poll.
            let ladder = lens.clone();
            el_layer = el_layer.modal_tx(false, move |s: &mut S, _tx: &mut Tx| {
                ladder(s).pending_actions.push(Action::CloseButton {
                    how: Activation::Keyboard,
                });
            });
        }

        for child in self.children {
            el_layer = el_layer.child(child);
        }

        let mut portal = el()
            .key(keys::portal())
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .instant_changes()
            .transition(Transition::none())
            .child(el_layer);
        // RTL-001: the Root's direction is carried by the portal host, so the viewer lays out in
        // that direction even inside an LTR page (ramka's Portal host carries `dir`).
        if let Some(dir) = self.dir {
            portal = portal.dir(direction(dir));
        }
        // The flight paints above the modal (MOR-032) and only exists while a morph runs, so the
        // frozen I-FLIGHT stub is never built on a still view.
        if view.morph.flight.is_some() {
            portal = portal.child(crate::flight::flight(lb, cx));
        }
        portal
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts::content::content;
    use ramka_core::SkinView;
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

    struct App {
        lb: LightboxState,
        dir_seen: Option<Direction>,
    }

    impl App {
        fn with(view: ramka_core::ViewState) -> Self {
            App {
                lb: LightboxState::for_test(view),
                dir_seen: None,
            }
        }
    }

    fn base() -> ramka_core::ViewState {
        ramka_core::ViewState {
            mounted: true,
            skin: SkinView {
                content_opacity: 1.0,
                backdrop_opacity: 1.0,
            },
            ..ramka_core::ViewState::default()
        }
    }

    fn open_view() -> ramka_core::ViewState {
        ramka_core::ViewState {
            open: true,
            ..base()
        }
    }

    fn preparing_view() -> ramka_core::ViewState {
        ramka_core::ViewState {
            preparing: true,
            ..base()
        }
    }

    fn buttons() -> (El, El) {
        let a = el()
            .key("a")
            .size(40.0, 30.0)
            .role("button")
            .label("a")
            .focusable(true);
        let b = el()
            .key("b")
            .size(40.0, 30.0)
            .role("button")
            .label("b")
            .focusable(true);
        (a, b)
    }

    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
        let (a, b) = buttons();
        let content = content(&lb).label("Viewer").child(a).child(b).build(cx);
        let layer = layer(&lb).label("Viewer").child(content).build(cx);
        lb.finish();
        el().key("root").w_full().h_full().child(layer)
    }

    fn runtime(view_state: ramka_core::ViewState) -> Runtime<App> {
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

    fn view_rtl(s: &App, cx: &mut Cx<App>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
        let probe =
            el().key("probe")
                .size(40.0, 30.0)
                .focusable(true)
                .on_key(|s: &mut App, _e, tx| {
                    s.dir_seen = Some(tx.key_direction());
                    true
                });
        let content = content(&lb).child(probe).build(cx);
        let layer = layer(&lb).dir(Dir::Rtl).child(content).build(cx);
        lb.finish();
        el().key("root").w_full().h_full().child(layer)
    }

    fn tab(rt: &mut Runtime<App>, shift: bool) -> Option<String> {
        rt.key(KeyEvent {
            key: Key::Tab,
            mods: Mods {
                shift,
                ..Mods::default()
            },
        });
        rt.frame(0.016);
        rt.presented_focus_key().map(str::to_owned)
    }

    fn opacity(rt: &Runtime<App>, key: &str) -> f32 {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .map_or(-1.0, |e| e.opacity)
    }

    #[test]
    fn layer_hosts_a_full_window_dialog_ui_200_ui_300() {
        let rt = runtime(open_view());
        assert_eq!(
            rt.presented(keys::portal()).unwrap().0,
            [0.0, 0.0, 800.0, 600.0]
        );
        assert_eq!(
            rt.presented(keys::layer()).unwrap().0,
            [0.0, 0.0, 800.0, 600.0]
        );
        let layer = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(keys::layer()))
            .unwrap();
        assert_eq!(layer.role, "dialog");
        assert_eq!(layer.label.as_deref(), Some("Viewer"));
        assert!(layer.focusable);
        assert!((opacity(&rt, keys::layer()) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn layer_focuses_content_at_reveal_and_keeps_tab_containment_ui_202_foc_001() {
        let mut rt = runtime(open_view());
        assert_eq!(rt.presented_focus_key(), Some(keys::content()));
        // Tab from Content → first tabbable; it wraps inside the modal and never reaches the page.
        assert_eq!(tab(&mut rt, false).as_deref(), Some("a"));
        assert_eq!(tab(&mut rt, false).as_deref(), Some("b"));
        assert_eq!(tab(&mut rt, false).as_deref(), Some("a"));
        assert_eq!(tab(&mut rt, true).as_deref(), Some("b"));
        // Shift+Tab from Content itself → last tabbable.
        rt.update(|_, tx| tx.focus(keys::content(), false));
        rt.frame(0.0);
        assert_eq!(rt.presented_focus_key(), Some(keys::content()));
        assert_eq!(tab(&mut rt, true).as_deref(), Some("b"));
    }

    #[test]
    fn layer_is_hidden_and_unfocused_while_preparing_sty_025_foc_001() {
        let rt = runtime(preparing_view());
        assert_eq!(opacity(&rt, keys::layer()), 0.0);
        assert_eq!(opacity(&rt, keys::content()), 0.0);
        assert_eq!(rt.presented_focus_key(), None);
    }

    #[test]
    fn layer_static_root_fade_factor_mor_050() {
        let rt = runtime(ramka_core::ViewState {
            morph: ramka_core::MorphView {
                layer_opacity: 0.4,
                ..Default::default()
            },
            ..open_view()
        });
        assert!((opacity(&rt, keys::layer()) - 0.4).abs() < 1e-6);
    }

    #[test]
    fn layer_carries_the_root_direction_rtl_001() {
        let mut rt = Runtime::new(
            App::with(open_view()),
            view_rtl,
            (800.0, 600.0),
            Env::new(false, 1.0),
        );
        rt.frame(0.0);
        rt.frame(0.0);
        rt.update(|_, tx| tx.focus("probe", false));
        rt.frame(0.0);
        rt.key(KeyEvent {
            key: Key::Right,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(rt.state.dir_seen, Some(Direction::Rtl));
    }

    #[test]
    fn escape_queues_a_keyboard_close_ui_400() {
        let mut rt = runtime(open_view());
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(0.016);
        assert_eq!(
            rt.state.lb.pending_actions,
            vec![Action::CloseButton {
                how: Activation::Keyboard
            }]
        );
    }
}
