//! Per-slide zoom runtime: props/defaults, auto maxZoom + GES-301 quirk, content size and stage layout, reset
//! on index change, commits/`onZoomChange`, host attributes, chrome progress/hold (zoom-chrome), active bridge.
//! Ports `L/lightbox-zoom-runtime.tsx`, `L/lightbox-zoom.tsx`, `L/zoom-chrome.ts`.
//!
//! Spec: GES-130c, GES-300…303, GES-750…755, UI-104, UI-402. Owner: **C-ZENGINE**. Fields private; type stays
//! `Clone + Debug`.

use super::gestures::{GestureCtx, ZoomGestures};
use super::session::{ZoomSession, ZoomSessionDeps};
use crate::types::{FrameClock, Rect, Size};
use crate::view::{ZoomState, ZoomView};

/// Zoom part props (UI-801). `Default` = GES-300 defaults (implemented by W0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomProps {
    pub min_zoom: f64,
    /// `None` = auto (image natural px ÷ container; fallback 4).
    pub max_zoom: Option<f64>,
    pub zoom_step: f64,
    pub scroll_to_zoom: bool,
    pub wheel_sensitivity: f64,
    /// Content px.
    pub keyboard_pan_distance: f64,
    /// ms.
    pub double_click_delay: f64,
}

impl Default for ZoomProps {
    /// L/lightbox-zoom.tsx:113-118: 1, auto (fallback 4), 2, false, 100, 50, 300 ms.
    fn default() -> Self {
        ZoomProps {
            min_zoom: 1.0,
            max_zoom: None,
            zoom_step: 2.0,
            scroll_to_zoom: false,
            wheel_sensitivity: 100.0,
            keyboard_pan_distance: 50.0,
            double_click_delay: 300.0,
        }
    }
}

/// Layout facts for one slide's zoom engine (client px).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZoomMeasure {
    pub host: Rect,
    pub viewport: Rect,
    /// Untransformed media size.
    pub content: Size,
    pub image_natural: Option<Size>,
    /// The image source changed since the last measure.
    pub image_changed: bool,
}

/// `bindZoomChrome` output; outer `Some` = changed this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChromeOut {
    pub zoomed: Option<bool>,
    pub progress: Option<Option<f64>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EngineEvent {
    /// `onZoomChange(zoom)` (committed).
    ZoomChange(f64),
    Haptic,
}

/// L/zoom-chrome.ts:24-27: `clamp((scale − min) / (min(max, min + 1) − min), 0, 1)`.
pub fn zoom_progress_from_scale(scale: f64, min_zoom: f64, max_zoom: f64) -> f64 {
    let _ = (scale, min_zoom, max_zoom);
    todo!("C-ZENGINE")
}

#[derive(Clone, Debug)]
pub struct ZoomEngine {
    _owned_by_c_zengine: (),
}

impl ZoomEngine {
    pub fn new(index: usize, props: ZoomProps, reduced_motion: bool) -> Self {
        let _ = (index, props, reduced_motion);
        todo!("C-ZENGINE")
    }
    pub fn set_props(&mut self, props: ZoomProps) {
        let _ = props;
        todo!("C-ZENGINE")
    }
    pub fn measure(&mut self, m: &ZoomMeasure) {
        let _ = m;
        todo!("C-ZENGINE")
    }
    /// `replacePose` reset + GES-301 quirk.
    pub fn on_active_index_change(&mut self, active: usize) {
        let _ = active;
        todo!("C-ZENGINE")
    }
    pub fn deps(&self) -> ZoomSessionDeps {
        todo!("C-ZENGINE")
    }
    pub fn session_mut(&mut self) -> &mut ZoomSession {
        todo!("C-ZENGINE")
    }
    pub fn split(&mut self) -> (&mut ZoomGestures, &mut ZoomSession) {
        todo!("C-ZENGINE")
    }
    pub fn props(&self) -> ZoomProps {
        todo!("C-ZENGINE")
    }
    pub fn state(&self) -> ZoomState {
        todo!("C-ZENGINE")
    }
    pub fn view(&self) -> ZoomView {
        todo!("C-ZENGINE")
    }
    /// GES-752 hold logic.
    pub fn chrome(&mut self, is_active: bool) -> ChromeOut {
        let _ = is_active;
        todo!("C-ZENGINE")
    }
    pub fn on_frame(&mut self, fc: FrameClock, gctx: &GestureCtx) -> Vec<EngineEvent> {
        let _ = (fc, gctx);
        todo!("C-ZENGINE")
    }
    pub fn next_deadline(&self) -> Option<crate::types::Ms> {
        todo!("C-ZENGINE")
    }
    pub fn wants_frame(&self) -> bool {
        todo!("C-ZENGINE")
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
