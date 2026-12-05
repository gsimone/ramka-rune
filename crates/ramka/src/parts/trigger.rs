//! Trigger part (`L/lightbox-trigger.tsx`): a button with `has_popup(dialog)`, `expanded`, `controls`, focus ring
//! hook, `live_opacity` from `TriggerView.opacity` (TRG-020…022), image/decor registration for the flight and
//! placeholders, pass-registry registration (`TriggerSpec`) and measurement requests (morph rect, radii,
//! scroll margin). Activation → `Action::ActivateTrigger { how }` (keyboard vs pointer, UI-111).
//!
//! Spec: TRG-001…030, UI-302, IDX-005, IDX-009, LIF-020. Owner: **B-TRIGGER**. Key: `keys::trigger(id)`.
//!
//! # What the element is
//!
//! One transparent flex box that is the tile's button (TRG-001, UI-302):
//! - `role("button")`, focusable, `aria-haspopup="dialog"` always, `aria-expanded` =
//!   `TriggerView::expanded` (this trigger is the opener and the viewer is open), `aria-controls` = the
//!   Content key only while `TriggerView::popup_open` (TRG:395-408, 460-466).
//! - The root **is** the morph element (TRG-010): ramka's `morphRef` override has no counterpart here, so
//!   the root carries the hide opacity and its box is what `TriggerMeasure` reports.
//! - Size, background, padding and the tile's own content belong to the consumer (ramka's tile classes
//!   live on the consumer's `className`); restyle from `TriggerView` with `Trigger::with_state`.
//!   `.radius(..)` is applied (paint + clip) because it is also the morph radius source (MOR-040) and the
//!   focus-ring radius source (UI-209).
//!
//! # Hide rule (TRG-020…022, MTH:34-39)
//!
//! Core runs the 0…1 hide opacity as a 200 ms `cubic-bezier(0.16, 1, 0.3, 1)` transition and publishes
//! `TriggerView::opacity` every frame; the trigger paints exactly that value and **no** Rune motion of its
//! own (`opacity_motion(INSTANT)` + no presence transition) so the fade is ramka's, not a second Rune-side
//! curve (PLAN §3.3). The instant 0 of a morph open (TRG-021) and the instant 1 on release (TRG-022) are
//! therefore just successive published values. Rune also drops an element at opacity ≤ 0.001 from hit
//! testing, where CSS keeps it hittable; while a trigger is hidden the morph owns the screen (OPN-040), so
//! there is no frame in which that difference is observable.
//!
//! # Registration (IDX-005, TRG-010, PLH-002)
//!
//! Each build pass registers a `TriggerSpec` (item, overflow stand-ins, crossfade), the `TriggerVisual`
//! (image + natural size for placeholders and the flight, decor re-render) and asks for the trigger key's
//! layout so the next pass can report its rendered rect (S6: `cx.layout`, page scroll applied by I-BIND).

use ramka_core::{
    Action, Activation, Crossfade, ItemId, Size, TriggerId, TriggerSpec, TriggerView,
};
use rune::{Cx, El, HasPopup, Key, KeyEvent, Pixels, Transition, Tx};

use crate::ctx::{DecorFn, Lb, Lens, TriggerVisual};
use crate::keys;

pub struct Trigger<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) id: TriggerId,
    pub(crate) item: ItemId,
    pub(crate) overflow: Vec<ItemId>,
    pub(crate) crossfade: Option<Crossfade>,
    pub(crate) image: Option<(Pixels, Size)>,
    pub(crate) decor: Option<DecorFn>,
    pub(crate) children: Vec<El>,
    /// `(width, offset, color)` (UI-209: 2, 2, blue-500).
    pub(crate) focus_ring: Option<(f32, f32, rune::Color)>,
    /// Corner radius (px) of the trigger box (morph radii source).
    pub(crate) radius: f32,
    /// Block/inline scroll margin (px) for STI (UI-627: 48 block).
    pub(crate) scroll_margin: [f32; 4],
    pub(crate) label: Option<String>,
    pub(crate) style: Option<super::StyleFn<'a, TriggerView>>,
}

/// New trigger for `item` with app-chosen stable `id`.
pub fn trigger<'a, S: 'static>(lb: &'a Lb<'a, S>, id: TriggerId, item: ItemId) -> Trigger<'a, S> {
    Trigger {
        lb,
        id,
        item,
        overflow: Vec::new(),
        crossfade: None,
        image: None,
        decor: None,
        children: Vec::new(),
        focus_ring: None,
        radius: 0.0,
        scroll_margin: [0.0; 4],
        label: None,
        style: None,
    }
}

/// The published state of this trigger, or its closed default when the pass has no entry for it
/// (TRG-002: everything false while closed, opacity 1).
fn trigger_view<S: 'static>(lb: &Lb<'_, S>, id: TriggerId, item: &ItemId) -> TriggerView {
    lb.view()
        .triggers
        .iter()
        .find(|t| t.id == id)
        .cloned()
        .unwrap_or(TriggerView {
            id,
            item: item.clone(),
            popup_open: false,
            active: false,
            morph_target: false,
            opacity: 1.0,
            expanded: false,
        })
}

/// Whether `ev` is a bare Enter/Space activation of a focused button (TRG-001, LIF-020).
///
/// Chromium's native `<button>`: Return activates even with Shift (but not with a command modifier);
/// Space activates only bare (Shift+Space scrolls the page). A key repeat does not re-activate, as
/// Rune's own default-button rules do not.
fn is_activation_key(ev: &KeyEvent, repeat: bool) -> bool {
    if repeat {
        return false;
    }
    let m = ev.mods;
    if m.ctrl || m.cmd || m.alt || m.logo {
        return false;
    }
    match &ev.key {
        Key::Enter => true,
        Key::Text(t) => t == " " && !m.shift,
        _ => false,
    }
}

/// Queue `Action::ActivateTrigger` (LIF-020: `openFromTrigger(reg, payload)`).
///
/// A non-`live_only` handler already gets a follow-up `poll` in the same frame (RUNE-NOTES §3.1), so the
/// action is applied in the activation frame; `request_poll` keeps that true if this handler ever becomes
/// live-only.
fn activate<S: 'static>(
    lens: &Lens<S>,
    s: &mut S,
    trigger: TriggerId,
    how: Activation,
    tx: &mut Tx,
) {
    // ICR B-TRIGGER-1: applied at the handler's clock (queued when there is no core).
    let f: &dyn for<'a> Fn(&'a mut S) -> &'a mut crate::state::LightboxState = &**lens;
    f(s).note_activation_touch(how == Activation::Pointer && tx.touch_tap());
    f(s).dispatch(Action::ActivateTrigger { trigger, how }, tx);
}

impl<'a, S: 'static> Trigger<'a, S> {
    /// `overflowItemIds` (stand-in for items without a trigger).
    pub fn overflow(mut self, items: Vec<ItemId>) -> Self {
        self.overflow = items;
        self
    }
    pub fn crossfade(mut self, c: Crossfade) -> Self {
        self.crossfade = Some(c);
        self
    }
    /// Trigger image (cover-fit) with its natural size; also the flight's old image and the placeholder source.
    ///
    /// Registration only (TRG-010, PLH-002): the consumer draws the tile's image itself, as ramka's
    /// `imageRef` is attached to the consumer's `<img>`.
    pub fn image(mut self, pixels: &Pixels, natural: Size) -> Self {
        self.image = Some((pixels.clone(), natural));
        self
    }
    /// Decor drawn over the image, re-rendered by the flight at scale `k` ("+2" scrim/text).
    pub fn decor(mut self, f: DecorFn) -> Self {
        self.decor = Some(f);
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    pub fn focus_ring(mut self, width: f32, offset: f32, color: rune::Color) -> Self {
        self.focus_ring = Some((width, offset, color));
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }
    /// `[top, right, bottom, left]` px.
    pub fn scroll_margin(mut self, m: [f32; 4]) -> Self {
        self.scroll_margin = m;
        self
    }
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// Restyle the trigger element from its state.
    pub fn with_state(mut self, f: impl Fn(El, &TriggerView) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let Trigger {
            lb,
            id,
            item,
            overflow,
            crossfade,
            image,
            decor,
            children,
            focus_ring,
            radius,
            scroll_margin,
            label,
            style,
        } = self;
        let _ = cx; // layout is read through `Lb` (S6); nothing here needs `Cx`
        let view = trigger_view(lb, id, &item);
        let key = keys::trigger(id);

        // ---- pass registry: IDX-005 registration + TRG-010 visual + measurement request ----
        lb.register_trigger(TriggerSpec {
            id,
            item,
            overflow,
            crossfade,
        });
        lb.register_trigger_visual(TriggerVisual { id, image, decor });
        lb.measure(key.clone());
        // ICR B-TRIGGER-2: the trigger root is the morph element (TRG-010), so its radius is the morph radius.
        let r = f64::from(radius);
        lb.register_trigger_geometry(crate::ctx::TriggerGeometry {
            id,
            radii: [r; 4],
            scroll_margin: ramka_core::Insets {
                top: f64::from(scroll_margin[0]),
                right: f64::from(scroll_margin[1]),
                bottom: f64::from(scroll_margin[2]),
                left: f64::from(scroll_margin[3]),
            },
        });

        // ---- the button (TRG-001, UI-302) ----
        let mut e = rune::el()
            .key(key)
            .role("button")
            .has_popup(HasPopup::Dialog)
            .expanded(view.expanded)
            .focusable(true)
            // Core runs the hide transition (TRG-020…022): paint its value, add no Rune curve.
            .live_opacity(&lb.lives().trigger_opacity(id))
            .opacity_motion(rune::Anim::INSTANT)
            .transition(Transition::none());
        if view.popup_open {
            // `aria-controls` only on the opener, only while the dialog exists (TRG-001).
            e = e.controls(keys::content());
        }
        if let Some(label) = label {
            e = e.label(label);
        }
        if radius > 0.0 {
            e = e.radius(radius).clip_rounded(radius);
        }
        e = match focus_ring {
            Some((width, offset, color)) => e.focus_ring(width, offset, color),
            // ramka's library paints no ring; the skin supplies one (UI-209: `.focus_ring(..)`).
            None => e.no_focus_ring(),
        };

        // ---- activation (LIF-020, UI-111) ----
        let press_lens = lb.lens();
        let press_id = id;
        e = e.on_press_tx(move |s: &mut S, tx: &mut Tx| {
            activate(&press_lens, s, press_id, Activation::Pointer, tx);
        });
        let key_lens = lb.lens();
        let key_id = id;
        e = e.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
            if !is_activation_key(ev, tx.key_repeat()) {
                return false;
            }
            activate(&key_lens, s, key_id, Activation::Keyboard, tx);
            true
        });

        e = e.children(children);
        if let Some(f) = style {
            e = f(e, &view);
        }
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctx::Lb;
    use crate::state::LightboxState;
    use ramka_core::ViewState;
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

    const KEY: &str = "ramka/trigger-7";
    const ID: TriggerId = TriggerId(7);

    struct App {
        lb: LightboxState,
    }

    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
        let tile = trigger(&lb, ID, ItemId::new("photo-7"))
            .overflow(vec![ItemId::new("photo-8")])
            .crossfade(Crossfade::Both)
            .radius(12.0)
            .scroll_margin([48.0, 0.0, 48.0, 0.0])
            .label("Photo 7")
            .focus_ring(
                2.0,
                2.0,
                rune::Color {
                    r: 0.0,
                    g: 0.5,
                    b: 1.0,
                    a: 1.0,
                },
            )
            .child(rune::el().key("tile-body").size(200.0, 120.0))
            .build(cx);
        lb.finish(cx);
        // The dialog surface the trigger points at (only `aria-controls` resolution needs it here).
        let dialog = rune::el().key(crate::keys::content()).size(20.0, 20.0);
        rune::col()
            .key("page")
            .w_full()
            .h_full()
            .child(tile)
            .child(dialog)
    }

    fn state(opacity: f64, popup_open: bool, expanded: bool) -> ViewState {
        ViewState {
            open: popup_open,
            triggers: vec![TriggerView {
                id: ID,
                item: ItemId::new("photo-7"),
                popup_open,
                active: popup_open,
                morph_target: popup_open,
                opacity,
                expanded,
            }],
            ..ViewState::default()
        }
    }

    fn runtime(v: ViewState) -> Runtime<App> {
        let app = App {
            lb: LightboxState::for_test(v),
        };
        let mut rt = Runtime::new(app, view, (400.0, 300.0), Env::new(false, 1.0));
        rt.frame(0.0);
        rt
    }

    fn info(rt: &Runtime<App>) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(KEY))
            .unwrap_or_else(|| {
                panic!(
                    "no {KEY} in {:?}",
                    rt.elements()
                        .iter()
                        .map(|e| e.key.clone())
                        .collect::<Vec<_>>()
                )
            })
    }

    /// The AccessibilityKit dump as text (the fixture holds one trigger, so its fields are unique).
    /// (`ramka` has no `serde_json` dependency, so the dump is inspected as text.)
    fn a11y(rt: &Runtime<App>) -> String {
        let json = rt.accessibility_json().to_string();
        assert!(
            json.contains(&format!("\"key\":\"{KEY}\"")),
            "no {KEY} in {json}"
        );
        json
    }

    fn actions(rt: &Runtime<App>) -> Vec<Action> {
        rt.state.lb.pending_actions.clone()
    }

    #[test]
    fn trigger_is_a_button_that_advertises_a_dialog() {
        let rt = runtime(state(1.0, false, false));
        let e = info(&rt);
        assert_eq!(e.role, "button", "UI-302: Trigger is a button");
        assert!(e.focusable, "UI-302: the trigger is a Tab stop");
        assert_eq!(e.radius, 12.0, "UI-209/MOR-040: the tile's radius");
        assert!(e.clips, "the tile clips its image to its radius");

        let w = a11y(&rt);
        assert!(
            w.contains("\"name\":\"Photo 7\""),
            "UI-302: name = content/label; {w}"
        );
        assert!(
            w.contains("\"hasPopup\":\"dialog\""),
            "UI-302: aria-haspopup=dialog; {w}"
        );
        assert_eq!(
            e.expanded,
            Some(false),
            "TRG-001: aria-expanded=false while closed"
        );
        assert!(w.contains("collapsed"), "TRG-001: aria-expanded=false; {w}");
        assert!(
            !w.contains("\"controls\""),
            "TRG-001: no aria-controls while closed; {w}"
        );
    }

    #[test]
    fn trigger_is_expanded_and_controls_the_dialog_only_while_it_opened_it() {
        let rt = runtime(state(1.0, true, true));
        let e = info(&rt);
        assert_eq!(
            e.expanded,
            Some(true),
            "TRG-001: aria-expanded on the opener"
        );
        let w = a11y(&rt);
        assert!(
            w.contains("expanded"),
            "TRG-001: aria-expanded=true on the opener; {w}"
        );
        assert!(
            w.contains("\"controls\":[\"ramka/content\"]"),
            "TRG-001: aria-controls = the dialog id; {w}"
        );
    }

    #[test]
    fn trigger_paints_the_published_hide_opacity_exactly() {
        // TRG-020…022: core publishes the fade; the element must not add a Rune curve on top.
        let mut rt = runtime(state(1.0, false, false));
        let (rect, opacity) = rt.presented(KEY).expect("mounted");
        assert_eq!(opacity, 1.0, "{rect:?}");
        assert_eq!(
            rect,
            [0.0, 0.0, 400.0, 120.0],
            "a tile fills its container's width; its height is its content's"
        );

        rt.update(|s, _| {
            s.lb.fallback_view.triggers[0].opacity = 0.4;
            let v = s.lb.fallback_view.clone();
            s.lb.lives.publish(&v);
        });
        rt.frame(0.0);
        let (_, opacity) = rt.presented(KEY).expect("mounted");
        assert!(
            (opacity - 0.4).abs() < 1e-4,
            "TRG-020: the exact mid-fade value, got {opacity}"
        );

        rt.update(|s, _| {
            s.lb.fallback_view.triggers[0].opacity = 0.0;
            let v = s.lb.fallback_view.clone();
            s.lb.lives.publish(&v);
        });
        rt.frame(0.0);
        let (_, opacity) = rt.presented(KEY).expect("still laid out");
        assert!(
            opacity.abs() < 1e-4,
            "TRG-021: hidden while the morph owns it, got {opacity}"
        );
    }

    #[test]
    fn pointer_press_queues_a_pointer_activation() {
        let mut rt = runtime(state(1.0, false, false));
        rt.pointer_down(100.0, 60.0);
        rt.pointer_up(100.0, 60.0);
        rt.frame(0.0);
        assert_eq!(
            actions(&rt),
            vec![Action::ActivateTrigger {
                trigger: ID,
                how: Activation::Pointer
            }],
            "LIF-020 / UI-111"
        );
    }

    #[test]
    fn return_and_space_activate_as_keyboard_once_per_press() {
        let mut rt = runtime(state(1.0, false, false));
        rt.update(|_, tx| tx.focus(KEY, true));
        rt.frame(0.0);
        assert_eq!(rt.presented_focus_key(), Some(KEY), "a tile is a Tab stop");

        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(0.0);
        assert_eq!(
            actions(&rt),
            vec![Action::ActivateTrigger {
                trigger: ID,
                how: Activation::Keyboard
            }],
            "TRG-001: Enter activates the button"
        );

        // A held Return repeats without re-activating.
        rt.repeat_key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(0.0);
        assert_eq!(actions(&rt).len(), 1);

        // Space presses it exactly once (Rune must not also run `on_press`).
        rt.key(KeyEvent {
            key: Key::Text(" ".into()),
            mods: Mods::default(),
        });
        rt.frame(0.0);
        assert_eq!(actions(&rt).len(), 2, "one activation per Space press");
        assert_eq!(
            actions(&rt)[1],
            Action::ActivateTrigger {
                trigger: ID,
                how: Activation::Keyboard
            }
        );

        // A command modifier is not a button activation.
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods {
                cmd: true,
                ..Mods::default()
            },
        });
        rt.frame(0.0);
        assert_eq!(actions(&rt).len(), 2, "modified Return must not activate");
    }

    #[test]
    fn trigger_registers_its_spec_visual_and_measurement() {
        let mut rt = runtime(state(1.0, false, false));
        // Force a second build pass: `Lb::begin` reads the previous pass's measure keys.
        rt.update(|_, _| {});
        rt.frame(0.0);
        let pass = rt.state.lb.published_pass();
        assert_eq!(
            pass.triggers,
            vec![TriggerSpec {
                id: ID,
                item: ItemId::new("photo-7"),
                overflow: vec![ItemId::new("photo-8")],
                crossfade: Some(Crossfade::Both),
            }],
            "IDX-005: id, item, overflow stand-ins, crossfade"
        );
        assert_eq!(
            pass.trigger_visuals.len(),
            1,
            "TRG-010: one visual per trigger"
        );
        assert_eq!(pass.trigger_visuals[0].id, ID);
        assert!(pass.trigger_visuals[0].image.is_none());
        assert!(pass.trigger_visuals[0].decor.is_none());
        assert!(
            pass.measure_keys.iter().any(|k| k == KEY),
            "measurement: the morph rect comes from this key's layout ({:?})",
            pass.measure_keys
        );
        let (_, rect) = pass
            .layouts
            .iter()
            .find(|(k, _)| k == KEY)
            .expect("the trigger key was measured");
        assert_eq!(*rect, Some([0.0, 0.0, 400.0, 120.0]));

        // `for_test` renders from the fallback view; the state itself is untouched.
        assert!(!rt.state.lb.is_mounted());
    }

    #[test]
    fn image_and_decor_are_registered_for_the_flight_and_placeholders() {
        fn decor(_k: f32, _opacity: f32) -> El {
            rune::el().size(8.0, 8.0)
        }

        fn decorated_view(s: &App, cx: &mut Cx<App>) -> El {
            let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
            let pixels = Pixels::new();
            let el = trigger(&lb, ID, ItemId::new("photo-7"))
                .image(&pixels, Size::new(1600.0, 1067.0))
                .decor(decor)
                .child(rune::el().size(200.0, 120.0))
                .build(cx);
            lb.finish(cx);
            rune::col().key("page").w_full().h_full().child(el)
        }

        let mut rt = Runtime::new(
            App {
                lb: LightboxState::for_test(state(1.0, false, false)),
            },
            decorated_view,
            (400.0, 300.0),
            Env::new(false, 1.0),
        );
        rt.frame(0.0);
        let pass = rt.state.lb.published_pass();
        let visual = pass.trigger_visuals.first().expect("one trigger visual");
        assert_eq!(visual.id, ID);
        let (_, natural) = visual
            .image
            .as_ref()
            .expect("TRG-010/PLH-002: the tile image feeds placeholders and the flight");
        assert_eq!(
            *natural,
            Size::new(1600.0, 1067.0),
            "natural size, never decode"
        );
        assert!(
            visual.decor.is_some(),
            "the \"+2\" scrim is re-rendered by the flight"
        );
    }

    #[test]
    fn style_hook_sees_the_trigger_state() {
        struct Styled {
            lb: LightboxState,
            seen: std::cell::Cell<(bool, f64)>,
        }

        fn styled_view(s: &Styled, cx: &mut Cx<Styled>) -> El {
            let lb = Lb::begin(&s.lb, |s: &mut Styled| &mut s.lb, cx);
            let el = trigger(&lb, ID, ItemId::new("photo-7"))
                .with_state(|el, v| {
                    s.seen.set((v.popup_open, v.opacity));
                    el.w_full()
                })
                .child(rune::el().size(200.0, 120.0))
                .build(cx);
            lb.finish(cx);
            rune::col().key("page").w_full().h_full().child(el)
        }

        let mut rt = Runtime::new(
            Styled {
                lb: LightboxState::for_test(state(0.5, true, true)),
                seen: std::cell::Cell::new((false, 1.0)),
            },
            styled_view,
            (400.0, 300.0),
            Env::new(false, 1.0),
        );
        rt.frame(0.0);
        assert_eq!(
            rt.state.seen.get(),
            (true, 0.5),
            "UI-803: restyle from TriggerView"
        );
        let rect = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(KEY))
            .expect("the trigger")
            .rect;
        assert_eq!(
            rect,
            [0.0, 0.0, 400.0, 120.0],
            "the hook's own width applies"
        );
    }
}
