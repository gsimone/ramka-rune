//! Environment probes → `ramka_core::Environment`: reduced motion (`PassEnv` from `cx.is_reduced_motion()`),
//! low-end device (web: `navigator.hardwareConcurrency`/`deviceMemory` per `L/vt-constants.ts:35` via
//! `web-sys`; native = capable), Safari gesture events (WebKit profile). Owner: **I-BIND**.
//!
//! `has_gesture_events` is always false: the reference engine is Chrome desktop (docs/DECISIONS.md), which has
//! no `GestureEvent`, so trackpad pinches take the Chromium ctrl-wheel path on every target.

use ramka_core::Environment;

use crate::ctx::PassEnv;

const LOW_END_MEMORY_GIB: f64 = 4.0;
const LOW_END_CORE_COUNT: f64 = 4.0;

/// A forced device profile (H-01/AT-E42): overrides the platform probes so headless runs can report a
/// low-end (`deviceMemory < 4` GiB or `hardwareConcurrency < 4` cores, `L/vt-constants.ts:26-49`) or a
/// capable machine. `LightboxState::set_device_profile(Some(profile))`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeviceProfile {
    /// `navigator.hardwareConcurrency` (logical cores).
    pub hardware_concurrency: f64,
    /// `navigator.deviceMemory` (GiB, the browser's capped hint).
    pub device_memory: f64,
}

impl DeviceProfile {
    /// `isLowEndDevice()` against the profile (`<` both thresholds, as the reference).
    pub fn is_low_end(&self) -> bool {
        self.device_memory < LOW_END_MEMORY_GIB || self.hardware_concurrency < LOW_END_CORE_COUNT
    }
}

/// `isLowEndDevice()` (L/vt-constants.ts:35-49). Native: false.
pub fn is_low_end_device() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(window) = web_sys::window() else {
            return false;
        };
        let navigator = window.navigator();
        // `deviceMemory` is not in web-sys' typed surface; read it like the TS cast does.
        let memory = js_sys::Reflect::get(&navigator, &"deviceMemory".into())
            .ok()
            .and_then(|v| v.as_f64());
        if let Some(m) = memory
            && m < LOW_END_MEMORY_GIB
        {
            return true;
        }
        let cores = navigator.hardware_concurrency();
        if cores.is_finite() && cores < LOW_END_CORE_COUNT {
            return true;
        }
        false
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (LOW_END_MEMORY_GIB, LOW_END_CORE_COUNT);
        false
    }
}

/// Build the core environment from the last pass's facts.
pub fn environment(pass: &PassEnv) -> Environment {
    Environment {
        reduced_motion: pass.reduced_motion,
        low_end: is_low_end_device(),
        has_gesture_events: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_environment_is_capable_chromium() {
        let env = environment(&PassEnv {
            reduced_motion: true,
            ..PassEnv::default()
        });
        assert!(env.reduced_motion);
        assert!(!env.low_end);
        assert!(!env.has_gesture_events);
    }
}
