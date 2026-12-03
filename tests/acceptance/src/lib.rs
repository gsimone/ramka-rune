//! Headless acceptance harness (PLAN §4.9, SPEC-ui §12.1 H-01…H-08): device profiles (H-02), settle (H-03),
//! zoomSettled (H-04), dragBy (H-05), touchDrag (H-06), centreOf (H-07), phase recorder (H-08), scenario
//! replay (`scenario`). Drives the real demo through `rune::Runtime` with a virtual clock. Owner: **T-HARNESS**.
//!
//! Units: Rune points / f32 at this boundary; `t_ms` = elapsed virtual ms since `H::new`.

pub mod scenario;

use ramka::core::{MorphPhase, Pose, ViewState};
use ramka_demo::{DemoApp, FixtureKind};

pub use scenario::{Scenario, Trace};

/// Device profiles (H-02).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Device {
    /// 1280 × 720, scale 2, mouse.
    Desktop1280,
    /// 412 × 839 (Pixel 7), scale 2.625, touch.
    Pixel7,
    /// 393 × 852 (iPhone 15), scale 3, touch.
    IPhone15,
    Custom {
        width: f32,
        height: f32,
        scale: f32,
        touch: bool,
    },
}

/// Records morph phase changes with their virtual times (H-08).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhaseRecorder {
    /// `(t_ms, phase)` transitions in order.
    pub changes: Vec<(f64, MorphPhase)>,
}

/// The harness.
pub struct H {
    pub rt: rune::Runtime<DemoApp>,
    pub t_ms: f64,
    pub phases: PhaseRecorder,
    /// Commit counts per frame (perf assertions).
    pub writes: Vec<usize>,
}

impl H {
    pub fn new(kind: FixtureKind, device: Device) -> H {
        let _ = (kind, device);
        todo!("T-HARNESS")
    }
    /// One frame at the harness frame interval (1/120 s).
    pub fn frame(&mut self) {
        todo!("T-HARNESS")
    }
    pub fn run_ms(&mut self, ms: f64) {
        let _ = ms;
        todo!("T-HARNESS")
    }
    /// H-03.
    pub fn settle_open(&mut self) {
        todo!("T-HARNESS")
    }
    /// H-04: run until the active zoom pose stops changing; returns it.
    pub fn zoom_settled(&mut self) -> Pose {
        todo!("T-HARNESS")
    }
    pub fn click(&mut self, key: &str) {
        let _ = key;
        todo!("T-HARNESS")
    }
    pub fn tap(&mut self, key: &str) {
        let _ = key;
        todo!("T-HARNESS")
    }
    pub fn key(&mut self, k: rune::Key) {
        let _ = k;
        todo!("T-HARNESS")
    }
    pub fn key_mods(&mut self, k: rune::Key, mods: rune::Mods) {
        let _ = (k, mods);
        todo!("T-HARNESS")
    }
    /// H-05 mouse drag.
    pub fn drag_by(&mut self, from: [f32; 2], d: [f32; 2]) {
        let _ = (from, d);
        todo!("T-HARNESS")
    }
    /// H-06 touch drag.
    pub fn touch_drag(&mut self, from: [f32; 2], d: [f32; 2]) {
        let _ = (from, d);
        todo!("T-HARNESS")
    }
    pub fn wheel(&mut self, at: [f32; 2], dx: f32, dy: f32, ctrl: bool) {
        let _ = (at, dx, dy, ctrl);
        todo!("T-HARNESS")
    }
    pub fn pinch(&mut self, at: [f32; 2], scale: f32, steps: u32) {
        let _ = (at, scale, steps);
        todo!("T-HARNESS")
    }
    /// H-07.
    pub fn centre_of(&self, key: &str) -> [f32; 2] {
        let _ = key;
        todo!("T-HARNESS")
    }
    /// Presented rect `[x, y, w, h]`.
    pub fn rect(&self, key: &str) -> [f32; 4] {
        let _ = key;
        todo!("T-HARNESS")
    }
    pub fn opacity(&self, key: &str) -> f32 {
        let _ = key;
        todo!("T-HARNESS")
    }
    pub fn view(&self) -> &ViewState {
        todo!("T-HARNESS")
    }
    pub fn focus_key(&self) -> Option<String> {
        todo!("T-HARNESS")
    }
    pub fn phase_duration(&self, p: MorphPhase) -> Option<f64> {
        let _ = p;
        todo!("T-HARNESS")
    }
    /// Replay a scenario (same JSON as `tools/live`, PLAN §7.4) and return the trace.
    pub fn replay(&mut self, scenario: &Scenario) -> Trace {
        let _ = scenario;
        todo!("T-HARNESS")
    }
}
