//! Debug trace hook (L-COMPARE): native `--trace` and wasm `ramka_trace()` emitting the shared per-frame trace
//! schema (PLAN §7.4) from `ViewState`. Owner: **L-COMPARE**.

use crate::app::DemoApp;

/// One JSONL trace record for the current frame (`t_ms` since the first input).
pub fn trace_record(s: &DemoApp, t_ms: f64) -> String {
    let _ = (s, t_ms);
    todo!("L-COMPARE")
}
