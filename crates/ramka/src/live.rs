//! Live channels the binding publishes `ViewState` to with `Live::snap` (f64 → f32 here only): track
//! offset, zoom wrapper scale/offset per slide, pull transform per item, strip track, layer/backdrop/content
//! opacity, trigger hide opacity. Owner: **I-BIND**.
//!
//! Parts reach the channels through [`crate::Lb::lives`] (ICR B-OVERLAY-1, B-SLIDES-1, B-THUMBS-1,
//! B-TRIGGER-3). Per-index channels are created on first use (by the part or by `publish`, whichever comes
//! first) and memoised, so the producer (`publish`) and the consumer (the element binding) share one handle.
//! Every value is published with `Live::snap`: core already computed the motion, Rune adds none (PLAN §3.3).

use std::cell::RefCell;
use std::collections::BTreeMap;

use ramka_core::{TriggerId, ViewState};
use rune::Live;

/// Zoom wrapper channels: scale, offset `[z·ox, z·oy]`.
pub type ZoomChannels = (Live<f32>, Live<[f32; 2]>);
/// Pull channels: offset, scale.
pub type PullChannels = (Live<[f32; 2]>, Live<f32>);

/// All `rune::Live` handles of one lightbox.
pub struct Lives {
    layer_opacity: Live<f32>,
    content_opacity: Live<f32>,
    backdrop_opacity: Live<f32>,
    track: Live<[f32; 2]>,
    strip_track: Live<[f32; 2]>,
    /// Per slide: wrapper scale, wrapper offset `[z·ox, z·oy]`.
    zoom: RefCell<BTreeMap<usize, ZoomChannels>>,
    /// Per item: pull offset, pull scale.
    pull: RefCell<BTreeMap<usize, PullChannels>>,
    /// Per trigger: hide opacity (TRG-020…022).
    triggers: RefCell<BTreeMap<TriggerId, Live<f32>>>,
}

impl Default for Lives {
    fn default() -> Self {
        Self::new()
    }
}

impl Lives {
    pub fn new() -> Self {
        Lives {
            layer_opacity: Live::new(1.0),
            content_opacity: Live::new(0.0),
            backdrop_opacity: Live::new(0.0),
            track: Live::new([0.0, 0.0]),
            strip_track: Live::new([0.0, 0.0]),
            zoom: RefCell::new(BTreeMap::new()),
            pull: RefCell::new(BTreeMap::new()),
            triggers: RefCell::new(BTreeMap::new()),
        }
    }

    /// Root crossfade factor on `ramka/layer` (MOR-050/051); 0 while preparing (STY-025).
    pub fn layer_opacity(&self) -> &Live<f32> {
        &self.layer_opacity
    }
    /// Content skin opacity (PLAN §4.10); 0 while preparing.
    pub fn content_opacity(&self) -> &Live<f32> {
        &self.content_opacity
    }
    /// Backdrop skin opacity (PLAN §4.10); 0 while preparing.
    pub fn backdrop_opacity(&self) -> &Live<f32> {
        &self.backdrop_opacity
    }
    /// Slides track translate `[track_translate_x, 0]` (GES-103).
    pub fn track(&self) -> &Live<[f32; 2]> {
        &self.track
    }
    /// Thumbnail strip track translate `[track_x, 0]` (UI-504).
    pub fn strip_track(&self) -> &Live<[f32; 2]> {
        &self.strip_track
    }
    /// Zoom wrapper `(scale, offset)` of slide `index` (S4: `live_scale(z)` + `live_offset([z·ox, z·oy])`).
    pub fn zoom(&self, index: usize) -> ZoomChannels {
        self.zoom
            .borrow_mut()
            .entry(index)
            .or_insert_with(|| (Live::new(1.0), Live::new([0.0, 0.0])))
            .clone()
    }
    /// Pull transform `(offset, scale)` of item `index` (`translate(x, y) scale(s)`).
    pub fn pull(&self, index: usize) -> PullChannels {
        self.pull
            .borrow_mut()
            .entry(index)
            .or_insert_with(|| (Live::new([0.0, 0.0]), Live::new(1.0)))
            .clone()
    }
    /// Hide opacity of trigger `id`.
    pub fn trigger_opacity(&self, id: TriggerId) -> Live<f32> {
        self.triggers
            .borrow_mut()
            .entry(id)
            .or_insert_with(|| Live::new(1.0))
            .clone()
    }

    /// Publish a view (`Live::snap` every channel). Returns whether any channel changed.
    pub fn publish(&mut self, view: &ViewState) -> bool {
        let mut changed = false;
        let preparing = view.preparing;
        let hidden = |v: f64| if preparing { 0.0 } else { v as f32 };
        changed |= self.layer_opacity.snap(hidden(view.morph.layer_opacity));
        changed |= self.content_opacity.snap(hidden(view.skin.content_opacity));
        changed |= self
            .backdrop_opacity
            .snap(hidden(view.skin.backdrop_opacity));
        changed |= self.track.snap([view.slides.track_translate_x as f32, 0.0]);
        changed |= self.strip_track.snap([view.strip.track_x as f32, 0.0]);
        for item in &view.items {
            let pose = item.zoom.map(|z| z.visual);
            let (scale, offset) = self.zoom(item.index);
            let (z, ox, oy) = pose.map_or((1.0, 0.0, 0.0), |p| (p.zoom, p.offset_x, p.offset_y));
            changed |= scale.snap(z as f32);
            changed |= offset.snap([(z * ox) as f32, (z * oy) as f32]);
            let pull = item.pull.unwrap_or_default();
            let (offset, scale) = self.pull(item.index);
            changed |= offset.snap([pull.x as f32, pull.y as f32]);
            changed |= scale.snap(pull.scale as f32);
        }
        for t in &view.triggers {
            changed |= self.trigger_opacity(t.id).snap(t.opacity as f32);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ramka_core::{ItemView, Pose, ZoomView};

    #[test]
    fn publish_snaps_every_channel() {
        let mut lives = Lives::new();
        let mut view = ViewState::default();
        view.slides.track_translate_x = -412.5;
        view.morph.layer_opacity = 0.25;
        view.skin.content_opacity = 0.5;
        view.items = vec![ItemView {
            index: 2,
            zoom: Some(ZoomView {
                visual: Pose {
                    zoom: 2.0,
                    offset_x: 10.0,
                    offset_y: -3.0,
                },
                ..ZoomView::default()
            }),
            ..ItemView::default()
        }];
        assert!(lives.publish(&view));
        assert_eq!(lives.track().get(), [-412.5, 0.0]);
        assert_eq!(lives.layer_opacity().get(), 0.25);
        assert_eq!(lives.content_opacity().get(), 0.5);
        let (s, o) = lives.zoom(2);
        assert_eq!((s.get(), o.get()), (2.0, [20.0, -6.0]));
        assert!(!lives.publish(&view));
        view.preparing = true;
        assert!(lives.publish(&view));
        assert_eq!(lives.layer_opacity().get(), 0.0);
    }
}
