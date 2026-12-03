//! Composited open/close morph math (MOR-001…072). **Module layout frozen (W0-SKEL)**; contents owned by
//! **C-MORPHMATH**: [`timing`] (L/vt-timing.ts), [`radius`] (L/vt-morph-radius.ts + resolveMorphBorderRadius),
//! [`composited`] (keyframe sampling of L/vt-composited-morph.ts, crossfade schedule of
//! L/vt-structural-styles.ts, shouldUseCrossfade), [`frame`] (`MorphRun` sampler → `FlightFrame`).
//! Orchestration lives in `root::lifecycle` (C-ROOT); rendering in `ramka::flight` (I-FLIGHT).

pub mod composited;
pub mod frame;
pub mod radius;
pub mod timing;

pub use frame::{Endpoint, MorphPlan, MorphRun};
pub use timing::{MorphEase, ViewTransitionTimingSpec};

#[cfg(test)]
mod tests;
