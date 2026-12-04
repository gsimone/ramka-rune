//! `LightboxCore`: the aggregate that owns every sub-machine by value and emulates the HTML event loop
//! (PLAN §3.2): timers → input dispatch → scroll steps → rAF callbacks (fixed order) → `ViewState`. Applies
//! cross-machine effects, routes `Action`s (`navigate` through the strip, UI-005), runs skin transitions
//! (§4.10).
//!
//! Owner: **I-CORE** (integrator). All times are lightbox-clock ms (`now = tx.clock() * 1000`). Fields private.

use crate::css::SkinTransitions;
use crate::input::{Action, Consumed, HitTarget, Input};
use crate::root::{ItemSpec, RootConfig, TriggerSpec};
use crate::types::{Ms, Point, ScrollProfile};
use crate::view::{Effect, FrameOut, LightboxEvent, Measurements, ViewState};
use crate::zoom::ZoomProps;

/// Everything configurable on one lightbox (Root + Slides + Content + Zoom + Strip props).
#[derive(Clone, Debug, PartialEq)]
pub struct LightboxConfig {
    pub root: RootConfig,
    /// Zoom props applied to every slide's engine (per-slide overrides come from the pass registry).
    pub zoom: ZoomProps,
    /// Slides `preload` (default 1).
    pub preload: usize,
    /// Content `pullToClose` (default true).
    pub pull_to_close: bool,
    pub scroll_profile: ScrollProfile,
    /// ThumbnailStrip `scrubOnSelect` (default true).
    pub scrub_on_select: bool,
    /// A Stage part is mounted.
    pub has_stage: bool,
    pub skin: SkinTransitions,
}

impl Default for LightboxConfig {
    fn default() -> Self {
        LightboxConfig {
            root: RootConfig::default(),
            zoom: ZoomProps::default(),
            preload: 1,
            pull_to_close: true,
            // docs/DECISIONS.md: Chrome desktop is the reference engine.
            scroll_profile: ScrollProfile::Chromium,
            scrub_on_select: true,
            has_stage: false,
            skin: SkinTransitions::default(),
        }
    }
}

/// Platform facts (binding: `cx.is_reduced_motion()`, low-end probe, Safari gesture events).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Environment {
    pub reduced_motion: bool,
    pub low_end: bool,
    pub has_gesture_events: bool,
}

#[derive(Clone, Debug)]
pub struct LightboxCore {
    _owned_by_i_core: (),
}

impl LightboxCore {
    pub fn new(cfg: LightboxConfig) -> Self {
        let _ = cfg;
        todo!("I-CORE")
    }
    pub fn config(&self) -> &LightboxConfig {
        todo!("I-CORE")
    }
    pub fn set_config(&mut self, cfg: LightboxConfig, now: Ms) {
        let _ = (cfg, now);
        todo!("I-CORE")
    }
    pub fn set_environment(&mut self, env: Environment) {
        let _ = env;
        todo!("I-CORE")
    }
    pub fn set_items(&mut self, items: &[ItemSpec]) {
        let _ = items;
        todo!("I-CORE")
    }
    pub fn set_triggers(&mut self, t: &[TriggerSpec]) {
        let _ = t;
        todo!("I-CORE")
    }
    pub fn measure(&mut self, m: Measurements, now: Ms) {
        let _ = (m, now);
        todo!("I-CORE")
    }
    pub fn hit_target(&self, p: Point) -> HitTarget {
        let _ = p;
        todo!("I-CORE")
    }
    /// Fires timers with `due <= t` first (PLAN §3.2 step 1), then dispatches synchronously.
    pub fn input(&mut self, ev: Input, now: Ms) -> Consumed {
        let _ = (ev, now);
        todo!("I-CORE")
    }
    pub fn action(&mut self, a: Action, now: Ms) {
        let _ = (a, now);
        todo!("I-CORE")
    }
    pub fn frame(&mut self, now: Ms) -> FrameOut {
        let _ = now;
        todo!("I-CORE")
    }
    pub fn view(&self) -> &ViewState {
        todo!("I-CORE")
    }
    pub fn take_effects(&mut self) -> Vec<Effect> {
        todo!("I-CORE")
    }
    pub fn take_events(&mut self) -> Vec<LightboxEvent> {
        todo!("I-CORE")
    }
}

#[cfg(test)]
#[path = "lightbox_tests.rs"]
mod tests;
