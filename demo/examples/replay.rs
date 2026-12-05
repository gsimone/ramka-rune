//! L-COMPARE headless lane: replay a ramka.dev recording's scripted input (`tools/live/recordings/<id>.json`,
//! `scenario.steps_expanded`) through Rune's in-process `Runtime` on a virtual 60 Hz clock and write the
//! port's trace (`demo/src/trace.rs` schema) as JSONL.
//!
//! ```sh
//! cargo run -p ramka-demo --example replay -- tools/live/recordings/GES-V6-pull-90.json out.jsonl
//! ```
//!
//! Mapping of the CDP primitives (`tools/live/record.mjs`): `touch` → `rt.touch`, `mouse` → `pointer_*`,
//! `wheel` → `wheel_event` with Rune signs (`−DOM delta`, `precise`, as Rune's web backend reports a
//! `deltaMode 0` wheel), Ctrl+wheel → `magnify_event{wheel}` with Rune's web `−deltaY / 200` mapping, `key` →
//! `rt.key`/`key_up`. `gesture`/`pinch` (CDP synthesized gestures) have no headless equivalent and are skipped
//! (reported in the header record). Inputs are delivered at the first frame whose time is ≥ the step time.
//!
//! Setup: `open: i` clicks (mouse) or taps (touch) trigger `i` after scrolling it into view (Playwright's
//! centring), then waits for the lightbox to settle; `scroll_page: y` scrolls the page instantly; `wait*` are
//! no-ops. The port's page has ramka.dev's layout, so step coordinates are used as recorded; the header's
//! `geometry` reports the page scroll and tile rects against the recording's.

use std::io::Write as _;

use ramka::core::TriggerId;
use ramka::keys;
use ramka_demo::{DemoApp, FixtureKind, trace};
use rune::{Env, Key, KeyEvent, MagnifyEvent, Mods, Runtime, TouchPhase, WheelEvent};
use serde_json::Value;

const DT: f64 = 1.0 / 60.0;
/// How far past a frame's vsync time its callbacks still see a key (ms; shared with the web lane).
const FRAME_CALLBACK_SLACK_MS: f64 = ramka::input::KEY_FRAME_SLACK_MS;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rec_path = args
        .first()
        .expect("usage: replay <recording.json> [out.jsonl]");
    let out_path = args.get(1).cloned();
    let rec: Value =
        serde_json::from_str(&std::fs::read_to_string(rec_path).expect("read recording"))
            .expect("parse recording");
    let lines = replay(&rec);
    let mut out: Box<dyn std::io::Write> = match out_path {
        Some(p) => Box::new(std::fs::File::create(p).expect("create out")),
        None => Box::new(std::io::stdout()),
    };
    for l in lines {
        writeln!(out, "{l}").unwrap();
    }
}

struct Lane {
    rt: Runtime<DemoApp>,
    clock: f64,
}

impl Lane {
    fn frame(&mut self) {
        self.rt.frame(DT);
        self.clock += DT;
    }
    fn run(&mut self, secs: f64) {
        for _ in 0..(secs / DT).round() as usize {
            self.frame();
        }
    }
    fn click(&mut self, x: f32, y: f32) {
        self.rt.pointer_move(x, y);
        self.rt.pointer_down(x, y);
        self.frame();
        self.rt.pointer_up(x, y);
        self.frame();
    }
    fn tap(&mut self, x: f32, y: f32) {
        self.rt.touch(1, TouchPhase::Started, x, y, self.clock);
        self.frame();
        self.rt.touch(1, TouchPhase::Ended, x, y, self.clock);
        self.frame();
    }
}

fn key_of(k: &str) -> Option<Key> {
    Some(match k {
        "ArrowRight" => Key::Right,
        "ArrowLeft" => Key::Left,
        "ArrowUp" => Key::Up,
        "ArrowDown" => Key::Down,
        "Enter" => Key::Enter,
        "Escape" => Key::Escape,
        "Tab" => Key::Tab,
        "Home" => Key::Home,
        "End" => Key::End,
        " " | "Space" => Key::Text(" ".into()),
        k if k.chars().count() == 1 => Key::Text(k.into()),
        _ => return None,
    })
}

fn key_event(k: &str) -> Option<KeyEvent> {
    // "Shift+Tab"
    let (shift, name) = match k.strip_prefix("Shift+") {
        Some(rest) => (true, rest),
        None => (false, k),
    };
    Some(KeyEvent {
        key: key_of(name)?,
        mods: Mods {
            shift,
            ..Mods::default()
        },
    })
}

fn f(v: &Value, k: &str) -> f32 {
    v[k].as_f64().unwrap_or(0.0) as f32
}

/// The trigger rect (viewport coords) the port shows for tile `i`.
fn trigger_rect(rt: &Runtime<DemoApp>, i: usize) -> Option<[f64; 4]> {
    let m = rt.state.lb.measurements()?;
    m.triggers
        .iter()
        .find(|t| t.id == TriggerId(i as u64))
        .and_then(|t| t.morph_rect)
        .map(|r| [r.left, r.top, r.width, r.height])
}

fn init_home() -> DemoApp {
    // The comparator replays ramka.dev's default (snug) layout, never the developer's saved preference.
    ramka_demo::gallery::skin::isolate_prefs();
    ramka_demo::init(FixtureKind::Home)
}

pub fn replay(rec: &Value) -> Vec<String> {
    let sc = &rec["scenario"];
    let vw = sc["viewport"][0].as_f64().unwrap() as f32;
    let vh = sc["viewport"][1].as_f64().unwrap() as f32;
    let touch = sc["input"].as_str() == Some("touch");
    let dark = sc["color_scheme"].as_str() == Some("dark");
    // The app's own spec (setup loads the photos, so slide widths, triggers and flights see real images).
    let spec = rune::AppSpec {
        setup: Some(ramka_demo::app::setup),
        poll: Some(ramka_demo::poll),
        on_key: Some(ramka_demo::app::on_key),
        ..rune::AppSpec::new("ramka", (vw, vh), init_home, ramka_demo::view)
    };
    let mut rt = rune::App::new(spec)
        .tab_visits_controls(true)
        .modifier_keys()
        .headless_runtime((vw, vh), Env::new(dark, 1.0));
    for image in &rt.state.images.photos {
        let _ = image.wait();
    }
    rt.check_live_only(false);
    if sc["reduced_motion"].as_bool() == Some(true) {
        rt.set_system_reduced_motion(true);
    }
    let mut lane = Lane { rt, clock: 0.0 };
    lane.rt.frame(0.0);
    lane.rt.frame(0.0);
    lane.run(0.5);

    let mut skipped = Vec::new();
    // ramka.dev's page scroll after its setup (checked against the port's in the header).
    let live_scroll = rec["pre"]["scroll_y"].as_f64();

    for s in sc["setup"].as_array().into_iter().flatten() {
        if let Some(i) = s["open"].as_u64() {
            open(&mut lane, i as usize, touch);
        } else if let Some(y) = s["scroll_page"].as_f64() {
            lane.rt.update(move |_, tx| {
                tx.scroll_to_instant(keys::page(), 0.0, y as f32);
            });
            lane.run(0.3);
        } else if let Some(k) = s["key"].as_str() {
            if let Some(ev) = key_event(k) {
                lane.rt.key(ev.clone());
                lane.frame();
                lane.rt.key_up(ev);
                lane.frame();
            }
        } else if let Some(h) = s["hover"].as_array() {
            let (x, y) = (h[0].as_f64().unwrap() as f32, h[1].as_f64().unwrap() as f32);
            lane.rt.pointer_move(x, y);
            lane.frame();
        }
    }
    lane.run(0.3);
    let park = sc["park_mouse"].as_array();
    let (px, py) = park.map_or((2.0, 2.0), |p| {
        (
            p[0].as_f64().unwrap_or(2.0) as f32,
            p[1].as_f64().unwrap_or(2.0) as f32,
        )
    });
    if !touch {
        lane.rt.pointer_move(px, py);
    }
    lane.run(0.2);

    // The port's page is ramka.dev's page layout (`demo/src/landing.rs`): no coordinate remap. Record how far
    // the port's page scroll and tile rects are from the recording's (`pre.scroll_y`, `pre.triggers`).
    let port_scroll = lane.rt.state.lb.measurements().map(|m| m.page_scroll.y);
    let mut trigger_max: f64 = 0.0;
    for (i, t) in rec["pre"]["triggers"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let live: Vec<f64> = t
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .collect();
        if let (4, Some(p)) = (live.len(), trigger_rect(&lane.rt, i)) {
            for k in 0..4 {
                trigger_max = trigger_max.max((live[k] - p[k]).abs());
            }
        }
    }
    trace::enable();
    // Frame phase: the virtual 60 Hz frames land on the recording's rAF times (mod one frame), so the per-frame
    // browser models (fling updates, snap starts) see the same input-to-frame offsets as ramka.dev did.
    // Two frames ahead of the first input, so the trace starts before it.
    let t0 = lane.clock - live_frame_phase(rec) / 1000.0 + 2.0 * DT;
    let duration = sc["duration_ms"].as_f64().unwrap_or(1500.0) / 1000.0;
    let steps: Vec<Value> = sc["steps_expanded"].as_array().cloned().unwrap_or_default();
    let mut next = 0;
    let mut mods = Mods::default();
    let mut presented_checks = Vec::new();
    let mut last_touch: Vec<(u64, f32, f32)> = Vec::new();
    let mut header = serde_json::json!({
        "lane": "headless",
        "id": rec["id"],
        "dt_ms": DT * 1000.0,
        "geometry": {"live_scroll": live_scroll, "port_scroll": port_scroll, "trigger_max_px": trigger_max},
    });
    let mut out = Vec::new();
    while lane.clock - t0 <= duration + 1e-9 {
        // The frame about to run. Chrome handles an input that reached the main thread before a frame's
        // BeginMainFrame before that frame's rAF and rendering: the frame starts (its clock), the inputs whose time
        // it reaches are dispatched, then its core frame runs and it is presented.
        let t_now = (lane.clock - t0) * 1000.0;
        let t_next = t_now + DT * 1000.0;
        // Key steps up to a few ms past the frame's time (0: a key 0.5 ms after a vsync shows a frame later on
        // ramka.dev, UI-006); pointer/wheel steps keep their exact times (the core's time-based models read them).
        let slack = |st: &Value| {
            if st.get("key").is_some() {
                FRAME_CALLBACK_SLACK_MS
            } else {
                1e-6
            }
        };
        // ramka's JS handles touch input and the wheels it owns (vertical: pull, Ctrl: zoom) after the frame's rAF
        // (probes: `pt` after the frame's rAF, the change shows a frame later), so those steps are applied after
        // the frame their time reaches, like ramka.dev; the rest before it.
        let after_frame = |st: &Value| {
            st.get("touch").is_some()
                || st.get("wheel").is_some_and(|w| {
                    w["ctrl"].as_bool() == Some(true) || f(w, "dy").abs() > f(w, "dx").abs()
                })
        };
        // A pull's paired touch dispatch carries the moves up to a few ms past the last frame's vsync.
        let touch_window = lane.rt.state.lb.touch_dispatch_window();
        let due = |i: usize, held: bool| {
            i < steps.len() && {
                let t = steps[i]["t"].as_f64().unwrap_or(0.0);
                if after_frame(&steps[i]) {
                    // A wheel just past the frame's vsync is still dispatched with it.
                    let slack = if steps[i].get("wheel").is_some() {
                        ramka::core::input::WHEEL_DISPATCH_SLACK_MS
                    } else if held {
                        touch_window
                    } else {
                        0.0
                    };
                    t <= t_now + slack + 1e-6
                } else {
                    held && t <= t_next + slack(&steps[i])
                }
            }
        };
        let mut held = false;
        for phase in [false, true] {
            if phase {
                if !due(next, true) {
                    break;
                }
                held = true;
                ramka::clock::set_replay_hold_frame(true);
                lane.frame();
                drop(trace::drain());
            }
            while due(next, phase) {
                let st = &steps[next];
                next += 1;
                let at = lane.clock;
                // The step's own time (Rune's headless input carries no arrival time; the scroller's velocity and
                // fling origin need the real event times, not the frame they are delivered in).
                ramka::clock::set_replay_input_time(Some(
                    t0 * 1000.0 + st["t"].as_f64().unwrap_or(0.0),
                ));
                if let Some(tch) = st.get("touch") {
                    let (mut x, mut y) = (f(tch, "x"), f(tch, "y"));
                    let id = tch["id"].as_u64().unwrap_or(1);
                    let phase = match tch["phase"].as_str() {
                        Some("start") => TouchPhase::Started,
                        Some("move") => TouchPhase::Moved,
                        Some("end") => TouchPhase::Ended,
                        _ => TouchPhase::Cancelled,
                    };
                    // CDP `touchEnd` coordinates are not a move: Chrome's touchend reports the last moved point.
                    if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled)
                        && let Some(&(_, lx, ly)) = last_touch.iter().find(|(i, _, _)| *i == id)
                    {
                        (x, y) = (lx, ly);
                    }
                    last_touch.retain(|(i, _, _)| *i != id);
                    if !matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                        last_touch.push((id, x, y));
                    }
                    lane.rt.touch(id, phase, x, y, at);
                } else if let Some(m) = st.get("mouse") {
                    let (x, y) = (f(m, "x"), f(m, "y"));
                    match m["phase"].as_str() {
                        Some("down") => lane.rt.pointer_down(x, y),
                        Some("up") => lane.rt.pointer_up(x, y),
                        _ => lane.rt.pointer_move(x, y),
                    }
                } else if let Some(w) = st.get("wheel") {
                    let (x, y) = (f(w, "x"), f(w, "y"));
                    let (dx, dy) = (f(w, "dx"), f(w, "dy"));
                    let ctrl = w["ctrl"].as_bool() == Some(true);
                    let shift_key = w["shift"].as_bool() == Some(true);
                    if ctrl {
                        // Rune web: Ctrl+wheel → `pinch_wheel(x, y, rune_dy)` → magnify `rune_dy / 200`.
                        lane.rt
                            .magnify_event(MagnifyEvent::new(-dy / 200.0).at(x, y).wheel(true));
                    } else {
                        // Chrome swaps Shift+vertical into horizontal before the page sees it off macOS;
                        // ramka.dev under CDP reports deltaY with shiftKey: Rune's wheel_delta swaps too.
                        let (dx, dy) = if shift_key && dx == 0.0 {
                            (dy, 0.0)
                        } else {
                            (dx, dy)
                        };
                        let mut ev = WheelEvent::new(-dx, -dy).at(x, y);
                        ev.precise = true;
                        ev.mods = Mods {
                            shift: shift_key,
                            ..Mods::default()
                        };
                        lane.rt.wheel_event(ev);
                    }
                } else if let Some(k) = st.get("key") {
                    let name = k["key"].as_str().unwrap_or("");
                    if name == "Shift" {
                        mods.shift = k["phase"].as_str() == Some("down");
                        continue;
                    }
                    if let Some(mut ev) = key_event(name) {
                        ev.mods.shift |= mods.shift;
                        match k["phase"].as_str() {
                            Some("up") => {
                                lane.rt.key_up(ev);
                            }
                            Some("down") => lane.rt.key(ev),
                            _ => {
                                lane.rt.key(ev.clone());
                                lane.rt.key_up(ev);
                            }
                        }
                    }
                } else if let Some(h) = st.get("hover").and_then(Value::as_array) {
                    let (x, y) = (h[0].as_f64().unwrap() as f32, h[1].as_f64().unwrap() as f32);
                    lane.rt.pointer_move(x, y);
                } else if st.get("gesture").is_some() || st.get("pinch").is_some() {
                    skipped.push(st.clone());
                }
                // Dispatch this step's handlers now (a zero-length frame: the clock does not advance and the held
                // core frame does not run), so each event sees its own time instead of the frame's last one.
                lane.rt.frame(0.0);
                // Its polls are not a presented frame (the frame's core frame presents the result).
                drop(trace::drain());
            }
        }
        ramka::clock::set_replay_input_time(None);
        if held {
            // Release the frame: its core frame runs at the same frame time, after the inputs.
            ramka::clock::set_replay_hold_frame(false);
            lane.rt.frame(0.0);
        } else {
            lane.frame();
        }
        // Validate trace's composed item rect against Rune's presented rect.
        let v = lane.rt.state.lb.view();
        if v.mounted
            && let (Some(p), Some(c)) = (
                lane.rt.presented(&keys::media(v.active_index)),
                trace::active_media_rect(&lane.rt.state),
            )
        {
            let d = [
                f64::from(p.0[0]) - c.left,
                f64::from(p.0[1]) - c.top,
                f64::from(p.0[2]) - c.width,
                f64::from(p.0[3]) - c.height,
            ];
            presented_checks.push(d.iter().fold(0.0f64, |a, b| a.max(b.abs())));
        }
        // The frame Rune presents carries the focus its handlers moved this frame; the poll that wrote the
        // record still read the previous one (a Tab landed one frame late in the trace, not on screen).
        // A focus returned by a rAF callback of this frame (the overlay is gone, so the old focus is `body`)
        // runs after ramka.dev's sampler, registered a frame earlier, which reads it a frame later.
        let presented = if lane.rt.state.lb.focus_returned_in_raf() {
            "body".to_string()
        } else {
            trace::focus_name(lane.rt.presented_focus_key())
        };
        for l in trace::drain() {
            out.push(stamp_focus(&stamp(&l, t0), &presented));
        }
    }
    header["skipped_steps"] = Value::from(skipped.len());
    header["item_rect_vs_presented_max_px"] =
        Value::from(presented_checks.iter().fold(0.0f64, |a, b| a.max(*b)));
    let mut all = vec![header.to_string()];
    all.extend(out);
    all
}

/// Median rAF phase (ms in `[0, DT)`) of the recording's frames relative to its first input.
fn live_frame_phase(rec: &Value) -> f64 {
    let dt = DT * 1000.0;
    let mut ph: Vec<f64> = rec["frames"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f.get("raf").and_then(Value::as_f64))
        .map(|r| r.rem_euclid(dt))
        .collect();
    if ph.is_empty() {
        return 0.0;
    }
    ph.sort_by(f64::total_cmp);
    ph[ph.len() / 2]
}

/// Add `t` (ms since the first input) from the record's `now`.
fn stamp_focus(line: &str, presented: &str) -> String {
    let mut v: Value = serde_json::from_str(line).expect("trace json");
    if v["focus"]
        .as_str()
        .is_some_and(|f| f != "body" || presented == "body")
    {
        v["focus"] = Value::from(presented);
    }
    v.to_string()
}

fn stamp(line: &str, t0: f64) -> String {
    let mut v: Value = serde_json::from_str(line).expect("trace json");
    let now = v["now"].as_f64().unwrap_or(0.0);
    v["t"] = Value::from(((now - t0 * 1000.0) * 100.0).round() / 100.0);
    v.to_string()
}

fn open(lane: &mut Lane, i: usize, touch: bool) {
    // Scroll the tile into view (instant), like Playwright's scrollIntoViewIfNeeded.
    let vh = lane
        .rt
        .state
        .lb
        .measurements()
        .map_or(720.0, |m| m.viewport.height);
    if let Some(r) = trigger_rect(&lane.rt, i)
        && (r[1] < 0.0 || r[1] + r[3] > vh)
    {
        let scroll = lane
            .rt
            .state
            .lb
            .measurements()
            .map_or(0.0, |m| m.page_scroll.y);
        // Playwright's `scrollIntoViewIfNeeded` (CDP `DOM.scrollIntoViewIfNeeded`, Blink `CenterIfNeeded`): a
        // hidden tile is centred, a partly visible one goes to the nearest edge; Chrome keeps the document
        // scroll offset in whole CSS px (`run-rune-web.mjs` `scrollIntoViewTarget`).
        let (top, bottom) = (r[1], r[1] + r[3]);
        let d = if bottom <= 0.0 || top >= vh {
            top + r[3] / 2.0 - vh / 2.0
        } else if top < 0.0 {
            top
        } else {
            bottom - vh
        };
        let target = (scroll + d).max(0.0).round();
        lane.rt.update(move |_, tx| {
            tx.scroll_to_instant(keys::page(), 0.0, target as f32);
        });
        lane.run(0.2);
    }
    let (x, y) = lane
        .rt
        .find(&keys::trigger(TriggerId(i as u64)))
        .expect("trigger on screen");
    if touch {
        lane.tap(x, y);
    } else {
        lane.click(x, y);
    }
    lane.run(1.5);
}
