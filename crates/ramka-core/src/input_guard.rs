//! Port of `L/vt-input-guard.ts` as a ref-counted guard object (holds, touch tails, 1000 ms wheel quiet,
//! 50 ms stream gap, close-tail, pass-through latch). The TS guard is module-global across Roots; the port
//! keeps one per `LightboxCore` (one Root per app in practice).
//!
//! Spec: OPN-040, OPN-041, EMU-018. Owner: **C-GUARD**. Time: event timestamps / lightbox-clock ms.
//!
//! Deviations from the TS mechanics, all of them SKP-016 (input-guard mechanics are not ported, only the
//! observable OPN-040/OPN-041 behaviour):
//! - the `overscroll-behavior-x: none` root style is not modelled (the host page owns it);
//! - passive/non-passive listener swapping is not modelled — `on_wheel` returns a [`WheelVerdict`] instead;
//! - the capture-phase listeners are not registered here: the caller forwards `touchmove` with the event's
//!   `cancelable` flag ([`crate::input::TouchInput::cancelable`], ICR C-GUARD-1); the TS handler
//!   preventDefaults only cancelable moves (a non-cancelable move belongs to a scroll the browser already
//!   committed to).

use crate::types::Ms;

/// L/vt-input-guard.ts:70
pub const WHEEL_QUIET_MS: f64 = 1000.0;
/// L/vt-input-guard.ts:72
pub const WHEEL_STREAM_GAP_MS: f64 = 50.0;

/// Which morph acquired a hold (`acquireVtInputGuard(morph)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardMorph {
    Open,
    Close,
}

/// An idempotent release token (the TS release closure).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuardHold {
    pub id: u64,
    pub epoch: u64,
}

/// Verdict for one wheel event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelVerdict {
    /// Guard not attached or passing through: deliver normally.
    Pass,
    /// `preventDefault` + `stopPropagation`: no lightbox handler sees it.
    Swallow,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputGuard {
    pub hold_count: u32,
    pub epoch: u64,
    pub attached: bool,
    pub touch_in_flight: bool,
    /// Wheel quiet timer deadline (`setTimeout(onWheelQuiet, 1000)`).
    pub wheel_quiet: crate::timers::Timer,
    pub wheel_passthrough: bool,
    /// `lastWheelTime` (−∞ initially ⇒ `None`).
    pub last_wheel_time: Option<Ms>,
    pub close_start_time: Option<Ms>,
    pub close_tail: bool,
    /// Released holds (idempotence), by id.
    pub released: Vec<u64>,
    pub next_id: u64,
}

impl InputGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// L/vt-input-guard.ts:90-94 `detachIfIdle`.
    fn detach_if_idle(&mut self) {
        if self.hold_count == 0 && !self.touch_in_flight && !self.wheel_quiet.is_armed() {
            self.detach();
        }
    }

    /// L/vt-input-guard.ts:96-98 `onTouchStart`.
    fn on_touch_start_impl(&mut self) {
        self.touch_in_flight = true;
    }

    /// L/vt-input-guard.ts:114-121 `setWheelPassthrough` (the listener swap is SKP-016; only the flag is
    /// observable).
    fn set_wheel_passthrough(&mut self, passthrough: bool) {
        if self.wheel_passthrough == passthrough {
            return;
        }
        self.wheel_passthrough = passthrough;
    }

    /// L/vt-input-guard.ts:150-162 `attach` (DOM listeners + `overscroll-behavior-x` are SKP-016).
    fn attach(&mut self) {
        if self.attached {
            return;
        }
        self.attached = true;
        self.touch_in_flight = false;
    }

    /// L/vt-input-guard.ts:164-183 `detach`.
    fn detach(&mut self) {
        if !self.attached {
            return;
        }
        self.attached = false;
        self.wheel_passthrough = false;
        self.close_start_time = None;
        self.close_tail = false;
        self.wheel_quiet.clear();
    }

    /// L/vt-input-guard.ts:185-203 (`now` = `performance.now()` at acquire).
    pub fn acquire(&mut self, morph: GuardMorph, now: Ms) -> GuardHold {
        // `if (typeof document === 'undefined') return () => {};` — there is no document in core, so the
        // JS early return disappears with the whole DOM layer.
        self.hold_count += 1;
        self.attach();
        if morph == GuardMorph::Close {
            self.close_start_time = Some(now);
        }
        // A new morph (e.g. closing during an open's tail) swallows wheel again.
        self.set_wheel_passthrough(false);
        self.next_id += 1;
        GuardHold {
            id: self.next_id,
            epoch: self.epoch,
        }
    }

    /// The release closure (idempotent; stale epoch ⇒ no-op). L/vt-input-guard.ts:194-202.
    pub fn release(&mut self, hold: GuardHold) {
        if self.released.contains(&hold.id) || hold.epoch != self.epoch {
            return;
        }
        self.released.push(hold.id);
        self.hold_count -= 1;
        // Defer teardown while a gesture is still in flight (see the module comment of the TS).
        self.detach_if_idle();
    }

    /// `touchstart` (capture). The TS listener exists only while attached, so a touch that starts
    /// before the guard attaches is not tracked.
    pub fn on_touch_start(&mut self) {
        if !self.attached {
            return;
        }
        self.on_touch_start_impl();
    }

    /// `touchmove`: true ⇒ preventDefault (swallow the pan) while attached and `event.cancelable`.
    /// L/vt-input-guard.ts:100-106 (ICR C-GUARD-1).
    pub fn on_touch_move(&mut self, cancelable: bool) -> bool {
        // `if (event.cancelable) event.preventDefault();` — only reachable while the listeners are attached.
        self.attached && cancelable
    }

    /// `touchend`/`touchcancel` with `touches` remaining. L/vt-input-guard.ts:108-112.
    pub fn on_touch_settled(&mut self, touches: u32) {
        // `detach` removed the TS listeners; a settle that arrives afterwards is not seen.
        if !self.attached || touches > 0 {
            return;
        }
        self.touch_in_flight = false;
        self.detach_if_idle();
    }

    /// `wheel` at `t`; `targets_root` = the wheel stream's latched target is the root (stream started while
    /// the morph covered the screen, OPN-041). L/vt-input-guard.ts:123-143.
    pub fn on_wheel(&mut self, t: Ms, targets_root: bool) -> WheelVerdict {
        // The TS listener only exists while attached (added by `attach`, removed by `detach`).
        if !self.attached {
            return WheelVerdict::Pass;
        }
        // `clearTimeout(wheelQuietTimer); wheelQuietTimer = setTimeout(onWheelQuiet, WHEEL_QUIET_MS);`
        self.wheel_quiet.start(t, WHEEL_QUIET_MS);
        // `const gap = event.timeStamp - lastWheelTime;` with `lastWheelTime = -Infinity` initially.
        let gap = match self.last_wheel_time {
            Some(last) => t - last,
            None => t - f64::NEG_INFINITY,
        };
        self.last_wheel_time = Some(t);
        if let Some(close_start) = self.close_start_time {
            if t - close_start < WHEEL_STREAM_GAP_MS {
                self.close_tail = true;
            }
            self.close_start_time = None;
        }
        if self.wheel_passthrough {
            return WheelVerdict::Pass;
        }
        if self.hold_count == 0 && !targets_root && (!self.close_tail || gap >= WHEEL_STREAM_GAP_MS)
        {
            self.set_wheel_passthrough(true);
            return WheelVerdict::Pass;
        }
        // `event.preventDefault(); event.stopPropagation();`
        WheelVerdict::Swallow
    }

    /// Fire the wheel-quiet timer if due. L/vt-input-guard.ts:145-148 `onWheelQuiet`.
    ///
    /// The event loop (PLAN §3.2) fires timers with `due <= t` before dispatching input at `t`, so a
    /// 1000 ms-quiet timeout runs before a wheel event at or after its deadline, as in the browser.
    pub fn on_timers(&mut self, now: Ms) {
        if self.wheel_quiet.fire(now) {
            self.detach_if_idle();
        }
    }

    pub fn next_deadline(&self) -> Option<Ms> {
        self.wheel_quiet.due()
    }

    /// Guard listeners attached (touch pans swallowed while true).
    pub fn is_attached(&self) -> bool {
        self.attached
    }

    /// `resetVtInputGuardForTesting`. L/vt-input-guard.ts:211-219.
    pub fn reset(&mut self) {
        self.hold_count = 0;
        self.epoch += 1;
        self.detach();
        // Not in the TS (closures are garbage-collected); keeps the released set from growing across runs.
        // `epoch` already makes every older hold a no-op, and ids stay unique.
        self.released.clear();
    }
}

#[cfg(test)]
#[path = "input_guard_tests.rs"]
mod tests;
