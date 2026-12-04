//! Zoom part (`L/lightbox-zoom.tsx` DOM side): host `keys::zoom_host(i)` (unscaled, `clip_soft(0)`) and wrapper
//! `keys::zoom_wrapper(i)` with `live_scale(z)` about the centre + `live_offset([z·ox, z·oy])` (spike S4),
//! cursor (`ZoomView.cursor`), registers `ZoomProps`.
//!
//! Spec: GES-201, 751, MED-002. Owner: **B-SLIDES**.
//!
//! Rune mapping:
//! - Host (`L/lightbox-zoom.tsx:388-409`): `position: relative; width/height: 100%`, `cursor: zoom > 1 ? grab :
//!   dragging ? grabbing : default` (GES-751), `touch-action` emulated by the input arbiter (GES-201, not a
//!   paint property). **The host does not clip**: ramka leaves `overflow` visible, so a zoomed media paints into
//!   the slide's letterbox padding under the (hidden-while-zoomed) chrome as UI-610 describes; the clip that
//!   matches the browser is the Slides scrollport (`parts::slides`), an unscaled ancestor (SPIKES S4 /
//!   RUNE-NOTES §8, GES-159). `keys::zoom_host`'s doc line says "clips" — see docs/icr/B-SLIDES.md.
//! - Wrapper (`:361-376`): `width/height: 100%; display: flex; align-items: center; justify-content: center;
//!   transform-origin: center`, `transform: scale(z) translate(ox, oy)`. Rune composes the same pose as
//!   `live_scale(z)` (centre) + `live_offset([z·ox, z·oy])` because `live_offset` is parent-space and is not
//!   scaled by the element's own scale (SPIKES S4).
//! - `data-zoom` (committed zoom > 1) has no Rune equivalent; skin code reads `ZoomView.committed`.

use ramka_core::{Pose, ZoomCursor, ZoomProps};
use rune::{Cursor, Cx, El, Live};

use crate::ctx::Lb;
use crate::keys;

pub struct Zoom<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) index: usize,
    /// The part's own props (GES-750); `None` = `LightboxConfig.zoom`.
    pub(crate) props: Option<ZoomProps>,
    pub(crate) child: Option<El>,
    live_scale: Option<Live<f32>>,
    live_offset: Option<Live<[f32; 2]>>,
}

pub fn zoom<'a, S: 'static>(lb: &'a Lb<'a, S>, index: usize) -> Zoom<'a, S> {
    Zoom {
        lb,
        index,
        props: None,
        child: None,
        live_scale: None,
        live_offset: None,
    }
}

impl<'a, S: 'static> Zoom<'a, S> {
    /// This slide's Zoom props (`L/lightbox-zoom.tsx` `minZoom`/`maxZoom`/`zoomStep`/…, GES-750); without
    /// them the engine uses `LightboxConfig.zoom`.
    pub fn props(mut self, props: ZoomProps) -> Self {
        self.props = Some(props);
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.child = Some(el);
        self
    }
    /// Bind the wrapper scale to a persistent channel (I-BIND `Lives`; ICR B-SLIDES-1).
    pub fn live_scale(mut self, live: Live<f32>) -> Self {
        self.live_scale = Some(live);
        self
    }
    /// Bind the wrapper offset (`[z·ox, z·oy]`, parent-space) to a persistent channel (ICR B-SLIDES-1).
    pub fn live_offset(mut self, live: Live<[f32; 2]>) -> Self {
        self.live_offset = Some(live);
        self
    }

    /// Build without a `Cx`.
    ///
    /// `L/pose-controller.ts:65`: `transform: scale(z) translate(ox px, oy px)`, origin centre.
    pub fn el(self) -> El {
        let item = self.lb.view().items.get(self.index);
        let zoom = item.and_then(|item| item.zoom);
        let pose = zoom.map_or(Pose::IDENTITY, |zoom| zoom.visual);
        let cursor = zoom.map_or(ZoomCursor::Default, |zoom| zoom.cursor);
        // An Item drops its children when it is not visible (ITM-003): an unattached Zoom must not claim the
        // pass.
        let mounted = item.is_none_or(|item| item.visible);
        if mounted {
            // GES-303: the Zoom host rect is the zoom engine's `containerSize`/`stage`.
            self.lb.measure(keys::zoom_host(self.index));
            self.lb.register_zoom_props(self.index, self.props);
        }

        // ICR B-SLIDES-1: the binding's persistent per-slide channels (`[z·ox, z·oy]`, S4).
        let _ = pose;
        let (live_scale, live_offset) = self.lb.lives().zoom(self.index);
        let scale = self.live_scale.unwrap_or(live_scale);
        let offset = self.live_offset.unwrap_or(live_offset);

        let mut wrapper = rune::el()
            .key(keys::zoom_wrapper(self.index))
            .w_full()
            .h_full()
            .center()
            .live_scale(&scale)
            .live_offset(&offset)
            .pixel_snap(false);
        if let Some(child) = self.child {
            wrapper = wrapper.child(child);
        }

        // `.hit()`: the host is the media pointer surface (a cursor only applies to a hit target in
        // Rune); it adds no handler, so presses still reach the Content gesture surface.
        let mut host = rune::el()
            .key(keys::zoom_host(self.index))
            .w_full()
            .h_full()
            .hit()
            .child(wrapper);
        host = match cursor {
            ZoomCursor::Grabbing => host.cursor(Cursor::Grabbing),
            ZoomCursor::Grab => host.cursor(Cursor::Grab),
            // `cursor: undefined` at rest → inherit (GES-751).
            ZoomCursor::Default => host,
        };
        host
    }

    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = cx;
        self.el()
    }
}

#[cfg(test)]
mod tests {
    use ramka_core::{ItemView, Pose, ViewState, ZoomState, ZoomView};
    use rune::{Cursor, Cx, El};

    use super::super::slides::testkit::{BuildRoot, Test, approx, harness, info, rect};
    use super::*;
    use crate::ctx::Lb;

    fn state(zoom: Option<ZoomView>) -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            item_count: 1,
            items: vec![ItemView {
                index: 0,
                visible: true,
                active: true,
                zoom,
                ..ItemView::default()
            }],
            ..ViewState::default()
        }
    }

    fn zoomed(visual: Pose, cursor: ZoomCursor) -> Option<ZoomView> {
        Some(ZoomView {
            visual,
            committed: ZoomState {
                zoom: visual.zoom,
                ..ZoomState::default()
            },
            data_zoom: visual.zoom > 1.0,
            cursor,
            touch_pan_allowed: false,
        })
    }

    fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
        rune::col()
            .w_full()
            .h_full()
            .child(
                crate::parts::item::item(lb, 0)
                    .child(
                        zoom(lb, 0)
                            .child(rune::el().key("media").w_full().h_full())
                            .el(),
                    )
                    .el(),
            )
            .build(cx)
    }

    #[test]
    fn s4_wrapper_pose_is_scale_about_the_centre_plus_z_times_the_offset() {
        let rt = harness(
            build,
            state(zoomed(Pose::new(2.0, 10.0, -5.0), ZoomCursor::Grab)),
            (1000.0, 600.0),
        );
        assert_eq!(rect(&rt, &keys::zoom_host(0)), [0.0, 0.0, 1000.0, 600.0]);
        let (cx, cy) = (500.0, 300.0);
        approx(
            rect(&rt, &keys::zoom_wrapper(0)),
            [
                cx - 1000.0 + 2.0 * 10.0,
                cy - 600.0 + 2.0 * -5.0,
                2000.0,
                1200.0,
            ],
            1e-3,
        );
        assert_eq!(
            rt.presented_pose(&keys::zoom_wrapper(0)).unwrap().scale(),
            2.0
        );
    }

    #[test]
    fn zoom_host_fills_the_item_and_leaves_overflow_visible_for_the_scrollport_to_clip() {
        let rt = harness(build, state(None), (1000.0, 600.0));
        assert_eq!(rect(&rt, &keys::zoom_host(0)), [0.0, 0.0, 1000.0, 600.0]);
        let host = info(&rt, &keys::zoom_host(0));
        assert!(!host.clips, "ramka's Zoom host has overflow: visible");
        // Wrapper fills the host at rest (one centred flex box).
        assert_eq!(rect(&rt, &keys::zoom_wrapper(0)), [0.0, 0.0, 1000.0, 600.0]);
    }

    #[test]
    fn ges_751_cursor_tracks_the_view_grab_and_grabbing() {
        let mut rt = harness(
            build,
            state(zoomed(Pose::new(2.0, 0.0, 0.0), ZoomCursor::Grab)),
            (1000.0, 600.0),
        );
        rt.pointer_move(500.0, 300.0);
        rt.frame(0.0);
        assert_eq!(rt.cursor(), Cursor::Grab);

        let mut rt = harness(
            build,
            state(zoomed(Pose::new(2.0, 0.0, 0.0), ZoomCursor::Grabbing)),
            (1000.0, 600.0),
        );
        rt.pointer_move(500.0, 300.0);
        rt.frame(0.0);
        assert_eq!(rt.cursor(), Cursor::Grabbing);
    }

    #[test]
    fn the_hit_host_does_not_swallow_presses_meant_for_the_gesture_surface() {
        fn build_drag(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            rune::el()
                .w_full()
                .h_full()
                .on_drag(|s: &mut Test, d: &mut rune::Drag, _: &mut rune::Tx| {
                    if d.phase == rune::Phase::Down {
                        s.drags.set(s.drags.get() + 1);
                    }
                })
                .child(
                    zoom(lb, 0)
                        .child(rune::el().key("media").w_full().h_full())
                        .build(cx),
                )
                .build(cx)
        }
        let mut rt = harness(build_drag, state(None), (1000.0, 600.0));
        rt.pointer_down(500.0, 300.0);
        rt.frame(0.0);
        rt.pointer_up(500.0, 300.0);
        rt.frame(0.0);
        assert_eq!(
            rt.state.drags.get(),
            1,
            "the zoom host is a .hit() cursor surface, not a press target"
        );
    }

    #[test]
    fn the_hit_host_does_not_block_a_control_painted_above_it() {
        fn build_above(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            rune::el()
                .w_full()
                .h_full()
                .child(
                    zoom(lb, 0)
                        .child(rune::el().key("media").w_full().h_full())
                        .build(cx),
                )
                .child(
                    rune::el()
                        .key("close")
                        .absolute(0.0, 0.0)
                        .size(36.0, 36.0)
                        .on_press(|s: &mut Test| s.drags.set(s.drags.get() + 1)),
                )
                .build(cx)
        }
        let mut rt = harness(build_above, state(None), (1000.0, 600.0));
        rt.pointer_down(18.0, 18.0);
        rt.frame(0.0);
        rt.pointer_up(18.0, 18.0);
        rt.frame(0.0);
        assert_eq!(
            rt.state.drags.get(),
            1,
            "the control above the host keeps its press"
        );
    }

    #[test]
    fn zoom_registers_its_props_and_host_box_for_the_engine() {
        fn build_props(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            let props = ZoomProps {
                max_zoom: Some(6.0),
                min_zoom: 1.0,
                ..ZoomProps::default()
            };
            rune::col()
                .w_full()
                .h_full()
                .child(zoom(lb, 0).props(props).build(cx))
                .build(cx)
        }
        let rt = harness(build_props, state(None), (800.0, 600.0));
        let pass = rt.state.lb.published_pass();
        let (index, props) = pass.zoom_props.first().expect("zoom props");
        assert_eq!(*index, 0);
        assert_eq!(props.and_then(|p| p.max_zoom), Some(6.0));
        assert!(
            pass.measure_keys.iter().any(|k| *k == keys::zoom_host(0)),
            "host measured for GES-303"
        );
    }
}
