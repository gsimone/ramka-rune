//! Slide part (`L/lightbox-slide.tsx`): one snap box `keys::slide(i)` (always laid out; width from the
//! slides layout; `scroll-snap-align: center` semantics handled by core). Owner: **B-SLIDES**.
//!
//! `L/lightbox-slide.tsx:49-62`: the box is a plain div with `scroll-snap-align: center`,
//! `scroll-snap-stop: always`, `overflow: visible` and `position: relative`. Rune has no snap (core owns the
//! geometry, GES-100) and no clipping unless asked, so the port is a fixed-width, full-height row child with
//! no clip: a scrollport-sized Item/Zoom stage (and zoomed media) paints outside the card exactly as
//! `overflow: visible` allows. Width defaults to the scrollport's width (one scrollport per slide; the demo's
//! bleed layout, UI-610) and is set explicitly for snug cards.

use rune::{Cx, El};

use crate::ctx::Lb;
use crate::keys;

pub struct Slide<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) index: usize,
    pub(crate) width: Option<f32>,
    pub(crate) children: Vec<El>,
}

pub fn slide<'a, S: 'static>(lb: &'a Lb<'a, S>, index: usize) -> Slide<'a, S> {
    Slide {
        lb,
        index,
        width: None,
        children: Vec::new(),
    }
}

impl<'a, S: 'static> Slide<'a, S> {
    /// Explicit slide width (px); default = scrollport width.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    /// Build without a `Cx` (for a `Slides::slide` callback).
    ///
    /// Width: `width(..)` or the scrollport's measured width (`lb.layout(keys::slides())`, one pass behind;
    /// the settle run of the same frame fills it in, SPIKES S6). Height: 100% of the track, which is the
    /// scrollport's height.
    pub fn el(self) -> El {
        let width = self.width.unwrap_or_else(|| {
            self.lb
                .layout(keys::slides())
                .map(|rect| rect[2])
                .unwrap_or(0.0)
        });
        // The snap box is measured for `SlidesMeasure.slides` (left + width, GES-159).
        self.lb.measure(keys::slide(self.index));
        let mut el = rune::el()
            .key(keys::slide(self.index))
            .w(width.max(0.0))
            .h_full();
        for child in self.children {
            el = el.child(child);
        }
        el
    }

    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = cx;
        self.el()
    }
}

#[cfg(test)]
mod tests {
    use ramka_core::{ItemView, ViewState};
    use rune::{Cx, El};

    use super::super::slides::testkit::{Test, harness, rect};
    use super::slide;
    use crate::ctx::Lb;
    use crate::keys;
    use crate::parts::slides::slides;

    fn state() -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            item_count: 1,
            items: vec![ItemView {
                index: 0,
                visible: true,
                active: true,
                ..ItemView::default()
            }],
            ..ViewState::default()
        }
    }

    #[test]
    fn ui_610_slide_defaults_to_the_scrollport_width_and_full_height() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            slides(lb).slide(move |i, _| slide(lb, i).el()).build(cx)
        }
        let rt = harness(build, state(), (1280.0, 720.0));
        assert_eq!(
            rect(&rt, &keys::slide(0)),
            [0.0, 0.0, 1280.0, 720.0],
            "one scrollport per slide"
        );
    }

    #[test]
    fn ui_610_explicit_snug_width_is_applied_px_exact() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            slides(lb)
                .slide(move |i, _| slide(lb, i).width(412.5).el())
                .build(cx)
        }
        let rt = harness(build, state(), (1280.0, 720.0));
        assert_eq!(rect(&rt, &keys::slide(0))[2], 412.5);
        assert_eq!(rect(&rt, &keys::slide(0))[3], 720.0);
    }

    #[test]
    fn slide_does_not_clip_its_children_overflow_visible() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            slides(lb)
                .slide(move |i, _| {
                    slide(lb, i)
                        .width(200.0)
                        .child(rune::el().key("wide").w(600.0).h_full())
                        .el()
                })
                .build(cx)
        }
        let rt = harness(build, state(), (1280.0, 720.0));
        let wide = rect(&rt, "wide");
        assert_eq!(wide[2], 600.0);
        let info = super::super::slides::testkit::info(&rt, &keys::slide(0));
        assert!(!info.clips, "the snap box must keep overflow visible");
        // The wide child is not trimmed by the slide box (only the scrollport, 1280 wide, clips).
        let wide_info = super::super::slides::testkit::info(&rt, "wide");
        assert_eq!(wide_info.visible[2], 600.0);
    }
}
