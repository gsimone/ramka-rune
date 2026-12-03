# Headless rendering & testing in Rune

Repo root used for every citation below: `/Users/gsimone/Projects/00.Anomaly/rune`.

Rune has **two distinct headless lanes**, and they expose different APIs:

| | In-process (`cargo test`) | CLI headless (the app binary) |
|---|---|---|
| Entry | `App::headless_runtime(size, env)` → `Runtime<S>` | `app --snap/--tree/--script/…` |
| GPU needed | no | yes (offscreen `wgpu`/Metal) |
| PNG output | manual: `Gpu` + `Renderer` + `Offscreen` + `write_png` | built in (`--snap`, `--out`, `--strip`, `--video`) |
| JSON scripts / tree JSON | **not public** | yes |
| Element rects/state | `rt.elements()`, `rt.presented()`, `rt.find()` | `--tree` JSON |

Debug builds *always* parse the flags; release builds do only with `features = ["tooling"]` (`/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/README.md:4254`, `/Users/gsimone/Projects/00.Anomaly/rune/examples/README.md:5`). The `keys-overlay` feature also draws `--keys`/`--pointer` overlay in release.

## 1. CLI headless: PNG, tree, scripted input, frames

Canonical invocations (`/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/README.md:4260`):

```sh
S=target/release/myapp
$S --snap out.png [--scene light] [--at 0.4] [--settle] [--size 620x520] [--scale 2] [--theme dark|light]
$S --list-scenes
$S --script examples/settings/scripts/toggle.json --frames 30 --start 0.1 --out frames/
$S --script demo.json --video demo.mp4 [--fps 60] [--duration 3|auto]
$S --script demo.json --snap poster.png --at mark:end+0.5
$S --script demo.json --start 0.12 --frames 24 --every 3 --cols 4 --strip strip.png --crop 370,74,214,36
$S --tree tree.json [--at T] [--settle]
$S --trace run.jsonl                 # motion-trace JSONL, keyed elements only
```

Timeline semantics (`/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/tooling/headless.rs:615`): `dt = 1/fps` (fps default 60), `start_frame = round(start*fps)`, `snap_frame = round(at*fps)`. `--at` defaults to the last frame when `--frames` is given, else the script's end + 1 s. `--tree-at T1,T2,…` writes `<tree>.0.json`, `<tree>.1.json`, … in one run (`/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/tooling/args.rs:24`, usage text `:411`). Marks: `{"t":3.2,"type":"mark","name":"end"}`, then `--at mark:end`, `--at mark:end+0.5`, `--start mark:intro-0.2`; exact names win over offsets.

Determinism details that matter for a lightbox animation test:
- The clock is virtual; script events fire on the first frame whose virtual time reaches their `t`, with `1e-9` slack (`/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/tooling/headless.rs:431`).
- A coarse `dt` still **sub-steps at timer deadlines** (`/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/runtime/frame.rs:232`), so debounce/`wake_at` fires at its deadline, not the frame edge.
- `--snap`/`--tree` without `--settle` observe frame 0 unchanged; `--settle` runs up to 3 zero-dt passes so `on_layout`/`on_drawn_layout`/`on_visible` callbacks have run (README:4293).
- `on_ready` never runs headless unless `--realtime` (README:1299).
- Text metrics differ across OSes unless `RUNE_SYSTEM_FONTS=off` (or `rune::text::set_system_fonts(false)` before first layout); glyph rasterisation still differs (README:4281).

### Script JSON schema (verified in `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/tooling/script.rs:176`)

Events: `move`, `down`, `up`, `tap`/`click` (`hold`, default 0.08), `double-click`/`triple-click` (`hold`, `gap` default 0.15), `drag` (`dx`,`dy`,`dur` default 0.3, or `to`: element key; steps eased with smoothstep), `type` (`text`), `key`/`key-up` (`name`, `cmd`/`shift`/`alt`/`ctrl`, optional `code`, `base`), `wheel` (`dx`,`dy`, `phase`, `precise`), `magnify` (`delta`), `rotate` (`degrees`), `smart-magnify`, `scroll` (eased swipe), `resize`, `shortcut`, `mark`, `menu-pick`, `file-dialog`, `drag_files`/`drop_files`. Positions are `"x": 40, "y": 60` or `"key": "slide-2"` (a scoped path like `"slider/knob"` works; unkeyed intermediate elements don't count). `"button": "middle"|"back"|"forward"|"secondary"` on pointer events (README:4327).

Real drag JSON (`/Users/gsimone/Projects/00.Anomaly/rune/examples/settings/scripts/demo.json` pattern):

```json
[
  {"t": 0.10, "type": "move", "key": "thumb-3"},
  {"t": 0.16, "type": "down", "key": "thumb-3"},
  {"t": 0.20, "type": "drag", "x": 470, "y": 304, "dx": 230, "dy": -150, "dur": 0.6},
  {"t": 1.00, "type": "wheel", "key": "stage", "dx": 0, "dy": -40, "phase": "began"},
  {"t": 1.20, "type": "magnify", "key": "stage", "delta": 0.1},
  {"t": 1.40, "type": "double-click", "key": "slide-0"},
  {"t": 1.80, "type": "key", "name": "ArrowRight"},
  {"t": 2.10, "type": "mark", "name": "settled"}
]
```

A pinched/wheel-zoom lightbox can be driven entirely by `magnify`/`wheel`; a pull-down dismiss by `drag` with negative `dy`; keyboard nav by `key`; RTL by whichever `dir` your view sets. `--tree` copies `x,y,w,h` (presented) and the animated values so you can assert positions numerically.

### Frame sequences and animation-curve evidence

- `--out frames/` writes `frame_0000.png`… at `--fps`, sampled by `--every N`; PNG encoding happens on worker threads (README:4385-4391). `--video` always writes every frame, `--every` only affects PNGs/strips.
- `--strip strip.png --every 3 --cols 4 [--crop x,y,w,h …]` prints a contact sheet, one crop stack per frame — the cheapest way to eyeball an ease curve (README:4269).
- `--trace run.jsonl` writes per-frame JSONL with each keyed element's rect, opacity, scale, blur and paint channels (README:4274, `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/tooling/trace.rs:440`). This is the numeric curve; `scripts/trace-quality.py` and `scripts/motion-audit/track.py` (`--dump`) print one element frame by frame.
- `--tree-at 0,0.05,0.1,0.2` gives sampled rects at exact virtual times in one run.
- Long-lived live-reload loop: `--hot-control control.json` with `{"id":3,"pause":true}` / `{"id":4,"step":0.05}` freezes and steps the virtual clock so you can inspect an in-flight morph across edits (README:4828).

## 2. In-process: driving the real `Runtime` in `cargo test`

```rust
use rune::{App, AppSpec, Env, Key, KeyEvent, Mods};

let mut rt = App::new(spec).headless_runtime((800.0, 500.0), Env::new(false, 1.0));
rt.frame(0.0);                                  // builds view + lays out
let (x, y) = rt.find("slide-0").unwrap();       // centre of drawn rect, points
rt.pointer_down(x, y); rt.pointer_up(x, y);
rt.frame(0.0);
let r = rt.presented("slide-0");                // Option<([f32;4], f32)> — rect + opacity, includes exiting
let els = rt.elements();                        // Vec<ElementInfo>
```

Exact signatures (all verified):

- `App::headless_runtime(self, size: (f32, f32), env: Env) -> Runtime<S>` — `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/playground/testing.rs:13`. Wires `init`/`view`/`fonts`/`poll`/`on_key`/`setup` (no-op waker), ignores argv, never runs `on_ready`.
- `Runtime::frame(&mut self, dt: f64) -> bool` — `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/runtime/api/frame.rs:11`. Returns `self.animating`: `true` while anything still wants another frame. `dt = 0.0` commits without advancing time.
- `find(&self, key: &str) -> Option<(f32, f32)>` — `.../runtime/api/elements.rs:17`; `presented(&self, key) -> Option<([f32;4], f32)>` — `:20`; `elements(&self) -> Vec<ElementInfo>` — `:11`; `presented_focus_key(&self) -> Option<&str>` — `:154`; `element_at`/`element_at_with(Pick::interactive)` — `:23`.
- Input: `pointer_move(x,y)` `:21`, `pointer_down(x,y)` `:68`, `pointer_up(x,y)` `:74`, `button_down/up(x,y,PointerButton)` `:211/:216`, `secondary_down/up` `:185`, `key(KeyEvent)` `:277`, `key_up(KeyEvent) -> bool` `:221`, `paste(impl Into<String>)` `:285`, `ime(Ime)` `:281`, `wheel(x,y,dy)` `:158`, `wheel_xy(x,y,dx,dy)` `:259`, `wheel_event(WheelEvent)` `:201`, `magnify_event(MagnifyEvent)` `:203`, `rotate_event` `:205`, `smart_magnify(x,y)` `:207`, `has_pending_input()` `:179`.
- Builders: `WheelEvent::new(dx,dy).at(x,y).mods(m).phase(GesturePhase::Began).precise(true)` — `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/input/canvas_input.rs:51`; `MagnifyEvent::new(delta)` scales by `1.0 + delta` — `:83/:101`; `RotateEvent::new(degrees)`.
- State: `rt.state`, `rt.update(|s, tx| …)` (`.../runtime/api/update.rs:11`, applies on the next frame), `rt.set_viewport((w,h), scale)` (`.../runtime/api/frame.rs:137`), `rt.stats` (`FrameStats { commits, layout_nodes, glyphs, shaped }`, `.../runtime/types.rs:562`), `rt.accessibility_json()` (`.../runtime/api/a11y.rs:36`), `rt.popup_menu()` / `rt.resolve_popup(Some("id"))` (`.../runtime/input/api.rs:566`).

### Real patterns to copy

**Settle helper + assertion on state/elements** — `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/tests/integration/playground_testing.rs:60`:

```rust
const DT: f64 = 1.0 / 60.0;
fn advance(rt: &mut Runtime<Pad>, secs: f64) { for _ in 0..(secs / DT).round() as usize { rt.frame(DT); } }
```

**Idle-aware settle (good for "did the morph land?")** — `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/examples/canvas_input.rs:130`:

```rust
fn settle(rt: &mut Runtime<Canvas>) {
    for _ in 0..600 { if !rt.frame(1.0 / 60.0) && !rt.has_pending_input() { return; } }
    panic!("never settled");
}
```

**Horizontal swipe / pull-down drag** — `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/examples/canvas_input.rs:169`: `pointer_move` → `button_down` → several `pointer_move` steps → `button_up` → `settle`. Rune applies a click slop: a drag past it suppresses `on_press` (`/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/tests/integration/canvas_input.rs:153`), so a swipe cannot also fire the tap-to-close handler — worth an explicit test.

**Wheel zoom with modifiers and phases** — `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/tests/integration/canvas_input.rs:73`:

```rust
let cmd = Mods { cmd: true, ..Mods::default() };
rt.wheel_event(WheelEvent::new(-10.0, -20.0).at(80.0, 90.0).mods(cmd).precise(true));
rt.frame(1.0 / 60.0);
assert_eq!(rt.state.pan, (-10.0, -20.0));
```

**Pinch / rotate — yes, fully scriptable** — `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/tests/integration/canvas_input.rs:126`:

```rust
rt.magnify_event(MagnifyEvent::new(0.25).at(70.0, 80.0));
rt.rotate_event(RotateEvent::new(15.0).at(70.0, 80.0));
rt.smart_magnify(100.0, 60.0);
rt.frame(1.0 / 60.0);
assert_eq!(rt.state.zoom, [(0.25, 20.0, 30.0)]); // (delta, local x, local y)
```

`MagnifyEvent`/`WheelEvent` coordinates are in the handler's **own** points (canvas `live_scale` divided out). Gesture ownership survives the pointer leaving the element until a phase/axis/modifier change (`:80`).

**Double-click / double-tap**: two `pointer_down/up` inside 0.5 s (`Key` handling note at README:246); no dedicated runtime call.

**Keys to `on_key` and focus** — same file `:200`: `rt.key(KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() })`; unhandled keys go to `spec.on_key`; `rt.key_up` returns whether a handler consumed it. Focus-trap tests read `rt.presented_focus_key()`.

**Menu / a11y assertions** — `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune-kit/src/overlays/popup_menu_tests.rs:105`:

```rust
let (px, py) = rt.find("pm-item-paste").expect("disabled paste item mounted");
rt.pointer_down(px, py); rt.pointer_up(px, py); rt.frame(0.0);
assert!(rt.state.popup.is_some(), "disabled item must keep menu open");
assert!(rt.accessibility_json().to_string().contains("\"role\":\"menu\""));
```

**Relayout / commit counting** (catches accidental per-frame view rebuilds in a drag) — `/Users/gsimone/Projects/00.Anomaly/rune/examples/kit-gallery/src/gallery_tests.rs:25`:

```rust
let mut rt = rune::Runtime::new(init(), counted, (800.0, 560.0), rune::Env::new(true, 1.0));
rt.frame(0.0);
for w in [840.0, 900.0] { rt.set_viewport((w, 560.0), 1.0); rt.frame(1.0 / 60.0); }
assert_eq!(VIEWS.get() - v0, 0, "resize must take Relayout without rebuilding view");
```

`ElementInfo` gives `rect`, `visible`, `target`, `opacity`, `layer_opacity`, `scale`, `radius`, `fill`, `border_color`, `text`, `label`, `role`, `path`, `parent`, `clips`, `exiting`, `moving`, `hover`, `press`, `scrolled`, `focused` (`/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/runtime/elements.rs:22`). For a morph open/close, `exiting == true` plus `presented()` is how you watch the outgoing slide while the thumbnail flight lands; `find`/`elements` treat exiting nodes as gone, `presented` does not (`.../elements.rs:30`, `:607`).

### PNG / pixels from a test

`Runtime` needs no GPU, so rect/state assertions are free. To get pixels you add a headless device manually:

```rust
use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer, write_png};

let Some(gpu) = Gpu::test_headless() else { return };     // skips under RUNE_ALLOW_NO_GPU=1
let mut rt = App::new(spec).headless_runtime((W as f32, H as f32), Env::new(true, 1.0));
rt.frame(0.0);
for _ in 0..12 { rt.frame(1.0 / 60.0); }                 // deterministic frame steps

let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
let target = Offscreen::new(&gpu.device, W, H);
renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
let rgba = target.read(&gpu.device);                      // tight sRGB RGBA8
write_png(std::path::Path::new("target/frame.png"), W, H, &rgba).unwrap();
```

APIs: `Gpu::test_headless() -> Option<Gpu>` (`.../render/device.rs:336`; `Gpu::headless()` panics without an adapter, `:327`), `Offscreen::new(&device,w,h)` / `read(&device)` / `render_runtime_to_offscreen` (`.../render/offscreen.rs:49,94,142`), `write_png` (`:171`, public as `rune::render::write_png`). Copying frames to a directory yourself is the only way to get a PNG **sequence** in-process — the `--out`/`--strip`/`--video` drivers are CLI-only.

Pixel-assert example (real test): `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune-kit/tests/integration/scroll_bar_fade.rs:31` — `Gpu::test_headless()`, scroll, 120 frames, then `renderer.prepare`/`draw`/`target.copy`/`submit`/`read` and `px(50, H-2) < 64`.

### Motion gate: curve quality instead of ad-hoc assertions

`rune::motion_gate` records every frame of a real `Runtime` on the virtual clock and fails on pops, jumps, overshoot, flicker, never-settles, region snaps/flashes (`/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/motion_gate/mod.rs:1`, rules in `check::RULES`).

```rust
use rune::motion_gate::{self, AllowRow, Job, Run};

fn open_morph() -> motion_gate::Recording {
    let mut rt = App::new(spec).headless_runtime((800.0, 500.0), Env::new(true, 1.0));
    let mut r = Run::new(rt, 120.0);       // hz
    r.idle(1.0);                           // settle unrecorded
    r.step();                              // frame 0 = settled start
    r.act("tap thumb", |rt| Run::tap(rt, "thumb-3"));
    r.play(0.8);
    r.quiet();
    r.rec
}

fn motion_gate() {
    motion_gate::gate_rows(vec![("lightbox/open/wide".into(), Box::new(open_morph) as Job)], ALLOW);
}
```

`Run::{idle, step, step_n, play, act, quiet, tap, finish}` and `Run::pixels(draw)` for GPU-backed region checks (`.../motion_gate/mod.rs:190-255`). `scripts/motion-audit/gate --dump 'cell|element'` writes per-frame tracks; `--sheet 'cell|frame'` writes a PNG strip (`/Users/gsimone/Projects/00.Anomaly/rune/scripts/motion-audit/README.md:69`). Deterministic and headless; it is the best existing tool for "verify an animation curve".

## 3. What Rune can't do / is awkward for a lightbox, and workarounds

- **No public in-process snapshot/tree API.** `--snap`, `--tree`, `--tree-at`, `--script` are implemented in `crate::tooling::headless`; `script_input` (`/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/tooling.rs:545`) and `tree_json` (`.../tooling/trace.rs:440`) are `pub(crate)`. A `cargo test` cannot replay your JSON scripts or dump the documented tree. Workaround: assert on `rt.elements()`/`presented()` in Rust, or shell out to the built example binary with `--tree`/`--script` (`cargo run -p myapp -- --tree …`). Keep one source of truth for scenarios by writing the same `t,type,…` JSON and a Rust driver that maps it onto `pointer_*`/`key`/`wheel_event`.
- **No `Rt::snap()`.** You must build `Gpu`+`Renderer`+`Offscreen` and call `write_png` yourself, and skip tests when no adapter exists (`Gpu::test_headless`). Pixel tests therefore need `RUNE_ALLOW_NO_GPU=1` on GPU-less Linux (AGENTS.md:31) and are macOS/Linux/Windows-font dependent.
- **No scroll-snap primitive.** `Tx::scroll_to`/`scroll_to_with` (spring glide)/`scroll_to_instant` exist (`/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/el/tx/scroll.rs:119-137`), but there is no "snap to nearest page". The swipe-with-snap slide strip must be app logic (track drag deltas in `on_drag`, call `Tx::scroll_to_with` on release), driven in tests by `pointer_*` steps and verified via `presented("slide-N")` offsets across frames. Note `El::scroll_x`/`scroll_xy` and `stop_scroll` exist; `rt.fling(x, y, velocity)` (`.../runtime/input/api.rs:177`) can emulate a flick if you compute velocity yourself.
- **No runtime-level RTL switch.** Direction is per-element/subtree via `El::dir(Direction::Rtl)` (`/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src/el/direction.rs:24`); tests must render a `dir(Rtl)` root and assert mirrored rects. `D::direction()` on drag events tells you the handler's flow.
- **`on_ready` never runs** in `headless_runtime` or CLI headless (unless `--realtime`). Seed lightbox state in `AppSpec::init`/`App::init` or `rt.update(...)` before the first `frame`.
- **Font-dependent pixels.** For byte-stable goldens bundle every face and set `RUNE_SYSTEM_FONTS=off`; otherwise only assert geometry/opacity, not antialiased text.
- **Debug-build side effects**: `Tx::live_only` triggers a self-check commit 0.25 s later in debug (`Tz::check_live_only(false)` disables it), so tests that count `rt.stats.commits` must turn it off (`.../runtime/types.rs:563`).
- **`--settle` is opt-in**; without it a `--tree`/`--snap` at a frame where `on_layout`/`on_drawn_layout` will write state shows the pre-callback rect, which will make morph assertions flaky.
- **`ElementInfo.moving` is the only "is it animating" flag** per element; there is no per-track progress accessor. Use `--trace`/`motion_gate::Run` recordings when you need the actual curve, not just "settled".