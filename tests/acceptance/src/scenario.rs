//! Scenario JSON (shared with `tools/live`, PLAN §7.4) and trace JSONL. Owner: **T-HARNESS**.
//!
//! The format is exactly [`tools/live`](../../../tools/live/README.md)'s: one scenario object per entry,
//! with PLAN §7.4's fields (`id`, `viewport`, `dpr`, `input`, `setup`, `steps`, `sample`, `duration_ms`)
//! plus the recorder's extras (`device`, `covers`, `description`, `mobile`, `animations`, …, all ignored
//! here). Macros (`swipe`, `touch_path`, `wheel_seq`, `tap`, `click`, `key_repeat`) expand to primitive
//! timed events with `tools/live/record.mjs`'s exact rules ([`expand`]), so a scenario recorded against
//! ramka.dev and replayed here describes the same input stream.
//!
//! Trace: JSONL, one record per rendered frame, `{ "t": ms since the first input, ...sampled }`
//! ([`Trace::to_jsonl`]).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// A recorded/replayed interaction.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scenario {
    pub id: String,
    /// `[width, height]` CSS px.
    #[serde(default = "default_viewport")]
    pub viewport: [f32; 2],
    #[serde(default = "default_dpr")]
    pub dpr: f32,
    /// `"mouse" | "touch" | "trackpad"`.
    #[serde(default = "default_input")]
    pub input: String,
    #[serde(default)]
    pub setup: Vec<Value>,
    #[serde(default)]
    pub steps: Vec<Value>,
    #[serde(default)]
    pub sample: Vec<String>,
    #[serde(default = "default_duration")]
    pub duration_ms: f64,
}

fn default_viewport() -> [f32; 2] {
    [1280.0, 720.0]
}
fn default_dpr() -> f32 {
    1.0
}
fn default_input() -> String {
    "mouse".to_string()
}
fn default_duration() -> f64 {
    1000.0
}

impl Scenario {
    /// A scenario skeleton with `duration_ms = 1000`, no setup/steps/samples.
    pub fn new(id: impl Into<String>, viewport: [f32; 2], dpr: f32, input: &str) -> Scenario {
        Scenario {
            id: id.into(),
            viewport,
            dpr,
            input: input.to_string(),
            setup: Vec::new(),
            steps: Vec::new(),
            sample: Vec::new(),
            duration_ms: 1000.0,
        }
    }

    /// `{ "open": index }`: activate trigger `index` and settle, `tools/live`'s first setup step.
    pub fn with_open(mut self, index: usize) -> Self {
        self.setup.push(json!({ "open": index }));
        self
    }

    /// `{ "wait": "settled" }`.
    pub fn with_settled(mut self) -> Self {
        self.setup.push(json!({ "wait": "settled" }));
        self
    }

    /// `{ "key": key }` in the setup (a press).
    pub fn with_setup_key(mut self, key: &str) -> Self {
        self.setup.push(json!({ "key": key }));
        self
    }

    /// A `{ t, key: { key, phase: "press" } }` step.
    pub fn with_key(mut self, t: f64, key: &str) -> Self {
        self.steps
            .push(json!({ "t": t, "key": { "key": key, "phase": "press" } }));
        self
    }

    /// A `{ t, click: { x, y } }` step (mouse macro: move, down, up).
    pub fn with_click(mut self, t: f64, x: f32, y: f32) -> Self {
        self.steps
            .push(json!({ "t": t, "click": { "x": x, "y": y } }));
        self
    }

    /// A `{ t, touch: { id, phase, x, y } }` step.
    pub fn with_touch(mut self, t: f64, id: u64, phase: &str, x: f32, y: f32) -> Self {
        self.steps.push(json!({
            "t": t,
            "touch": { "id": id, "phase": phase, "x": x, "y": y },
        }));
        self
    }

    /// A `{ t, wheel: { x, y, dx, dy, ctrl } }` step.
    pub fn with_wheel(mut self, t: f64, x: f32, y: f32, dx: f32, dy: f32, ctrl: bool) -> Self {
        self.steps.push(json!({
            "t": t,
            "wheel": { "x": x, "y": y, "dx": dx, "dy": dy, "ctrl": ctrl },
        }));
        self
    }

    /// The sampled observables (`["active_index", "zoom", …]`, PLAN §7.4).
    pub fn with_samples(mut self, names: &[&str]) -> Self {
        self.sample = names.iter().map(|n| (*n).to_string()).collect();
        self
    }

    /// `duration_ms` for the replay (`Trace` records one entry per frame until then).
    pub fn with_duration(mut self, ms: f64) -> Self {
        self.duration_ms = ms;
        self
    }

    /// Parse a scenario file: an array of scenarios, or a single object.
    pub fn parse(text: &str) -> Result<Vec<Scenario>, serde_json::Error> {
        let value: Value = serde_json::from_str(text)?;
        match value {
            Value::Array(items) => items
                .into_iter()
                .map(serde_json::from_value)
                .collect::<Result<Vec<_>, _>>(),
            object @ Value::Object(_) => Ok(vec![serde_json::from_value(object)?]),
            _ => Ok(Vec::new()),
        }
    }

    /// [`Scenario::parse`] on a file.
    pub fn load(path: impl AsRef<std::path::Path>) -> Result<Vec<Scenario>, ScenarioLoadError> {
        let text = std::fs::read_to_string(path)?;
        Ok(Scenario::parse(&text)?)
    }
}

/// Why a scenario file could not be read.
#[derive(Debug)]
pub enum ScenarioLoadError {
    Io(std::io::Error),
    Json(serde_json::Error),
}

impl std::fmt::Display for ScenarioLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScenarioLoadError::Io(e) => write!(f, "{e}"),
            ScenarioLoadError::Json(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ScenarioLoadError {}

impl From<std::io::Error> for ScenarioLoadError {
    fn from(e: std::io::Error) -> Self {
        ScenarioLoadError::Io(e)
    }
}

impl From<serde_json::Error> for ScenarioLoadError {
    fn from(e: serde_json::Error) -> Self {
        ScenarioLoadError::Json(e)
    }
}

/// A touch phase of one finger (`record.mjs`'s `start | move | end | cancel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    Start,
    Move,
    End,
    Cancel,
}

impl TouchPhase {
    /// `"start" | "move" | "end" | "cancel"`.
    pub fn parse(text: &str) -> Option<TouchPhase> {
        match text {
            "start" | "down" => Some(TouchPhase::Start),
            "move" => Some(TouchPhase::Move),
            "end" | "up" => Some(TouchPhase::End),
            "cancel" => Some(TouchPhase::Cancel),
            _ => None,
        }
    }
}

/// A mouse phase (`record.mjs`'s `move | down | up`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MousePhase {
    Move,
    Down,
    Up,
}

impl MousePhase {
    pub fn parse(text: &str) -> Option<MousePhase> {
        match text {
            "move" => Some(MousePhase::Move),
            "down" => Some(MousePhase::Down),
            "up" => Some(MousePhase::Up),
            _ => None,
        }
    }
}

/// A key phase (`press` = down and up together).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPhase {
    Press,
    Down,
    Up,
}

impl KeyPhase {
    pub fn parse(text: &str) -> Option<KeyPhase> {
        match text {
            "press" => Some(KeyPhase::Press),
            "down" => Some(KeyPhase::Down),
            "up" => Some(KeyPhase::Up),
            _ => None,
        }
    }
}

/// A magnification phase (`pinch` macro → trackpad pinch stream).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MagnifyPhase {
    Begin,
    Move,
    End,
}

/// One primitive input event, after macro expansion.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Touch {
        id: u64,
        phase: TouchPhase,
        x: f64,
        y: f64,
    },
    Mouse {
        phase: MousePhase,
        x: f64,
        y: f64,
        click_count: u32,
    },
    Wheel {
        x: f64,
        y: f64,
        dx: f64,
        dy: f64,
        ctrl: bool,
    },
    Key {
        key: String,
        phase: KeyPhase,
        repeat: bool,
    },
    Hover {
        x: f64,
        y: f64,
    },
    Magnify {
        x: f64,
        y: f64,
        delta: f64,
        phase: MagnifyPhase,
    },
    /// `mark` / `eval` / `rate`: a recorder marker, nothing to drive.
    Mark,
}

/// An [`Event`] at a scenario time (ms from the scenario start).
#[derive(Clone, Debug, PartialEq)]
pub struct TimedEvent {
    pub t: f64,
    pub event: Event,
}

/// Expand a scenario's `steps` into primitive timed events, with `tools/live/record.mjs`'s macro
/// rules (`swipe`, `wheel_seq`, `touch_path`, `tap`, `click`, `key_repeat`, `gesture`, `pinch`).
/// The result is sorted by time; equal times keep their insertion order.
pub fn expand(scenario: &Scenario) -> Vec<TimedEvent> {
    let mut out = Vec::new();
    for step in &scenario.steps {
        expand_step(step, &mut out);
    }
    out.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn expand_step(step: &Value, out: &mut Vec<TimedEvent>) {
    let Some(obj) = step.as_object() else { return };
    let t = num(obj, "t", 0.0);
    if let Some(s) = obj.get("swipe").and_then(Value::as_object) {
        let id = num(s, "id", 1.0) as u64;
        let fm = num(s, "frame_ms", 8.0).max(1.0);
        let ms = num(s, "ms", 0.0);
        let n = ((ms / fm).round() as usize).max(1);
        let (x, y, dx, dy) = (
            num(s, "x", 0.0),
            num(s, "y", 0.0),
            num(s, "dx", 0.0),
            num(s, "dy", 0.0),
        );
        let ease = s.get("ease").and_then(Value::as_str).unwrap_or("linear");
        let ease = |u: f64| match ease {
            "decel" => 1.0 - (1.0 - u) * (1.0 - u),
            "accel" => u * u,
            _ => u,
        };
        push_touch(out, t, id, TouchPhase::Start, x, y);
        for i in 1..=n {
            let u = ease(i as f64 / n as f64);
            push_touch(
                out,
                t + i as f64 * fm,
                id,
                TouchPhase::Move,
                r2(x + dx * u),
                r2(y + dy * u),
            );
        }
        let hold = num(s, "hold_ms", 0.0);
        let tend = t + n as f64 * fm + hold;
        if hold > 0.0 {
            push_touch(out, tend, id, TouchPhase::Move, r2(x + dx), r2(y + dy));
        }
        let no_release = s
            .get("no_release")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !no_release {
            push_touch(
                out,
                tend + num(s, "release_ms", 0.0),
                id,
                TouchPhase::End,
                r2(x + dx),
                r2(y + dy),
            );
        }
    } else if let Some(w) = obj.get("wheel_seq").and_then(Value::as_object) {
        let n = num(w, "events", 1.0).max(1.0) as usize;
        let ratio = num(w, "ratio", 0.9);
        let decay = w.get("profile").and_then(Value::as_str) == Some("decay");
        let weights: Vec<f64> = (0..n)
            .map(|i| if decay { ratio.powi(i as i32) } else { 1.0 })
            .collect();
        let sum: f64 = weights.iter().sum();
        let (dx, dy) = (num(w, "dx", 0.0), num(w, "dy", 0.0));
        let ctrl = flag(w, "ctrl");
        for (i, weight) in weights.iter().enumerate() {
            out.push(TimedEvent {
                t: t + i as f64 * num(w, "interval_ms", 16.0),
                event: Event::Wheel {
                    x: num(w, "x", 0.0),
                    y: num(w, "y", 0.0),
                    dx: r2(dx * weight / sum),
                    dy: r2(dy * weight / sum),
                    ctrl,
                },
            });
        }
    } else if let Some(s) = obj.get("touch_path").and_then(Value::as_object) {
        let id = num(s, "id", 1.0) as u64;
        let fm = num(s, "frame_ms", 8.0).max(1.0);
        let points: Vec<(f64, f64, f64)> = s
            .get("points")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|p| {
                        let p = p.as_array()?;
                        Some((
                            p.first()?.as_f64()?,
                            p.get(1)?.as_f64()?,
                            p.get(2)?.as_f64()?,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let Some(&(t0, x0, y0)) = points.first() else {
            return;
        };
        push_touch(out, t + t0, id, TouchPhase::Start, x0, y0);
        for pair in points.windows(2) {
            let (ta, xa, ya) = pair[0];
            let (tb, xb, yb) = pair[1];
            let n = (((tb - ta) / fm).round() as usize).max(1);
            for i in 1..=n {
                let u = i as f64 / n as f64;
                push_touch(
                    out,
                    t + ta + (tb - ta) * u,
                    id,
                    TouchPhase::Move,
                    r2(xa + (xb - xa) * u),
                    r2(ya + (yb - ya) * u),
                );
            }
        }
        if let Some(&(tl, xl, yl)) = points.last() {
            let no_release = s
                .get("no_release")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if !no_release {
                push_touch(
                    out,
                    t + tl + num(s, "release_ms", 0.0),
                    id,
                    TouchPhase::End,
                    xl,
                    yl,
                );
            }
        }
    } else if let Some(s) = obj.get("tap").and_then(Value::as_object) {
        let id = num(s, "id", 1.0) as u64;
        let (x, y) = (num(s, "x", 0.0), num(s, "y", 0.0));
        push_touch(out, t, id, TouchPhase::Start, x, y);
        push_touch(out, t + num(s, "ms", 40.0), id, TouchPhase::End, x, y);
    } else if let Some(s) = obj.get("click").and_then(Value::as_object) {
        let (x, y) = (num(s, "x", 0.0), num(s, "y", 0.0));
        out.push(TimedEvent {
            t,
            event: Event::Mouse {
                phase: MousePhase::Move,
                x,
                y,
                click_count: 0,
            },
        });
        out.push(TimedEvent {
            t: t + 1.0,
            event: Event::Mouse {
                phase: MousePhase::Down,
                x,
                y,
                click_count: 1,
            },
        });
        out.push(TimedEvent {
            t: t + num(s, "ms", 60.0),
            event: Event::Mouse {
                phase: MousePhase::Up,
                x,
                y,
                click_count: 1,
            },
        });
    } else if let Some(k) = obj.get("key_repeat").and_then(Value::as_object) {
        let key = k
            .get("key")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let count = num(k, "count", 1.0).max(1.0) as usize;
        let interval = num(k, "interval_ms", 33.0);
        for i in 0..count {
            out.push(TimedEvent {
                t: t + i as f64 * interval,
                event: Event::Key {
                    key: key.clone(),
                    phase: KeyPhase::Down,
                    repeat: i > 0,
                },
            });
        }
        out.push(TimedEvent {
            t: t + (count - 1) as f64 * interval + 30.0,
            event: Event::Key {
                key,
                phase: KeyPhase::Up,
                repeat: false,
            },
        });
    } else if let Some(g) = obj.get("gesture").and_then(Value::as_object) {
        // CDP `synthesizeScrollGesture`: a finger/trackpad scroll of (x_distance, y_distance)
        // points. Rune's wheel deltas are the direction the content moves by, so they pass
        // through unchanged (positive x_distance scrolls toward the start).
        let n = 19;
        let (dx, dy) = (num(g, "x_distance", 0.0), num(g, "y_distance", 0.0));
        for i in 0..n {
            out.push(TimedEvent {
                t: t + i as f64 * 16.0,
                event: Event::Wheel {
                    x: num(g, "x", 0.0),
                    y: num(g, "y", 0.0),
                    dx: r2(dx / n as f64),
                    dy: r2(dy / n as f64),
                    ctrl: false,
                },
            });
        }
    } else if let Some(p) = obj.get("pinch").and_then(Value::as_object) {
        // Trackpad pinch: cumulative `scale` over a 200 ms stream, as Chromium's ctrl+wheel.
        let scale = num(p, "scale", 1.0).max(0.01);
        let n = 12usize;
        let step = scale.powf(1.0 / n as f64) - 1.0;
        for i in 0..=n {
            let (delta, phase) = if i == 0 {
                (step, MagnifyPhase::Begin)
            } else if i == n {
                (0.0, MagnifyPhase::End)
            } else {
                (step, MagnifyPhase::Move)
            };
            out.push(TimedEvent {
                t: t + i as f64 * 16.0,
                event: Event::Magnify {
                    x: num(p, "x", 0.0),
                    y: num(p, "y", 0.0),
                    delta,
                    phase,
                },
            });
        }
    } else if let Some(touch) = obj.get("touch").and_then(Value::as_object) {
        if let Some(phase) = touch
            .get("phase")
            .and_then(Value::as_str)
            .and_then(TouchPhase::parse)
        {
            push_touch(
                out,
                t,
                num(touch, "id", 1.0) as u64,
                phase,
                num(touch, "x", 0.0),
                num(touch, "y", 0.0),
            );
        }
    } else if let Some(mouse) = obj.get("mouse").and_then(Value::as_object) {
        if let Some(phase) = mouse
            .get("phase")
            .and_then(Value::as_str)
            .and_then(MousePhase::parse)
        {
            out.push(TimedEvent {
                t,
                event: Event::Mouse {
                    phase,
                    x: num(mouse, "x", 0.0),
                    y: num(mouse, "y", 0.0),
                    click_count: num(mouse, "click_count", 1.0) as u32,
                },
            });
        }
    } else if let Some(wheel) = obj.get("wheel").and_then(Value::as_object) {
        out.push(TimedEvent {
            t,
            event: Event::Wheel {
                x: num(wheel, "x", 0.0),
                y: num(wheel, "y", 0.0),
                dx: num(wheel, "dx", 0.0),
                dy: num(wheel, "dy", 0.0),
                ctrl: flag(wheel, "ctrl"),
            },
        });
    } else if let Some(key) = obj.get("key").and_then(Value::as_object) {
        if let Some(phase) = key
            .get("phase")
            .and_then(Value::as_str)
            .and_then(KeyPhase::parse)
        {
            out.push(TimedEvent {
                t,
                event: Event::Key {
                    key: key
                        .get("key")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    phase,
                    repeat: key.get("repeat").and_then(Value::as_bool).unwrap_or(false),
                },
            });
        }
    } else if let Some(hover) = obj.get("hover").and_then(Value::as_array) {
        let x = hover.first().and_then(Value::as_f64).unwrap_or(0.0);
        let y = hover.get(1).and_then(Value::as_f64).unwrap_or(0.0);
        out.push(TimedEvent {
            t,
            event: Event::Hover { x, y },
        });
    } else if obj.contains_key("mark")
        || obj.contains_key("eval")
        || obj.contains_key("rate")
        || obj.contains_key("source")
        || obj.contains_key("kind")
    {
        out.push(TimedEvent {
            t,
            event: Event::Mark,
        });
    }
}

fn push_touch(out: &mut Vec<TimedEvent>, t: f64, id: u64, phase: TouchPhase, x: f64, y: f64) {
    out.push(TimedEvent {
        t,
        event: Event::Touch { id, phase, x, y },
    });
}

/// `record.mjs`'s `r2`: two decimals, for a stable trace across machines.
fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn num(obj: &Map<String, Value>, key: &str, default: f64) -> f64 {
    obj.get(key).and_then(Value::as_f64).unwrap_or(default)
}

fn flag(obj: &Map<String, Value>, key: &str) -> bool {
    obj.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// One record per frame: `{ "t": ms since first input, ...sampled observables }`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Trace {
    pub records: Vec<Map<String, Value>>,
}

impl Trace {
    /// Appends a record and returns it.
    pub fn push(&mut self, record: Map<String, Value>) {
        self.records.push(record);
    }

    /// The last record, if any.
    pub fn last(&self) -> Option<&Map<String, Value>> {
        self.records.last()
    }

    /// Field `name` of record `index`.
    pub fn get_at(&self, index: usize, name: &str) -> Option<&Value> {
        self.records.get(index).and_then(|r| r.get(name))
    }

    /// Field `name` of the last record.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.last().and_then(|r| r.get(name))
    }

    /// The numeric field `name` of the last record.
    pub fn number(&self, name: &str) -> Option<f64> {
        self.get(name).and_then(Value::as_f64)
    }

    /// Every `(t, value)` of numeric field `name`, for curve assertions.
    pub fn series(&self, name: &str) -> Vec<(f64, f64)> {
        self.records
            .iter()
            .filter_map(|r| Some((r.get("t")?.as_f64()?, r.get(name)?.as_f64()?)))
            .collect()
    }

    /// JSONL, one record per line (the `tools/live` trace format). `t` is written first, then every
    /// other field in name order.
    pub fn to_jsonl(&self) -> String {
        let mut out = String::new();
        for record in &self.records {
            out.push_str("{\"t\":");
            out.push_str(
                &record
                    .get("t")
                    .map_or_else(|| "null".to_string(), Value::to_string),
            );
            let mut rest: Vec<(&String, &Value)> = record
                .iter()
                .filter(|(name, _)| name.as_str() != "t")
                .collect();
            rest.sort_by(|a, b| a.0.cmp(b.0));
            for (name, value) in rest {
                out.push(',');
                out.push_str(&Value::String(name.clone()).to_string());
                out.push(':');
                out.push_str(&value.to_string());
            }
            out.push('}');
            out.push('\n');
        }
        out
    }

    /// Parse JSONL written by [`Trace::to_jsonl`] (or `tools/live/recordings/*.jsonl`).
    pub fn from_jsonl(text: &str) -> Result<Trace, serde_json::Error> {
        let mut records = Vec::new();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let value: Value = serde_json::from_str(line)?;
            if let Value::Object(map) = value {
                records.push(map);
            }
        }
        Ok(Trace { records })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenario() -> Scenario {
        Scenario::new("test", [1280.0, 720.0], 1.0, "mouse")
            .with_open(0)
            .with_settled()
            .with_key(0.0, "ArrowRight")
            .with_samples(&["active_index", "zoom"])
    }

    #[test]
    fn round_trips_through_json() {
        let sc = scenario();
        let text = serde_json::to_string(&vec![sc.clone()]).unwrap();
        let back = Scenario::parse(&text).unwrap();
        assert_eq!(back, vec![sc.clone()]);
        let single = Scenario::parse(&serde_json::to_string(&sc).unwrap()).unwrap();
        assert_eq!(single.len(), 1);
    }

    #[test]
    fn reads_tools_live_fields_and_ignores_extras() {
        let text = r#"[{ "id": "x", "viewport": [412, 839], "dpr": 2.625, "input": "touch",
            "device": "Pixel 7", "covers": ["GES-V1"], "animations": true,
            "setup": [{ "open": 0 }, { "wait": "settled" }],
            "steps": [{ "t": 0, "swipe": { "x": 200, "y": 300, "dx": -100, "dy": 0, "ms": 100 } }],
            "sample": ["active_index"], "duration_ms": 800 }]"#;
        let list = Scenario::parse(text).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].viewport, [412.0, 839.0]);
        assert_eq!(list[0].dpr, 2.625);
        // swipe → start + n moves + end.
        let expanded = expand(&list[0]);
        assert_eq!(expanded.len(), 1 + 13 + 1);
        assert!(matches!(
            expanded[0].event,
            Event::Touch {
                phase: TouchPhase::Start,
                ..
            }
        ));
        // The end lands at x + dx.
        match &expanded.last().unwrap().event {
            Event::Touch { phase, x, .. } => {
                assert_eq!(*phase, TouchPhase::End);
                assert!((x - 100.0).abs() < 1e-9);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn key_repeat_matches_the_recorder() {
        let step = json!({ "t": 100, "key_repeat": { "key": "ArrowRight", "count": 3, "interval_ms": 33 } });
        let mut out = Vec::new();
        expand_step(&step, &mut out);
        assert_eq!(out.len(), 4);
        assert_eq!(out[0].t, 100.0);
        assert_eq!(out[2].t, 166.0);
        assert_eq!(out[3].t, 196.0);
        assert!(matches!(
            out[3].event,
            Event::Key {
                phase: KeyPhase::Up,
                ..
            }
        ));
    }

    #[test]
    fn trace_jsonl_round_trip() {
        let mut trace = Trace::default();
        trace.push(
            json!({ "t": 0.0, "active_index": 0 })
                .as_object()
                .unwrap()
                .clone(),
        );
        trace.push(
            json!({ "t": 8.33, "active_index": 1 })
                .as_object()
                .unwrap()
                .clone(),
        );
        let text = trace.to_jsonl();
        assert_eq!(text.lines().count(), 2);
        assert_eq!(Trace::from_jsonl(&text).unwrap(), trace);
        assert_eq!(trace.number("active_index"), Some(1.0));
        assert_eq!(trace.series("active_index"), vec![(0.0, 0.0), (8.33, 1.0)]);
    }
}
