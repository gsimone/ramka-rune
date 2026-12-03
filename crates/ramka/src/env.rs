//! Environment probes → `ramka_core::Environment`: reduced motion (`PassEnv` from `cx.is_reduced_motion()`),
//! low-end device (web: `navigator.hardwareConcurrency`/`deviceMemory` per `L/vt-constants.ts:35` via
//! `web-sys`; native = capable), Safari gesture events (WebKit profile). Owner: **I-BIND**.

use ramka_core::Environment;

use crate::ctx::PassEnv;

/// `isLowEndDevice()` (L/vt-constants.ts:35-49). Native: false.
pub fn is_low_end_device() -> bool {
    todo!("I-BIND")
}

/// Build the core environment from the last pass's facts.
pub fn environment(pass: &PassEnv) -> Environment {
    let _ = pass;
    todo!("I-BIND")
}
