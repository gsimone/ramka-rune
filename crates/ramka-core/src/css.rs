//! CSS Transitions Level 1 emulation (§3–4): start from the current value, reversing-shortening factor,
//! `transition-delay`, `@starting-style` first frame, and the `visibility` step. No ramka source file.
//!
//! Spec: UI-700, 701, 621, TRG-020…022, EMU-005, AT-H07 samples (ROOT_FADE/360: 0.826 @ 90 ms, 0.972 @
//! 180 ms; EASE/200: 0.802 @ 100 ms). Owner: **C-CSS**. Time: lightbox-clock ms. A transition started in
//! frame F at `now` is first sampled at that same `now` (value = start value) — callers start transitions
//! from `frame()`/handlers with the frame time, matching "style change event" timing.

use crate::easing::Easing;
use crate::types::Ms;

/// A declared transition for one property (`transition: <prop> duration easing delay`).
#[derive(Clone, Debug, PartialEq)]
pub struct TransitionSpec {
    pub duration_ms: f64,
    pub easing: Easing,
    /// `transition-delay`, ms (default 0).
    pub delay_ms: f64,
    /// `@starting-style` value used for the first frame after mount (UI-701); `None` = no starting style.
    pub starting_style: Option<f64>,
}

/// Content/Backdrop skin transitions declared by the app to core (PLAN §4.10).
#[derive(Clone, Debug)]
pub struct SkinTransitions {
    pub content: Option<TransitionSpec>,
    pub backdrop: Option<TransitionSpec>,
    /// Backdrop resting opacity as a function of pull progress (homepage: `1 − 0.6·p`, UI-607).
    pub backdrop_target: fn(f64) -> f64,
}

fn backdrop_full(_pull_progress: f64) -> f64 {
    1.0
}

impl PartialEq for SkinTransitions {
    fn eq(&self, other: &Self) -> bool {
        self.content == other.content
            && self.backdrop == other.backdrop
            && std::ptr::fn_addr_eq(self.backdrop_target, other.backdrop_target)
    }
}

impl Default for SkinTransitions {
    fn default() -> Self {
        SkinTransitions {
            content: None,
            backdrop: None,
            backdrop_target: backdrop_full,
        }
    }
}

/// One numeric property under CSS transition semantics.
#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    /// Current target (computed value after the last style change).
    target: f64,
    /// Running transition: `(start_value, end_value, start_time incl. delay, duration, easing,
    /// reversing_adjusted_start_value, reversing_shortening_factor)` — layout is the owner's choice.
    running: Option<RunningTransition>,
}

/// Internal state of a running transition (fields owned by C-CSS).
#[derive(Clone, Debug, PartialEq)]
pub struct RunningTransition {
    pub start_value: f64,
    pub end_value: f64,
    pub start_time: Ms,
    pub duration_ms: f64,
    pub easing: Easing,
    pub reversing_adjusted_start_value: f64,
    pub reversing_shortening_factor: f64,
}

impl Transition {
    /// A property at rest at `value` (no transition).
    pub fn new(value: f64) -> Self {
        Transition {
            target: value,
            running: None,
        }
    }
    /// Element mounted this frame with `@starting-style` `spec.starting_style` and resting value `target`:
    /// transitions from the starting value at `now` (UI-701). Without a starting style, rests at `target`.
    pub fn mount(target: f64, spec: &TransitionSpec, now: Ms) -> Self {
        let _ = (target, spec, now);
        todo!("C-CSS")
    }
    /// Style change at `now` to `target` under `spec` (CSS Transitions L1 §3: from the current value; the
    /// reversing-shortening rule when `target` equals the running transition's reversing-adjusted start
    /// value; `duration + delay <= 0` ⇒ jump). `None` spec (no transition declared, e.g. while pulling) ⇒
    /// cancel and jump to `target`.
    pub fn set_target(&mut self, target: f64, spec: Option<&TransitionSpec>, now: Ms) {
        let _ = (target, spec, now);
        todo!("C-CSS")
    }
    /// Jump to `value` cancelling any transition.
    pub fn snap(&mut self, value: f64) {
        self.target = value;
        self.running = None;
    }
    /// The animated value at `now` (start value during the delay).
    pub fn value(&self, now: Ms) -> f64 {
        let _ = now;
        todo!("C-CSS")
    }
    pub fn target(&self) -> f64 {
        self.target
    }
    /// True while a transition is running or delayed at `now`.
    pub fn is_running(&self, now: Ms) -> bool {
        let _ = now;
        todo!("C-CSS")
    }
    /// Drop a finished transition (call once per frame); returns true if it finished at/before `now`
    /// (≙ `transitionend`).
    pub fn on_frame(&mut self, now: Ms) -> bool {
        let _ = now;
        todo!("C-CSS")
    }
    /// End time of the running transition (start + delay + duration), if any.
    pub fn end_time(&self) -> Option<Ms> {
        self.running.as_ref().map(|r| r.start_time + r.duration_ms)
    }
}

/// `visibility` transitioned alongside opacity (UI-621): interpolates as a step that is visible whenever
/// either endpoint is visible — hiding stays visible until `delay + duration` elapses, showing is
/// immediate.
#[derive(Clone, Debug, PartialEq)]
pub struct VisibilityTransition {
    visible_target: bool,
    hide_at: Option<Ms>,
}

impl VisibilityTransition {
    pub fn new(visible: bool) -> Self {
        VisibilityTransition {
            visible_target: visible,
            hide_at: None,
        }
    }
    /// Change at `now`; `spec` gives duration + delay of the visibility transition (`None` = instant).
    pub fn set_visible(&mut self, visible: bool, spec: Option<&TransitionSpec>, now: Ms) {
        let _ = (visible, spec, now);
        todo!("C-CSS")
    }
    /// Effective visibility at `now` (hit-testable / tabbable iff true).
    pub fn visible(&self, now: Ms) -> bool {
        let _ = now;
        todo!("C-CSS")
    }
}

/// A keyed set of numeric transitions (demo skins: one entry per hideable property).
#[derive(Clone, Debug, PartialEq)]
pub struct TransitionSet<K: Copy + Eq> {
    pub entries: Vec<(K, Transition)>,
}

impl<K: Copy + Eq> Default for TransitionSet<K> {
    fn default() -> Self {
        TransitionSet {
            entries: Vec::new(),
        }
    }
}

impl<K: Copy + Eq> TransitionSet<K> {
    pub fn new() -> Self {
        Self::default()
    }
    /// Get or create (at rest at `initial`) the transition for `key`.
    pub fn entry(&mut self, key: K, initial: f64) -> &mut Transition {
        let _ = (key, initial);
        todo!("C-CSS")
    }
    pub fn value(&self, key: K, now: Ms) -> Option<f64> {
        let _ = (key, now);
        todo!("C-CSS")
    }
    /// Any transition still running at `now`.
    pub fn any_running(&self, now: Ms) -> bool {
        let _ = now;
        todo!("C-CSS")
    }
}

#[cfg(test)]
#[path = "css_tests.rs"]
mod tests;
