//! Media part (`L/lightbox-media.tsx`): fit box from metadata (MED-002; never from decode), image, placeholder
//! layer (PLH; `keys::placeholder(i)`), registers `ItemVisual` and measurement (morph target, radii).
//!
//! Spec: MED-002, 004, UI-610, 611. Owner: **B-SLIDES**. Key: `keys::media(i)`.
//!
//! Rune mapping:
//! - `width: min(100cqw, calc(100cqh * ratio)); aspect-ratio: w / h` (`L/lightbox-media.tsx:59-68`) resolves
//!   (MED-002) to [`ramka_core::media::fit_box`] against the enclosing Zoom host's content box, which the port
//!   reads from the previous pass (`keys::zoom_host(i)`, else `keys::item(i)`). The box is centred by the Zoom
//!   wrapper's flex centring (`parts::zoom`), never by this part.
//! - `display: grid; position: relative; isolation: isolate` + the fill rules (`:86-91`) → a plain box whose
//!   direct media child fills it exactly (MED-004). A `<img>`/`<video>`/`<canvas>` supplied by the consumer is
//!   `w_full().h_full()`; the port's [`Media::image`] pixels are drawn the same way (`SurfaceFit::Fill`; the box
//!   already has the media's aspect, so no crop and no letterbox, UI-611).
//! - No dims (`MED-003`): no fit box, the media takes its child's intrinsic size (`.w_fit().h_fit()`).
//! - Placeholder (`PLH-004`): a clipped full-box layer under the image with the source drawn at
//!   [`placeholder_draw_rect`] (cover + object-position), rastered from the pixels' own natural aspect
//!   (uniform scale, so device-px vs point units cancel). `ItemView.placeholder` decides visibility; the source
//!   pixels come from [`Media::placeholder`].
//! - Radius/clip: the demo clips at Media (`overflow-hidden rounded-lg`, UI-611); the port always clips to the
//!   box (radius from [`Media::radius`], 0 = hard edge).

use ramka_core::media::fit_box;
use ramka_core::placeholder::{ObjectFit, placeholder_draw_rect};
use ramka_core::types::{Rect, Size};
use rune::{Cx, El, Pixels, SurfaceFit};

use crate::ctx::{ItemVisual, Lb};
use crate::keys;

pub struct Media<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) index: usize,
    /// Intrinsic `(width, height)` px (MED-001).
    pub(crate) size: Option<(f32, f32)>,
    pub(crate) image: Option<Pixels>,
    pub(crate) placeholder: Option<Pixels>,
    pub(crate) radius: f32,
    pub(crate) children: Vec<El>,
    alt: Option<String>,
}

pub fn media<'a, S: 'static>(lb: &'a Lb<'a, S>, index: usize) -> Media<'a, S> {
    Media {
        lb,
        index,
        size: None,
        image: None,
        placeholder: None,
        radius: 0.0,
        children: Vec::new(),
        alt: None,
    }
}

impl<'a, S: 'static> Media<'a, S> {
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = Some((w, h));
        self
    }
    pub fn image(mut self, pixels: &Pixels) -> Self {
        self.image = Some(pixels.clone());
        self
    }
    pub fn placeholder(mut self, pixels: &Pixels) -> Self {
        self.placeholder = Some(pixels.clone());
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }
    /// Overlay children (e.g. the demo hairline).
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    /// The mediated image's `alt` (the reference's `<img alt>`, UI-611). `Some("")` marks it decorative.
    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.alt = Some(alt.into());
        self
    }

    /// Build without a `Cx`.
    ///
    /// `L/lightbox-media.tsx:262-311` (structural style + fit box), `:172-254` (image discovery: the port's
    /// [`Media::image`] is the discovered `<img>`), `PH:64-135` (placeholder layer).
    pub fn el(self) -> El {
        let item_view = self.lb.view().items.get(self.index);
        let item = item_view.cloned().unwrap_or_default();

        // MED-001: `hasFitBox = !!(width && height && width > 0 && height > 0)`.
        let dims = self.size.and_then(|(w, h)| {
            if w > 0.0 && h > 0.0 {
                Some(Size::new(f64::from(w), f64::from(h)))
            } else {
                None
            }
        });

        // An Item drops its children when it is not visible (ITM-003), so an unattached Media must not claim
        // the pass (no visual, no layout key) — the caller still built its element eagerly.
        let mounted = item_view.is_none_or(|item| item.visible);

        // The flight/placeholder read the discovered image + its intrinsic size.
        let image = match (&self.image, self.size) {
            (Some(pixels), Some((w, h))) if w > 0.0 && h > 0.0 => {
                Some((pixels.clone(), Size::new(f64::from(w), f64::from(h))))
            }
            _ => None,
        };
        if mounted {
            self.lb.register_item_visual(ItemVisual {
                index: self.index,
                image,
                placeholder: self.placeholder.clone(),
                radii: [f64::from(self.radius); 4],
            });
            // The morph destination box (`Measurements.items[].media` / `morph_target`).
            self.lb.measure(keys::media(self.index));
        }

        // MED-002: `mediaW = min(W, H·ratio)`, `mediaH = mediaW / ratio`, centred in the host content box.
        let box_size = dims.map(|dims| {
            let host = self
                .lb
                .layout(&keys::zoom_host(self.index))
                .or_else(|| self.lb.layout(&keys::item(self.index)));
            match host {
                Some(host) => {
                    let fitted = fit_box(Rect::from_xywh(host), dims);
                    Size::new(fitted.width, fitted.height)
                }
                // First pass / no host yet: the media's own intrinsic size (the settle run of the same frame
                // fills the host in, SPIKES S6).
                None => dims,
            }
        });

        let mut media = rune::el()
            .key(keys::media(self.index))
            .radius(self.radius)
            .clip_rounded(self.radius);
        match box_size {
            Some(size) => media = media.w(size.width as f32).h(size.height as f32),
            // MED-003: no fit box → the child's intrinsic size.
            None => media = media.w_fit().h_fit(),
        }

        // PLH-004: beneath the destination image, above everything behind the host, not hit-testable.
        if item.placeholder
            && let (Some(source), Some(size)) = (&self.placeholder, box_size)
        {
            let (natural_w, natural_h) = source.size();
            if natural_w > 0 && natural_h > 0 {
                let draw = placeholder_draw_rect(
                    Size::new(f64::from(natural_w), f64::from(natural_h)),
                    size,
                    ObjectFit::Cover,
                    "center",
                );
                media = media.child(
                    rune::el()
                        .key(keys::placeholder(self.index))
                        .absolute(0.0, 0.0)
                        .w_full()
                        .h_full()
                        // PLH-004: beneath the image and not hit-testable (ramka: `pointer-events: none`).
                        .inert()
                        .a11y_hidden()
                        .child(
                            rune::el()
                                .absolute(draw.left as f32, draw.top as f32)
                                .w(draw.width as f32)
                                .h(draw.height as f32)
                                .pixels(source),
                        ),
                );
            }
        }

        if let Some(pixels) = &self.image {
            let mut image = if box_size.is_some() {
                // MED-004: a direct media child fills the box exactly.
                rune::el()
                    .w_full()
                    .h_full()
                    .pixels_fit(pixels, SurfaceFit::Fill)
            } else {
                rune::el().pixels(pixels)
            };
            match self.alt.as_deref() {
                Some("") => image = image.a11y_hidden(),
                Some(alt) => image = image.role("img").label(alt),
                None => {}
            }
            media = media.child(image);
        }

        for child in self.children {
            media = media.child(child);
        }
        media
    }

    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = cx;
        self.el()
    }
}

#[cfg(test)]
mod tests {
    use ramka_core::{ItemView, ViewState};
    use rune::{Cx, El, Pixels};

    use super::super::slides::testkit::{BuildRoot, Test, approx, harness, info, rect};
    use super::*;
    use crate::ctx::Lb;
    use crate::parts::zoom::zoom;

    fn state(item: ItemView) -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            item_count: 1,
            items: vec![item],
            ..ViewState::default()
        }
    }

    /// First direct child of `key` (`ElementInfo::parent` is an index into `elements()`).
    fn child_of(rt: &rune::Runtime<Test>, key: &str) -> Option<rune::ElementInfo> {
        let all = rt.elements();
        let at = all.iter().position(|e| e.key.as_deref() == Some(key))?;
        all.into_iter().find(|e| e.parent == Some(at))
    }

    fn square() -> Pixels {
        let pixels = Pixels::new();
        pixels.set(8, 8, vec![0u8; 8 * 8 * 4]);
        pixels
    }

    fn build_zoom_media(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
        rune::col()
            .w_full()
            .h_full()
            .child(build_item(lb))
            .build(cx)
    }

    fn build_item(lb: &Lb<'_, Test>) -> El {
        crate::parts::item::item(lb, 0)
            .child(
                zoom(lb, 0)
                    .child(
                        media(lb, 0)
                            .size(4000.0, 3000.0)
                            .image(&square())
                            .placeholder(&square())
                            .el(),
                    )
                    .el(),
            )
            .el()
    }

    #[test]
    fn med_002_fit_box_is_min_of_width_and_height_times_ratio_centred_in_the_host() {
        let rt = harness(
            build_zoom_media,
            state(ItemView {
                index: 0,
                visible: true,
                active: true,
                ..ItemView::default()
            }),
            (1280.0, 720.0),
        );
        // r = 4/3, host 1280×720 → mediaW = min(1280, 720·4/3 = 960) = 960, mediaH = 720.
        approx(rect(&rt, &keys::media(0)), [160.0, 0.0, 960.0, 720.0], 1e-3);
    }

    #[test]
    fn med_002_a_tall_host_letterboxes_the_media_vertically() {
        let rt = harness(
            build_zoom_media,
            state(ItemView {
                index: 0,
                visible: true,
                active: true,
                ..ItemView::default()
            }),
            (600.0, 900.0),
        );
        // mediaW = min(600, 900·4/3 = 1200) = 600, mediaH = 450 → top = (900 − 450)/2.
        approx(rect(&rt, &keys::media(0)), [0.0, 225.0, 600.0, 450.0], 1e-3);
    }

    #[test]
    fn med_004_the_image_fills_the_fit_box_exactly() {
        let rt = harness(
            build_zoom_media,
            state(ItemView {
                index: 0,
                visible: true,
                active: true,
                ..ItemView::default()
            }),
            (1280.0, 720.0),
        );
        let media = rect(&rt, &keys::media(0));
        let image = child_of(&rt, &keys::media(0)).expect("image element");
        approx(image.rect, media.map(f64::from), 1e-3);
    }

    #[test]
    fn med_003_without_dims_the_media_takes_the_child_intrinsic_size() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            rune::col()
                .w_full()
                .h_full()
                .child(
                    media(lb, 0)
                        .child(rune::el().key("poster").size(120.0, 80.0))
                        .build(cx),
                )
                .build(cx)
        }
        let rt = harness(
            build,
            state(ItemView {
                index: 0,
                visible: true,
                ..ItemView::default()
            }),
            (400.0, 300.0),
        );
        assert_eq!(rect(&rt, &keys::media(0)), [0.0, 0.0, 120.0, 80.0]);
    }

    #[test]
    fn plh_004_placeholder_draws_the_source_cover_cropped_beneath_the_image() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            rune::col()
                .w_full()
                .h_full()
                .child(build_item(lb))
                .build(cx)
        }
        let rt = harness(
            build,
            state(ItemView {
                index: 0,
                visible: true,
                active: true,
                placeholder: true,
                ..ItemView::default()
            }),
            (1280.0, 720.0),
        );
        let media = rect(&rt, &keys::media(0));
        let layer = rect(&rt, &keys::placeholder(0));
        approx(layer, media.map(f64::from), 1e-3);
        // Source 8×8 into a 960×720 box: cover scale = max(120, 90) = 120 → 960×960, centred vertically.
        let draw = child_of(&rt, &keys::placeholder(0)).expect("draw element");
        approx(
            draw.rect,
            [
                f64::from(media[0]),
                f64::from(media[1]) - 120.0,
                960.0,
                960.0,
            ],
            1e-3,
        );
        // The layer is clipped by the media box (PLH-004: the canvas is box-sized).
        assert_eq!(draw.visible[1], 0.0);
        assert_eq!(draw.visible[3], 720.0);
    }

    #[test]
    fn plh_the_placeholder_is_absent_when_the_view_says_so() {
        let rt = harness(
            build_zoom_media,
            state(ItemView {
                index: 0,
                visible: true,
                active: true,
                placeholder: false,
                ..ItemView::default()
            }),
            (1280.0, 720.0),
        );
        assert!(rt.presented(&keys::placeholder(0)).is_none());
    }

    #[test]
    fn ui_611_media_radius_is_applied_and_clipped() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            rune::col()
                .w_full()
                .h_full()
                .child(build_item(lb))
                .build(cx)
        }
        let rt = harness(
            build,
            state(ItemView {
                index: 0,
                visible: true,
                active: true,
                ..ItemView::default()
            }),
            (1280.0, 720.0),
        );
        let info = info(&rt, &keys::media(0));
        assert!(info.clips, "the media box clips its image/placeholder");
    }

    #[test]
    fn media_registers_the_item_visual_for_the_flight_and_placeholder() {
        let rt = harness(
            build_zoom_media,
            state(ItemView {
                index: 0,
                visible: true,
                active: true,
                ..ItemView::default()
            }),
            (1280.0, 720.0),
        );
        let pass = rt.state.lb.published_pass();
        let visual = pass
            .item_visuals
            .iter()
            .find(|v| v.index == 0)
            .expect("item visual");
        let (_, natural) = visual.image.as_ref().expect("image pixels + natural size");
        assert_eq!((natural.width, natural.height), (4000.0, 3000.0));
        // The LQIP/trigger source travels with the visual (PLH: the placeholder layer + the flight).
        assert!(visual.placeholder.is_some());
        assert!(
            pass.measure_keys.contains(&keys::media(0)),
            "media box measured"
        );
    }
}
