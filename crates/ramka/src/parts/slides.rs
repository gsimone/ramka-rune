//! Slides part (`L/lightbox-slides.tsx` DOM side): scrollport (`keys::slides()`, clip) + track
//! (`keys::track()`, `live_offset` = `SlidesView.track_translate_x`, `pixel_snap(false)`), slide boxes always laid
//! out (GES-100) with explicit widths, `gap`; measures `SlidesMeasure` inputs. Custom translate, never `scroll_x`
//! (RUNE-NOTES §9).
//!
//! Spec: GES-100, 128, UI-303. Owner: **B-SLIDES**.
//!
//! Rune mapping (`L/lightbox-slides.tsx:796-903`):
//! - ramka's scroller is one `display:flex; overflow-x:auto` box whose children are the slides. The port keeps
//!   the clip on `ramka/slides` (`.clip_soft(0.0)`; ramka clips both axes once the binding translates the track,
//!   GES-159) and puts the slides on a separate `ramka/track` row translated by
//!   `view.slides.track_translate_x` (GES-103: physical `-p` LTR, `+p` RTL, computed by core). The track is a
//!   plain row with Rune's default `flex-shrink: 0`, so its width is its content (the laid-out slides + gaps)
//!   and it overflows the scrollport exactly like the browser's `scrollWidth` does (RUNE-NOTES §9).
//! - `role="group"` (UI-303); `data-orientation="horizontal"` has no Rune equivalent (the published `ViewState`
//!   is the data source for skin code).
//! - The track offset is published through a `Live<[f32; 2]>` so I-BIND can move it without rebuilding the
//!   view. Without an external channel the part binds a per-build channel latched at the published value
//!   (docs/icr/B-SLIDES.md, ICR B-SLIDES-1).

use ramka_core::ItemView;
use rune::{Cx, El, Live};

use crate::ctx::Lb;
use crate::keys;

/// Renders slide `i`'s content given its `ItemView` (usually `parts::slide(lb, i).child(item(lb, i).el()).el()`).
///
/// The callback receives no `Cx`, so it composes with the cx-free `el()` form of the parts that have one.
pub type SlideFn<'a> = Box<dyn Fn(usize, &ItemView) -> El + 'a>;

/// VirtualSlides `children(index, itemId)`.
pub type SlideByIdFn<'a> = Box<dyn Fn(usize, &ramka_core::ItemId) -> El + 'a>;

pub struct Slides<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) gap: f32,
    pub(crate) slide: Option<SlideFn<'a>>,
    pub(crate) overlay: Vec<El>,
    /// External track-translate channel; `None` = the binding's `Lives::track` (ICR B-SLIDES-1).
    live_offset: Option<Live<[f32; 2]>>,
    label: Option<String>,
    role_description: Option<String>,
    tab_stop: bool,
    only_tab_stop: bool,
}

pub fn slides<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Slides<'a, S> {
    Slides {
        lb,
        gap: 0.0,
        slide: None,
        overlay: Vec::new(),
        live_offset: None,
        label: None,
        role_description: None,
        tab_stop: false,
        only_tab_stop: false,
    }
}

impl<'a, S: 'static> Slides<'a, S> {
    /// Track column gap (px).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
    pub fn slide(mut self, f: impl Fn(usize, &ItemView) -> El + 'a) -> Self {
        self.slide = Some(Box::new(f));
        self
    }
    /// Non-scrolling children inside the scrollport (e.g. the docked strip, UI-619).
    pub fn overlay(mut self, el: El) -> Self {
        self.overlay.push(el);
        self
    }
    /// Chrome's keyboard-focusable scrollers: the `overflow-x: auto` scrollport becomes a Tab stop (no
    /// `tabIndex`, `L/lightbox-slides.tsx:810-818`) while none of its descendants is keyboard-focusable. Rune
    /// has no such rule, so the consumer, who knows what it put inside, says when it holds (on ramka.dev:
    /// while zoomed, once the strip's tabs inside the scrollport are hidden). Keyboard focus only: a press
    /// still focuses what it did before. The stop is [`keys::slides_focus`].
    pub fn tab_stop(mut self, on: bool) -> Self {
        self.tab_stop = on;
        self
    }
    /// The consumer's word that the [`Slides::tab_stop`] scroller is the dialog's *only* Tab stop (every
    /// control and the strip hidden, e.g. zoomed on a phone). ramka's focus guards then decide Tab
    /// (`L/lightbox-content.tsx:325-339`): the scroller is never in their `tabbables` (tabIndex −1), so Tab past
    /// it and Shift+Tab land on Content (`tabbables[0] ?? Content`): ramka.dev alternates scroller ↔ Content
    /// (AT-F05, `tools/live/probe-f04.mjs key --412`).
    pub fn only_tab_stop(mut self, on: bool) -> Self {
        self.only_tab_stop = on;
        self
    }
    /// Bind the track translate to a persistent channel (I-BIND `Lives`; ICR B-SLIDES-1).
    pub fn live_offset(mut self, live: Live<[f32; 2]>) -> Self {
        self.live_offset = Some(live);
        self
    }
    /// Consumer copy for `aria-label` (UI-303: e.g. `"Full-size images"`).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// Consumer copy for `aria-roledescription` (UI-303: e.g. `"carousel"`).
    pub fn role_description(mut self, text: impl Into<String>) -> Self {
        self.role_description = Some(text.into());
        self
    }

    /// Build without a `Cx`: the form to use inside a `Slides::slide` callback (which has none).
    ///
    /// `L/lightbox-slides.tsx:796-903`:
    /// ```tsx
    /// role: 'group', 'data-orientation': 'horizontal',
    /// style: { display: 'flex', overflowX: 'auto', overflowY: 'hidden', overscrollBehaviorX: 'contain',
    ///          scrollSnapType: SLIDES_SCROLL_SNAP_TYPE, scrollBehavior: 'auto', overflowAnchor: 'none',
    ///          position: 'relative', containerType: 'size' }
    /// ```
    /// Rune: clip scrollport + translated row track; snap offsets are core's `SlidesMeasure`.
    pub fn el(self) -> El {
        let view = self.lb.view();
        // Measured for `SlidesMeasure` (I-BIND reads these keys: scrollport client box, track extent, and the
        // slide boxes that `parts::slide` measures).
        self.lb.measure(keys::slides());
        self.lb.measure(keys::track());

        // ICR B-SLIDES-1: the binding's persistent channel (published with `Live::snap` every poll).
        let offset = match self.live_offset {
            Some(live) => live,
            None => self.lb.lives().track().clone(),
        };
        let mut track = rune::row()
            .key(keys::track())
            .gap(self.gap)
            .live_offset(&offset)
            // moved per frame at sub-pixel speeds (RUNE-NOTES §8).
            .pixel_snap(false);

        if let Some(slide) = &self.slide {
            // GES-100: every slide box is always laid out, in index order.
            for index in 0..view.item_count {
                let item = view.items.get(index).cloned().unwrap_or_else(|| ItemView {
                    index,
                    ..ItemView::default()
                });
                track = track.child(slide(index, &item));
            }
        }

        // `L/lightbox-slides.tsx:826-845`: `overflow-y: hidden` + the scrollport clips; GES-159: zoomed content
        // never widens the reachable range.
        let mut port = rune::el()
            .key(keys::slides())
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .clip_soft(0.0)
            .role("group");
        if self.tab_stop && self.only_tab_stop {
            self.lb.st.pass.borrow_mut().only_tab_stop = true;
        }
        if self.tab_stop {
            // A focusable Rune element is a primary pointer target, which would take every press and
            // drag from Content's gesture surface, so the Tab stop is a 1 px proxy (Rune skips zero-size
            // elements in Tab order) at the scrollport's top-left corner. Chrome's outline around the full-window scroller is drawn outside the
            // window, so nothing is lost by not ringing it.
            let mut proxy = rune::el()
                .key(keys::slides_focus())
                .absolute(0.0, 0.0)
                .size(1.0, 1.0)
                .focusable(true)
                .keyboard_focus_only()
                .role("group");
            if let Some(label) = &self.label {
                proxy = proxy.label(label.clone());
            }
            port = port.child(proxy);
        }
        if let Some(label) = self.label {
            port = port.label(label);
        }
        if let Some(text) = self.role_description {
            port = port.role_description(text);
        }
        port = port.child(track);

        // Overlays (docked strip) sit inside the scrollport but must not scroll: an out-of-flow full-size
        // wrapper, so the overlay's own pins resolve against the scrollport box.
        for overlay in self.overlay {
            port = port.child(
                rune::el()
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .child(overlay),
            );
        }
        port
    }

    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = cx;
        self.el()
    }
}

#[cfg(test)]
pub(crate) mod testkit {
    //! Shared headless harness for the B-SLIDES part tests (`LightboxState::for_test` + `rune::Runtime`).

    use rune::{Cx, El, Env, Runtime};

    use crate::Lb;
    use crate::state::LightboxState;

    pub struct Test {
        pub lb: LightboxState,
        pub build: for<'a> fn(&'a Lb<'a, Test>, &mut Cx<Test>) -> El,
        /// Press/drag deliveries observed by an ancestor handler (B-SLIDES never handles input itself).
        pub drags: std::cell::Cell<u32>,
    }

    fn view(s: &Test, cx: &mut Cx<Test>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut Test| &mut s.lb, cx);
        let el = (s.build)(&lb, cx);
        lb.finish(cx);
        // The binding's `ramka/layer` carries `.instant_changes()` (RUNE-NOTES §7.6, SPIKES S5/S7): every
        // commit lands at once, so `presented` equals layout here too.
        el.instant_changes()
    }

    /// A runtime rendering `build` over a fixed `ViewState`; commits twice so the measure loop settles
    /// (SPIKES S6: `cx.layout` settles inside the commit that changes it and the view runs twice).
    pub fn harness(
        build: for<'a> fn(&'a Lb<'a, Test>, &mut Cx<Test>) -> El,
        state_view: ramka_core::ViewState,
        size: (f32, f32),
    ) -> Runtime<Test> {
        let state = Test {
            lb: LightboxState::for_test(state_view),
            build,
            drags: std::cell::Cell::new(0),
        };
        let mut rt = Runtime::new(state, view, size, Env::new(false, 1.0));
        rt.check_live_only(false);
        // Measurement lags one build pass (`Lb::begin` reads the previous pass's keys): pass 1 lays out and
        // asks for the keys, pass 2 reads them and commits the settled tree (SPIKES S6).
        rt.frame(0.0);
        rt.update(|_, _| {});
        rt.update(|_, _| {});
        rt.frame(0.0);
        rt
    }

    /// A small opaque picture (8×8) for image/placeholder tests.
    pub fn square_pixels() -> rune::Pixels {
        let pixels = rune::Pixels::new();
        pixels.set(8, 8, vec![0u8; 8 * 8 * 4]);
        pixels
    }

    /// Root elements are built with `Cx`-free builders; this lets a test root end in `.build(cx)` exactly like
    /// a part does.
    pub trait BuildRoot {
        fn build(self, cx: &mut Cx<Test>) -> El;
    }

    impl BuildRoot for El {
        fn build(self, _cx: &mut Cx<Test>) -> El {
            self
        }
    }

    /// Presented rect of `key` (panics with the key when missing).
    pub fn rect(rt: &Runtime<Test>, key: &str) -> [f32; 4] {
        rt.presented(key)
            .unwrap_or_else(|| panic!("missing presented element {key}"))
            .0
    }

    /// `ElementInfo` of `key`.
    pub fn info(rt: &Runtime<Test>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element {key}"))
    }

    pub fn approx(actual: [f32; 4], expected: [f64; 4], tol: f64) {
        for i in 0..4 {
            assert!(
                (f64::from(actual[i]) - expected[i]).abs() <= tol,
                "rect {actual:?} vs {expected:?} (component {i})"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::parts::slide::slide;
    use ramka_core::{ItemView, SlidesView, ViewState};
    use rune::{Cx, El};

    use super::super::{item::item, media::media, zoom::zoom};
    use super::testkit::{Test, approx, harness, info, rect};
    use super::*;

    fn state(count: usize, translate: f64) -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            item_count: count,
            items: (0..count)
                .map(|index| ItemView {
                    index,
                    visible: true,
                    active: index == 0,
                    ..ItemView::default()
                })
                .collect(),
            slides: SlidesView {
                inline_position: -translate,
                track_translate_x: translate,
                user_scroll_enabled: true,
            },
            ..ViewState::default()
        }
    }

    fn build_port(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
        slides(lb)
            .gap(20.0)
            .slide(move |i, _| {
                let width = [300.0, 260.0, 420.0][i % 3];
                slide(lb, i).width(width).el()
            })
            .build(cx)
    }

    #[test]
    fn ges_103_track_translates_by_the_published_physical_offset() {
        let rt = harness(build_port, state(3, -120.25), (1280.0, 720.0));
        let port = rect(&rt, keys::slides());
        let track = rect(&rt, keys::track());
        assert_eq!(port[0], 0.0);
        assert!((track[0] - (-120.25)).abs() < 1e-3, "{track:?}");
        assert_eq!(track[1], 0.0);
        // Sub-pixel offsets survive (pixel_snap(false)).
        let rt2 = harness(build_port, state(3, -120.6), (1280.0, 720.0));
        let track2 = rect(&rt2, keys::track());
        assert!((track2[0] - (-120.6)).abs() < 1e-3, "{track2:?}");
    }

    #[test]
    fn ges_100_every_slide_box_is_laid_out_in_index_order_with_the_track_gap() {
        let rt = harness(build_port, state(3, 0.0), (1280.0, 720.0));
        let port = rect(&rt, keys::slides());
        let s0 = rect(&rt, &keys::slide(0));
        let s1 = rect(&rt, &keys::slide(1));
        let s2 = rect(&rt, &keys::slide(2));
        assert_eq!(s0, [port[0], port[1], 300.0, port[3]]);
        assert_eq!(s1[0], s0[0] + 300.0 + 20.0);
        assert_eq!(s2[0], s1[0] + 260.0 + 20.0);
        assert_eq!(s2[2], 420.0);
        // Track extent = widths + gaps.
        assert_eq!(rect(&rt, keys::track())[2], 300.0 + 260.0 + 420.0 + 40.0);

        // A narrow scrollport must not squash the track (rn flex-shrink: 0): `scrollWidth` is the content.
        let narrow = harness(build_port, state(3, 0.0), (400.0, 720.0));
        assert_eq!(rect(&narrow, keys::track())[2], 1020.0);
        assert_eq!(
            rect(&narrow, &keys::slide(2)),
            [300.0 + 20.0 + 260.0 + 20.0, 0.0, 420.0, 720.0]
        );
    }

    #[test]
    fn ui_303_scrollport_is_a_group_with_consumer_copy() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            slides(lb)
                .label("Full-size images")
                .role_description("carousel")
                .build(cx)
        }
        let rt = harness(build, state(2, 0.0), (1280.0, 720.0));
        let info = super::testkit::info(&rt, keys::slides());
        assert_eq!(info.role, "group");
        assert_eq!(info.label.as_deref(), Some("Full-size images"));
    }

    #[test]
    fn overlays_sit_inside_the_clip_but_do_not_scroll_with_the_track() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            slides(lb)
                .overlay(rune::el().key("dock").absolute(0.0, 600.0).size(80.0, 40.0))
                .build(cx)
        }
        let a = harness(build, state(2, 0.0), (1280.0, 720.0));
        let b = harness(build, state(2, -300.0), (1280.0, 720.0));
        assert_eq!(rect(&a, "dock"), rect(&b, "dock"));
        assert_eq!(rect(&b, "dock")[0], 0.0);
        assert_eq!(rect(&b, keys::track())[0], -300.0);
    }

    // ---- full chain: Slides → Slide → Item → Zoom → Media -------------------------------------------------

    fn chain_state() -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            item_count: 3,
            active_index: 1,
            slides: SlidesView {
                inline_position: 320.0,
                track_translate_x: -320.0,
                user_scroll_enabled: true,
            },
            items: (0..3)
                .map(|index| ItemView {
                    index,
                    visible: index != 2,
                    active: index == 1,
                    inert: index != 1,
                    role_tabpanel: true,
                    zoom: (index == 1).then_some(ramka_core::ZoomView {
                        visual: ramka_core::Pose::new(2.0, 0.0, 0.0),
                        committed: ramka_core::ZoomState {
                            zoom: 2.0,
                            ..ramka_core::ZoomState::default()
                        },
                        data_zoom: true,
                        cursor: ramka_core::ZoomCursor::Grab,
                        touch_pan_allowed: false,
                    }),
                    ..ItemView::default()
                })
                .collect(),
            ..ViewState::default()
        }
    }

    fn build_chain(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
        slides(lb)
            .gap(20.0)
            .label("Full-size images")
            .slide(move |i, _| {
                slide(lb, i)
                    .width(300.0)
                    .child(
                        item(lb, i)
                            .id(ramka_core::ItemId::new(&format!("p{i}")))
                            .child(
                                zoom(lb, i)
                                    .child(
                                        media(lb, i)
                                            .size(400.0, 300.0)
                                            .image(&testkit::square_pixels())
                                            .el(),
                                    )
                                    .el(),
                            )
                            .el(),
                    )
                    .el()
            })
            .build(cx)
    }

    thread_local! {
        /// External channel handed to the part (ICR B-SLIDES-1): the binding's `Lives` would own it.
        static TRACK: rune::Live<[f32; 2]> = rune::Live::new([0.0, 0.0]);
        static BUILDS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }

    fn build_with_channel(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
        BUILDS.with(|b| b.set(b.get() + 1));
        let track = TRACK.with(|t| t.clone());
        slides(lb)
            .slide(move |i, _| crate::parts::slide::slide(lb, i).width(300.0).el())
            .live_offset(track)
            .build(cx)
    }

    #[test]
    fn an_external_track_channel_moves_the_track_without_rebuilding_the_view() {
        BUILDS.with(|b| b.set(0));
        TRACK.with(|t| t.snap([0.0, 0.0]));
        let mut rt = harness(build_with_channel, state(2, 0.0), (1280.0, 720.0));
        let builds = BUILDS.with(|b| b.get());
        assert_eq!(rect(&rt, keys::track())[0], 0.0);
        // The binding publishes a new pose: the element follows with no view run (ICR B-SLIDES-1 path).
        TRACK.with(|t| t.snap([-87.5, 0.0]));
        rt.frame(0.0);
        assert_eq!(rect(&rt, keys::track())[0], -87.5);
        assert_eq!(
            BUILDS.with(|b| b.get()),
            builds,
            "no rebuild for a Live move"
        );
    }
    #[test]
    fn full_chain_composes_slides_slide_item_zoom_media_with_published_geometry() {
        let rt = harness(build_chain, chain_state(), (1280.0, 720.0));
        // Track is translated by -320 (slide 1's centre is then in the scrollport).
        assert_eq!(rect(&rt, keys::track())[0], -320.0);
        // Slide 1 sits at its laid-out x, moved by the track.
        let s1 = rect(&rt, &keys::slide(1));
        assert_eq!(s1[0], 300.0 + 20.0 - 320.0);
        assert_eq!(s1[2], 300.0);
        // Item 2 is not visible (ITM-002/003): no element, no media.
        assert!(rt.find(&keys::item(2)).is_none());
        assert!(rt.find(&keys::media(2)).is_none());
        // Item 1 is a tabpanel and inert=false (active); item 0 is inert.
        assert_eq!(info(&rt, &keys::item(1)).role, "tabpanel");
        assert!(!info(&rt, &keys::item(1)).inert);
        assert!(info(&rt, &keys::item(0)).inert);
        // Zoom host = the item box (300 × 720); the wrapper is scaled 2× about its centre.
        assert_eq!(rect(&rt, &keys::zoom_host(1)), [s1[0], 0.0, 300.0, 720.0]);
        let z = rect(&rt, &keys::zoom_wrapper(1));
        approx(z, [f64::from(s1[0]) - 150.0, -360.0, 600.0, 1440.0], 1e-3);
        // Media fit box 400:300 (4:3) inside the 300×720 host → 300×225, centred. (Layout box: the
        // presented rect is the wrapper's 2× pose applied to it, as in the browser.)
        // `target` is layout: untransformed by the track's live offset (cx.layout semantics).
        let s1_layout = info(&rt, &keys::slide(1)).target;
        let media = info(&rt, &keys::media(1)).target;
        approx(
            media,
            [f64::from(s1_layout[0]), (720.0 - 225.0) / 2.0, 300.0, 225.0],
            1e-3,
        );
        let media_presented = rect(&rt, &keys::media(1));
        approx(
            media_presented,
            [
                f64::from(s1[0]) + 150.0 - 300.0,
                360.0 - 225.0,
                600.0,
                450.0,
            ],
            1e-3,
        );
        // Slide 0 is preloaded and inert; it still has its full box and media.
        assert_eq!(rect(&rt, &keys::slide(0))[2], 300.0);
        assert!(rt.find(&keys::media(0)).is_some());
        // The invisible item contributes neither a visual nor zoom props to the pass.
        let pass = rt.state.lb.published_pass();
        assert!(pass.item_visuals.iter().all(|v| v.index != 2));
        assert!(pass.zoom_props.iter().all(|(i, _)| *i != 2));
    }
    #[test]
    fn slides_measure_their_keys_for_the_next_pass() {
        let rt = harness(build_port, state(2, 0.0), (1280.0, 720.0));
        let pass = rt.state.lb.published_pass();
        for key in [
            keys::slides().to_string(),
            keys::track().to_string(),
            keys::slide(0),
            keys::slide(1),
        ] {
            assert!(
                pass.measure_keys.contains(&key),
                "missing measure key {key}"
            );
        }
        let track_layout = pass
            .layouts
            .iter()
            .find(|(k, _)| k == keys::track())
            .and_then(|(_, r)| *r)
            .expect("track layout read");
        approx(track_layout, [0.0, 0.0, 580.0, 720.0], 1e-3);
    }
}
