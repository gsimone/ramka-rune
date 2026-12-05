//! Viewer top chrome (UI-612…617, 705, 706, 626): top row (inline-end 12, top 12, gap 8), glass button token
//! (blur σ=40; the CSS saturate pass is an open ICR, D-CHROME-1), 74×36 capsule with divider,
//! layout toggle with icons, tooltips (600 ms delay, warm window, 150 ms enter/exit). Owner: **D-CHROME**.
//!
//! # Layout (UI-612)
//!
//! One absolutely positioned row, pinned to the inline-end edge at 12 px and the top at 12 px (safe areas are
//! 0 on desktop, UI-629), 36 px tall, 8 px gap, `z 30` among Content's children. Children in tree order:
//! layout toggle (≥ md and only when the gallery enables it), zoom capsule (≥ md and when `zoomControls`),
//! Close. LTR puts Close rightmost: 36 + 8 + 74 + 8 + 36 = 162 px wide (UI-630). At < md only Close (36).
//!
//! # Glass token (UI-613, UI-706, UI-626)
//!
//! 36 × 36 circle, 1 px border, translucent fill, `backdrop_blur(40)` (CSS `blur(40px)`, Rune's sigma is the
//! same Gaussian standard deviation), the three CSS shadows in order (two drops and the specular inset), the
//! hover/press tints, the 0.96 press scale and the 2 px outer keyboard ring. Colours come from
//! [`crate::theme::tokens`] so light and dark are the UI-626 pairs. The capsule is the same glass pill,
//! fully rounded and clipping, 74 × 36 with two flat 36 × 34 segments inside the 1 px border (UI-614); the
//! Zoom-in segment carries the 1 px divider at its inline-start edge, from 22 % to 78 % of its height
//! (7.48 px inset at both ends ⇒ 19.04 px long).
//!
//! Rune has no `backdrop-filter` saturation pass (UI-706 asks for `saturate(1.5)` after the blur). The
//! `El::backdrop_blur(40)` pass is exact for the blur; the saturation boost is not expressible, see
//! `docs/icr/D-CHROME.md` (D-CHROME-1). The fill alpha and shadow stack are still the exact UI-613 values.
//!
//! # Interaction (UI-613, UI-704, UI-705, UI-208)
//!
//! Hover and press are Rune's paint tracks, sampled from the real pointer by the renderer rather than from
//! `view` (B-CHROME's `ButtonState` cannot be sampled at build time): `hover_fill` / `press_fill` replace the
//! fill with the UI-613 `rgba()` tint composited over it (a press replaces the hover tint, as the source's
//! background-image rules do), and the press scale is `.press_scale(0.96)`. Both are instant
//! (`Anim::INSTANT`): the homepage's Tailwind v4 `active:scale-[0.96]` writes the CSS `scale` property, which
//! is not in the 150 ms transition list (UI-613, Appendix A7), and the tints are background-image overlays,
//! which are not transitioned either. Hover only happens for a hovering pointer, so UI-705's gating is
//! Rune's own. A disabled control is not focusable or pressable and gets no tooltip; the skin dims it to
//! 30 % (UI-613).
//!
//! Focus rings are keyboard-only (`:focus-visible`): the standalone glass pill draws a 2 px ring outside its
//! border, the capsule segments an inset 2 px ring (the pill clips outset rings), both in the UI-613 / UI-614
//! colour. A pointer activation focuses its button without a ring, exactly like Chromium (UI-208).
//!
//! # Tooltips (UI-617, AT-H10)
//!
//! Rune's design-system tooltip (`HelpLook` + `El::help`) is the Base UI behaviour: 600 ms rest delay, a
//! 400 ms warm window after one closes, 150 ms fade/scale enter and exit, placed below the control 4 px clear
//! and centred, `#0a0a0a`/`#fafafa` fill with inverted ink, 12/16 text, 6 × 12 padding, 8 px radius, 320 px
//! max width, and a 5 px arrow (Rune draws a triangle where Base UI rotates a 10 × 10 square; see
//! `docs/icr/D-CHROME.md` D-CHROME-2). Disabled controls get no help text, so they show none. Focus shows the
//! tooltip at once, which is Base UI's default (`[VERIFY-LIVE]` in UI-617; see the ICR).
//!
//! # Layout toggle (UI-616, AT-A04, AT-H11)
//!
//! The toggle is the current layout's miniature (GalleryHorizontal while snug, RectangleHorizontal while
//! bleed), names the target ("Switch to theater layout" / "Switch to peek layout"), exposes `aria-pressed`
//! (`El::checked` on a button) and the target tooltip ("Theater" / "Peek"). Activation flips
//! `Prefs::slides_layout`, persists it with `Prefs::save` and commits instantly so the keyed track swap has no
//! geometry animation. The 250 ms full-viewport crossfade and hiding the toggle while zoomed/pulling are
//! demo-skin state (D-SKIN, UI-616/622/623); D-CHROME renders the toggle at rest and the handoff is
//! `docs/icr/D-CHROME.md` D-CHROME-3/4.

use ramka::core::ControlId;
use ramka::parts::{self, ButtonState};
use ramka::{Lb, keys};
use rune::{Anim, Color, Cx, El, HelpLook, Key, KeyEvent, Shadow, Side, TextStyle, Tx, el, row};

use crate::app::DemoApp;
use crate::gallery::skin::SlidesLayout;
use crate::icons::{IconKind, icon};
use crate::theme::{Tokens, tokens};

/// Tailwind's `md` breakpoint (UI-612): the capsule and the layout toggle appear at ≥ 768 px.
const MD: f32 = 768.0;
/// Row inset from the top and inline-end edges (UI-612), safe areas are 0 on desktop (UI-629).
const ROW_INSET: f32 = 12.0;
/// Row gap (UI-612).
const ROW_GAP: f32 = 8.0;
/// Glass button border box (UI-613).
const BUTTON: f32 = 36.0;
/// Capsule border box (UI-614): 1 + 36 + 36 + 1 by 1 + 34 + 1.
const CAPSULE_W: f32 = 74.0;
const CAPSULE_H: f32 = 36.0;
const SEGMENT_W: f32 = 36.0;
const SEGMENT_H: f32 = 34.0;
/// Divider inset from the segment's top and bottom: 22 % of 34 px (UI-614, Appendix A3).
const DIVIDER_INSET: f32 = SEGMENT_H * 0.22;
/// UI-613/706: `backdrop-filter: blur(40px) saturate(1.5)`, drawn by the demo's compositor at an effect slot
/// ahead of the element's own fill (`crate::glass`: Chrome filters only the backdrop inside the border box).
fn glass_backdrop(e: El) -> El {
    e.effect(crate::glass::GLASS_MARK)
        .effect_backdrop(true)
        .effect_applies_opacity(true)
}
/// Press scale (UI-613).
const PRESS_SCALE: f32 = 0.96;
/// Tooltips: provider delay, warm window and enter/exit (UI-617, AT-H10).
const TOOLTIP_DELAY_S: f64 = 0.6;
const TOOLTIP_SKIP_S: f64 = 0.4;
const TOOLTIP_FADE_S: f64 = 0.15;

/// Keys for elements that have no library key (the frozen `keys.rs` owns the controls' keys).
const KEY_ROW: &str = "demo/chrome-top";
const KEY_CAPSULE: &str = "demo/zoom-capsule";
const KEY_DIVIDER: &str = "demo/zoom-capsule-divider";
const KEY_LAYOUT_ICON: &str = "demo/layout-glyph";
const KEY_CLOSE_ICON: &str = "demo/close-glyph";
const KEY_ZOOM_OUT_ICON: &str = "demo/zoom-out-glyph";
const KEY_ZOOM_IN_ICON: &str = "demo/zoom-in-glyph";

/// Top row: layout toggle (≥ md), zoom capsule (≥ md), Close.
///
/// `cx` is read for the scheme (`Cx::system_dark`), the md breakpoint (`Cx::layout_size("root")`), the
/// safe-area top (0 on desktop, UI-629) and to install the UI-617 tooltip look on every build.
pub fn top_chrome<'a>(s: &DemoApp, lb: &'a Lb<'a, DemoApp>, cx: &mut Cx<DemoApp>) -> El {
    let dark = cx.system_dark();
    let t = tokens(dark);
    // UI-617: the viewer's own tooltip provider (Base UI's `delay={600}`). Set every build; Rune reads it
    // when it lays the help overlay out, so a colour-scheme change applies without extra state.
    cx.help_look(tooltip_look(&t));

    let width = cx.layout_size("root").map_or(0.0, |size| size[0]);
    let md = width >= MD;
    let snug = s.skin.slides_layout() == SlidesLayout::Snug;
    // UI-612/UI-629: `top-[calc(0.75rem + env(safe-area-inset-top))]`; `end-3` takes no safe inset.
    let top = ROW_INSET + cx.safe_area()[0];

    let mut row_el = row()
        .key(KEY_ROW)
        .pin(None, Some(top), Some(ROW_INSET), None)
        .h(BUTTON)
        .items_center()
        .gap(ROW_GAP)
        // UI-622/625: the row paints above zoomed media (z 30).
        .paint_order(30);

    if md && s.fixture.gallery.layout_toggle {
        // UI-622/623: the toggle hides with the bottom chrome (zoomed, pulling) — ICR D-CHROME-3.
        let vis = s.skin.bottom_chrome();
        let mut toggle = layout_toggle(snug, t, dark, lb).opacity(vis.opacity);
        if !vis.visible {
            toggle = toggle.inert();
        }
        row_el = row_el.child(toggle);
    }
    if md && s.fixture.gallery.zoom_controls {
        row_el = row_el.child(zoom_capsule(lb, cx, t, dark));
    }
    row_el = row_el.child(close_button(lb, cx, t, dark));
    row_el
}

/// UI-613: 36 × 36 glass circle. `disabled` is the only state `view` can supply; hover, press and focus are
/// painted by Rune's interaction tracks (`ButtonState` cannot be sampled at build time, see B-CHROME-3).
fn glass_button(mut e: El, t: &Tokens, dark: bool, disabled: bool) -> El {
    e = e
        .size(BUTTON, BUTTON)
        .radius(BUTTON / 2.0)
        .center()
        .fill(t.glass_fill)
        .border(1.0, t.glass_border);
    e = glass_backdrop(e);
    e = glass_shadows(e, dark);
    if disabled {
        // UI-613: opacity 0.3 and no hover tint, press or tooltip (Rune's `disabled` removes the pointer).
        e = e.opacity(0.3);
    } else {
        e = e
            // UI-613: the hover/press tints are background-image overlays above the fill, and the
            // pressed rule replaces the hover rule (Tailwind emits `active` after `hover`). Rune's
            // separate `hover()`/`press()` layers would stack (5 % + 9 %), so use replacement fills
            // composited exactly as CSS paints the gradient over the background colour.
            .hover_fill(composite(t.overlay_hover, t.glass_fill))
            .press_fill(composite(t.overlay_press, t.glass_fill))
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            .press_motion(Anim::INSTANT, Anim::INSTANT)
            .press_scale(PRESS_SCALE)
            // UI-613: 2 px ring outside the border, combined with the shadows.
            .focus_ring(2.0, 0.0, t.focus_ring);
    }
    e
}

/// CSS `linear-gradient(tint, tint)` painted over `bottom` (a background-image over a background-colour):
/// source-over in premultiplied sRGB-encoded space, Rune's default blend space, returned as a linear
/// [`Color`]. Used so the press tint *replaces* the hover tint instead of stacking over it.
fn composite(top: Color, bottom: Color) -> Color {
    let t = top.premul_srgb(1.0);
    let b = bottom.premul_srgb(1.0);
    let [r, g, bl, a] = rune::color::over(t, b);
    if a <= 0.0 {
        return Color::TRANSPARENT;
    }
    Color {
        r: srgb_decode(r / a),
        g: srgb_decode(g / a),
        b: srgb_decode(bl / a),
        a,
    }
}

/// Gamma-encoded sRGB channel to linear light.
fn srgb_decode(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// UI-613 / UI-626: the three CSS shadows of the glass token, in source order.
fn glass_shadows(mut e: El, dark: bool) -> El {
    if dark {
        // `0 0 0 0.5px #000` (offsets and blur 0, spread 0.5).
        e = e.box_shadow(Shadow {
            x: 0.0,
            y: 0.0,
            blur: 0.0,
            spread: 0.5,
            color: Color::BLACK,
            inset: false,
        });
        e = e.box_shadow(Shadow {
            x: 0.0,
            y: 0.5,
            blur: 1.0,
            spread: 0.0,
            color: Color::BLACK.alpha(0.45),
            inset: false,
        });
        e = e.box_shadow(Shadow {
            x: 0.0,
            y: 1.0,
            blur: 2.0,
            spread: 0.0,
            color: Color::BLACK.alpha(0.35),
            inset: false,
        });
        e.box_shadow(Shadow {
            x: 0.0,
            y: 0.5,
            blur: 0.0,
            spread: 0.0,
            color: Color::WHITE.alpha(0.14),
            inset: true,
        })
    } else {
        e = e.box_shadow(Shadow {
            x: 0.0,
            y: 0.5,
            blur: 1.0,
            spread: 0.0,
            color: Color::BLACK.alpha(0.12),
            inset: false,
        });
        e = e.box_shadow(Shadow {
            x: 0.0,
            y: 1.0,
            blur: 2.0,
            spread: 0.0,
            color: Color::BLACK.alpha(0.08),
            inset: false,
        });
        e.box_shadow(Shadow {
            x: 0.0,
            y: 0.5,
            blur: 0.0,
            spread: 0.0,
            color: Color::WHITE.alpha(0.65),
            inset: true,
        })
    }
}

/// UI-614: the zoom capsule. One glass pill holds two flat segments; the pill clips and owns the glass.
fn zoom_capsule<'a>(lb: &'a Lb<'a, DemoApp>, cx: &mut Cx<DemoApp>, t: Tokens, dark: bool) -> El {
    let mut capsule = row()
        .key(KEY_CAPSULE)
        .size(CAPSULE_W, CAPSULE_H)
        .radius(CAPSULE_H / 2.0)
        .clip_rounded(CAPSULE_H / 2.0)
        .fill(t.glass_fill)
        .border(1.0, t.glass_border)
        // The 1 px border is part of the 74 × 36 box (UI-614); the segments live in the 72 × 34 content box.
        .border_layout();
    capsule = glass_backdrop(capsule);
    capsule = glass_shadows(capsule, dark);

    let out = parts::zoom_out(lb)
        .label("Zoom out")
        .child(icon(IconKind::ZoomOut, 16.0, t.glass_icon).key(KEY_ZOOM_OUT_ICON))
        .style(segment_style(t, dark, false, "Zoom out"))
        .build(cx);
    let in_ = parts::zoom_in(lb)
        .label("Zoom in")
        .child(icon(IconKind::ZoomIn, 16.0, t.glass_icon).key(KEY_ZOOM_IN_ICON))
        .style(segment_style(t, dark, true, "Zoom in"))
        .build(cx);

    capsule.child(out).child(in_)
}

/// UI-614: a flat capsule segment, 36 × 34, no glass of its own, an inset keyboard ring and (on the
/// follow-up segment) the hairline divider.
fn segment_style(
    t: Tokens,
    dark: bool,
    divider: bool,
    tooltip: &'static str,
) -> impl Fn(El, &ButtonState) -> El + 'static {
    let _ = dark;
    move |e: El, state: &ButtonState| {
        let mut e = e.size(SEGMENT_W, SEGMENT_H).center();
        if divider {
            // The hairline is structural (UI-614) and stays when the segment is disabled.
            e = e.child(
                el().key(KEY_DIVIDER)
                    .pin(Some(0.0), Some(DIVIDER_INSET), None, Some(DIVIDER_INSET))
                    .w(1.0)
                    .fill(t.divider),
            );
        }
        if state.disabled {
            // No hover/press overlay or tooltip on a disabled segment (UI-613/614).
            return e.opacity(0.3);
        }
        e = e
            // UI-614: the segment has no glass of its own; the tints are the background-image over the
            // pill's glass, and a press replaces the hover tint (see `glass_button`).
            .fill(Color::TRANSPARENT)
            .hover_fill(t.overlay_hover)
            .press_fill(t.overlay_press)
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            .press_motion(Anim::INSTANT, Anim::INSTANT)
            // UI-614: the pill clips outset rings, so the segment draws a 2 px inset ring (offset -2).
            .focus_visible_within_ring(2.0, -2.0, t.focus_ring)
            .help(tooltip)
            .help_side(Side::Bottom);
        e
    }
}

/// Close (UI-306/307, UI-613): a named button with the 18 px X, tooltip "Close".
fn close_button<'a>(lb: &'a Lb<'a, DemoApp>, cx: &mut Cx<DemoApp>, t: Tokens, dark: bool) -> El {
    parts::close(lb)
        .label("Close")
        .child(icon(IconKind::X, 18.0, t.glass_icon).key(KEY_CLOSE_ICON))
        .style(move |e, state| {
            let e = glass_button(e, &t, dark, state.disabled);
            if state.disabled {
                e
            } else {
                e.help("Close").help_side(Side::Bottom)
            }
        })
        .build(cx)
}

/// UI-616 / AT-A04: the layout toggle. Icon = the current layout, name and tooltip = the target.
fn layout_toggle(snug: bool, t: Tokens, dark: bool, lb: &Lb<'_, DemoApp>) -> El {
    let label = if snug {
        "Switch to theater layout"
    } else {
        "Switch to peek layout"
    };
    let tooltip = if snug { "Theater" } else { "Peek" };
    let glyph = if snug {
        IconKind::GalleryHorizontal
    } else {
        IconKind::RectangleHorizontal
    };
    let key = keys::control(ControlId::LayoutToggle);
    // A registered control with a measured rect keeps a press on the toggle out of the pull/swipe
    // arbiter (GES-801) and gives hit testing its box, the same contract the library buttons use.
    lb.register_control(ControlId::LayoutToggle);
    lb.measure(key.clone());
    let press_key = key.clone();
    let e = el()
        .key(key)
        .role("button")
        .label(label)
        // `aria-pressed={snug}` (UI-307/AT-A04): Rune maps `checked` on a button to `aria-pressed`.
        .checked(snug)
        .focusable(true)
        .on_press_tx(move |s: &mut DemoApp, tx: &mut Tx| {
            // Chromium focuses a button it is clicked on, without a ring (UI-208); Space keeps the ring.
            if tx.press_point().is_some() {
                tx.focus(press_key.clone(), false);
            }
            activate_layout(s, tx);
        })
        .on_key(move |s: &mut DemoApp, ev: &KeyEvent, tx: &mut Tx| {
            // An HTML button activates on Return at key-down (and every repeat, UI-111); Rune presses
            // Space itself.
            if ev.key == Key::Enter {
                activate_layout(s, tx);
                true
            } else {
                false
            }
        })
        .child(icon(glyph, 16.0, t.glass_icon).key(KEY_LAYOUT_ICON));
    glass_button(e, &t, dark, false)
        .help(tooltip)
        .help_side(Side::Bottom)
}

/// UI-616 / AT-H11: flip snug ⇄ bleed, persist it, and make the commit instant so the keyed track swap has no
/// geometry animation. The skin's 250 ms crossfade and the track rebuild happen on the next build (D-SKIN /
/// D-VIEWER; see `docs/icr/D-CHROME.md` D-CHROME-4).
fn activate_layout(s: &mut DemoApp, tx: &mut Tx) {
    // ICR D-CHROME-4: the toggle runs in a View Transition (`app::poll` applies it): the first frame after the
    // click captures the outgoing frame, the new layout and the UI-710 crossfade start at the next one
    // (UI-710-layout-toggle on ramka.dev: `::view-transition-new(root)` at p = 0 one frame after the capture).
    // Reduced motion flips at once (`lightbox-chrome.tsx:359`).
    let reduced = s.lb.published_pass().env.reduced_motion;
    if reduced {
        let now = s.lb.input_now(tx);
        s.skin
            .toggle_layout(&mut s.prefs, reduced, Vec::new(), now, tx);
        return;
    }
    if s.skin.pending_layout.is_none() {
        let ghost = crate::gallery::viewer::ghost_frame(s);
        s.skin.pending_layout = Some((ghost, false));
    }
    tx.wake_after(std::time::Duration::ZERO);
}

/// UI-617: Base UI's tooltip look on Rune's help overlay.
fn tooltip_look(t: &Tokens) -> HelpLook {
    HelpLook::system(false)
        .fill(t.tooltip_bg)
        .ink(t.tooltip_text)
        .ring(0.0, Color::TRANSPARENT)
        .radius(8.0)
        .padding(12.0, 6.0)
        .font(TextStyle::new(12.0, 400.0).lh(16.0))
        .max_width(Some(320.0))
        // Base UI's `sideOffset: 4` places the popup box 4 px from the control and lets its rotated
        // square overlap that gap; Rune measures the gap to the arrow's tip, so -1 + the 5 px arrow puts
        // the box at +4 and the tip 1 px above the control edge, as the source's diamond does.
        .gap(-1.0)
        .delay(TOOLTIP_DELAY_S)
        .skip_delay(TOOLTIP_SKIP_S)
        .fade(TOOLTIP_FADE_S, TOOLTIP_FADE_S, 0.95)
        .side(Side::Bottom)
        // Base UI's trigger opens on hover and on focus; the spec marks focus display [VERIFY-LIVE].
        .on_focus(true)
        // Base UI rotates a 10 × 10 square by 45°; Rune's arrow is a triangle of this height (5 px, base 10),
        // the closest built-in shape (docs/icr/D-CHROME.md D-CHROME-2).
        .arrow(5.0)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]

    use ramka::LightboxState;
    use ramka::core::{ControlsView, ViewState};
    use rune::{Cx, El, Env, Runtime, el};

    use crate::app::{DemoApp, Images};
    use crate::fixtures::{FixtureKind, fixture};
    use crate::gallery::skin::{Prefs, Skin, SlidesLayout};
    use crate::theme::tokens;

    use super::*;

    fn rest_controls() -> ControlsView {
        ControlsView {
            zoom_out_disabled: true,
            ..ControlsView::default()
        }
    }

    fn view_state(controls: ControlsView) -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            item_count: 14,
            counter: (1, 14),
            controls,
            ..ViewState::default()
        }
    }

    fn app(view: ViewState) -> DemoApp {
        let mut fixture = fixture(FixtureKind::Home);
        fixture.item_count = 14;
        let prefs = Prefs::default();
        DemoApp {
            lb: LightboxState::for_test(view),
            skin: Skin::at_rest(&fixture, &prefs),
            fixture,
            images: Images::default(),
            prefs,
        }
    }

    fn view(s: &DemoApp, cx: &mut Cx<DemoApp>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut DemoApp| &mut s.lb, cx);
        let chrome = top_chrome(s, &lb, cx);
        lb.finish(cx);
        el().key("root").w_full().h_full().child(chrome)
    }

    fn rt_at(width: f32, height: f32, dark: bool, view_state: ViewState) -> Runtime<DemoApp> {
        let mut rt = Runtime::new(app(view_state), view, (width, height), Env::new(dark, 1.0));
        rt.check_live_only(false);
        rt.frame(0.0);
        rt
    }

    fn rt(width: f32) -> Runtime<DemoApp> {
        rt_at(width, 720.0, false, view_state(rest_controls()))
    }

    fn rect(rt: &Runtime<DemoApp>, key: &str) -> [f32; 4] {
        rt.presented(key)
            .unwrap_or_else(|| panic!("{key} missing"))
            .0
    }

    fn info(rt: &Runtime<DemoApp>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{key} missing"))
    }

    fn a11y_node(rt: &Runtime<DemoApp>, key: &str) -> String {
        let json = rt.accessibility_json().to_string();
        let needle = format!("\"key\":\"{key}\"");
        let at = json
            .find(&needle)
            .unwrap_or_else(|| panic!("{key} missing from the a11y tree: {json}"));
        let start = json[..at].rfind('{').expect("node object start");
        let mut end = (start + 400).min(json.len());
        while !json.is_char_boundary(end) {
            end -= 1;
        }
        json[start..end].to_owned()
    }

    /// UI-612/UI-630: 1280 × 720 top row at the inline-end edge, 162 px wide, 36 px tall, 8 px gaps, and the
    /// exact Close / capsule / toggle boxes.
    #[test]
    fn ui_612_row_geometry_at_1280() {
        let rt = rt(1280.0);
        assert_eq!(rect(&rt, KEY_ROW), [1106.0, 12.0, 162.0, 36.0]);
        assert_eq!(
            rect(&rt, &keys::control(ControlId::LayoutToggle)),
            [1106.0, 12.0, 36.0, 36.0]
        );
        assert_eq!(rect(&rt, KEY_CAPSULE), [1150.0, 12.0, 74.0, 36.0]);
        assert_eq!(
            rect(&rt, &keys::control(ControlId::Close)),
            [1232.0, 12.0, 36.0, 36.0]
        );
    }

    /// UI-612/UI-630 at 412: no capsule or toggle, only the 36 px Close at the inline-end edge.
    #[test]
    fn ui_612_mobile_row_is_close_only() {
        let rt = rt_at(412.0, 839.0, false, view_state(rest_controls()));
        assert_eq!(rect(&rt, KEY_ROW), [364.0, 12.0, 36.0, 36.0]);
        assert_eq!(
            rect(&rt, &keys::control(ControlId::Close)),
            [364.0, 12.0, 36.0, 36.0]
        );
        assert!(rt.find(KEY_CAPSULE).is_none(), "capsule is md-only");
        assert!(rt.find(&keys::control(ControlId::LayoutToggle)).is_none());
        assert!(rt.find(&keys::control(ControlId::ZoomIn)).is_none());
        assert!(rt.find(&keys::control(ControlId::ZoomOut)).is_none());
    }

    fn view_rtl(s: &DemoApp, cx: &mut Cx<DemoApp>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut DemoApp| &mut s.lb, cx);
        let chrome = top_chrome(s, &lb, cx);
        lb.finish(cx);
        el().key("root")
            .w_full()
            .h_full()
            .dir(rune::Direction::Rtl)
            .child(chrome)
    }

    /// UI-612/UI-630: 767 px is < md (Close only), 768 px is md (all three); the gallery options can turn
    /// the toggle and the capsule off independently.
    #[test]
    fn ui_612_breakpoint_and_gallery_options() {
        let rt = rt_at(767.0, 720.0, false, view_state(rest_controls()));
        assert!(rt.find(KEY_CAPSULE).is_none());
        assert!(rt.find(&keys::control(ControlId::LayoutToggle)).is_none());
        assert_eq!(
            rect(&rt, &keys::control(ControlId::Close)),
            [719.0, 12.0, 36.0, 36.0]
        );

        let rt = rt_at(768.0, 720.0, false, view_state(rest_controls()));
        assert!(rt.find(KEY_CAPSULE).is_some());
        assert_eq!(rect(&rt, KEY_ROW), [594.0, 12.0, 162.0, 36.0]);

        let mut state = app(view_state(rest_controls()));
        state.fixture.gallery.layout_toggle = false;
        state.fixture.gallery.zoom_controls = false;
        let mut rt = Runtime::new(state, view, (1280.0, 720.0), Env::new(false, 1.0));
        rt.check_live_only(false);
        rt.frame(0.0);
        assert!(rt.find(KEY_CAPSULE).is_none());
        assert!(rt.find(&keys::control(ControlId::LayoutToggle)).is_none());
        assert_eq!(rect(&rt, KEY_ROW), [1232.0, 12.0, 36.0, 36.0]);
    }

    /// UI-612/RTL-001: `end-3` is the inline-end edge. Under RTL the row sits 12 px from the left, the
    /// children run right to left (Close leftmost) and the Zoom-in segment's inline-start divider is on its
    /// right edge.
    #[test]
    fn ui_612_row_mirrors_in_rtl() {
        let mut rt = Runtime::new(
            app(view_state(rest_controls())),
            view_rtl,
            (1280.0, 720.0),
            Env::new(false, 1.0),
        );
        rt.check_live_only(false);
        rt.frame(0.0);

        assert_eq!(rect(&rt, KEY_ROW), [12.0, 12.0, 162.0, 36.0]);
        assert_eq!(
            rect(&rt, &keys::control(ControlId::Close)),
            [12.0, 12.0, 36.0, 36.0]
        );
        assert_eq!(
            rect(&rt, &keys::control(ControlId::LayoutToggle)),
            [138.0, 12.0, 36.0, 36.0]
        );
        assert_eq!(rect(&rt, KEY_CAPSULE), [56.0, 12.0, 74.0, 36.0]);
        // The capsule's row mirrors too: Zoom out (first child) is on the right.
        assert_eq!(
            rect(&rt, &keys::control(ControlId::ZoomOut)),
            [93.0, 13.0, 36.0, 34.0]
        );
        assert_eq!(
            rect(&rt, &keys::control(ControlId::ZoomIn)),
            [57.0, 13.0, 36.0, 34.0]
        );
        // `start-0` on the Zoom-in segment is its right edge under RTL.
        let divider = rect(&rt, KEY_DIVIDER);
        assert_eq!(divider[0], 92.0);
        assert!((divider[1] - (13.0 + 7.48)).abs() <= 0.01);
        assert!((divider[3] - 19.04).abs() <= 0.01);
    }
    /// UI-614/Appendix A3: the two 36 × 34 segments inside the 1 px border and the 1 px divider inset by 22 %.
    #[test]
    fn ui_614_capsule_segments_and_divider() {
        let rt = rt(1280.0);
        assert_eq!(
            rect(&rt, &keys::control(ControlId::ZoomOut)),
            [1151.0, 13.0, 36.0, 34.0]
        );
        assert_eq!(
            rect(&rt, &keys::control(ControlId::ZoomIn)),
            [1187.0, 13.0, 36.0, 34.0]
        );
        let divider = rect(&rt, KEY_DIVIDER);
        // Rune lays out in device-snapped points: 22 % of 34 px lands on 1/64 pt.
        let expected = [1187.0, 13.0 + 7.48, 1.0, 19.04];
        for (got, want) in divider.iter().zip(expected) {
            assert!(
                (got - want).abs() <= 0.01,
                "divider {divider:?} != {expected:?}"
            );
        }
    }

    /// UI-612/UI-630: Close is rightmost in LTR; toggle before capsule before Close.
    #[test]
    fn ui_612_child_order_is_toggle_capsule_close() {
        let rt = rt(1280.0);
        let toggle = rect(&rt, &keys::control(ControlId::LayoutToggle));
        let capsule = rect(&rt, KEY_CAPSULE);
        let close = rect(&rt, &keys::control(ControlId::Close));
        assert!(toggle[0] < capsule[0], "toggle before capsule");
        assert!(capsule[0] < close[0], "capsule before Close");
        // Rightmost edge: 12 px inset.
        assert_eq!(close[0] + close[2], 1268.0);
    }

    /// UI-613/UI-626: the glass token's fill, border, radius and blur, light and dark.
    #[test]
    fn ui_613_glass_token_light_and_dark() {
        let rt = rt(1280.0);
        let close = info(&rt, &keys::control(ControlId::Close));
        let light = tokens(false);
        assert_eq!(close.fill, light.glass_fill);
        assert_eq!(close.border_color, Some(light.glass_border));
        assert_eq!(close.radius, 18.0);
        assert_eq!(
            close.backdrop_blur, 0.0,
            "the glass compositor filters the backdrop"
        );
        assert!(
            rt.effect_slots().any(|e| e.mark == crate::glass::GLASS_MARK
                && e.rect[2..] == [36.0 * e.scale, 36.0 * e.scale]),
            "the Close button is a glass backdrop slot"
        );
        assert_eq!(close.rect[2..], [36.0, 36.0]);

        let rt = rt_at(1280.0, 720.0, true, view_state(rest_controls()));
        let close = info(&rt, &keys::control(ControlId::Close));
        let dark = tokens(true);
        assert_eq!(close.fill, dark.glass_fill);
        assert_eq!(close.border_color, Some(dark.glass_border));
    }

    /// UI-613/AT-H08: disabled controls are 30 % opaque (Zoom out at rest), enabled ones are not; disabled
    /// controls are out of the Tab order.
    #[test]
    fn ui_613_disabled_controls_are_dimmed() {
        let rt = rt(1280.0);
        let out = info(&rt, &keys::control(ControlId::ZoomOut));
        assert_eq!(out.opacity, 0.3);
        assert!(!out.focusable);
        let in_ = info(&rt, &keys::control(ControlId::ZoomIn));
        assert_eq!(in_.opacity, 1.0);
        assert!(in_.focusable);
    }

    /// UI-613/AT-H08: the hover tint is 5 % black (8 % white in dark) painted over the fill, and the pressed
    /// rule (9 % / 12 %) *replaces* it rather than stacking on it, as Tailwind orders `active` after `hover`.
    #[test]
    fn ui_613_hover_and_press_composites() {
        let light = tokens(false);
        let hover = composite(light.overlay_hover, light.glass_fill);
        // 1 − (1 − 0.55)(1 − 0.05).
        assert!((hover.a - 0.5725).abs() <= 1e-6, "{hover:?}");
        // sRGB 0.95 white over 0.55 white: the encoded result is 0.95, decoded back into linear light.
        assert!((hover.r - 0.812_704_7).abs() <= 1e-5, "{hover:?}");
        assert_eq!(hover.r, hover.g);
        assert_eq!(hover.g, hover.b);

        let press = composite(light.overlay_press, light.glass_fill);
        assert!((press.a - 0.5905).abs() <= 1e-6, "{press:?}");
        let stacked = composite(light.overlay_press, hover);
        assert!(
            (stacked.a - press.a).abs() > 1e-3,
            "press must replace hover: {press:?} / {stacked:?}"
        );
        assert!((stacked.a - 0.611).abs() <= 1e-4, "{stacked:?}");

        let dark = tokens(true);
        let hover = composite(dark.overlay_hover, dark.glass_fill);
        // 1 − (1 − 0.45)(1 − 0.08).
        assert!((hover.a - 0.494).abs() <= 1e-6, "{hover:?}");
        let press = composite(dark.overlay_press, dark.glass_fill);
        // 1 − (1 − 0.45)(1 − 0.12).
        assert!((press.a - 0.516).abs() <= 1e-6, "{press:?}");
    }

    /// UI-615/UI-630: the icons are the source sizes, 18 for the X and 16 for the rest, centred in their boxes.
    #[test]
    fn ui_615_icons_are_centred_at_their_rendered_sizes() {
        let rt = rt(1280.0);
        let close = rect(&rt, &keys::control(ControlId::Close));
        let x = rect(&rt, KEY_CLOSE_ICON);
        assert_eq!(x[2..], [18.0, 18.0]);
        assert_eq!(
            [x[0] + x[2] / 2.0, x[1] + x[3] / 2.0],
            [close[0] + 18.0, close[1] + 18.0]
        );

        let zin = rect(&rt, &keys::control(ControlId::ZoomIn));
        let glyph = rect(&rt, KEY_ZOOM_IN_ICON);
        assert_eq!(glyph[2..], [16.0, 16.0]);
        assert_eq!(
            [glyph[0] + glyph[2] / 2.0, glyph[1] + glyph[3] / 2.0],
            [zin[0] + 18.0, zin[1] + 17.0]
        );
        assert_eq!(rect(&rt, KEY_LAYOUT_ICON)[2..], [16.0, 16.0]);
    }

    /// UI-614/AT-B02: at 6× the Zoom-in segment is disabled (30 %) but the structural divider stays.
    #[test]
    fn ui_614_divider_stays_when_zoom_in_disables() {
        let rt = rt_at(
            1280.0,
            720.0,
            false,
            view_state(ControlsView {
                zoom_in_disabled: true,
                zoom_out_disabled: false,
                ..ControlsView::default()
            }),
        );
        assert_eq!(info(&rt, &keys::control(ControlId::ZoomIn)).opacity, 0.3);
        assert!(rt.find(KEY_DIVIDER).is_some(), "the divider is structural");
        assert_eq!(info(&rt, &keys::control(ControlId::ZoomOut)).opacity, 1.0);
    }
    /// GES-801/AT-F02: the row registers every control (the toggle included) with its measured rect, and
    /// Tab walks the enabled controls in tree order: toggle → Zoom in (Zoom out is disabled) → Close.
    #[test]
    fn chrome_registers_controls_and_tab_order() {
        let mut rt = rt(1280.0);
        {
            let pass = rt.state.lb.published_pass();
            for control in [
                ControlId::LayoutToggle,
                ControlId::ZoomOut,
                ControlId::ZoomIn,
                ControlId::Close,
            ] {
                assert!(pass.controls.contains(&control), "{control:?}");
                assert!(
                    pass.measure_keys.contains(&keys::control(control)),
                    "{control:?} rect"
                );
            }
        }

        let start = keys::control(ControlId::LayoutToggle);
        rt.update(|_, tx| tx.focus(start, true));
        rt.frame(0.0);
        for (next, name) in [
            (keys::control(ControlId::ZoomIn), "Zoom in"),
            (keys::control(ControlId::Close), "Close"),
        ] {
            rt.key(rune::KeyEvent {
                key: Key::Tab,
                mods: rune::Mods::default(),
            });
            rt.frame(0.0);
            assert_eq!(rt.presented_focus_key(), Some(next.as_str()), "{name} next");
        }
    }
    /// UI-307/AT-A04: the toggle is a pressed button whose name describes the target layout.
    #[test]
    fn ui_616_layout_toggle_initial_state() {
        let rt = rt(1280.0);
        let key = keys::control(ControlId::LayoutToggle);
        let toggle = info(&rt, &key);
        assert_eq!(toggle.role, "button");
        assert_eq!(toggle.label.as_deref(), Some("Switch to theater layout"));
        assert_eq!(toggle.rect[2..], [36.0, 36.0]);
        let node = a11y_node(&rt, &key);
        assert!(node.contains("\"role\":\"button\""), "{node}");
        assert!(
            node.contains("\"name\":\"Switch to theater layout\""),
            "{node}"
        );
        // `aria-pressed={snug}` (Rune reports a button's pressed state as checked/unchecked).
        assert!(node.contains("\"checked\""), "{node}");
        assert!(!node.contains("\"unchecked\""), "{node}");
        // UI-617: the tooltip names the target layout.
        assert!(node.contains("\"description\":\"Theater\""), "{node}");
        assert!(rt.find(KEY_LAYOUT_ICON).is_some());
    }

    /// UI-616/AT-H11: activating the toggle flips and persists the preference; the icon/name follow the new
    /// state on the next build.
    #[test]
    fn ui_616_layout_toggle_flips_and_persists() {
        let mut rt = rt(1280.0);
        rt.poll = Some(crate::app::poll);
        let (x, y) = rt.find(&keys::control(ControlId::LayoutToggle)).unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        // The toggle's View Transition: the capture frame, then the update.
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(rt.state.prefs.slides_layout, SlidesLayout::Bleed);
        assert_eq!(
            info(&rt, &keys::control(ControlId::LayoutToggle))
                .label
                .as_deref(),
            Some("Switch to peek layout")
        );
        let node = a11y_node(&rt, &keys::control(ControlId::LayoutToggle));
        assert!(
            node.contains("\"name\":\"Switch to peek layout\""),
            "{node}"
        );
        assert!(node.contains("\"unchecked\""), "{node}");
        assert!(node.contains("\"description\":\"Peek\""), "{node}");
    }

    /// UI-617/AT-H10: tooltips wait 600 ms, appear below the control, keep the warm window across siblings
    /// and never show for disabled controls.
    #[test]
    fn ui_617_tooltip_delay_warm_window_and_side() {
        let mut rt = rt(1280.0);
        let close = rect(&rt, &keys::control(ControlId::Close));
        let (cx, cy) = (close[0] + 18.0, close[1] + 18.0);
        rt.pointer_move(cx, cy);
        // ~592 ms: still waiting.
        for _ in 0..71 {
            rt.frame(1.0 / 120.0);
        }
        assert!(rt.help_tooltip().is_none(), "a tooltip before 600 ms");
        // 600 ms: "Close" below the control.
        for _ in 0..2 {
            rt.frame(1.0 / 120.0);
        }
        let (text, tip) = rt.help_tooltip().expect("tooltip at 600 ms");
        assert_eq!(text, "Close");

        // Below the control, 4 px clear (the 4 px viewport margin shifts a Close tooltip 2.5 px because
        // the control sits 12 px from the edge; centring is asserted on a control away from the edge).
        assert!(
            tip[1] >= close[1] + close[3] + 4.0,
            "below the control: {tip:?}"
        );
        assert!(
            tip[1] <= close[1] + close[3] + 10.0,
            "4 px gap + arrow: {tip:?}"
        );
        assert!(
            (tip[0] + tip[2] / 2.0 - cx).abs() <= 3.0,
            "centred: {tip:?}"
        );

        // Move to Zoom in: the provider's warm window opens it at once.
        let zin = rect(&rt, &keys::control(ControlId::ZoomIn));
        rt.pointer_move(zin[0] + 18.0, zin[1] + 17.0);
        rt.frame(1.0 / 120.0);
        rt.frame(1.0 / 120.0);
        let (text, tip) = rt.help_tooltip().expect("warm-window tooltip");
        assert_eq!(text, "Zoom in");
        assert!(
            (tip[0] + tip[2] / 2.0 - (zin[0] + 18.0)).abs() <= 1.0,
            "centred on Zoom in: {tip:?}"
        );

        // Leaving hides it after the 150 ms exit.
        rt.pointer_move(2.0, 600.0);
        rt.frame(1.0 / 120.0);
        for _ in 0..20 {
            rt.frame(1.0 / 120.0);
        }
        assert!(rt.help_tooltip().is_none(), "tooltip after leaving");
    }

    /// UI-613/AT-H10: a disabled control (Zoom out at rest) has no help text and never opens a tooltip.
    #[test]
    fn ui_617_disabled_controls_have_no_tooltip() {
        let mut rt = rt(1280.0);
        let out = rect(&rt, &keys::control(ControlId::ZoomOut));
        rt.pointer_move(out[0] + 18.0, out[1] + 17.0);
        for _ in 0..120 {
            rt.frame(1.0 / 120.0);
        }
        assert!(rt.help_tooltip().is_none());
    }

    /// UI-617: the popup's height is the 16 px line plus 6 px padding either side (+ the 5 px arrow when Rune
    /// includes it in the rect).
    #[test]
    fn ui_617_tooltip_box_metrics() {
        let mut rt = rt(1280.0);
        let close = rect(&rt, &keys::control(ControlId::Close));
        rt.pointer_move(close[0] + 18.0, close[1] + 18.0);
        for _ in 0..80 {
            rt.frame(1.0 / 120.0);
        }
        let (text, tip) = rt.help_tooltip().expect("tooltip");
        assert_eq!(text, "Close");
        assert!(
            (28.0..=33.0).contains(&tip[3]),
            "16 px line + 12 px padding: {tip:?}"
        );
    }

    /// UI-613/UI-208: a pointer press focuses the control without a ring; keyboard focus draws the ring.
    #[test]
    fn ui_208_pointer_focus_has_no_ring_and_keyboard_focus_does() {
        let mut pointer_rt = rt(1280.0);
        let close = rect(&pointer_rt, &keys::control(ControlId::Close));
        pointer_rt.pointer_down(close[0] + 18.0, close[1] + 18.0);
        pointer_rt.pointer_up(close[0] + 18.0, close[1] + 18.0);
        pointer_rt.frame(0.0);
        assert_eq!(pointer_rt.presented_focus_key(), Some("ramka/close"));
        assert!(!info(&pointer_rt, &keys::control(ControlId::Close)).focus_visible);

        let mut rt = rt(1280.0);
        rt.update(|_, tx| tx.focus(keys::control(ControlId::Close), true));
        rt.frame(0.0);
        assert!(info(&rt, &keys::control(ControlId::Close)).focus_visible);
    }
}
