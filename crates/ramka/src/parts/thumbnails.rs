//! Thumbnail parts (`L/lightbox-thumbnail-strip.tsx`, `-track.tsx`, `L/lightbox-thumbnail.tsx`,
//! `-group.tsx`): ThumbnailStrip root (`keys::strip_root()`, clip), Track (`keys::strip_track()`, tablist,
//! `focus_group`, padding `StripView.pad_start/end`, `live_offset` `track_x`), Thumbnail (`keys::thumb(i)`, tab,
//! roving tab stop, selected, activation → `Action::SelectThumb`), ThumbnailGroup (non-strip tablist).
//!
//! Spec: UI-305, 500…506, 512, 515, STY-022, STY-032. Owner: **B-THUMBS**.

use ramka_core::StripView;
use rune::{Cx, El, Pixels};

use crate::ctx::Lb;

pub struct ThumbnailStrip<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) children: Vec<El>,
    pub(crate) style: Option<super::StyleFn<'a, StripView>>,
}

pub fn thumbnail_strip<'a, S: 'static>(lb: &'a Lb<'a, S>) -> ThumbnailStrip<'a, S> {
    ThumbnailStrip {
        lb,
        children: Vec::new(),
        style: None,
    }
}

impl<'a, S: 'static> ThumbnailStrip<'a, S> {
    /// Usually one `thumbnail_strip_track` plus consumer chrome (indicator).
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    pub fn with_state(mut self, f: impl Fn(El, &StripView) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = (cx, self.lb);
        todo!("B-THUMBS")
    }
}

pub struct ThumbnailStripTrack<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) gap: f32,
    pub(crate) children: Vec<El>,
}

pub fn thumbnail_strip_track<'a, S: 'static>(lb: &'a Lb<'a, S>) -> ThumbnailStripTrack<'a, S> {
    ThumbnailStripTrack {
        lb,
        gap: 0.0,
        children: Vec::new(),
    }
}

impl<'a, S: 'static> ThumbnailStripTrack<'a, S> {
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
    /// Thumbnails in index order.
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = (cx, self.lb);
        todo!("B-THUMBS")
    }
}

pub struct Thumbnail<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) index: usize,
    pub(crate) image: Option<Pixels>,
    pub(crate) size: Option<(f32, f32)>,
    pub(crate) radius: f32,
    pub(crate) label: Option<String>,
    pub(crate) children: Vec<El>,
}

pub fn thumbnail<'a, S: 'static>(lb: &'a Lb<'a, S>, index: usize) -> Thumbnail<'a, S> {
    Thumbnail {
        lb,
        index,
        image: None,
        size: None,
        radius: 0.0,
        label: None,
        children: Vec::new(),
    }
}

impl<'a, S: 'static> Thumbnail<'a, S> {
    pub fn image(mut self, pixels: &Pixels) -> Self {
        self.image = Some(pixels.clone());
        self
    }
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = Some((w, h));
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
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
        let _ = (cx, self.lb, self.index);
        todo!("B-THUMBS")
    }
}

pub struct ThumbnailGroup<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) children: Vec<El>,
}

pub fn thumbnail_group<'a, S: 'static>(lb: &'a Lb<'a, S>) -> ThumbnailGroup<'a, S> {
    ThumbnailGroup {
        lb,
        children: Vec::new(),
    }
}

impl<'a, S: 'static> ThumbnailGroup<'a, S> {
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = (cx, self.lb);
        todo!("B-THUMBS")
    }
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: B-THUMBS replaces this with real tests (use LightboxState::for_test + rune::Runtime)"]
    fn placeholder() {}
}
