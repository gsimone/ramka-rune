//! Scenario JSON (shared with `tools/live`, PLAN §7.4) and trace JSONL. Owner: **T-HARNESS**.

use serde::{Deserialize, Serialize};

/// A recorded/replayed interaction.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scenario {
    pub id: String,
    /// `[width, height]` CSS px.
    pub viewport: [f32; 2],
    pub dpr: f32,
    /// `"mouse" | "touch" | "trackpad"`.
    pub input: String,
    #[serde(default)]
    pub setup: Vec<serde_json::Value>,
    #[serde(default)]
    pub steps: Vec<serde_json::Value>,
    #[serde(default)]
    pub sample: Vec<String>,
    pub duration_ms: f64,
}

/// One record per frame: `{ "t": ms since first input, ...sampled observables }`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Trace {
    pub records: Vec<serde_json::Map<String, serde_json::Value>>,
}

impl Trace {
    pub fn to_jsonl(&self) -> String {
        todo!("T-HARNESS")
    }
}
