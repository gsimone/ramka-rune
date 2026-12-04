//! Owned morph flight renderer (RUNE-NOTES §7.5 B, PLAN §3.3): renders `ViewState.morph.flight`
//! (`FlightFrame`: clip rect + per-corner radii, old/new endpoint images or decor at content scale `k`,
//! crossfade "old at 1 under new at e"), committed per frame with `instant_changes`; hides endpoints via
//! `ItemView.hidden_for_morph` / `TriggerView.opacity`. Uses `PassRegistry.trigger_visuals/item_visuals`.
//! Owner: **I-FLIGHT**. Called by the Layer part (`parts::portal`) as the sibling after `ramka/layer`.
//!
//! # Recipe (SPIKES S5, option B)
//!
//! - `ramka/flight` is the clip box at `FlightFrame.clip` (viewport coords; the portal host is the unpadded
//!   full window at the origin), clipped with per-corner radii (`clip_corners`). Rune has circular corners
//!   only, so each corner's elliptical `(h, v)` radius is drawn as the circle `√(h·v)` (DEVIATIONS.md, R4).
//! - `ramka/flight-old` / `ramka/flight-new` are the endpoint re-renders at `FlightImage.rect` relative to the
//!   clip box, at `FlightImage.opacity` (core already folds MOR-034's `plus-lighter` crossfade into "old at 1
//!   under new at e").
//! - The view is rebuilt every frame while a flight runs (`LightboxState::poll` reports it), and the subtree
//!   carries `instant_changes()` + `transition(Transition::none())`, so every rect, radius and opacity lands
//!   exactly at the sampled value with no Rune spring or presence fade (S5).
//! - The flight sits outside `ramka/layer`, so the layer's root-crossfade opacity and Content's skin fade do not
//!   dim it (MOR-030: snapshots exclude ancestor effects). It carries no handlers: input passes through.
//! - Image endpoints are drawn `object-fit: cover` into the endpoint rect (the trigger tile's and the media's
//!   own fit); under a crossfade the rect is the clip itself (`object-fit: fill` of the snapshot, MOR-034) and
//!   the content is stretched with it, as the browser's snapshot is.

use ramka_core::{FlightFrame, FlightImage, FlightSource, Rect, Size};
use rune::{Cx, El, Pixels, SurfaceFit, Transition, el};

use crate::ctx::Lb;
use crate::keys;

/// The `ramka/flight` element (empty, non-hit-testable when no morph runs).
pub fn flight<'a, S: 'static>(lb: &'a Lb<'a, S>, cx: &mut Cx<S>) -> El {
    let _ = cx;
    let view = lb.view();
    let Some(frame) = view.morph.flight else {
        return el()
            .key(keys::flight())
            .absolute(0.0, 0.0)
            .size(0.0, 0.0)
            .instant_changes()
            .transition(Transition::none());
    };
    render(lb, &frame)
}

/// Per-corner circular radius standing in for the elliptical `(h, v)` pair (R4).
fn corner(h: f64, v: f64) -> f32 {
    if h <= 0.0 || v <= 0.0 {
        0.0
    } else {
        (h * v).sqrt() as f32
    }
}

fn render<S: 'static>(lb: &Lb<'_, S>, frame: &FlightFrame) -> El {
    let clip = frame.clip;
    let radii = [0, 1, 2, 3].map(|i| corner(frame.radii_h[i], frame.radii_v[i]));
    let mut host = el()
        .key(keys::flight())
        .absolute(clip.left as f32, clip.top as f32)
        .size(clip.width as f32, clip.height as f32)
        .corners(radii)
        .clip_corners(radii)
        .a11y_hidden()
        .instant_changes()
        .transition(Transition::none())
        .pixel_snap(false);
    if let Some(old) = frame.old {
        host = host.child(endpoint(lb, &old, clip, keys::flight_old()));
    }
    if let Some(new) = frame.new {
        host = host.child(endpoint(lb, &new, clip, keys::flight_new()));
    }
    host
}

/// One endpoint re-render at `img.rect` (relative to the clip box).
fn endpoint<S: 'static>(lb: &Lb<'_, S>, img: &FlightImage, clip: Rect, key: &str) -> El {
    let r = img.rect;
    let mut e = el()
        .key(key)
        .absolute((r.left - clip.left) as f32, (r.top - clip.top) as f32)
        .size(r.width as f32, r.height as f32)
        .opacity(img.opacity as f32)
        .instant_changes()
        .transition(Transition::none())
        .pixel_snap(false);
    let pass = lb.st.published.borrow();
    match img.source {
        FlightSource::Trigger(id) => {
            if let Some(v) = pass.trigger_visuals.iter().find(|v| v.id == id) {
                if let Some((pixels, natural)) = &v.image {
                    e = e.child(cover(pixels, *natural, r.size()));
                }
                if let Some(decor) = v.decor {
                    e = e.child(
                        el().absolute(0.0, 0.0)
                            .w_full()
                            .h_full()
                            .child(decor(img.content_scale as f32, 1.0)),
                    );
                }
            }
        }
        FlightSource::Item(index) => {
            if let Some(v) = pass.item_visuals.iter().find(|v| v.index == index) {
                if let Some((pixels, natural)) = &v.image {
                    e = e.child(cover(pixels, *natural, r.size()));
                } else if let Some(pixels) = &v.placeholder {
                    e = e.child(
                        el().absolute(0.0, 0.0)
                            .w_full()
                            .h_full()
                            .pixels_fit(pixels, SurfaceFit::Fill),
                    );
                }
            }
        }
    }
    e
}

/// `object-fit: cover` of an image with intrinsic size `natural` into a `size` box (centred crop).
pub(crate) fn cover(pixels: &Pixels, natural: Size, size: Size) -> El {
    let (bw, bh) = (size.width, size.height);
    let (nw, nh) = (natural.width, natural.height);
    if nw <= 0.0 || nh <= 0.0 || bw <= 0.0 || bh <= 0.0 {
        return el()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .pixels_fit(pixels, SurfaceFit::Fill);
    }
    let k = if bw / nw > bh / nh { bw / nw } else { bh / nh };
    let (w, h) = (nw * k, nh * k);
    el().absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .clip_soft(0.0)
        .child(
            el().absolute(((bw - w) / 2.0) as f32, ((bh - h) / 2.0) as f32)
                .size(w as f32, h as f32)
                .pixels_fit(pixels, SurfaceFit::Fill),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LightboxState;
    use crate::parts::layer;
    use ramka_core::{FlightImage, MorphView, ViewState};
    use rune::{Env, Runtime};

    struct App {
        lb: LightboxState,
    }

    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
        let layer = layer(&lb).build(cx);
        lb.finish(cx);
        el().key("root").w_full().h_full().child(layer)
    }

    fn frame(x: f64, e: f64) -> FlightFrame {
        FlightFrame {
            clip: Rect::new(x, 50.0, 200.0, 100.0),
            radii_h: [8.0, 8.0, 0.0, 4.0],
            radii_v: [8.0, 2.0, 0.0, 4.0],
            old: Some(FlightImage {
                source: FlightSource::Trigger(ramka_core::TriggerId(0)),
                rect: Rect::new(x - 20.0, 40.0, 240.0, 120.0),
                opacity: 1.0,
                content_scale: 1.2,
            }),
            new: Some(FlightImage {
                source: FlightSource::Item(0),
                rect: Rect::new(x, 50.0, 200.0, 100.0),
                opacity: e,
                content_scale: 1.0,
            }),
        }
    }

    fn state(f: FlightFrame) -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            morph: MorphView {
                flight: Some(f),
                ..MorphView::default()
            },
            ..ViewState::default()
        }
    }

    #[test]
    fn mor_021_flight_lands_exactly_on_each_sample_s5() {
        let mut rt = Runtime::new(
            App {
                lb: LightboxState::for_test(state(frame(10.0, 0.25))),
            },
            view,
            (800.0, 600.0),
            Env::new(false, 1.0),
        );
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(
            rt.presented(keys::flight()).unwrap(),
            ([10.0, 50.0, 200.0, 100.0], 1.0)
        );
        assert_eq!(
            rt.presented(keys::flight_old()).unwrap().0,
            [-10.0, 40.0, 240.0, 120.0]
        );
        let (r, o) = rt.presented(keys::flight_new()).unwrap();
        assert_eq!(r, [10.0, 50.0, 200.0, 100.0]);
        assert!((o - 0.25).abs() < 1e-6);
        let info = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(keys::flight()))
            .unwrap();
        assert!((info.radius - 8.0).abs() < 1e-4, "{}", info.radius);
        // Next sample: the flight moves with no spring and no presence fade.
        rt.update(|s, _| s.lb.fallback_view = state(frame(300.0, 0.75)));
        rt.frame(1.0 / 120.0);
        assert_eq!(
            rt.presented(keys::flight()).unwrap(),
            ([300.0, 50.0, 200.0, 100.0], 1.0)
        );
        let (_, o) = rt.presented(keys::flight_new()).unwrap();
        assert!((o - 0.75).abs() < 1e-6);
    }

    #[test]
    fn corner_is_the_geometric_mean_of_the_elliptical_pair() {
        assert_eq!(corner(8.0, 2.0), 4.0);
        assert_eq!(corner(0.0, 5.0), 0.0);
    }
}
