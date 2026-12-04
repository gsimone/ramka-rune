//! CSS Transitions Level 1 emulation (§3–4): start from the current value, reversing-shortening factor,
//! `transition-delay`, `@starting-style` first frame, and the `visibility` step. No ramka source file.
//!
//! Spec: UI-700, 701, 621, TRG-020…022, EMU-005, AT-H07 samples (ROOT_FADE/360: 0.826 @ 90 ms, 0.972 @
//! 180 ms; EASE/200: 0.802 @ 100 ms). Owner: **C-CSS**. Time: lightbox-clock ms. A transition started in
//! frame F at `now` is first sampled at that same `now` (value = start value) — callers start transitions
//! from `frame()`/handlers with the frame time, matching "style change event" timing.
//!
//! The algorithm is CSS Transitions Level 1 §3 "Starting of transitions" (W3C Working Draft, 8 Jan 2026):
//! the *before-change style* is the property's current animated value, the *after-change style* is the new
//! target, and a style change starts a transition from the current value, multiplies the declared duration
//! by the reversing-shortening factor when it reverses a running transition back to its reversing-adjusted
//! start value, and folds `transition-delay` into the start time (a negative delay shortens the reversal
//! proportionally). §4 "Application of transitions" gives the sampling rule: at/before the start time the
//! value is the start value; after it, `start + (end - start) · easing((now − start) / duration)`.
//! Completion (≙ `transitionend`) happens at/after the end time, detected by [`Transition::on_frame`].

use crate::easing::Easing;
use crate::js::{js_max, js_min, lerp};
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

/// CSS Transitions L1 §3: `combined duration = max(matching transition duration, 0s) + matching
/// transition delay`. A transition only starts (or replaces a running one) when this is `> 0`; NaN (a
/// malformed spec) compares false, as in JS.
fn combined_duration(spec: &TransitionSpec) -> f64 {
    js_max(spec.duration_ms, 0.0) + spec.delay_ms
}

/// One numeric property under CSS transition semantics.
///
/// The spec's set of *completed transitions* is not modelled: a `Transition` is one property of one
/// element, so once a transition has completed the next style change is compared with the resting target
/// directly. The completed set only stops an inherited property from re-transitioning when the inherited
/// end value did not change, which cannot arise for a per-element property here.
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

impl RunningTransition {
    /// CSS L1 §3: `end time = start time + matching transition duration` (`start_time` already includes
    /// the delay).
    fn end_time(&self) -> Ms {
        self.start_time + self.duration_ms
    }

    /// The timing-function input at `now` used for the reversing-shortening factor. During the delay
    /// phase the animation is in its before phase, so its progress is 0 (CSS L1 §4); the caller applies
    /// the timing function to that input.
    fn progress(&self, now: Ms) -> f64 {
        if now < self.start_time {
            0.0
        } else if self.duration_ms <= 0.0 || now >= self.end_time() {
            // A zero-duration transition completes at its start time: at exactly that instant the
            // timing function's output is 1 (Chromium-verified), not 0.
            1.0
        } else {
            (now - self.start_time) / self.duration_ms
        }
    }

    /// CSS L1 §4: during the delay the animation is in its *before* phase — progress 0 with the
    /// timing function applied. For `linear`/`cubic-bezier` that output is 0, so the delay holds the
    /// start value; a `linear()` whose first stop is not 0 yields that stop instead (Chromium-verified).
    /// A non-positive duration has no duration phase, so the transition completes at its start time and
    /// the value there is already the end value; at/after any end time the transition is complete (§5),
    /// so the computed value is the end value — never an extrapolation past it, even if
    /// [`Transition::on_frame`] has not dropped it yet.
    fn value_at(&self, now: Ms) -> f64 {
        if now < self.start_time {
            let eased = self.easing.eval(0.0);
            return lerp(self.start_value, self.end_value, eased);
        }
        if self.duration_ms <= 0.0 {
            // No duration phase: the transition completes exactly at the start time, so at that
            // instant the computed value is already the end value (zero-duration transitions with a
            // positive delay flip at the end of the delay; Chromium-verified).
            return self.end_value;
        }
        if now >= self.end_time() {
            return self.end_value;
        }
        let p = (now - self.start_time) / self.duration_ms;
        let eased = self.easing.eval(p);
        // JS `a + (b - a) * t` (the operation order every interpolator uses).
        lerp(self.start_value, self.end_value, eased)
    }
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
    /// transitions from the starting value at `now` (UI-701, EMU-005). Without a starting style, rests at
    /// `target`.
    ///
    /// This is the element-insertion case of CSS L1 §3: the starting style plays the role of the
    /// before-change style, so the transition's start value is `starting_style`, its
    /// reversing-adjusted start value is the same, and its reversing-shortening factor is 1. At `now`
    /// (the first sampled frame) the value is the delay-phase value — the starting value for the usual
    /// `linear`/`cubic-bezier` easings with a non-negative delay — exactly like the browser's first
    /// painted frame.
    // @starting-style / UI-701, EMU-005
    pub fn mount(target: f64, spec: &TransitionSpec, now: Ms) -> Self {
        let mut transition = Transition::new(target);
        if let Some(start_value) = spec.starting_style
            && start_value != target
            && combined_duration(spec) > 0.0
        {
            transition.running = Some(RunningTransition {
                start_value,
                end_value: target,
                start_time: now + spec.delay_ms,
                duration_ms: spec.duration_ms,
                easing: spec.easing.clone(),
                reversing_adjusted_start_value: start_value,
                reversing_shortening_factor: 1.0,
            });
        }
        transition
    }
    /// Style change at `now` to `target` under `spec` (CSS Transitions L1 §3: from the current value; the
    /// reversing-shortening rule when `target` equals the running transition's reversing-adjusted start
    /// value; `duration + delay <= 0` ⇒ jump). `None` spec (no transition declared, e.g. while pulling) ⇒
    /// cancel and jump to `target`.
    // CSS Transitions L1 §3 "Starting of transitions" / UI-700
    pub fn set_target(&mut self, target: f64, spec: Option<&TransitionSpec>, now: Ms) {
        let Some(spec) = spec else {
            // No matching transition-property value ⇒ cancel the running transition (CSS L1 §3).
            self.snap(target);
            return;
        };
        // The before-change style, with declarative animations updated to the current time (CSS L1 §3).
        let current = self.value(now);
        let combined = combined_duration(spec);
        match self.running.clone() {
            None => {
                // Element has no running transition: start one if the value changed and the combined
                // duration is positive.
                if current != target && combined > 0.0 {
                    self.running = Some(RunningTransition {
                        start_value: current,
                        end_value: target,
                        start_time: now + spec.delay_ms,
                        duration_ms: spec.duration_ms,
                        easing: spec.easing.clone(),
                        reversing_adjusted_start_value: current,
                        reversing_shortening_factor: 1.0,
                    });
                }
            }
            Some(old) => {
                if old.end_value == target {
                    // The property's end value did not change ⇒ the running transition is left alone.
                } else if current == target {
                    // The current value already equals the after-change value ⇒ cancel (no new
                    // transition is started), leaving the property where it is.
                    self.running = None;
                } else if combined <= 0.0 {
                    // Combined duration <= 0 ⇒ cancel and jump to the after-change value.
                    self.running = None;
                } else if old.reversing_adjusted_start_value == target {
                    // Reversal (CSS L1 §3): the new reversing-adjusted start value is the old end value,
                    // and the new factor measures how much of the old transition's value space the old
                    // transition had traversed at the change.
                    let output = old.easing.eval(old.progress(now));
                    let factor = js_min(
                        js_max(
                            (output * old.reversing_shortening_factor
                                + (1.0 - old.reversing_shortening_factor))
                                .abs(),
                            0.0,
                        ),
                        1.0,
                    );
                    // A negative delay is shortened by the new factor, a non-negative one is used as is.
                    let start_time = now
                        + if spec.delay_ms >= 0.0 {
                            spec.delay_ms
                        } else {
                            factor * spec.delay_ms
                        };
                    self.running = Some(RunningTransition {
                        start_value: current,
                        end_value: target,
                        start_time,
                        duration_ms: spec.duration_ms * factor,
                        easing: spec.easing.clone(),
                        reversing_adjusted_start_value: old.end_value,
                        reversing_shortening_factor: factor,
                    });
                } else {
                    // Mid-flight change to an unrelated value: start from the current value with the
                    // declared duration and a fresh factor.
                    self.running = Some(RunningTransition {
                        start_value: current,
                        end_value: target,
                        start_time: now + spec.delay_ms,
                        duration_ms: spec.duration_ms,
                        easing: spec.easing.clone(),
                        reversing_adjusted_start_value: current,
                        reversing_shortening_factor: 1.0,
                    });
                }
            }
        }
        self.target = target;
    }
    /// Move a running transition's start to `now` (keeping its values, delay and duration): a transition
    /// created by a style change that Chrome first renders at a later frame starts at that frame's time.
    pub fn restart_at(&mut self, now: Ms, spec: &TransitionSpec) {
        if let Some(running) = self.running.as_mut() {
            running.start_time = now + spec.delay_ms;
        }
    }
    /// Jump to `value` cancelling any transition.
    pub fn snap(&mut self, value: f64) {
        self.target = value;
        self.running = None;
    }
    /// The animated value at `now` (start value during the delay).
    pub fn value(&self, now: Ms) -> f64 {
        match &self.running {
            Some(running) => running.value_at(now),
            None => self.target,
        }
    }
    pub fn target(&self) -> f64 {
        self.target
    }
    /// True while a transition is running or delayed at `now`.
    pub fn is_running(&self, now: Ms) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| now < running.end_time())
    }
    /// Drop a finished transition (call once per frame); returns true if it finished at/before `now`
    /// (≙ `transitionend`).
    // CSS L1 §5 "Completion of transitions" / EMU-005
    pub fn on_frame(&mut self, now: Ms) -> bool {
        let finished = self
            .running
            .as_ref()
            .is_some_and(|running| now >= running.end_time());
        if finished {
            self.running = None;
        }
        finished
    }
    /// End time of the running transition (`start_time + duration_ms`, where `start_time` already includes
    /// the delay — CSS L1 §3), if any.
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
    // UI-621 (chrome hide recipe: `visibility 0s linear 200ms` when hiding, `0s` when showing)
    pub fn set_visible(&mut self, visible: bool, spec: Option<&TransitionSpec>, now: Ms) {
        let Some(spec) = spec else {
            // `transition: none` (e.g. the dismissing chrome) ⇒ flip immediately.
            self.visible_target = visible;
            self.hide_at = None;
            return;
        };
        if visible {
            // Showing: visibility is "visible" whenever either endpoint is visible, so the step lands
            // immediately even while the paired opacity transition runs.
            self.visible_target = true;
            self.hide_at = None;
        } else {
            // Hiding: the step keeps the element visible through the whole combined duration, then flips
            // to hidden at the end (at exactly `hide_at` it is hidden — visible only for `now < hide_at`).
            // Re-setting `hidden` while the hide is pending does not re-arm the timer: the running
            // transition's end value already equals the after-change value (CSS L1 §3).
            if self.visible_target && self.hide_at.is_none() {
                self.hide_at = Some(now + combined_duration(spec));
            }
            self.visible_target = false;
        }
    }
    /// Effective visibility at `now` (hit-testable / tabbable iff true).
    pub fn visible(&self, now: Ms) -> bool {
        match self.hide_at {
            Some(hide_at) => now < hide_at,
            None => self.visible_target,
        }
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
        match self.entries.iter().position(|(k, _)| *k == key) {
            Some(index) => &mut self.entries[index].1,
            None => {
                self.entries.push((key, Transition::new(initial)));
                let index = self.entries.len() - 1;
                &mut self.entries[index].1
            }
        }
    }
    pub fn value(&self, key: K, now: Ms) -> Option<f64> {
        self.entries
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, transition)| transition.value(now))
    }
    /// Any transition still running at `now`.
    pub fn any_running(&self, now: Ms) -> bool {
        self.entries
            .iter()
            .any(|(_, transition)| transition.is_running(now))
    }
}

#[cfg(test)]
#[path = "css_tests.rs"]
mod tests;
