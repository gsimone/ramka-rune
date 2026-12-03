//! Live channels the binding publishes `ViewState` to with `Live::snap` (f64 → f32 here only): track
//! offset, zoom wrapper scale/offset per slide, pull transform, strip track, layer/backdrop/content opacity,
//! flight rects. Owner: **I-BIND**.

/// All `rune::Live` handles of one lightbox (fields owned by I-BIND).
pub struct Lives {
    _owned_by_i_bind: (),
}

impl Default for Lives {
    fn default() -> Self {
        Self::new()
    }
}

impl Lives {
    pub fn new() -> Self {
        todo!("I-BIND")
    }
    /// Publish a view (`Live::snap` every changed channel).
    pub fn publish(&mut self, view: &ramka_core::ViewState) {
        let _ = view;
        todo!("I-BIND")
    }
}
