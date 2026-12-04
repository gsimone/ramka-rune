# PLAN — ramka-rune build plan

Status: normative for the implementation swarm. Owner of this file: integrator (strong model). Read with the four synthesis docs:
`docs/SPEC-gestures.md` (GES-*), `docs/SPEC-lifecycle-morph.md` (LIF/IDX/OPN/CLS/INT/EXT/LCK/FOC/STI/MOR/TRG/ITM/MED/PLH/VIR/RTL/STY/EMU/SKP-*), `docs/SPEC-ui-acceptance.md` (UI-*, AT-*, H-*), `docs/RUNE-NOTES.md` (Rune facts, §-refs below are to it).

Pins:
- Rune `cbe95190fa10cd69a309ffa26fa9ed92f47721e7` (git dep; never edit `/Users/gsimone/Projects/00.Anomaly/rune`).
- ramka reference checkout `de54cacf5ce08cea3044970cefc5a54be62bfae5` at `reference/ramka` (MIT, © 2026 Artur Bień). Citations `L/x.ts:12` = `reference/ramka/packages/ramka/src/lightbox/x.ts` line 12; `D/` = `reference/ramka/apps/docs/app/`.

Roles:
- **Integrator** (strong model): wave 0 (skeleton + spikes), every package marked `hard-integration`, reviews, interface-change requests, fidelity sign-off.
- **Workers** (DeepSeek V4.1 Flash): every `mechanical-port` and `moderate` package. One worker per package, in its own git worktree, touching only the files its package owns.

---

## 1. Ground rules for every worker

### 1.1 Fidelity rules (non-negotiable)
1. **Port, don't redesign.** Each function in a `core` module is a line-for-line port of the cited TypeScript. Keep the TS name in snake_case, keep argument order, keep branch order, keep early returns. Put `// L/<file>.ts:<lines>` above every ported function.
2. **f64 everywhere in core.** Convert to `f32` only at the Rune `Live`/`El` boundary (binding crate).
3. **JS numeric semantics** (GES-003): use `ramka_core::js::{js_round, js_sign, clamp, round_to, ...}`; never `f64::round`, never `f64::signum` for `Math.sign`, never `f64::clamp` (it panics when `min > max`; JS doesn't). Do not simplify expressions that feed exact comparisons (`!==`, `===`, `slidesGeometryEqual`).
4. **null/undefined** → `Option`. `??` is "None only"; `||` also treats `0`/`NaN`/`false` as falsy — port each operator literally (`x || 1` → `if x == 0.0 || x.is_nan() { 1.0 } else { x }`).
5. **Quirks are requirements.** Anything the specs flag as a quirk (GES-301 auto-maxZoom fallback, GES-408 sampler mismatch, GES-852 inert wheel pull, TRG-022 instant snap-back, …) is ported as-is. Never "fix" ramka.
6. **SKIP lists** (GES §11, SKP-001…020, UI §11) are not ported. Their observable effects are already in the specs.
7. **Units.** Lengths: CSS px = Rune logical points (1:1). Time in core: **milliseconds** (`Ms = f64`) on the lightbox clock. Physics `dt` in seconds exactly where the TS uses seconds.
8. **No wall clock in core.** Core never reads time; every call receives `now: Ms` or an event timestamp `t: Ms`.
9. **Tests use ramka's own vectors.** Every module's `*_tests.rs` ports the matching `L/*.test.ts` cases plus the spec appendix vectors (GES Appendix B, MOR-022, UI-630, …). Reals: relative tolerance `1e-9` (abs `1e-9` near 0) unless the spec gives another; integers/bools/lengths exact.

### 1.2 Process rules
- **Exclusive files.** Wave 0 creates every file in the tree (stubs with `todo!()`). After wave 0, each file has exactly one owner package (§6). A worker edits only its own files. Fix-ups after integration go back to the same owner package (re-opened), never to a new package.
- **Frozen interfaces.** Files owned by `W0-SKEL` (types, input/view enums, `mod.rs`/`lib.rs`, `Cargo.toml`s, keys) are frozen. If a worker needs an interface change it writes `docs/icr/<package-id>.md` (its own file: what, why, proposed signature) and continues with a local workaround; the integrator batches ICRs.
- **Private helpers** go in the owner's file as private fns. Do not create new files except those listed for the package.
- **Done** = the package's verification command passes, `cargo clippy -p <crate> -- -D warnings` is clean for the owned files, no `todo!()` left in owned files (except where the card says so), and every spec id listed on the card is cited in a doc comment or test name.
- **Build hygiene.** Core packages build only `ramka-core` (no Rune; seconds). Rune-dependent packages: first build of Rune takes minutes; use `sccache` (`RUSTC_WRAPPER=sccache`) and one target dir per worktree. Never run `cargo update`; `Cargo.lock` is W0-owned.

---

## 2. Workspace layout

```
ramka-rune/
  Cargo.toml                    workspace root: members, [workspace.dependencies], the 9 [patch.crates-io] entries (RUNE-NOTES §2.3)
  Cargo.lock                    seeded from $RUNE/Cargo.lock
  rust-toolchain.toml           channel 1.99.1, wasm32 target (RUNE-NOTES §2.2)
  LICENSE                       MIT, © ramka-rune authors + "Portions © 2026 Artur Bień (ramka)"
  NOTICE.md                     attribution: ported from github.com/<ramka> @ de54cacf, MIT, Artur Bień
  README.md
  scripts/check.sh              fmt --check; clippy; cargo test -p ramka-core; cargo check wasm32 for all crates
  scripts/web.sh                $RUNE/scripts/web-build.sh ramka-demo --out target/web && cp -R demo/assets target/web/
  crates/
    ramka-core/                 crate `ramka-core`: pure Rust, zero dependencies, no Rune. Line-for-line ports + emulations.
      src/ … (§4)
      tests/golden.rs, tests/golden/*.json      oracle vectors generated from the TS (O-ORACLE)
    ramka/                      crate `ramka`: the Rune binding. `pub use ramka_core as core;` + parts.
      src/ … (§4)
  demo/                         crate `ramka-demo` (lib cdylib+rlib + bin): ramka.dev homepage, native + web
    src/ … , assets/*.jpg (14 photos, from D/_assets/photos)
  tests/acceptance/             crate `ramka-acceptance`: headless harness (src/) + one test binary `tests/at.rs`
  spikes/                       crate `ramka-spikes` (publish = false): wave-0 spike tests
  tools/oracle/                 Bun scripts that execute the reference TS and emit golden JSON
  tools/live/                   Playwright recorder for https://ramka.dev + comparator vs Rune builds
  docs/                         specs, PLAN, SPIKES.md, icr/, LIVE-MEASUREMENTS.md, DEVIATIONS.md
```

Why a separate `ramka-core` crate: it enforces "framework-free" at compile time, and lets cheap workers iterate with `cargo test -p ramka-core` in seconds without compiling Rune. The public library is still the `ramka` crate (`ramka::core::…` re-export). License/attribution: both crates `license = "MIT"`, `NOTICE.md` and the crate-level doc of each crate credit Artur Bień's ramka.

---

## 3. Architecture

### 3.1 Layers

```
 demo (ramka-demo)            homepage skin: grid, chrome, tokens, CSS-like transitions, fixtures
        │  uses parts + reads ViewState
 binding (ramka)              Rune parts (Root/Trigger/Portal/Backdrop/Content/Stage/Slides/Slide/Item/Media/Zoom/
        │                     Close/Previous/Next/ZoomIn/ZoomOut/Counter/Caption/Thumbnail*/Flight),
        │                     LightboxState (owns core + Live channels), Rune→core input adapter, measurement
        │  Input / Action / Measurements  ▼        ▲ ViewState / Effect / LightboxEvent
 core (ramka-core)            LightboxCore aggregate + arbiter
                              ├ root (registry, lifecycle state machine, morph runs, input guard, STI)
                              ├ slides (controller, scroller = scroll-snap emulation, geometry)
                              ├ zoom (pose controller, session, gesture recogniser, engine/chrome)
                              ├ pull (touch + wheel), strip (geometry + controller), keyboard/focus logic
                              └ math: js, easing, gesture_math, pull_math, direction, css transitions, media/placeholder
```

Rules:
- **Single owner of state:** the app state `S` owns `ramka::LightboxState`, which owns exactly one `ramka_core::LightboxCore`, which owns every sub-machine by value. No `Rc<RefCell>` in core. Cross-machine reads are passed as explicit `*Ctx` structs; cross-machine writes are returned as effect enums that `LightboxCore` applies. This is how ramka's React contexts and DOM propagation become plain data flow.
- **Core is deterministic:** same inputs (events with timestamps, frame times, measurements) → same `ViewState`. Headless tests and the live comparator rely on that.
- **The binding is thin:** it measures (layout reads → `Measurements`), converts Rune events to DOM-shaped `Input`s, forwards activations as `Action`s, executes `Effect`s (`tx.focus`, `tx.scroll_to_instant`, …) and publishes `ViewState` to `Live` channels. It contains no gesture logic.

### 3.2 Time source and frame model

- Lightbox clock: `now_ms = tx.clock() * 1000.0` (Rune frame clock; virtual in headless runs).
- Event timestamp `t`: `rune::time::Instant` from `tx.input_time()` mapped onto the lightbox clock by `ramka::clock::InputClock` (anchor pair `(Instant, clock_ms)` captured in each `poll`; `t = anchor_ms + (input_time − anchor_instant)` clamped to `≤ now_ms`); falls back to `now_ms` when `input_time()` is `None` (headless, synthetic). Spike S3 validates the mapping.
- **Event-loop emulation** (normative for `LightboxCore`; mirrors HTML "update the rendering"):
  1. Before handling any `Input` with timestamp `t`, fire every module timer with `due ≤ t` in `(due, module order)` order (setTimeout tasks that would have run first).
  2. `Input`s are dispatched synchronously in arrival order (DOM event dispatch).
  3. `frame(now)`: (a) fire timers with `due ≤ now`; (b) **scroll steps**: `Scroller::on_frame` advances, then `position changed`/`scroll end` are dispatched to `SlidesController` (scroll/scrollend events); (c) **animation-frame callbacks** requested before this step, in fixed order: root (reveal/morph start), zoom session rAF snap, slides `process()`/jump passes/refit passes, strip, pull snap-back, pose players (finish detection), morph sampling, reveal-wait counter, placeholder frame counters, CSS transitions; (d) build `ViewState`.
  "Next frame" (`requestAnimationFrame`) = the next `frame()` call whose `FrameClock.frame` is greater than the frame in which the request was made (`ramka_core::timers::FrameRequest`). A request made inside step (b) runs in step (c) of the same frame (HTML snapshots the rAF list after scroll steps).
- **Animation players are sampled at `FrameClock.now`** (WAAPI `currentTime` semantics, GES-409): `LightboxCore` calls `set_frame_time(now)` on every player at the start of `frame()`; handlers later in the same Rune frame see that same time (Rune runs handlers after `poll` at the same clock, RUNE-NOTES §3.1), so interrupting/catching is jump-free.
- **Input-before-rAF ordering.** Chromium dispatches rAF-aligned input before rAF callbacks; Rune runs `poll` before handlers. The binding therefore defers the core `frame()` step to the follow-up poll round when `tx.input_waiting()` is true in the first round (ICR W0-SPIKES-1: `has_pending_input` does not exist, and `input_waiting()` stays true in every follow-up round of an input frame, so guard the deferral with a `deferred_at: Option<f64>` = the clock of the round already deferred). If the spike fails, document the 0-frame ordering deviation in `docs/DEVIATIONS.md`.

### 3.3 Rendering model (binding)

- Tree (window root must be unpadded): `root{ page, ramka/layer{ backdrop, content{…} }, ramka/flight }`. `ramka/layer` is the full-window modal (`.modal_tx`, `role("dialog")`, `.autofocus()`, `.instant_changes()`), mounted while `view.mounted`; it carries `live_opacity` = root-crossfade factor (MOR-050/051) while a morph runs, else 1. `ramka/flight` is the owned morph flight (RUNE-NOTES §7.5 B).
- All motion is core-computed and published with `Live::snap` (+ `.pixel_snap(false)` on moved elements). Rune's implicit motion is suppressed (`instant_changes`, RUNE-NOTES §7.6).
- Slides: custom translate (`live_offset` on the track), never `scroll_x` (RUNE-NOTES §9). Zoom pose: wrapper `live_scale(z)` about centre + `live_offset([z·ox, z·oy])` (spike S4), parent clips. Pull: drag target `live_offset([x,y])` + `live_scale(s)`. Strip: track `live_offset([track_x,0])`.
- Morph images: no subtree snapshot API exists in Rune; the flight re-renders endpoint content (trigger image/decor, item media image) at the per-frame rects from `FlightFrame` (MOR-020/021). Cover-fit counter transforms are uniform (scale `k`), so a re-render is exact for image endpoints. Crossfade (MOR-034, `plus-lighter`) of two opaque images in the same clip rect is emulated exactly by drawing *old at opacity 1* under *new at opacity e*.

### 3.4 Input adapter (binding)

One element (`ramka/content`) carries `on_drag` (with `.touch_drags_at_once()`), `on_wheel`, `on_magnify`; `ramka/layer` carries `on_key_preview`/`on_key`. The adapter turns Rune events into DOM-shaped `Input`s:
- `Drag` → `Pointer{Down/Move/Up/Cancel}` with id 1, `kind` from spike S1's discriminator (fallback `cx.hover_none() || cx.touch_controls()` sampled at build), `t` from `InputClock`, `target = core.hit_target(window_point)`; touch drags also emit `Touch{Start/Move/End}` counts.
- `WheelEvent` → `Wheel` with DOM signs (`delta = −rune_delta`), `delta_mode 0`, momentum/phase from Rune (web: unknown, RUNE-NOTES §6.2), line notches converted at 40 px/line (GES-161).
- `MagnifyEvent{wheel:false}` → WebKit profile: `Magnify{Begin/Change/End}` with cumulative scale `∏(1+delta)` (GES-633, spike S8); Chromium profile: synthetic ctrl-wheel `deltaY = −100·ln(1+delta)`. `MagnifyEvent{wheel:true}` → `Wheel{ctrl:true, deltaY = −200·delta}` (precise) or the notch inverse (RUNE-NOTES §13 #8).
- Touch pinch (Rune exposes no raw fingers): synthesize two virtual pointers (ids 2,3) placed symmetrically about the magnify centroid on the x-axis with span `d = d0·scale` where `d0` = Rune's 16 pt pinch slop span estimate; pan deltas from `WheelEvent{touch:true}` move both. Spike S2 decides; deviations go to `docs/DEVIATIONS.md` (R2).
- Optional raw-input taps (package `I-RAWINPUT`, gated by spikes S9/S10): web `web-sys` pointer/touch/wheel/gesture listeners on the canvas and macOS `NSEvent` local monitor feed exact DOM-shaped `Input`s; Rune events become fallback only.

---

## 4. Interfaces (the contract the skeleton materialises)

W0 writes these exactly (names, fields, signatures). Bodies are `todo!()` except where marked **[W0 implements]**. Signatures for pure ports not spelled out below follow the rule "snake_case TS export, same parameter order, `f64` for `number`, `Option<T>` for nullable, struct for object params" and are fixed by W0 in the stub.

### 4.1 `ramka-core/src/types.rs` [W0 implements]

```rust
pub type Ms = f64;
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Point { pub x: f64, pub y: f64 }
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Size { pub width: f64, pub height: f64 }
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Rect { pub left: f64, pub top: f64, pub width: f64, pub height: f64 }
impl Rect { pub fn right(&self) -> f64; pub fn bottom(&self) -> f64; pub fn center(&self) -> Point;
            pub fn contains(&self, p: Point) -> bool; pub fn from_xywh(a: [f32; 4]) -> Rect }
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Insets { pub top: f64, pub right: f64, pub bottom: f64, pub left: f64 }
pub type Radii = [f64; 4];                                   // [tl, tr, br, bl] px
#[derive(Clone, Copy, Debug, PartialEq)] pub struct Pose { pub zoom: f64, pub offset_x: f64, pub offset_y: f64 }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub enum Dir { #[default] Ltr, Rtl }
pub enum Axis { None, Vertical, Horizontal }                 // GestureAxis
pub enum NavSource { Trigger, Keyboard, Thumbnail, Button, Scroll, Imperative }
pub enum NavDirection { Forward, Backward }
pub enum PointerKind { Mouse, Touch, Pen }
#[derive(Clone, Debug, PartialEq, Eq, Hash)] pub struct ItemId(pub std::rc::Rc<str>);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)] pub struct TriggerId(pub u64);
pub enum Crossfade { Open, Close, Both }
pub enum MorphTo { Active, Origin, Closest }
pub enum MorphPreset { Default, Snappy, Relaxed, Spring }
pub enum ScrollProfile { WebKit, Chromium }                  // GES-006 profiles
pub enum ImageState { Pending, Decoded, Failed }
#[derive(Clone, Copy, Debug)] pub struct FrameClock { pub frame: u64, pub now: Ms }
```

### 4.2 `ramka-core/src/js.rs`, `easing.rs`, `timers.rs` [W0 implements]

```rust
// js.rs — GES-003, GES-010..012 (L/gesture-shared.ts)
pub fn js_round(x: f64) -> f64;            // Math.round: floor-based, -0 for x in [-0.5, -0]
pub fn js_sign(x: f64) -> f64;             // ±0 → ±0, NaN → NaN
pub fn clamp(v: f64, min: f64, max: f64) -> f64;          // min(max(v, min), max)  (gesture-shared)
pub fn clamp_slides(v: f64, min: f64, max: f64) -> f64;   // v < min ? min : v > max ? max : v  (lightbox-slides.tsx:172)
pub fn round_to(v: f64, decimals: i32) -> f64;            // gesture-shared round
pub fn distance(ax: f64, ay: f64, bx: f64, by: f64) -> f64;
pub fn hypot(x: f64, y: f64) -> f64;
pub fn lerp(a: f64, b: f64, t: f64) -> f64;               // a + (b - a) * t

// easing.rs — MOR-002 verbatim (L/vt-timing.ts:18-36); CSS keyword constants (UI §0)
#[derive(Clone, Copy, Debug, PartialEq)] pub struct CubicBezier { pub x1: f64, pub y1: f64, pub x2: f64, pub y2: f64 }
impl CubicBezier { pub const fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self; pub fn eval(&self, x: f64) -> f64 }
pub const EASE: CubicBezier;          // (0.25,0.1,0.25,1)
pub const EASE_IN_OUT: CubicBezier;   // (0.42,0,0.58,1)
pub const EASE_OUT: CubicBezier;      // Tailwind (0,0,0.2,1)
pub const ROOT_FADE: CubicBezier;     // (0.16,1,0.3,1)
pub const CLOSE_DISSOLVE: CubicBezier;// (0.22,0,0.35,1)
pub const STRIP_SCRUB: CubicBezier;   // (0.22,1,0.36,1)
#[derive(Clone, Debug, PartialEq)] pub struct LinearStops(pub Vec<f64>);   // CSS linear(): equally spaced stops
impl LinearStops { pub fn eval(&self, p: f64) -> f64 }                      // [W0 implements]
#[derive(Clone, Debug, PartialEq)] pub enum Easing { Linear, Bezier(CubicBezier), Stops(LinearStops) }
impl Easing { pub fn eval(&self, p: f64) -> f64 }

// timers.rs — setTimeout/rAF semantics on the lightbox clock
#[derive(Default)] pub struct Timer { due: Option<Ms> }
impl Timer { pub fn start(&mut self, now: Ms, delay_ms: f64); pub fn clear(&mut self); pub fn due(&self) -> Option<Ms>;
             pub fn is_armed(&self) -> bool; pub fn fire(&mut self, now: Ms) -> bool /* true once when due ≤ now; clears */ }
#[derive(Default)] pub struct FrameRequest { requested_in: Option<u64> }
impl FrameRequest { pub fn request(&mut self, current_frame: u64); pub fn cancel(&mut self); pub fn pending(&self) -> bool;
                    pub fn take(&mut self, fc: FrameClock) -> bool /* true if requested in an earlier frame */ }
pub fn earliest(a: Option<Ms>, b: Option<Ms>) -> Option<Ms>;
```

### 4.3 `ramka-core/src/input.rs` [W0 implements — data only]

```rust
#[derive(Clone, Copy, Debug, Default)] pub struct HitTarget {
    pub in_content: bool, pub content_self: bool, pub backdrop: bool,
    pub has_stage: bool, pub in_stage: bool,
    pub slides: bool,                     // inside the Slides scrollport
    pub zoom_wrapper: Option<usize>,      // slide index whose *transformed* zoom wrapper contains the point (GES-207)
    pub zoom_host: Option<usize>,         // slide index whose zoom host contains the point (GES-201)
    pub no_pull: bool,                    // interactive control / no-pull flag (GES-801)
    pub strip: bool,                      // docked strip (UI-619)
}
pub enum PointerPhase { Down, Move, Up, Cancel }
pub struct PointerInput { pub phase: PointerPhase, pub id: u32, pub kind: PointerKind, pub is_primary: bool,
                          pub button: i8 /* 0 primary, -1 none */, pub x: f64, pub y: f64, pub t: Ms, pub target: HitTarget }
pub enum TouchPhase { Start, Move, End, Cancel }
pub struct TouchInput { pub phase: TouchPhase, pub touches: u32 /* remaining/current count */, pub x: f64, pub y: f64, pub t: Ms, pub target: HitTarget }
pub enum ScrollPhase { Contact, Momentum, Unknown }
pub struct WheelInput { pub delta_x: f64, pub delta_y: f64 /* DOM sign: +y = "scroll down" */, pub delta_mode: u8,
                        pub ctrl: bool, pub meta: bool, pub phase: ScrollPhase, pub x: f64, pub y: f64, pub t: Ms, pub target: HitTarget }
pub enum MagnifyPhase { Begin, Change, End }
pub struct MagnifyInput { pub phase: MagnifyPhase, pub scale: Option<f64> /* cumulative, Safari GestureEvent.scale */,
                          pub x: f64, pub y: f64, pub t: Ms, pub target: HitTarget }
pub enum Key { Escape, ArrowLeft, ArrowRight, ArrowUp, ArrowDown, Home, End, Tab, Enter, Space, Control, Char(char), Other }
pub enum ControlId { Close, Previous, Next, ZoomIn, ZoomOut, LayoutToggle, Custom(u32) }
pub enum FocusTarget { None, Content, Trigger(TriggerId), Thumb(usize), Control(ControlId), TextField, Other }
pub struct KeyInput { pub key: Key, pub shift: bool, pub ctrl: bool, pub meta: bool, pub alt: bool, pub repeat: bool, pub t: Ms,
                      pub focus: FocusTarget, pub focus_in_stage: bool, pub handled: bool /* consumer preventDefault, UI-100 */ }
pub enum Input { Pointer(PointerInput), Touch(TouchInput), Wheel(WheelInput), Magnify(MagnifyInput),
                 KeyDown(KeyInput), KeyUp(KeyInput), WindowBlur, FocusChanged(FocusTarget) }
pub enum Activation { Pointer, Keyboard }
pub enum HandleCall { Open { item: Option<ItemId> }, Close, GoTo(ItemId) }
pub enum Action { ActivateTrigger { trigger: TriggerId, how: Activation }, CloseButton { how: Activation },
                  BackdropClick, ContentScrimClick, Previous, Next, ZoomIn, ZoomOut, SelectThumb { index: usize, how: Activation },
                  Handle(HandleCall) }
#[derive(Default)] pub struct Consumed { pub prevent_default: bool, pub stop_propagation: bool }
```

### 4.4 `ramka-core/src/view.rs` [W0 implements — data only]

```rust
pub struct Measurements {
    pub viewport: Size,
    pub page_scroll: Point, pub page_scroll_max: Point, pub page_scroll_padding: Insets,
    pub content: Option<Rect>, pub stage: Option<Rect>,
    pub slides: Option<SlidesMeasure>, pub items: Vec<ItemMeasure>, pub triggers: Vec<TriggerMeasure>,
    pub strip: Option<StripMeasure>, pub controls: Vec<(ControlId, Rect)>,
}
pub struct SlidesMeasure { pub client_width: f64, pub client_height: f64, pub scroll_width: f64, pub slides: Vec<SlideBox> }
pub struct SlideBox { pub index: usize, pub left: f64 /* layout x inside the track, physical */, pub width: f64 }
pub struct ItemMeasure { pub index: usize, pub zoom_host: Option<Rect>, pub media: Option<Rect> /* untransformed */,
                         pub image_natural: Option<Size>, pub image: ImageState, pub morph_target: Option<Rect>, pub morph_radii: Radii }
pub struct TriggerMeasure { pub id: TriggerId, pub attached: bool, pub morph_rect: Option<Rect> /* rendered, viewport coords */,
                            pub morph_size: Option<Size> /* untransformed layout size */, pub morph_radii: Radii,
                            pub scroll_margin: Insets, pub image_natural: Option<Size>, pub image: ImageState }
pub struct StripMeasure { pub root_client_width: f64, pub thumbs: Vec<ThumbBox> }
pub struct ThumbBox { pub index: usize, pub left: f64, pub width: f64 }

pub struct ViewState {
    pub mounted: bool, pub preparing: bool, pub open: bool, pub dir: Dir,
    pub active_index: usize, pub direction: NavDirection, pub item_count: usize, pub nav_locked: bool,
    pub slides: SlidesView, pub items: Vec<ItemView>, pub triggers: Vec<TriggerView>,
    pub content: ContentView, pub controls: ControlsView,
    pub caption: Option<std::rc::Rc<str>>, pub counter: (usize, usize),      // (current = active+1, total)
    pub strip: StripView, pub morph: MorphView, pub input_block: InputBlock,
    pub scroll_locked: bool, pub vt_duration_ms: f64, pub vt_easing: Easing,  // STY-030
    pub skin: SkinView,                                                        // content/backdrop CSS transitions (§4.10)
}
pub struct SlidesView { pub inline_position: f64, pub track_translate_x: f64 /* physical */, pub user_scroll_enabled: bool }
pub struct ItemView { pub index: usize, pub item_id: Option<ItemId>, pub visible: bool, pub active: bool, pub inert: bool,
                      pub skip_fade: bool, pub zoom: Option<ZoomView>, pub pull: Option<PullTransformView>,
                      pub placeholder: bool, pub hidden_for_morph: bool, pub role_tabpanel: bool }
pub struct ZoomState { pub zoom: f64, pub max_zoom: f64, pub offset_x: f64, pub offset_y: f64,
                       pub can_zoom_in: bool, pub can_zoom_out: bool, pub dragging: bool }       // GES-750 (committed)
pub enum ZoomCursor { Default, Grab, Grabbing }
pub struct ZoomView { pub visual: Pose, pub committed: ZoomState, pub data_zoom: bool, pub cursor: ZoomCursor, pub touch_pan_allowed: bool }
pub struct PullTransformView { pub x: f64, pub y: f64, pub scale: f64 }
pub struct TriggerView { pub id: TriggerId, pub item: ItemId, pub popup_open: bool, pub active: bool, pub morph_target: bool,
                         pub opacity: f64 /* TRG-020..022 */, pub expanded: bool }
pub struct ContentView { pub zoomed: bool, pub zooming: bool, pub pulling: bool, pub pull_snapping: bool, pub pull_dismissing: bool,
                         pub zoom_progress: Option<f64>, pub pull_progress: Option<f64>, pub pull_snap: Option<(f64, Easing)> }
pub struct ControlsView { pub prev_disabled: bool, pub next_disabled: bool, pub zoom_in_disabled: bool, pub zoom_out_disabled: bool }
pub struct StripView { pub track_x: f64, pub pad_start: f64, pub pad_end: f64, pub travel_var: f64, pub scrubbing: bool, pub positioned: bool }
pub enum MorphPhase { None, Opening, Closing }
pub struct MorphView { pub phase: MorphPhase, pub preset: MorphPreset, pub crossfade: bool, pub layer_opacity: f64, pub flight: Option<FlightFrame> }
pub struct FlightFrame { pub clip: Rect, pub radii_h: Radii, pub radii_v: Radii, pub old: Option<FlightImage>, pub new: Option<FlightImage> }
pub enum FlightSource { Trigger(TriggerId), Item(usize) }
pub struct FlightImage { pub source: FlightSource, pub rect: Rect, pub opacity: f64, pub content_scale: f64 /* k, for decor */ }
pub struct InputBlock { pub pointer: bool, pub wheel: bool, pub touch_pan: bool }
pub struct SkinView { pub content_opacity: f64, pub backdrop_opacity: f64 }
pub enum HapticPattern { Snap }
pub enum Effect { ScrollPageTo { x: f64, y: f64 }, Focus { target: FocusTarget, visible: Option<bool> }, Haptic(HapticPattern) }
pub enum LightboxEvent { OpenChange(bool), OpenChangeComplete(bool), ValueChange { item: ItemId, index: usize, source: NavSource },
                         BeforeClose, ZoomChange { index: usize, zoom: f64 } }
pub struct FrameOut { pub animating: bool, pub structural: bool, pub deadline: Option<Ms> }
```

### 4.5 Machine contract (every stateful core module)

```rust
impl X {
    pub fn new(cfg: XConfig) -> Self;
    pub fn on_<event>(&mut self, ev: &EvType, ctx: &XCtx, …) -> XOut;    // synchronous, DOM-dispatch semantics
    pub fn on_frame(&mut self, fc: FrameClock, ctx: &XCtx, …) -> XOut;  // fire due timers, then rAF work
    pub fn next_deadline(&self) -> Option<Ms>;                           // earliest armed Timer
    pub fn wants_frame(&self) -> bool;                                   // a FrameRequest or animation is pending
    pub fn view(&self) -> XView;                                         // pure read for ViewState assembly
}
```
Outputs are enums/structs, never callbacks. Where ramka passes a closure to run later (`whenZoomAnimationSettled(cb)`, WAAPI `onfinish`), the port stores a tagged enum and returns it when it fires.

### 4.6 Core module APIs (stateful)

```rust
// pose.rs  — L/pose-controller.ts (GES-400..409)
pub enum PosePhase { Idle, Tracking, Settling, Discrete }
pub struct SettleSpec { pub path: Vec<Pose>, pub path_offsets: Vec<f64>, pub to: Pose, pub duration_ms: f64, pub zoom_changes: Option<bool> }
pub struct DiscreteSpec { pub to: Pose, pub path: Option<Vec<Pose>>, pub path_offsets: Option<Vec<f64>>, pub duration_ms: Option<f64> }
pub struct RunningPathInfo { pub poses: Vec<Pose>, pub offsets: Option<Vec<f64>>, pub duration_ms: f64, pub matrix_interp: bool }
pub fn lerp_pose_matrix(a: Pose, b: Pose, t: f64) -> Pose;
pub fn live_pose_on_path(info: &RunningPathInfo, current_time: Option<f64>) -> Option<Pose>;
pub enum PoseFinish { Settle, Discrete }
#[derive(Default)] pub struct PoseNotify { pub committed: bool, pub visual: bool }
impl PoseController {
    pub fn new(min_zoom: f64, reduced_motion: bool) -> Self;
    pub fn set_attached(&mut self, attached: bool);          // "no element" guard
    pub fn set_frame_time(&mut self, now: Ms);               // WAAPI currentTime base (GES-409)
    pub fn phase(&self) -> PosePhase; pub fn animates_zoom(&self) -> bool;
    pub fn get_pose(&self) -> Pose; pub fn get_zoom(&self) -> f64;           // live while settling, target while discrete
    pub fn visual_pose(&self) -> Pose;                                        // what the transform shows now
    pub fn get_live_animated_zoom(&self) -> Option<f64>; pub fn get_live_zoom_velocity(&self) -> Option<f64>;
    pub fn begin_tracking(&mut self) -> Pose; pub fn end_tracking(&mut self, commit: bool);
    pub fn set_pose(&mut self, next: Pose, commit: bool); pub fn replace_pose(&mut self, next: Pose, phase: Option<PosePhase>);
    pub fn catch(&mut self) -> Option<Pose>; pub fn cancel(&mut self) -> Option<Pose>;
    pub fn settle(&mut self, spec: SettleSpec) -> bool; pub fn discrete(&mut self, spec: DiscreteSpec) -> bool;
    pub fn commit_snapshot(&mut self);
    pub fn on_frame(&mut self, fc: FrameClock) -> Option<PoseFinish>;
    pub fn take_notify(&mut self) -> PoseNotify;
}

// zoom/session.rs — L/zoom-session.ts (GES-500..512)
pub struct StageLayout { pub stage: Rect, pub viewport: Rect, pub content_width: f64, pub content_height: f64 }
pub struct ZoomSessionDeps { pub min_zoom: f64, pub max_zoom: f64, pub reduced_motion: bool, pub layout: Option<StageLayout> }
pub struct PinchOrigin { pub zoom: f64, pub offset_x: f64, pub offset_y: f64, pub centroid: Point }
pub enum Deferred { DoubleTap { target: f64, focal: Option<Point> }, ArmPinch }
pub enum SessionEvent { Haptic, Dragging(bool), RunDeferred(Deferred) }
impl ZoomSession {
    pub fn new(min_zoom: f64, reduced_motion: bool) -> Self;      // owns its PoseController
    pub fn controller(&self) -> &PoseController; pub fn controller_mut(&mut self) -> &mut PoseController;
    pub fn set_dragging(&mut self, v: bool, d: &ZoomSessionDeps);
    pub fn catch_settle(&mut self); pub fn cancel_zoom_animation(&mut self);
    pub fn when_zoom_animation_settled(&mut self, job: Deferred) -> Option<Deferred>;   // Some(job) = run now
    pub fn change_offsets(&mut self, dx: f64, dy: f64, overscroll: bool, overflow_axes_only: bool, d: &ZoomSessionDeps);
    pub fn change_zoom(&mut self, target: f64, rapid: bool, focal: Option<Point>, overscroll: bool, d: &ZoomSessionDeps);
    pub fn apply_pinch_pan(&mut self, target: f64, origin: PinchOrigin, centroid: Point, overflow_axes_only: bool, d: &ZoomSessionDeps);
    pub fn start_pan_physics(&mut self, vx: f64, vy: f64, spring: PanSpring, friction: f64, d: &ZoomSessionDeps) -> bool;
    pub fn snap_to_bounds(&mut self, d: &ZoomSessionDeps); pub fn snap_offsets_to_bounds(&mut self, d: &ZoomSessionDeps) -> bool;
    pub fn momentum_pan(&mut self, vx: f64, vy: f64, touch: bool, d: &ZoomSessionDeps) -> bool;
    pub fn pan_by(&mut self, dx: f64, dy: f64, d: &ZoomSessionDeps);
    pub fn zoom_in(&mut self, step: f64, d: &ZoomSessionDeps); pub fn zoom_out(&mut self, step: f64, d: &ZoomSessionDeps);
    pub fn zoom_to(&mut self, target: f64, rapid: bool, focal: Option<Point>, d: &ZoomSessionDeps);
    pub fn reset(&mut self, rapid: bool, d: &ZoomSessionDeps);
    pub fn start_zoom_snap(&mut self, d: &ZoomSessionDeps) -> bool; pub fn stop_zoom_snap(&mut self);
    pub fn commit_pose(&mut self); pub fn is_settling(&self) -> bool; pub fn is_discrete(&self) -> bool;
    pub fn get_zoom(&self) -> f64; pub fn get_pose(&self) -> Pose; pub fn dragging(&self) -> bool;
    pub fn on_frame(&mut self, fc: FrameClock, d: &ZoomSessionDeps) -> Vec<SessionEvent>;
    pub fn take_events(&mut self) -> Vec<SessionEvent>;
}

// zoom/gestures.rs — L/use-zoom-gestures.ts (GES-600..641)
pub struct GestureCtx { pub locked: bool, pub pulling: bool, pub pull_active: bool, pub host_rect: Rect,
                        pub zoom_step: f64, pub double_click_delay: f64, pub scroll_to_zoom: bool,
                        pub wheel_sensitivity: f64, pub has_gesture_events: bool, pub deps: ZoomSessionDeps }
pub struct Propagation { pub stop: bool, pub prevent_default: bool }
impl ZoomGestures {
    pub fn new() -> Self;
    pub fn pointer_down(&mut self, ev: &PointerInput, s: &mut ZoomSession, c: &GestureCtx) -> Propagation;
    pub fn pointer_move(&mut self, ev: &PointerInput, s: &mut ZoomSession, c: &GestureCtx) -> Propagation;
    pub fn pointer_up(&mut self, ev: &PointerInput, s: &mut ZoomSession, c: &GestureCtx);      // also cancel (GES-620)
    pub fn wheel(&mut self, ev: &WheelInput, s: &mut ZoomSession, c: &GestureCtx) -> Propagation;
    pub fn magnify(&mut self, ev: &MagnifyInput, s: &mut ZoomSession, c: &GestureCtx) -> Propagation;
    pub fn physical_ctrl(&mut self, down: bool); pub fn window_blur(&mut self);
    pub fn abort(&mut self, s: &mut ZoomSession, c: &GestureCtx);
    pub fn run_deferred(&mut self, job: Deferred, s: &mut ZoomSession, c: &GestureCtx);
    pub fn on_frame(&mut self, fc: FrameClock, s: &mut ZoomSession, c: &GestureCtx);   // 350 ms zooming clear, 120 ms wheel-pinch end
    pub fn zooming(&self) -> bool; pub fn next_deadline(&self) -> Option<Ms>; pub fn detach(&mut self, s: &mut ZoomSession);
}

// zoom/engine.rs — L/lightbox-zoom-runtime.tsx, L/lightbox-zoom.tsx, L/zoom-chrome.ts (GES-130c, 300-303, 750-760)
pub struct ZoomProps { pub min_zoom: f64, pub max_zoom: Option<f64>, pub zoom_step: f64, pub scroll_to_zoom: bool,
                       pub wheel_sensitivity: f64, pub keyboard_pan_distance: f64, pub double_click_delay: f64 }  // Default = GES-300
pub struct ZoomMeasure { pub host: Rect, pub viewport: Rect, pub content: Size, pub image_natural: Option<Size>, pub image_changed: bool }
pub struct ChromeOut { pub zoomed: Option<bool>, pub progress: Option<Option<f64>> }        // Some = changed this frame
pub enum EngineEvent { ZoomChange(f64), Haptic }
impl ZoomEngine {
    pub fn new(index: usize, props: ZoomProps, reduced_motion: bool) -> Self;
    pub fn set_props(&mut self, props: ZoomProps); pub fn measure(&mut self, m: &ZoomMeasure);
    pub fn on_active_index_change(&mut self, active: usize);           // replacePose reset + GES-301 quirk
    pub fn deps(&self) -> ZoomSessionDeps; pub fn session_mut(&mut self) -> &mut ZoomSession;
    pub fn split(&mut self) -> (&mut ZoomGestures, &mut ZoomSession);
    pub fn state(&self) -> ZoomState; pub fn view(&self) -> ZoomView;
    pub fn chrome(&mut self, is_active: bool) -> ChromeOut;            // GES-752 hold logic
    pub fn on_frame(&mut self, fc: FrameClock, gctx: &GestureCtx) -> Vec<EngineEvent>;
}

// pull.rs — L/use-pull-to-dismiss.ts (GES-800..860)
pub struct PullCtx { pub enabled: bool, pub zoom: f64, pub zooming: bool, pub locked: bool,
                     pub has_stage: bool, pub drag_target: Option<usize>, pub reduced_motion: bool }
pub enum PullEffect { RequestClose, SetCarouselScroll(bool), CapturePointer(u32), SuppressTouchMove }
impl Pull {
    pub fn new() -> Self;
    pub fn pointer_down(&mut self, ev: &PointerInput, c: &PullCtx); pub fn pointer_move(&mut self, ev: &PointerInput, c: &PullCtx);
    pub fn pointer_up(&mut self, ev: &PointerInput, c: &PullCtx); pub fn pointer_cancel(&mut self, ev: &PointerInput, c: &PullCtx);
    pub fn touch_move(&mut self, ev: &TouchInput) -> bool;           // GES-806 prevent
    pub fn wheel(&mut self, ev: &WheelInput, c: &PullCtx);
    pub fn on_open_edge(&mut self);                                   // GES-810
    pub fn on_frame(&mut self, fc: FrameClock, c: &PullCtx);
    pub fn view(&self) -> PullView; pub fn take_effects(&mut self) -> Vec<PullEffect>; pub fn next_deadline(&self) -> Option<Ms>;
}
pub struct PullView { pub pulling: bool, pub snapping: bool, pub dismissing: bool, pub progress: Option<f64>,
                      pub snap_vars: Option<(f64, Easing)>, pub target: Option<usize>, pub transform: Option<PullTransformView> }

// slides/controller.rs — L/lightbox-slides.tsx (GES-110..130, 158)
pub struct SlidesCtx { pub active_index: usize, pub item_count: usize, pub active_zoom: f64, pub dir: Dir, pub loop_: bool }
pub enum SlidesEffect { AdoptIndex(usize) /* setActiveIndex(i, Scroll) */, JumpTo(f64), StopScroller }
impl SlidesController {
    pub fn new(preload: usize) -> Self;
    pub fn measure(&mut self, m: &SlidesMeasure, c: &SlidesCtx, fc: FrameClock) -> Vec<SlidesEffect>;   // refit (GES-127)
    pub fn on_index_commit(&mut self, c: &SlidesCtx, fc: FrameClock, position: f64) -> Vec<SlidesEffect>; // GES-110
    pub fn on_position(&mut self, p: f64, c: &SlidesCtx, fc: FrameClock);                               // GES-120
    pub fn on_scroll_end(&mut self, c: &SlidesCtx) -> Vec<SlidesEffect>;                                // GES-121
    pub fn on_touch(&mut self, ev: &TouchInput, c: &SlidesCtx, fc: FrameClock) -> Vec<SlidesEffect>;    // GES-123
    pub fn on_pinch_interrupt(&mut self, now: Ms);                                                       // GES-126
    pub fn on_frame(&mut self, fc: FrameClock, c: &SlidesCtx, position: f64) -> Vec<SlidesEffect>;
    pub fn locked(&self) -> bool; pub fn geometry(&self) -> &SlidesGeometry; pub fn pmax(&self) -> f64;
    pub fn item_visible(&self, index: usize, c: &SlidesCtx) -> bool;                                    // GES-128
    pub fn next_deadline(&self) -> Option<Ms>;
}

// slides/scroller.rs + slides/profile.rs — [BROWSER-EMULATED] GES-150..161
pub struct ProfileParams { pub touch_slop: f64, pub rubber_band: bool, pub projection: Projection, pub stop_rule: StopRule,
                           pub snap_curve: SnapCurve, pub line_px: f64 }        // values per GES-151..154, tuned by L-LIVE
pub fn profile(p: ScrollProfile) -> ProfileParams;
pub struct SnapSet { pub snaps: Vec<f64>, pub pmax: f64, pub client_width: f64 }
pub enum Claim { Pending, Claimed, Refused }
pub enum ScrollerEvent { Position(f64), ScrollEnd }
impl Scroller {
    pub fn new(profile: ScrollProfile, dir: Dir) -> Self; pub fn set_snaps(&mut self, s: SnapSet);
    pub fn position(&self) -> f64; pub fn jump_to(&mut self, p: f64);
    pub fn touch_start(&mut self, id: u32, x: f64, y: f64, t: Ms); pub fn touch_move(&mut self, id: u32, x: f64, y: f64, t: Ms, may_claim: bool) -> Claim;
    pub fn touch_end(&mut self, id: u32, t: Ms); pub fn touch_cancel(&mut self, id: u32);
    pub fn wheel(&mut self, inline_delta: f64, phase: ScrollPhase, t: Ms) -> bool;
    pub fn set_user_scroll_enabled(&mut self, on: bool); pub fn stop(&mut self);
    pub fn has_contact(&self) -> bool; pub fn is_moving(&self) -> bool;
    pub fn on_frame(&mut self, fc: FrameClock) -> Vec<ScrollerEvent>;
}

// strip.rs — L/lightbox-thumbnail-strip.tsx (UI-500..514)
pub struct StripCtx<'a> { pub locked: bool, pub reduced_motion: bool, pub dir: Dir, pub active_index: usize,
                          pub slides_inline: f64, pub slides_geometry: &'a SlidesGeometry, pub zoomed: bool }
pub enum StripEffect { Commit { index: usize, source: NavSource } }
impl Strip {
    pub fn new(scrub_on_select: bool) -> Self;
    pub fn measure(&mut self, m: &StripMeasure, c: &StripCtx);
    pub fn select_index(&mut self, i: usize, source: NavSource, c: &StripCtx, fc: FrameClock) -> Vec<StripEffect>;
    pub fn on_frame(&mut self, fc: FrameClock, c: &StripCtx); pub fn view(&self) -> StripView;
}

// root/registry.rs — L/lightbox-root.tsx registry + L/scroll-trigger.ts:129-143
pub struct ItemSpec { pub index: usize, pub id: ItemId, pub caption: Option<std::rc::Rc<str>> }
pub struct TriggerSpec { pub id: TriggerId, pub item: ItemId, pub overflow: Vec<ItemId>, pub crossfade: Option<Crossfade> }
impl Registry {
    pub fn set_items(&mut self, items: &[ItemSpec]) -> Vec<RegistryEvent>; pub fn set_triggers(&mut self, t: &[TriggerSpec], m: &[TriggerMeasure]);
    pub fn resolve_item_index(&self, id: &ItemId, item_ids: Option<&[ItemId]>) -> isize;
    pub fn item_id_at(&self, i: usize) -> Option<ItemId>; pub fn effective_item_count(&self, item_ids: Option<&[ItemId]>, virtual_: bool) -> usize;
    pub fn find_trigger(&self, item: &ItemId) -> Option<(TriggerId, bool /* stand-in */)>;
    pub fn trigger_at(&self, index: usize) -> Option<(TriggerId, bool)>;
    pub fn pick_trigger_registration(&self, list: &[TriggerId], preferred: Option<TriggerId>) -> Option<TriggerId>;
    pub fn close_target_index(&self, morph_to: MorphTo, active: usize, opening: Option<usize>, n: usize) -> usize;   // CLS-020
    pub fn focus_return_target(&mut self, target: Option<TriggerId>, close_focus_item: Option<ItemId>, opening: Option<TriggerId>) -> Option<TriggerId>; // FOC-003
}

// root/lifecycle.rs — L/lightbox-root.tsx + L/use-view-transition-morph.ts (LIF/OPN/CLS/INT/EXT/LCK/FOC/STI)
pub struct RootConfig { pub default_open: bool, pub open: Option<bool>, pub loop_: bool, pub view_transition: Option<MorphPreset> /* None = false */,
                        pub scroll_trigger_into_view: Vec<ScrollOption>, pub morph_to: MorphTo, pub decode_max_wait_ms: f64,
                        pub dir: Option<Dir>, pub default_value: Option<ItemId>, pub value: Option<ItemId>, pub item_ids: Option<Vec<ItemId>> }
pub struct RootFacts<'a> { pub m: &'a Measurements, pub reduced_motion: bool, pub low_end: bool, pub content_animating: bool, pub nav_locked: bool }
pub enum RootOut { Effect(Effect), Event(LightboxEvent), IndexCommitted { prev: usize, next: usize, source: NavSource },
                   OpenEdge, CloseStart, Unmounted, MorphStarted, MorphEnded }
impl Root {
    pub fn new(cfg: RootConfig) -> Self; pub fn set_config(&mut self, cfg: RootConfig, f: &RootFacts, fc: FrameClock);
    pub fn registry(&self) -> &Registry; pub fn registry_mut(&mut self) -> &mut Registry;
    pub fn perform_open(&mut self, item: Option<ItemId>, origin: Option<TriggerId>, f: &RootFacts, fc: FrameClock);
    pub fn set_open(&mut self, next: bool, focus_visible: Option<bool>, f: &RootFacts, fc: FrameClock);
    pub fn set_active_index(&mut self, i: usize, source: NavSource, f: &RootFacts) -> bool;   // LIF-013
    pub fn go_to(&mut self, item: &ItemId, f: &RootFacts);
    pub fn on_frame(&mut self, fc: FrameClock, f: &RootFacts);
    pub fn view(&self) -> RootView; pub fn take_out(&mut self) -> Vec<RootOut>; pub fn next_deadline(&self) -> Option<Ms>;
}

// morph/frame.rs — composited morph run (MOR-005..041)
pub struct Endpoint { pub w: f64, pub h: f64, pub sx: f64, pub sy: f64, pub tx: f64, pub ty: f64, pub radii: Radii }
pub struct MorphPlan { pub phase: MorphPhase, pub preset: MorphPreset, pub can_morph: bool, pub crossfade: bool,
                       pub from: Option<Endpoint>, pub to: Option<Endpoint>, pub old_source: Option<FlightSource>, pub new_source: Option<FlightSource> }
impl MorphRun { pub fn new(plan: MorphPlan, start: Ms) -> Self; pub fn sample(&self, now: Ms) -> (Option<FlightFrame>, f64 /* root fade r */, bool /* done */) }

// lightbox.rs — aggregate (I-CORE)
pub struct LightboxConfig { pub root: RootConfig, pub zoom: ZoomProps, pub preload: usize, pub pull_to_close: bool,
                            pub scroll_profile: ScrollProfile, pub scrub_on_select: bool, pub has_stage: bool,
                            pub skin: SkinTransitions /* §4.10 */ }
pub struct Environment { pub reduced_motion: bool, pub low_end: bool, pub has_gesture_events: bool }
impl LightboxCore {
    pub fn new(cfg: LightboxConfig) -> Self; pub fn set_config(&mut self, cfg: LightboxConfig, now: Ms);
    pub fn set_environment(&mut self, env: Environment);
    pub fn set_items(&mut self, items: &[ItemSpec]); pub fn set_triggers(&mut self, t: &[TriggerSpec]);
    pub fn measure(&mut self, m: Measurements, now: Ms);
    pub fn hit_target(&self, p: Point) -> HitTarget;
    pub fn input(&mut self, ev: Input, now: Ms) -> Consumed;
    pub fn action(&mut self, a: Action, now: Ms);
    pub fn frame(&mut self, now: Ms) -> FrameOut;
    pub fn view(&self) -> &ViewState;
    pub fn take_effects(&mut self) -> Vec<Effect>; pub fn take_events(&mut self) -> Vec<LightboxEvent>;
}
```

Pure modules (signatures fixed by W0 per the snake_case rule): `gesture_math` (every export of `L/gesture-math.ts`, incl. deprecated ones; `AxisRange {min,max,overflows}`, `BakeSettleInput` takes `&dyn Fn(f64) -> Option<(AxisRange, AxisRange)>` and `&dyn Fn(f64, f64, f64) -> Point`), `pull_math` (`compute_pull_transform`, `compute_pull_velocity`, `resolve_drag_axis`, `should_dismiss_pull`, `wheel_axis`, `spring_easing_linear(v, damping, settle, stops) -> (LinearStops, String)`), `direction`, `slides_geometry` (`SlidesGeometry {offsets, base, step, count}` + `measure_slides_geometry(&SlidesMeasure, Dir)`), `strip_geometry` (`measure_thumb_travels(&StripMeasure, Dir)`, `thumb_travel_at_progress`, `thumb_travels_equal`, `midline_padding`), `morph::{timing, radius, composited}`, `css`, `scroll_into_view`, `reveal_wait`, `media`, `placeholder`, `input_guard`, `keyboard`, `focus`.

### 4.7 Binding API (`crates/ramka`)

```rust
// ctx.rs [W0 implements]
pub type Lens<S> = std::rc::Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut LightboxState>;
pub struct Lb<'a, S: 'static> { pub(crate) lens: Lens<S>, pub(crate) st: &'a LightboxState }
impl<'a, S: 'static> Lb<'a, S> {
    pub fn begin(st: &'a LightboxState, lens: impl for<'b> Fn(&'b mut S) -> &'b mut LightboxState + 'static, cx: &mut rune::Cx<S>) -> Self;
    pub fn view(&self) -> &'a ramka_core::ViewState;
    pub fn finish(self);                       // publishes this build pass's registry + measurements
}
// keys.rs [W0 implements] — the only key names used anywhere (tests too)
pub fn layer() -> &'static str /* "ramka/layer" */; pub fn backdrop(); pub fn content(); pub fn stage(); pub fn slides(); pub fn track();
pub fn slide(i: usize) -> String; pub fn item(i); pub fn zoom_host(i); pub fn zoom_wrapper(i); pub fn media(i);
pub fn trigger(id: TriggerId) -> String; pub fn thumb(i); pub fn strip_root(); pub fn strip_track(); pub fn caption(); pub fn counter();
pub fn control(c: ControlId) -> String; pub fn flight(); pub fn flight_old(); pub fn flight_new();

// state.rs (I-BIND; W0 implements the shell: new, view, for_test, pass registry storage)
pub struct LightboxState { /* core, lives, pass registry (RefCell), input clock, pending actions */ }
impl LightboxState {
    pub fn new(cfg: ramka_core::LightboxConfig) -> Self;
    pub fn config(&self) -> &ramka_core::LightboxConfig; pub fn set_config(&mut self, cfg: ramka_core::LightboxConfig);
    pub fn poll(&mut self, now_s: f64, tx: &mut rune::Tx) -> bool;          // forward from AppSpec::poll
    pub fn view(&self) -> &ramka_core::ViewState; pub fn is_mounted(&self) -> bool;
    pub fn handle(&mut self) -> Handle<'_>;                                // open/close/go_to/is_open (UI-802)
    pub fn take_events(&mut self) -> Vec<ramka_core::LightboxEvent>;
    #[doc(hidden)] pub fn for_test(view: ramka_core::ViewState) -> Self;    // parts tests without core
}
// parts/* — builders; each consumes `&Lb<S>` and returns El via `.build(cx)`
pub fn trigger<'a, S>(lb: &'a Lb<'a, S>, id: TriggerId, item: ItemId) -> Trigger<'a, S>;   // .overflow(..).crossfade(..).image(&Pixels, Size).decor(fn(f32 k, f32 opacity) -> El).child(El).focus_ring(..)
pub fn layer<'a, S>(lb: &'a Lb<'a, S>) -> Layer<'a, S>;           // Portal: modal host + flight; .dir(..).label(..).child(El)
pub fn backdrop<'a, S>(lb: &'a Lb<'a, S>) -> Backdrop<'a, S>;     // .fill(Color)
pub fn content<'a, S>(lb: &'a Lb<'a, S>) -> Content<'a, S>;       // .label(..).child(El) — gesture surface + key handler
pub fn stage<'a, S>(lb: &'a Lb<'a, S>) -> Stage<'a, S>;
pub fn slides<'a, S>(lb: &'a Lb<'a, S>) -> Slides<'a, S>;         // .gap(f32).slide(|i, &ItemView| -> El)
pub fn item<'a, S>(lb: &'a Lb<'a, S>, index: usize) -> Item<'a, S>;   // .caption(..)
pub fn zoom<'a, S>(lb: &'a Lb<'a, S>, index: usize) -> Zoom<'a, S>; // .props(ZoomProps).child(El)
pub fn media<'a, S>(lb: &'a Lb<'a, S>, index: usize) -> Media<'a, S>; // .size(w,h).image(&Pixels).placeholder(&Pixels)
pub fn close/previous/next/zoom_in/zoom_out<'a, S>(lb: &'a Lb<'a, S>) -> Button<'a, S>; // .label(..).child(El).style(|&ButtonState| ..)
pub fn counter<'a, S>(lb) -> Counter<'a, S>; pub fn caption<'a, S>(lb) -> Caption<'a, S>;
pub fn thumbnail_strip<'a, S>(lb) -> ThumbnailStrip<'a, S>; pub fn thumbnail<'a, S>(lb, index) -> Thumbnail<'a, S>;
```
Part state for styling (render-props replacement): each builder exposes `.with_state(|&PartState| -> El)` where `PartState` is the relevant slice of `ViewState` (`TriggerView`, `ItemView`, `ContentView`, `StripView`, …).

### 4.8 Demo API (`demo`)

```rust
pub struct DemoApp { pub lb: ramka::LightboxState, pub fixture: Fixture, pub images: Images, pub skin: gallery::skin::Skin, pub prefs: Prefs }
pub enum FixtureKind { Home, Photos, PhotosRtl, RtlHandle, Mini(MiniSpec) }
pub fn init(kind: FixtureKind) -> DemoApp;                       // no ImageCache needed (headless)
pub fn view(s: &DemoApp, cx: &mut rune::Cx<DemoApp>) -> rune::El;
pub fn poll(s: &mut DemoApp, now: f64, tx: &mut rune::Tx) -> bool; // skin.poll + lb.poll
pub fn start();                                                  // native main / wasm start; FixtureKind::Home
```

### 4.9 Harness API (`tests/acceptance/src`)

```rust
pub struct H { pub rt: rune::Runtime<DemoApp>, pub t_ms: f64, pub phases: PhaseRecorder, pub writes: Vec<usize> }
impl H {
    pub fn new(kind: FixtureKind, device: Device) -> H;          // Device::{Desktop1280, Pixel7, IPhone15, Custom}
    pub fn frame(&mut self); pub fn run_ms(&mut self, ms: f64); pub fn settle_open(&mut self); pub fn zoom_settled(&mut self) -> Pose;
    pub fn click(&mut self, key: &str); pub fn tap(&mut self, key: &str); pub fn key(&mut self, k: rune::Key); pub fn key_mods(..);
    pub fn drag_by(&mut self, from: [f32; 2], d: [f32; 2]); pub fn touch_drag(&mut self, from: [f32; 2], d: [f32; 2]);
    pub fn wheel(&mut self, at: [f32; 2], dx: f32, dy: f32, ctrl: bool); pub fn pinch(&mut self, at: [f32; 2], scale: f32, steps: u32);
    pub fn centre_of(&self, key: &str) -> [f32; 2]; pub fn rect(&self, key: &str) -> [f32; 4]; pub fn opacity(&self, key: &str) -> f32;
    pub fn view(&self) -> &ramka_core::ViewState; pub fn focus_key(&self) -> Option<String>;
    pub fn phase_duration(&self, p: MorphPhase) -> Option<f64>;
    pub fn replay(&mut self, scenario: &Scenario) -> Trace;      // same JSON as tools/live (§7.4)
}
```

### 4.10 Skin transitions (core `css` + `LightboxConfig.skin`)

ramka's plain-path waits (OPN-011, CLS-002/003, EXT-001) observe "animations running on Content". The homepage's Content/Backdrop fades are skin CSS. To keep those waits exact, the skin declares them to core: `SkinTransitions { content: Option<TransitionSpec>, backdrop: Option<TransitionSpec>, backdrop_target: fn(pull_progress: f64) -> f64 }` with `TransitionSpec { duration_ms, easing, starting_style: f64 }`; core runs them with `css::Transition` (CSS Transitions L1 semantics, UI-700/701) and publishes `ViewState.skin`. All other demo chrome transitions use `css::Transition` inside `demo/src/gallery/skin.rs`.

---

## 5. Wave 0 — skeleton and spikes (integrator)

### 5.1 W0-SKEL deliverables
1. Workspace exactly as §2 with pins (RUNE-NOTES §2.3: 9 patch entries, `wasm-bindgen = "=0.2.129"`), `Cargo.lock` seeded from `$RUNE/Cargo.lock`, toolchain file.
2. Every file listed in §6 exists. Each module file has: crate-level doc citing its spec ids and TS source; all pub types/fns from §4 with `todo!()` bodies; the test module declaration `#[cfg(test)] #[path = "<name>_tests.rs"] mod tests;` and an empty `<name>_tests.rs` containing one `#[test] #[ignore] fn placeholder() {}`.
3. Implemented by W0: `types.rs`, `js.rs` (+ tests for Appendix B.1), `easing.rs` (cubic bezier + keywords + `LinearStops`), `timers.rs`, `input.rs`, `view.rs`, `ctx.rs`, `keys.rs`, `LightboxState` shell (`new`, `view`, `for_test`, `is_mounted`), `demo/src/{lib.rs,main.rs,app.rs}` wiring, `gallery/mod.rs`, `tests/acceptance/tests/at.rs` module list, `scripts/*`.
4. Gates green: `cargo check --workspace`, `cargo check -p ramka -p ramka-demo --target wasm32-unknown-unknown`, `cargo test -p ramka-core` (only W0 tests run), `scripts/web.sh` produces `target/web/index.html` that boots to a blank Rune window.
5. `docs/icr/README.md` (ICR template) and `docs/SPIKES.md` (results of 5.2).

### 5.2 W0-SPIKES (integrator; `spikes/tests/*.rs`, results in `docs/SPIKES.md`)
Run before freezing the interfaces; each spike ends in a verdict that is copied into the relevant package card.

| # | Question | Method | Decides |
|---|---|---|---|
| S1 | Touch vs mouse and drag routing: does `on_drag` + `.touch_drags_at_once()` deliver Down at contact, Up on tap with no Move, exact `dx` below 8 pt? Is there a pointer-type discriminator inside `on_drag` (`tx.pressing()`, `touch_tap`, `input_mode`)? Does a touch drag that starts on a child with only `on_press` reach the parent's `on_drag`? | `Runtime` + `rt.touch` vs `rt.pointer_*`, log phases | `PointerKind` source; thumbnail/strip drag-through (UI-619) |
| S2 | Two-finger touch: order of first-finger drag cancel, `WheelEvent{touch}`, `MagnifyEvent`; centroid availability; does returning `false` from `on_magnify` keep the drag? | scripted `rt.touch(1..)`, `rt.touch(2..)` | virtual-pointer pinch synthesis (§3.4) |
| S3 | Frame driver: `poll` + `wake_after(ZERO)` cadence headless and native; `wake_at` timer precision; `tx.clock()` equal in poll and later handlers; `has_pending_input()` + follow-up poll round; `input_time()` → clock mapping on macOS and web | instrumented app + `--trace` | §3.2 ordering, `InputClock` |
| S4 | Pose composition: `live_scale(2)` + `live_offset([20,0])` on 100×100 inside a `clip_soft(0)` parent; hit-testing of the scaled wrapper | `rt.presented` | zoom rendering (B-SLIDES) |
| S5 | Owned flight: `live_rect` box + `clip_corners` re-committed per frame from `poll` with `instant_changes`; `live_opacity` on the `ramka/layer` subtree (offscreen layer) — cost with 14 slides; compare to `El::matched` | `rt.stats`, `--trace` 120 Hz | I-FLIGHT design |
| S6 | Measurement freshness: `cx.layout(key)` vs `on_layout_tx` vs `rt.presented`, under page scroll and live offsets; layout of an overlay mounted at opacity 0 / `a11y_hidden` (preparing) | headless | `Measurements` sourcing, prepare/reveal |
| S7 | Modal & focus: `modal_tx` + `autofocus` + `on_key_preview`; Tab/Shift+Tab endpoints (Shift+Tab from dialog → last control); `App::tab_visits_controls(true)`; `tx.focus(key, ring)` visible/invisible; focus when a focused button becomes disabled/hidden; default presence fades suppressed by `instant_changes` | headless | UI-200..208 binding, C-KEYS focus logic |
| S8 | Wheel/magnify data: web coalescing per rAF; `precise`/`notch`; line→px; macOS momentum phases; Ctrl+wheel→Magnify inverse; physical Control key events reaching `on_key_capture` | native + web logging page | GES-161, GES-630/631/633 adapter |
| S9 | Web: `scripts/web.sh` build/serve; WebGPU + WebGL2 fallback; feasibility of `web-sys` listeners on the canvas for raw PointerEvents (pointerType, pointerId, timeStamp, gesture events) without breaking Rune input | browser | I-RAWINPUT (web) go/no-go |
| S10 | macOS: `NSEvent addLocalMonitorForEventsMatchingMask` from app code for scroll (phase/momentumPhase), magnify, touches | native | I-RAWINPUT (macOS) go/no-go |
| S11 | Page scrolling: page as `scroll()` viewport; `tx.scroll_to_instant(key,x,y)`; modal swallowing page wheel; reading page scroll offset for STI-010 | headless | Effect::ScrollPageTo, LCK-001 |

---

## 6. Packages

Legend — **Wave**: dependency wave (same-wave packages run in parallel). **Diff**: `M` mechanical-port, `Mo` moderate, `H` hard-integration (integrator). Verification commands run from the repo root. All core paths are under `crates/ramka-core/src/`, binding under `crates/ramka/src/`, harness/tests under `tests/acceptance/`.

### 6.1 Overview

| Id | Title | Wave | Diff | Deps |
|---|---|---|---|---|
| W0-SKEL | Workspace skeleton, frozen interfaces | 0 | H | — |
| W0-SPIKES | Rune risk spikes S1–S11 | 0 | H | W0-SKEL |
| C-GMATH | gesture_math port | 1 | M | W0-SKEL |
| C-PULLMATH | pull_math port | 1 | M | W0-SKEL |
| C-GEOM | direction + slides/strip geometry | 1 | M | W0-SKEL |
| C-MORPHMATH | morph timing/radius/composited/run | 1 | Mo | W0-SKEL |
| C-CSS | CSS transition emulation | 1 | Mo | W0-SKEL |
| C-STI | scroll-into-view + reveal wait | 1 | Mo | W0-SKEL |
| C-MEDIA | media fit + placeholder logic | 1 | Mo | W0-SKEL |
| C-GUARD | morph input guard | 1 | Mo | W0-SKEL |
| C-KEYS | keyboard + focus logic | 1 | Mo | W0-SKEL |
| C-REGISTRY | root registry + close target | 1 | Mo | W0-SKEL |
| O-ORACLE | TS oracle → golden JSON | 1 | Mo | W0-SKEL |
| L-LIVE | ramka.dev recorder + measurements | 1 | Mo | W0-SKEL |
| D-DATA | demo photos, tokens, icons, assets | 1 | M | W0-SKEL |
| B-TRIGGER | Trigger part | 1 | Mo | W0-SKEL, W0-SPIKES |
| B-OVERLAY | Layer/Backdrop/Content parts | 1 | Mo | W0-SKEL, W0-SPIKES |
| B-SLIDES | Stage/Slides/Slide/Item/Media/Zoom parts | 1 | Mo | W0-SKEL, W0-SPIKES |
| B-CHROME | Close/Prev/Next/ZoomIn/ZoomOut/Counter/Caption | 1 | M | W0-SKEL |
| B-THUMBS | Thumbnail strip parts | 1 | Mo | W0-SKEL |
| C-POSE | pose controller | 2 | Mo | C-GMATH |
| C-PULL | pull-to-dismiss machine | 2 | Mo | C-PULLMATH |
| C-SLIDES | slides controller | 2 | Mo | C-GEOM |
| C-SCROLLER | scroll-snap emulation [BROWSER-EMULATED] | 2 | H | C-GEOM, L-LIVE |
| C-STRIP | thumbnail strip controller | 2 | Mo | C-GEOM |
| C-ROOT | root lifecycle + morph orchestration | 2 | H | C-MORPHMATH, C-STI, C-GUARD, C-REGISTRY, C-CSS, C-MEDIA |
| D-PAGE | homepage section + grid | 2 | Mo | D-DATA, B-TRIGGER |
| D-CHROME | top chrome, glass, capsule, tooltips | 2 | Mo | D-DATA, B-CHROME, B-OVERLAY |
| D-VIEWER | viewer layout (snug/bleed, media, placard, strip dock) | 2 | Mo | D-DATA, B-SLIDES, B-THUMBS, B-OVERLAY |
| C-SESSION | zoom session | 3 | Mo | C-POSE |
| D-SKIN | demo skin state + transitions + layout toggle | 3 | Mo | C-CSS, D-CHROME, D-VIEWER |
| D-FIXTURES | fixtures F-HOME/F-PHOTOS/RTL/handle/mini | 3 | Mo | D-PAGE, D-VIEWER |
| T-HARNESS | headless harness + scenario replay | 3 | Mo | D-FIXTURES (signatures) |
| C-ZGEST | zoom gesture recogniser | 4 | Mo | C-SESSION |
| C-ZENGINE | zoom engine + chrome | 4 | Mo | C-SESSION |
| C-VIRTUAL | VirtualSlides (core + part) | 4 | Mo | C-SLIDES, B-SLIDES |
| T-CAROUSEL … T-GEST | acceptance modules (12) | 4 | Mo | T-HARNESS |
| I-ARBITER | input arbiter + hit testing | 5 | H | all C-* |
| I-CORE | LightboxCore aggregate | 5 | H | I-ARBITER |
| I-BIND | LightboxState, Live publishing, handle, env | 5 | H | I-CORE, all B-* |
| I-INPUT | Rune → core input adapter + clock | 5 | H | I-BIND |
| I-FLIGHT | morph flight renderer | 5 | H | I-BIND |
| I-RAWINPUT | optional raw DOM / NSEvent taps | 5 | H | I-INPUT, S9/S10 go |
| L-COMPARE | trace hook + live comparator + videos | 6 | Mo | I-*, L-LIVE, T-HARNESS |
| F-SIGNOFF | green-up coordination, DEVIATIONS, fidelity report | 6 | H | everything |

### 6.2 Package cards

#### W0-SKEL — Workspace skeleton (wave 0, H)
Owns: `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `LICENSE`, `NOTICE.md`, `README.md`, `.gitignore`, `scripts/check.sh`, `scripts/web.sh`, `crates/ramka-core/Cargo.toml`, `crates/ramka-core/src/{lib.rs,types.rs,js.rs,js_tests.rs,easing.rs,timers.rs,input.rs,view.rs,morph/mod.rs,zoom/mod.rs,slides/mod.rs,root/mod.rs}`, `crates/ramka/Cargo.toml`, `crates/ramka/src/{lib.rs,ctx.rs,keys.rs,parts/mod.rs}` (+ the initial `state.rs` shell, handed to I-BIND), `demo/Cargo.toml`, `demo/src/{lib.rs,main.rs,app.rs,gallery/mod.rs}`, `tests/acceptance/Cargo.toml`, `tests/acceptance/tests/at.rs`, `docs/icr/README.md`. Creates stubs for every other file (ownership passes to the listed package).
Verify: `scripts/check.sh`. Done: §5.1 items 1–5.

#### W0-SPIKES — Rune spikes (wave 0, H)
Owns: `spikes/Cargo.toml`, `spikes/tests/s01_touch.rs … s11_page_scroll.rs`, `docs/SPIKES.md`. Verify: `cargo test -p ramka-spikes`. Done: every row of §5.2 has a verdict and the affected cards are annotated.

#### C-GMATH — gesture_math (wave 1, M)
Owns: `gesture_math.rs`, `gesture_math_tests.rs`. Ports `L/gesture-math.ts` (all exports, constants, deprecated fns), uses `L/gesture-shared.ts` via `js`. Spec: GES-300…306, GES-700, 701, 705, 710–713, Appendix A, B.2–B.8. Tests: `L/gesture-math.test.ts` + B.2–B.8 tables (every row).
Verify: `cargo test -p ramka-core --lib gesture_math`. Done: all B.2–B.8 rows asserted (incl. full 31-pose zoom path for `zoom 6` and the 31 offsets/zooms of B.8).

#### C-PULLMATH — pull_math (wave 1, M)
Owns: `pull_math.rs`, `pull_math_tests.rs`. Ports `L/pull-math.ts`. Spec: GES-803, 805, 807, 809a, B.10 (all tables, all four `springEasingLinear` stop lists for settle 7.5 and the settle-6 test lists, exact `linear(...)` string for vn = 0). Note Appendix C7/C8 corrections.
Verify: `cargo test -p ramka-core --lib pull_math`.

#### C-GEOM — direction, slides geometry, strip geometry (wave 1, M)
Owns: `direction.rs`, `direction_tests.rs`, `slides_geometry.rs`, `slides_geometry_tests.rs`, `strip_geometry.rs`, `strip_geometry_tests.rs`. Ports `L/lightbox-direction.ts`, `L/lightbox-slides-geometry.ts` (measurement from `SlidesMeasure` instead of DOM), `L/lightbox-thumbnail-strip-geometry.ts` (travels from `StripMeasure`; transform → number). Spec: GES-101…107, RTL-002…005, UI-501…504, UI-512, B.11, UI-502 examples, AT-T01/T02 numbers.
Verify: `cargo test -p ramka-core --lib direction slides_geometry strip_geometry` (run as three filters).

#### C-MORPHMATH — morph math and run sampler (wave 1, Mo)
Owns: `morph/timing.rs`, `morph/radius.rs`, `morph/composited.rs`, `morph/frame.rs`, `morph/tests.rs`. Ports `L/vt-timing.ts` (presets, `protectedSpring`, `morphTiming`), `L/vt-morph-radius.ts`, the sampling/keyframe math of `L/vt-composited-morph.ts` (CM:700-820), `resolveMorphBorderRadius` math (`L/use-view-transition-morph.ts:298-412`, input = resolved px radii + box size), crossfade opacity schedule (`L/vt-structural-styles.ts`), `shouldUseCrossfade` (`VM:265-273`). Implements `MorphRun::sample` (MOR-005/006 linear keyframe interpolation, MOR-021 rects, MOR-034 opacities with the "old at 1 under new at e" emulation flag, MOR-050 root fade `r`). Spec: MOR-001…072, STY-030, TRG-030. Tests: `L/vt-timing.test.ts`, `L/vt-morph-radius.test.ts`, `L/morph-border-radius.test.ts`, `L/vt-composited-morph.test.ts` (pure parts, MOR-022 anchor), `L/crossfade.test.ts`.
Verify: `cargo test -p ramka-core --lib morph::`.

#### C-CSS — CSS transition emulation (wave 1, Mo)
Owns: `css.rs`, `css_tests.rs`. Implements `Transition` (start from current value, reversing-shortening factor, delay, starting style, `visibility` step), `TransitionSet<K>`. Spec: UI-700, 701, 621, TRG-020…022, EMU-005, AT-H07 sample values (0.826 @90 ms, 0.972 @180 ms for ROOT_FADE/360; 0.802 @100 ms for EASE/200). Source: CSS Transitions Level 1 §3–4 (no ramka file).
Verify: `cargo test -p ramka-core --lib css`.

#### C-STI — scroll-into-view + reveal wait (wave 1, Mo)
Owns: `scroll_into_view.rs`, `scroll_into_view_tests.rs`, `reveal_wait.rs`, `reveal_wait_tests.rs`. Ports `L/scroll-trigger.ts` (option resolution, `resolveTriggerIndex`) and implements CSSOM `scrollIntoView` nearest/start/center/end with scroll-margin/padding + Chromium smooth curve (STI-010/011) as a per-frame player; ports `L/reveal-wait.ts` as a frame-counting machine. Spec: STI-001…012, CLS-020, CLS-021, UI-627, UI-713. Tests: `L/scroll-trigger.test.ts`, A10 settle bounds (3…8 frames).
Verify: `cargo test -p ramka-core --lib scroll_into_view reveal_wait`.

#### C-MEDIA — media fit + placeholder (wave 1, Mo)
Owns: `media.rs`, `media_tests.rs`, `placeholder.rs`, `placeholder_tests.rs`. Ports `L/lightbox-media.tsx` sizing (MED-001/002), `L/lightbox-placeholder.ts` (`resolveObjectPosition`, draw-rect maths), placeholder lifecycle state machine from `L/lightbox-item.tsx:257-452` (PLH-001…011: painted = load → decode → 2 frames; open-settled gate). Spec: MED-001…011, PLH-001…011, UI-611. Tests: `L/lightbox-placeholder.test.tsx`, `L/lightbox-media.test.tsx` (behavioural cases expressed as machine inputs).
Verify: `cargo test -p ramka-core --lib media placeholder`.

#### C-GUARD — morph input guard (wave 1, Mo)
Owns: `input_guard.rs`, `input_guard_tests.rs`. Ports `L/vt-input-guard.ts` as a ref-counted guard: holds, touch tails, 1000 ms wheel quiet, 50 ms stream gap, close-tail, pass-through latch. Spec: OPN-040, OPN-041, EMU-018. Tests: `L/vt-input-guard.test.ts`.
Verify: `cargo test -p ramka-core --lib input_guard`.

#### C-KEYS — keyboard + focus logic (wave 1, Mo)
Owns: `keyboard.rs`, `keyboard_tests.rs`, `focus.rs`, `focus_tests.rs`. Ports `L/use-content-keyboard.ts` (guard order, zoom keys, pan keys, nav keys → `KeyAction` enum), tablist keys (`L/lightbox-thumbnail-group.tsx:63-118`), `arrowKeyIndexDelta`, tab-wrap/tabbable rules (`L/lightbox-content.tsx:39-76, 209-228, 322-339`) as pure functions over an ordered list of focus stops. Spec: UI-100…112, GES-900…903, UI-202…205, RTL-004, UI-401 nav math. Tests: AT-K01…K07 logic level, `L/lightbox.test.tsx` keyboard blocks (`:915-1006`).
Verify: `cargo test -p ramka-core --lib keyboard focus`.

#### C-REGISTRY — root registry (wave 1, Mo)
Owns: `root/registry.rs`, `root/registry_tests.rs`. Ports item/trigger registries, `resolveItemIndex`, `pickTriggerRegistration`, `findTrigger`/stand-ins, `closeTargetIndex`/`resolveTriggerIndex`, `focusReturnTarget`, mid-open adoption, pending-open resolution (IDX-002…004). Spec: LIF-004, 005, 009, 010, 013, 014, IDX-001…009, CLS-020, FOC-003, TRG-002, UI-207 resolution. Tests: `L/keyed-triggers.test.tsx`, `L/identity-api.test.tsx` (registry-level cases).
Verify: `cargo test -p ramka-core --lib root::registry`.

#### O-ORACLE — golden vectors from the TypeScript (wave 1, Mo)
Owns: `tools/oracle/**` (Bun scripts, minimal DOM fakes for `Element.animate`/rAF), `crates/ramka-core/tests/golden.rs`, `crates/ramka-core/tests/golden/*.json`. Generates vectors by executing the reference TS (`bun tools/oracle/gen.ts`): gesture-math (grid + random seeds, incl. `bakeSettlePath`/`bakeDiscreteZoomPath` full outputs), pull-math, slides/strip geometry, vt-timing eases (1000 samples per preset), vt-morph-radius, composited keyframes (`buildKeyframes` with fake endpoints), pose-controller keyframes via fake `animate`, zoom-session scenarios from `L/zoom-session.test.ts` fakes, input-guard event sequences. Runner asserts with §1.1 tolerances.
Verify: `bun tools/oracle/gen.ts && cargo test -p ramka-core --test golden` (expected to pass only after the corresponding ports land; done = generation reproducible + runner compiles + every JSON file has a runner case).

#### L-LIVE — ramka.dev recorder (wave 1, Mo)
Owns: `tools/live/package.json`, `tools/live/record.mjs`, `tools/live/sampler.js`, `tools/live/scenarios/*.json`, `tools/live/recordings/**`, `docs/LIVE-MEASUREMENTS.md`. Playwright (Chromium, 1280×720 DPR 2 and Pixel 7 touch emulation; WebKit desktop where input allows) drives https://ramka.dev with CDP input (`Input.dispatchTouchEvent`, `dispatchMouseEvent`, `synthesizeScrollGesture`, `synthesizePinchGesture`, wheel) and samples UI-001 observables per rAF plus `getAnimations()` keyframes and a screencast. Scenarios: GES-V1…V9, UI-790 items, EMU-001…019, every [VERIFY-LIVE] in the three specs, AT-E/AT-H flows. Output: recordings + fitted parameters (touch slop, release projection, stop rule, snap curve, wheel line px, tooltip/press timings, focus-visible behaviour) in `docs/LIVE-MEASUREMENTS.md`, plus a manual iOS-Safari procedure (Web Inspector) for the WebKit touch profile.
Verify: `node tools/live/record.mjs --scenario GES-V1-swipe --dry` and a full run producing `recordings/*.jsonl`. Done: every [VERIFY-LIVE] id has a measured value or a documented "not measurable headless" note.

#### D-DATA — demo data (wave 1, M)
Owns: `demo/src/photos.rs`, `demo/src/theme.rs`, `demo/src/icons.rs`, `demo/assets/**`. PHOTOS table (UI-602: id, file, W×H, aspects <md/≥md, caption, alt, column breaks), light/dark tokens (UI-604, 605, 613, 614, 620, 626), lucide 1.73.0 icons X/ZoomIn/ZoomOut/GalleryHorizontal/RectangleHorizontal as Rune vector paths with stroke 2.25 (UI-615), assets copied from `D/_assets/photos/ramka-{a…n}.jpg` (verify sizes with `sips`).
Verify: `cargo test -p ramka-demo --lib photos theme icons`.

#### B-TRIGGER — Trigger part (wave 1, Mo)
Owns: `parts/trigger.rs`. Button with `has_popup(dialog)`, `expanded`, `controls`, focus ring hook, `live_opacity` from `TriggerView.opacity`, image/decor registration for the flight and placeholders, pass-registry registration + measurement (morph rect, radii, scroll margin). Spec: TRG-001…030, UI-302, IDX-005, IDX-009, LIF-020. Test via `LightboxState::for_test`.
Verify: `cargo test -p ramka --lib parts::trigger`.

#### B-OVERLAY — Layer, Backdrop, Content (wave 1, Mo)
Owns: `parts/portal.rs`, `parts/backdrop.rs`, `parts/content.rs`. Layer = full-window modal host (`modal_tx`, `role dialog`, `autofocus`, `instant_changes`, `dir`, root-fade `live_opacity`, hidden + non-hit-testable while `preparing`), Backdrop (inside the modal, `on_background_press_tx`, `a11y_hidden`, skin opacity), Content (gesture surface handlers delegating to `LightboxState` input methods, key handlers, scrim click rule UI-404, label). Spec: UI-200, 201, 300, 301, 403…406, STY-015, 018, 025, RTL-001, FOC-001, LCK-001 (via modal), §4.1-4.3 of RUNE-NOTES.
Verify: `cargo test -p ramka --lib parts::portal parts::backdrop parts::content`.

#### B-SLIDES — Stage, Slides, Slide, Item, Media, Zoom parts (wave 1, Mo)
Owns: `parts/stage.rs`, `parts/slides.rs`, `parts/slide.rs`, `parts/item.rs`, `parts/media.rs`, `parts/zoom.rs`. Track translate (`live_offset`, `pixel_snap(false)`, clip), slide boxes always laid out, item content mounted per `ItemView.visible`, inert/a11y-hidden inactive items, tabpanel/group roles, media fit box from metadata (MED-002), placeholder layer, zoom host/wrapper with `live_scale`+`live_offset` per S4 and cursor. Spec: GES-100, 128, 201, 751, ITM-001…012, MED-002, 004, UI-303, 304, 610, 611.
Verify: `cargo test -p ramka --lib parts::slides parts::item parts::media parts::zoom`.

#### B-CHROME — buttons, counter, caption (wave 1, M)
Owns: `parts/buttons.rs`, `parts/counter.rs`, `parts/caption.rs`. Close/Previous/Next/ZoomIn/ZoomOut emitting `Action`s with `Activation` (keyboard vs pointer), disabled state, no-pull flag, `ButtonState` for styling; Counter (format closure, default `"{c} / {n}"`) and Caption (fallback rule) as polite live regions. Spec: UI-306, 307, 400…402, 450…452, UI-111.
Verify: `cargo test -p ramka --lib parts::buttons parts::counter parts::caption`.

#### B-THUMBS — thumbnail parts (wave 1, Mo)
Owns: `parts/thumbnails.rs`. ThumbnailStrip root (clip), Track (tablist, `focus_group`, padding, `live_offset` track_x), Thumbnail (tab, roving tab stop, `aria-selected`, activation → `Action::SelectThumb`), ThumbnailGroup (non-strip). Spec: UI-305, 500…506, 512, 515, STY-022, STY-032.
Verify: `cargo test -p ramka --lib parts::thumbnails`.

#### C-POSE — pose controller (wave 2, Mo)
Owns: `pose.rs`, `pose_tests.rs`. Ports `L/pose-controller.ts` with a native keyframe player (component-wise for settle, matrix for discrete, ease-in-out 2-keyframe fallback, catch/cancel at the frame's sampled time). Spec: GES-400…409, B.9. Tests: `L/pose-controller.test.ts`.
Verify: `cargo test -p ramka-core --lib pose`.

#### C-PULL — pull-to-dismiss (wave 2, Mo)
Owns: `pull.rs`, `pull_tests.rs`. Ports `L/use-pull-to-dismiss.ts`: touch path (guards, 6 px lock + re-anchor, 5-sample velocity, dismiss rule, snap-back 270 ms with spring `linear()` easing), wheel path (90/50 ms shared timer slot, ≥3 events, cross-axis filter, horizontal latch, tail), reset on open edge. Spec: GES-800…860, STY-016, STY-031, AT-E26/E27 intermediates.
Verify: `cargo test -p ramka-core --lib pull::`.

#### C-SLIDES — slides controller (wave 2, Mo)
Owns: `slides/controller.rs`, `slides/controller_tests.rs`. Ports `L/lightbox-slides.tsx` behaviour: programmatic jump (two-frame window), scroll observation + `process()`, settle, navigation lock + 140 ms watchdog, speculative touch lock, pinch interrupt, refit generations, preload gating. Spec: GES-110…130, 158, UI-003, UI-006, AT-E06/E07. Tests: `L/lightbox-slides.test.tsx` (as machine-level scenarios).
Verify: `cargo test -p ramka-core --lib slides::controller`.

#### C-SCROLLER — scroll-snap emulation (wave 2, H)
Owns: `slides/scroller.rs`, `slides/profile.rs`, `slides/scroller_tests.rs`. Custom scroller: 1:1 touch drag after slop, rubber-band (WebKit) / clamp (Chromium), one-snap-per-gesture release targeting, snap animations, trackpad wheel follow + momentum replacement, line wheels, interruption, scroll-end detection. Parameters from `docs/LIVE-MEASUREMENTS.md`; until measured, the spec's best-known values marked `// VERIFY-LIVE`. Spec: GES-150…161, 152, 155, 156, 160, AT-E02, AT-E24/E25/E28, GES-V3/V4/V5.
Verify: `cargo test -p ramka-core --lib slides::scroller`; fidelity: L-COMPARE scenarios GES-V1/V4 within GES-V1 pass criteria.

#### C-STRIP — thumbnail strip controller (wave 2, Mo)
Owns: `strip.rs`, `strip_tests.rs`. Ports `L/lightbox-thumbnail-strip.tsx`: measure/padding/remeasure (0.5 px rule), zero-latency coupling to the slides position, `selectIndex` guard, scrub 450 ms `STRIP_SCRUB`, hold-then-jump, interruption from live x, reduced motion, zoom interplay. Spec: UI-504…514, AT-T02/T03/T07 numbers. Tests: `L/lightbox-thumbnail-strip.test.tsx`.
Verify: `cargo test -p ramka-core --lib strip::`.

#### C-ROOT — root lifecycle (wave 2, H)
Owns: `root/lifecycle.rs`, `root/lifecycle_tests.rs`. Ports the Root state machine and the morph flows of `L/lightbox-root.tsx` and `L/use-view-transition-morph.ts`: `performOpen`/`setOpen`/`setOpenNow` prologue, plain and morph open/close, prepare/reveal at the frame boundary, decode wait, `onBeforeOpen` (sync result API), generations and interruption table, controlled `open`, scroll lock bookkeeping, focus effects, STI moments and the 120 ms `onChange` timer, morph state tokens, trigger hide transitions (via `css`), placeholder settle signal. Spec: LIF-001…030, OPN-001…041, CLS-001…023, INT-001…004, EXT-001…003, LCK-001…003, FOC-001…004, STI-002…004, MOR-060…071, TRG-020…023, GEN-001…005.
Verify: `cargo test -p ramka-core --lib root::lifecycle`.

#### D-PAGE — homepage page and grid (wave 2, Mo)
Owns: `demo/src/page.rs`. Section padding/max-width, hint text, explicit column-major columns with forced breaks at 768 px breakpoint, tiles as `ramka::parts::trigger` (radius, hairline, background, "+2" scrim/text decor, focus ring 2 px `#2b7fff` offset 2, scroll margin 48). Spec: UI-600…605, 609 (n/a), 627 (scroll margin), 630 grid numbers.
Verify: `cargo test -p ramka-demo --lib page` (asserts UI-630 rects at 1280 and 412 via `Runtime`).

#### D-CHROME — viewer chrome (wave 2, Mo)
Owns: `demo/src/gallery/chrome.rs`. Top row (inline-end 12, top 12, gap 8), glass button token (blur σ=40 + saturate approximation, shadows, hover/press/focus/disabled), zoom capsule 74×36 with divider, layout toggle with icons, tooltips (600 ms delay, warm window, enter/exit 150 ms). Spec: UI-612…617, 705, 706, 626.
Verify: `cargo test -p ramka-demo --lib gallery::chrome`.

#### D-VIEWER — viewer layout (wave 2, Mo)
Owns: `demo/src/gallery/viewer.rs`. Portal/backdrop/content assembly, letterbox insets, snug/bleed slide geometry incl. leading/trailing spacers and 20 px gaps, media radius/hairline, placard (caption ellipsis, sr-only counter), strip dock inside the slides area (zero inline size, bottom aligned), strip cosmetics (72×72 thumbs, gap 10, 40 px edge mask, 82×82 indicator), stacking. Spec: UI-606…611, 618…620, 625, 630 viewer numbers.
Verify: `cargo test -p ramka-demo --lib gallery::viewer`.

#### C-SESSION — zoom session (wave 3, Mo)
Owns: `zoom/session.rs`, `zoom/session_tests.rs`. Ports `L/zoom-session.ts` against `PoseController`. Spec: GES-500…512, B.12, GES-760 (haptic events). Tests: `L/zoom-session.test.ts` (all cases).
Verify: `cargo test -p ramka-core --lib zoom::session`.

#### D-SKIN — demo skin state (wave 3, Mo)
Owns: `demo/src/gallery/skin.rs`. All [DEMO] state-driven transitions with `ramka_core::css`: chrome hide recipe (200 ms ease + visibility delay), zoomed/pull chrome rules, snug neighbour dimming (opacity + blur filter), backdrop `1 − 0.6·pull`, Content/Backdrop 360 ms fades declared as `SkinTransitions`, strip fade-in when positioned, layout toggle (persist `ramka-docs-slides-layout` via a small prefs file natively / `localStorage` on web, 250 ms full-viewport crossfade). Spec: UI-607, 608, 616, 621…624, 701, 710.
Verify: `cargo test -p ramka-demo --lib gallery::skin`.

#### D-FIXTURES — fixtures (wave 3, Mo)
Owns: `demo/src/fixtures.rs`. F-HOME, F-PHOTOS (48 items, 5-col grid, loop, bleed, desktop strip, scrim backdrop 0.9), F-PHOTOS-RTL, F-RTL-HANDLE (Hebrew open button, First/Photo 4/Last overlay buttons), Mini(n, loop, stage, text field) for AT-K/AT-B library cases; `LightboxGallery` options of UI-804. Spec: H-09, UI-804, AT-B05/K05/K07 fixture needs.
Verify: `cargo test -p ramka-demo --lib fixtures`.

#### T-HARNESS — harness (wave 3, Mo)
Owns: `tests/acceptance/src/lib.rs`, `tests/acceptance/src/scenario.rs`. Implements §4.9: device profiles (H-02), settle (H-03), zoomSettled (H-04), dragBy (H-05), touchDrag (H-06), centreOf (H-07), phase recorder (H-08), scenario JSON replay → trace JSONL (shared schema with `tools/live`).
Verify: `cargo test -p ramka-acceptance --lib`.

#### C-ZGEST — zoom gesture recogniser (wave 4, Mo; integrator review mandatory)
Owns: `zoom/gestures.rs`, `zoom/gestures_tests.rs`. Ports `L/use-zoom-gestures.ts` (pointer down/move/up order lists, tap/double-tap, pinch origin/engage, wheel/trackpad pinch session 120 ms, Safari gesture path, physical Control, `data-zooming` 350 ms, abort). Spec: GES-600…641, AT-E10/E13, GES-V8.
Verify: `cargo test -p ramka-core --lib zoom::gestures`.

#### C-ZENGINE — zoom engine (wave 4, Mo)
Owns: `zoom/engine.rs`, `zoom/engine_tests.rs`. Ports per-slide runtime: props/defaults, auto maxZoom + quirk, content size and stage layout, reset on index change, commits/`onZoomChange`, host attributes, chrome progress/hold (zoom-chrome), active bridge. Spec: GES-130c, GES-300…303, GES-750…755, UI-104, 402. Tests: `L/zoom-engine-swap.test.tsx` and `L/lightbox.test.tsx:6150-6230, 6823-6887` (engine-level).
Verify: `cargo test -p ramka-core --lib zoom::engine`.

#### C-VIRTUAL — VirtualSlides (wave 4, Mo; optional for the homepage, required by UI-800)
Owns: `slides/virtual.rs`, `slides/virtual_tests.rs`, `crates/ramka/src/parts/virtual_slides.rs`. Spec: VIR-001…010. Tests: `L/lightbox-virtual-slides.test.tsx`.
Verify: `cargo test -p ramka-core --lib slides::virtual && cargo test -p ramka --lib parts::virtual_slides`.

#### T-* — acceptance modules (wave 4, Mo, parallel)
Each owns one file under `tests/acceptance/tests/at/`. Write every listed test exactly as specified (Setup → Input → Expected, tolerances of §12.1 of SPEC-ui). Expected to fail until wave 5; done = compiles, one `#[test]` per AT id named `at_<id>_<slug>`, assertions match the spec numbers.

| Id | File | Tests |
|---|---|---|
| T-CAROUSEL | `e_carousel.rs` | AT-E01…E07 |
| T-ZOOM | `e_zoom.rs` | AT-E08…E13 |
| T-MORPH | `e_morph.rs` | AT-E14, E17…E20, E22, E23, E42, E43 (+ replacements for E15/16/21) |
| T-TOUCH | `e_touch.rs` | AT-E24…E28 |
| T-RTL | `e_rtl.rs` | AT-E29…E41 |
| T-KEYS | `keyboard.rs` | AT-K01…K17 |
| T-FOCUS | `focus.rs` | AT-F01…F10 |
| T-ARIA | `aria_buttons.rs` | AT-A01…A05, AT-B01…B06, AT-C01…C04 |
| T-STRIP | `strip.rs` | AT-T01…T13 |
| T-HOME | `homepage.rs` | AT-H01…H16 (pixel tests H08/H09 via `Gpu::test_headless`, may be `#[ignore]` on CI without GPU) |
| T-LIFE | `lifecycle.rs` | new AT-L01…: INT-003 table rows, callback orders OPN-028/CLS-012, CLS-021 frame counts, PLH-010/011, EXT-001, LCK-002 |
| T-GEST | `gestures.rs` | new AT-G01…: double-tap GES-621, trackpad pinch overshoot/snap (GES-V8), wheel pull GES-850…853, 2→1 lift GES-510, keyboard pan AT-K10/K11 numbers via real input, pull vs swipe arbitration GES-203 |

Verify: `cargo test -p ramka-acceptance --test at <module>` (e.g. `… --test at e_carousel`).

#### I-ARBITER — input arbiter (wave 5, H)
Owns: `crates/ramka-core/src/{arbiter.rs,arbiter_tests.rs}`. GES-200…209 dispatch order and consumption, pointercancel-on-claim, capture semantics, multi-touch gating, platform-default suppression flags, `hit_target` geometry (transformed wrapper bounds, stage, strip, controls). Spec: GES-200…209, 641, 860, UI-404.

#### I-CORE — LightboxCore aggregate (wave 5, H)
Owns: `crates/ramka-core/src/{lightbox.rs,lightbox_tests.rs}`. Event-loop emulation (§3.2), effect application between machines, `ViewState` assembly, `Action` handling (`navigate` routing through strip, UI-005), skin transitions (§4.10).
Verify: `cargo test -p ramka-core --lib lightbox arbiter`.

#### I-BIND — binding state (wave 5, H)
Owns: `crates/ramka/src/{state.rs,live.rs,handle.rs,env.rs}` (W0 wrote the `LightboxState` shell inside `state.rs`; ownership passes to I-BIND). Poll forwarding with input-before-rAF rule, Live publishing (`snap`), pass-registry → `set_items/set_triggers/measure`, effects → `tx.focus`/`tx.scroll_to_instant`/haptics, `LightboxEvent` queue, environment (reduced motion from `cx.is_reduced_motion()`, low-end via `web-sys` navigator on wasm, native = capable).

#### I-INPUT — input adapter (wave 5, H)
Owns: `crates/ramka/src/{input.rs,clock.rs,input_tests.rs}`. §3.4 conversions using S1/S2/S8 verdicts.

#### I-FLIGHT — flight renderer (wave 5, H)
Owns: `crates/ramka/src/flight.rs`. Renders `FlightFrame` (clip rect + per-corner radii, old/new images or decor at scale `k`, crossfade opacities), hides endpoints, per-frame commit rules from S5.
Verify (I-BIND/I-INPUT/I-FLIGHT): `cargo test -p ramka --lib && cargo test -p ramka-acceptance --test at`.

#### I-RAWINPUT — raw input taps (wave 5, H, optional)
Owns: `crates/ramka/src/raw_web.rs`, `crates/ramka/src/raw_macos.rs`. Only if S9/S10 say go.

#### L-COMPARE — live comparator (wave 6, Mo)
Owns: `demo/src/trace.rs`, `tools/live/compare.mjs`, `tools/live/run-rune-web.mjs`, `tools/live/report/**`. Debug trace hook (native `--trace` + wasm `#[wasm_bindgen] fn ramka_trace() -> String`) emitting the shared trace schema; runs each scenario against the Rune web build in the same Playwright browser with the same CDP input, and against the headless harness; compares to `recordings/`; renders side-by-side videos (screencast frames, `ffmpeg hstack`) and an HTML report.
Verify: `node tools/live/compare.mjs --all` → `tools/live/report/index.html`.

#### F-SIGNOFF — fidelity sign-off (wave 6, H)
Owns: `docs/DEVIATIONS.md`, `docs/FIDELITY-REPORT.md`. Re-opens owner packages for failures, records every accepted deviation with spec id, cause (Rune limitation, measurement gap) and magnitude.

---

## 7. Fidelity verification strategy

### 7.1 Ported unit vectors (wave 1–4, per package)
- Every core module ports the matching `L/*.test.ts(x)` cases and the spec appendix rows. Mapping: `gesture-math.test.ts`→C-GMATH (+pull-math cases inside it→C-PULLMATH), `pose-controller.test.ts`→C-POSE, `zoom-session.test.ts`→C-SESSION, `lightbox-slides-geometry.test.ts`→C-GEOM, `lightbox-slides.test.tsx`→C-SLIDES, `lightbox-thumbnail-strip.test.tsx`→C-STRIP/C-GEOM, `vt-timing.test.ts`/`vt-morph-radius.test.ts`/`morph-border-radius.test.ts`/`vt-composited-morph.test.ts`/`crossfade.test.ts`→C-MORPHMATH, `vt-input-guard.test.ts`→C-GUARD, `scroll-trigger.test.ts`→C-STI, `lightbox-placeholder.test.tsx`/`lightbox-media.test.tsx`→C-MEDIA, `keyed-triggers.test.tsx`/`identity-api.test.tsx`→C-REGISTRY, `lightbox-virtual-slides.test.tsx`→C-VIRTUAL, `lightbox.test.tsx` (8.6k lines) split by describe block: keyboard→C-KEYS/T-KEYS, zoom→C-ZENGINE/T-ZOOM, pull→C-PULL/T-GEST, lifecycle→C-ROOT/T-LIFE. SSR/CSP/style-sheet/warning tests are SKIP.
- **Golden oracle** (O-ORACLE): the same functions executed from the TypeScript under Bun on dense input grids and seeded random inputs, asserted at 1e-9. This catches porting slips the hand-picked vectors miss (branch order, `||` vs `??`, rounding).

### 7.2 Machine-level scenario tests
Stateful modules are tested with scripted event sequences and frame ticks against expected outputs derived from the TS (timers, frame counts, keyframe tracks): e.g. pull snap-back samples at each frame vs `springEasingLinear` stops; zoom snap 6→4 takes 31 frames; strip scrub values at 45/112.5/225/337.5/450 ms (AT-T03).

### 7.3 Ported e2e scenarios as headless tests
`tests/acceptance` drives the real demo through Rune's `Runtime` (virtual clock, `rt.touch/pointer/wheel/magnify/key`), asserting on `rt.presented(key)` rects/opacity, `ViewState` observables (UI-001 table) and the accessibility tree (`rt.accessibility_json()`). Covers ramka's Playwright specs (`e2e/*.spec.ts` → AT-E*) plus the source-derived AT-K/F/A/B/C/T/H and new AT-L/AT-G suites.

### 7.4 Side-by-side against the live site ([BROWSER-EMULATED] and [VERIFY-LIVE])
1. **Scenario format** (shared by `tools/live`, harness replay and the Rune web runner):
   ```json
   { "id": "GES-V4-flick-800", "viewport": [412, 839], "dpr": 2.625, "input": "touch",
     "setup": [{ "open": 0 }, { "wait": "settled" }],
     "steps": [ { "t": 0, "touch": { "id": 1, "phase": "start", "x": 300, "y": 400 } },
                { "t": 8, "touch": { "id": 1, "phase": "move", "x": 280, "y": 401 } },
                { "t": 120, "touch": { "id": 1, "phase": "end", "x": 180, "y": 405 } } ],
     "sample": ["active_index", "slides_inline", "zoom", "pull", "backdrop_opacity", "content_opacity",
                "morph_group", "strip_track_x", "focus", "chrome_opacity"],
     "duration_ms": 1500 }
   ```
   Trace = JSONL, one record per frame `{ "t": ms since first input, ...sampled observables }`.
2. **Record** (L-LIVE): ramka.dev in Playwright Chromium (and WebKit where its input model allows), CDP-synthesised input with the scenario timestamps, injected rAF sampler reading the DOM sources listed in UI-001 (`scrollLeft`, computed transforms, `getAnimations()`), plus CDP screencast frames.
3. **Replay** (L-COMPARE): the same scenario on (a) the headless harness (deterministic) and (b) the Rune web build (`scripts/web.sh`) loaded in the same Playwright browser, same CDP input into the canvas, trace via the wasm hook, screencast frames.
4. **Compare**: align `t = 0` at the first input event; pass if positions ≤ 0.5 px (carousel during motion: ≤ 2 % of slide step, GES-V1), opacities ≤ 0.01, discrete events (index change, phase change, focus) within one frame (16.7 ms), keyframe tracks ≤ 1e-6 when the TS produced them (GES-V2). Produce a side-by-side video (`ffmpeg hstack` of the two screencasts with frame counters) and an HTML report per scenario.
5. **Tune → freeze**: C-SCROLLER profile parameters, wheel conversion (40 px/line), touch slop, tooltip/press timings and focus-visible behaviour are fitted from recordings, frozen in code with a citation to `docs/LIVE-MEASUREMENTS.md`, then re-verified by L-COMPARE.
6. **WebKit/iOS** behaviours that Playwright cannot synthesise (native momentum, rubber-band, Safari `GestureEvent`) follow the manual device procedure in `tools/live/README.md` (Web Inspector timeline + the same sampler snippet); results feed the WebKit profile.
7. Every unresolved difference is recorded in `docs/DEVIATIONS.md` with its spec id; the owner decides acceptance.

### 7.5 Gates per wave
- Wave 1–4: package verification commands; `scripts/check.sh` on merge.
- Wave 5: all AT suites green on native headless; `cargo check` wasm32 green.
- Wave 6: L-COMPARE report green for all homepage scenarios on the web build; native spot-check on macOS with recorded `--trace` runs of the same scenarios.

---

## 8. Risks and open questions (summary; details in the specs)

Risks: R1 carousel physics are browser-defined (GES-150…156) and need measurement; R2 Rune lacks raw per-finger touch, pointer type and DOM propagation (arbiter + adapter emulate; possible deviations in pinch gating); R3 timestamp fidelity (input_time mapping, web wheel coalescing); R4 morph needs re-rendered endpoints (no snapshot API), elliptical radii approximated by per-corner circular radii, per-frame radius commits; R5 trackpad pinch scale mapping (GES-633); R6 workers "fixing" quirks; R7 f64/JS semantics; R8 Rune compile time and lock contention for parallel workers; R9 live-site drift (ramka.dev may be redeployed after the pinned commit `de54cacf`).

Open questions for the owner: Q1 reference engine per target (WebKit vs Chromium profile for the carousel; specs default WebKit for gestures, Chromium for morph/focus); Q2 WebKit lock-release timing with/without `scrollend`; Q3 haptics (parity = none on Apple platforms); Q4 accept deviations where Rune cannot provide raw multi-touch, or ask the Rune team for a raw-touch hook; Q5 is iOS-device recording available for the WebKit touch profile; Q6 should the web demo run full-window canvas (required for pinch) even though ramka.dev is a scrolling document page.

---

---

## 9. W0-SKEL interface decisions (normative; extends/overrides §2–§6)

Recorded by the integrator when the skeleton was frozen. Where this section and §4 disagree, **this section
and the code win**. Every stub body is `todo!("<OWNER-ID>")` and names its owner; stub test files contain one
`#[ignore]`d `placeholder` test the owner replaces.

### 9.1 Workspace
- Members: `crates/ramka-core`, `crates/ramka`, `demo`, `tests/acceptance`, `spikes`; `default-members` = core, ramka,
  demo (so plain `cargo check` skips the harness/spikes; use `--workspace` in gates).
- Extra workspace deps: `web-sys`/`js-sys` (ramka, wasm only, features for env + raw input), `web-sys/Storage` (demo
  wasm, prefs), `serde`/`serde_json` (acceptance scenarios). `[workspace.lints.rust] unsafe_code = "forbid"`;
  `[profile.dev.package."*"] opt-level = 1` (Rune headless tests at usable speed). macOS raw input (objc2) is
  **not** a dependency yet → I-RAWINPUT needs an ICR.
- `Cargo.lock` seeded from `$RUNE/Cargo.lock` then resolved by cargo. Default rustfmt config. `scripts/check.sh` runs
  fmt, `clippy --workspace --all-targets -D warnings`, core tests, native + wasm32 checks.
- LICENSE: MIT "Copyright (c) 2026 Gianmarco Simone" + a portions line; `NOTICE.md` carries ramka's MIT text.

### 9.2 Core foundation (implemented by W0)
- **types**: constructors (`Point::new`, `Size::new`, `Rect::new`), `Rect::{to_xywh, size}`; `Rect::contains` is
  **inclusive on all edges** (ramka's `>= left && <= right`); `Pose::IDENTITY` and `Pose::default()` = identity;
  enum defaults: `Dir::Ltr`, `Axis::None`, `NavDirection::Forward`, `PointerKind::Mouse`, `MorphTo::Active`,
  `MorphPreset::Default`, `ScrollProfile::WebKit`, `ImageState::Pending`. `FrameClock.frame` starts at **1** for the
  first `LightboxCore::frame` (0 = before any frame). `ItemId::{new, as_str}`, `From<&str>/From<String>`, `Display`.
- **js** adds `js_min/js_max` (NaN-propagating, signed-zero ordering; `clamp` is built on them), `js_min_all/
  js_max_all`, `js_or` (numeric `||`), `js_to_fixed/js_to_fixed_string` (`Number(x.toFixed(d))`, exact half-up, used
  by ramka's `fmt` helpers). Never use `f64::min/max/round/signum/clamp` in ports.
- **easing**: `Easing: Default (= Linear)`, `From<CubicBezier>`; `LinearStops` implements CSS Easing 2 incl.
  extrapolation.
- **timers**: `Timer::new`, `FrameRequest::new`; negative/NaN delays = 0; a second `request` while pending keeps the
  first; `FrameRequest::request_in_scroll_step(fc)` implements "requested in step (b) runs in step (c) of the same
  frame"; handlers between frames pass the last processed frame number; `earliest_all`.
- **view** defaults: `ZoomState::default()` = zoom 1, max 4, `can_zoom_in`; `PullTransformView` scale 1;
  `MorphView.layer_opacity` 1.

### 9.3 Pure-module signatures (frozen in the stubs; highlights)
- TS optional/default parameters are **explicit** arguments (callers pass the constant named in the doc).
- `gesture_math`: `AxisRange` (= `SettleAxisGeometry`), `MinMax`, `RectLike` (+`From<Rect>`), `ClampedOffset`,
  `ProjectedZoom`, `PinchMotion`, `PanPhysicsState` (includes `settled`); `BakeSettleInput<'a>` holds `&'a dyn Fn`
  closures; TS-private constants (`SETTLE_BAKE_MAX_FRAMES`, `SETTLE_BAKE_MAX_KEYFRAMES`,
  `DISCRETE_ZOOM_MIN_CARRY_TANGENT`) and `lerp_settle_pose_matrix` are public; `DISCRETE_ZOOM_EASE` is a `CubicBezier`.
- `pull_math`: `PullSample`; `spring_easing_linear(v, damping, settle, samples) -> (LinearStops, String)`.
- `direction`: DOM helpers become `inline_from_physical_scroll` / `physical_scroll_from_inline`;
  `arrow_key_index_delta(Key, Dir) -> i64`; `inline_axis_sign -> f64`.
- `slides_geometry`: `slide_inline_position_for_index(i64, …)` (JS numbers may be out of range); extra `slides_pmax`.
- `strip_geometry`: `ThumbTravels`; `track_translate_x` replaces `trackTransform`; `midline_padding(root_w, widths) ->
  Option<(start, end)>`; `trackTransformKeyframes`, `orderedThumbs`, ScrollTimeline and computed-style readers are
  SKIP (DOM-only).
- `morph`: `MorphEase { Bezier, ProtectedSpring }`; `ViewTransitionTimingSpec` keeps CSS easings as `CubicBezier`;
  `preset_timing`, `resolve_view_transition_timing(Option<MorphPreset>)`, `morph_timing(preset)` (preset explicit, not
  read from the document); radius functions return numbers `(Radii /*h*/, Radii /*v*/)` instead of CSS strings;
  `resolve_morph_border_radius(radii_px, w, h)` takes resolved px; composited: `Xform`, `MorphKeyframe`,
  `sample_steps`, `build_keyframes(from, to, D, ease, with_counter)`, `interpolate_keyframes`, `crossfade_opacities`,
  `should_use_crossfade(Option<Crossfade>, MorphPhase)`, `endpoint_from_rects`. `MorphRun` fields are public.
- `css`: `TransitionSpec { duration_ms, easing, delay_ms, starting_style: Option<f64> }` (adds delay; starting
  style optional); `SkinTransitions` lives in `css.rs` (manual `PartialEq` via `fn_addr_eq`); `Transition::{new, mount,
  set_target(target, Option<&spec>, now), snap, value, target, is_running, on_frame, end_time}` — a `None` spec means
  "no transition declared" (jump); `VisibilityTransition`; `TransitionSet<K>`.
- `scroll_into_view` (C-STI) owns `ScrollOption/ScrollMoment/ScrollBehavior/ScrollAlign/ResolvedScrollTrigger`,
  `resolve_trigger_index` (**`Registry::close_target_index` must call it**, not re-port it),
  `ScrollIntoViewInput` + `scroll_into_view_target` and the `SmoothScroll` player. `reveal` callbacks are **not
  supported in v1** (flag carried; logged in DEVIATIONS.md).
- `reveal_wait`: `RevealWait::{new(current_frame), abort, on_frame(fc, Option<Rect>) -> RevealStatus}`.
- `media`: `intrinsic_dims`, `dims_from_img`, `fit_box(host, dims) -> Rect`. `placeholder`: `ObjectFit`,
  `resolve_object_position(&str, …)`, `placeholder_draw_rect`, `PlaceholderEvent` + `Placeholder` machine.
- `input_guard`: one `InputGuard` **per LightboxCore** (the TS module-global is per document; one Root per app in
  practice); `acquire -> GuardHold` token, idempotent `release`; `on_wheel(t, targets_root) -> WheelVerdict`.
- `keyboard`: `content_key_down(&KeyInput, &ContentKeyCtx) -> KeyOutcome { handled, action: Option<KeyAction> }`,
  `tablist_key_down -> TablistOutcome`, `nav_target`. `focus`: `FocusStop`, `tab_wrap`,
  `should_reclaim_stranded_focus`, `CloseCause` + `return_focus_visible_hint`, `Modality` + `focus_ring_visible`.

### 9.4 Machines (§4.5/§4.6 deltas)
- Every machine struct has one private placeholder field (`_owned_by_<pkg>`): the owner replaces it with private
  fields and must keep the type `Clone + Debug`. Types with `new()` and no args also get `Default` (delegating).
- `wants_frame()` added where §4.5 requires it: `Pull`, `Strip`, `ZoomSession`, `ZoomEngine`, `SlidesController`,
  `Scroller`, `Root`, `RevealWait`, `Placeholder`.
- `Strip::on_frame` returns `Vec<StripEffect>` (hold-then-jump commits fire from frames).
- `ZoomEngine` adds `props()`, `next_deadline()`; `zoom_progress_from_scale` lives in `zoom/engine.rs`; `ZoomProps:
  Default` (GES-300 values) is implemented by W0; `StageLayout`/`ZoomSessionDeps` are `Copy`; `PanSpring =
  PanPhysicsSpring`.
- `Scroller` adds `set_dir`, `user_scroll_enabled`. `ProfileParams` adds `release_curve`, `fling_threshold`,
  `trackpad_snap_max_ms`; `Projection/StopRule/SnapCurve/ReleaseCurve` enums are defined in `slides/profile.rs`.
- VirtualSlides core module path is `slides::virtual_slides` (file `slides/virtual.rs`; `virtual` is reserved):
  `virtual_window`, `spacer_width`, `virtual_geometry`.
- `Registry` adds `new`, `items`, `triggers`; `RegistryEvent { CountChanged, ItemReplaced }`. `RootView` fields as
  in `root/lifecycle.rs` (incl. `trigger_opacity`, `opening_trigger`, `open_settled`, vt timing). `RootConfig:
  Default` = UI-801 defaults (`view_transition: Some(Default)`, decode cap 200 ms).
- `arbiter`: free fn `hit_target(m, wrappers: &[WrapperRect], has_stage, p)`, `Owner` enum, `Arbiter` skeleton
  (I-ARBITER designs the routing API). `LightboxConfig: Default` (preload 1, pull on, WebKit, scrub on);
  `LightboxCore::config()` added.

### 9.5 Binding (`crates/ramka`)
- **keys** (implemented): `portal()` = `"ramka/portal"` (new), `layer`, `backdrop`, `content`, `stage`, `slides`,
  `track`, `slide-{i}`, `item-{i}`, `zoom-host-{i}`, `zoom-{i}` (wrapper), `media-{i}`, `placeholder-{i}` (new),
  `trigger-{id}`, `thumb-{i}`, `strip`, `strip-track`, `caption`, `counter`, controls `close/previous/next/zoom-in/
  zoom-out/layout-toggle/control-{n}`, `flight`, `flight-old`, `flight-new` (all `ramka/`-prefixed); plus
  `focus_key(FocusTarget)` / `focus_target_of(Option<&str>)`.
- **Tree**: the Layer part (`parts::layer`, B-OVERLAY) returns `ramka/portal`, an unpadded full-window host whose
  children are `ramka/layer` (modal) and `crate::flight::flight(lb, cx)` (I-FLIGHT). Mount it last, only while
  `is_mounted()`.
- **ctx** (implemented): `PassRegistry { env: PassEnv, items, triggers, trigger_visuals, item_visuals, controls,
  thumbs, has_stage, has_strip, zoom_props, measure_keys, layouts }`; `TriggerVisual`/`ItemVisual` carry `Pixels` +
  natural size (+ `DecorFn = fn(k, opacity) -> El`). `Lb` methods: `begin`, `view`, `state`, `lens`, `env`, `layout`,
  `measure`, `register_{item,trigger,trigger_visual,item_visual,control,thumb,zoom_props}`,
  `set_has_stage/strip`, `finish`. **Measurement mechanism**: parts call `lb.measure(key)`; the next pass's
  `Lb::begin` reads `cx.layout(key)` for those keys into `layouts`; I-BIND assembles `Measurements` from
  `published.layouts`. Spike S6 may change how `begin` reads layout (integrator edits `ctx.rs`).
- **state.rs shell**: `core: Option<LightboxCore>` (None in `for_test` and until I-BIND constructs it), `poll` is
  inert (returns false) without a core, `handle() -> Handle { st }`, `published_pass()` (doc-hidden). I-BIND may
  add fields and change `new`.
- **parts**: setters are implemented (plain field stores); only `build` is `todo!()`. Styling hook signature is
  **restyle**: `with_state(Fn(El, &PartView) -> El)` / `Button::style(Fn(El, &ButtonState) -> El)` (type alias
  `parts::StyleFn`), not "build a child". Extra setters: `Trigger::{radius, scroll_margin, label}`,
  `Media::{radius, child}`, `Slide::width`, `Item::id`, `Slides::overlay` (docked strip), `Counter::{format, style}`,
  `Caption::{fallback, style}`, `Thumbnail::{image, size, radius, label}`, `ThumbnailStripTrack` builder,
  `VirtualSlides::{preload, overscan, gap, slide}`. Parts tests are inline `#[cfg(test)] mod tests` (no separate
  files are listed for parts), filterable as `parts::<name>`.
- `clock::InputClock { anchor }` with `anchor(now_ms)`, `map(input_time, now_ms)`; `input::{map_key, InputAdapter}`
  (I-INPUT may refine the adapter API — it is integrator-owned).

### 9.6 Demo and harness
- Frozen data shapes: `photos::Photo` (id, file, width, height, aspect_sm/md, caption, alt, break_before_sm/md,
  has_trigger), `theme::Tokens` + `tokens(dark)`, `icons::{IconKind, icon}`, `fixtures::{FixtureKind, MiniSpec,
  Thumbnails, BackdropKind, GalleryOptions, Fixture { kind, item_count, config, gallery }, fixture}`,
  `gallery::skin::{SlidesLayout, Prefs, Skin, skin_transitions}`, `app::{DemoApp, Images, init, setup, view, poll,
  run}`, `gallery::gallery` → `viewer::viewer` → `chrome::top_chrome`, `page::page`. All D-* render fns take
  `(s: &DemoApp, lb: &'a Lb<'a, DemoApp>, cx: &mut Cx<DemoApp>) -> El`.
- **Exception to "bodies are todo!()"**: `page::page`, `viewer::viewer`, `chrome::top_chrome`, `Skin::{new, poll}`,
  `Prefs::{load, save}` and `fixtures::fixture` have *minimal* bodies (empty element / defaults) so the demo boots
  to a blank window; `PHOTOS` is empty. Owners replace them.
- Harness: `H`, `Device { Desktop1280, Pixel7, IPhone15, Custom }`, `PhaseRecorder`, `scenario::{Scenario, Trace}`
  (steps as `serde_json::Value`). `tests/at.rs` declares the 12 suite modules via `#[path = "at/<m>.rs"]`.

### 9.7 ICR batch 1 (integrator; outcomes per ICR in `docs/icr/README.md`)
Frozen/shared interface changes applied:
- `input.rs`: `TouchInput::cancelable: bool` (C-GUARD-1), `WheelInput::precise: bool` (C-SCROLLER-2).
- `view.rs`: `ViewState::captions_registered: bool` (B-CHROME-1); `FlightImage::content_scale` doc (C-MORPHMATH-2).
- `types.rs`: `ScrollProfile::default()` = `Chromium`; `LightboxConfig::default().scroll_profile = Chromium`
  (docs/DECISIONS.md).
- `input_guard`: `on_touch_move(cancelable)`. `scroll_into_view`: `resolve_trigger_index(active, morph_to,
  opening_index: usize, has_trigger: &dyn Fn(i64) -> bool, n)`; `NO_TRIGGER_INDEX` removed; `SMOOTH_EASE`,
  `SMOOTH_MAX_FRAMES` (L-LIVE-2). `slides::profile`: L-LIVE-1 variants + `ProfileParams::wheel_snap`;
  `Scroller::wheel(delta, phase, precise, t)`.
- `pose`: `pose_transform`, `pose_matrix`, `PoseSnapshot`, `get_snapshot`, `is_attached`,
  `get/set_default_discrete_duration`. `pull`: `Pull::reset`. `strip`: `set_scrub_on_select`, `unmount`.
  `morph::radius::NON_FINITE_RADIUS_PX`. `ZoomEngine` creates its recogniser eagerly.
- Accepted additive APIs already in owner files: `Registry::{set_item_ids, set_opening, opening_trigger,
  adopt_opening_trigger}`, `Root::{set_items, set_triggers, set_clock, on_timers, flush_microtasks, input_guard[_mut],
  trigger_views, skip_fade, resolving_open, opening_trigger_index, close_target}`, `media::{dims_from_img_attrs,
  js_number_string, item_distance, item_visible, placeholder_box_size, canvas_raster_size, js_parse_float}`,
  `Xform::IDENTITY`.
- binding: `keys::page()` (`const fn`, D-PAGE-1); `keys::zoom_host` doc (host unclipped, B-SLIDES-3).
- §3.2 names `tx.input_waiting()` (W0-SPIKES-1).

Core call contracts I-CORE implements: Root registration only through `Root::set_items/set_triggers` (items only
while mounted); `set_clock` + `on_timers(t)` before every input, `flush_microtasks` after every dispatch;
`SlidesController::measure` before index commits and before the frame's scroll events (C-SLIDES-1); strip `Commit`
applied synchronously with the event time (C-STRIP-2); every pose player gets `set_frame_time(now)` at the start of
`input()` as well as `frame()` (C-SESSION-1 option B); `ZoomEngine::on_active_index_change` on every engine at each
index change; `Placeholder::showing` read after every event/frame (C-MEDIA-2).

Spike annotations for the remaining wave-5 cards (W0-SPIKES-5): **I-INPUT** — pointer kind from `tx.hovered()` on
Down; drop zero-travel Moves; harness injects `MagnifyEvent{wheel}` for Ctrl+wheel; GES-633 Σ-vs-∏ to settle.
**B-OVERLAY/I-FLIGHT** — `instant_changes()` + `transition(Transition::none())`; Tab owned in `on_key_preview`;
override Rune's return focus. **B-THUMBS** — no `on_press` on thumbnails. **B-SLIDES** — pose mapping confirmed (S4).
**I-BIND** — W0-SPIKES-1 deferral guard, W0-SPIKES-3 page-scroll watch. **DEVIATIONS** — R2 multi-touch (S2).

Deferred to the binding packages (accepted, not yet applied): B-CHROME-2/B-TRIGGER-1 action channel, B-OVERLAY-1..4,
B-SLIDES-1/2, B-THUMBS-1/2, B-TRIGGER-2/3, W0-SPIKES-2/3 → I-BIND/I-INPUT; D-CHROME-3/4, D-VIEWER-1 → D-SKIN;
D-VIEWER-3 → D-FIXTURES.


### 9.8 I-ARBITER (integrator)
- `view.rs`: `Measurements::{slides_rect, strip_rect}: Option<Rect>` (client coords) for hit-testing; `ItemMeasure`
  rect contract: `cx.layout` boxes **without** the track translate and zoom/pull transforms — `LightboxCore`
  adds the current `track_translate_x` to `zoom_host`/`media`/`morph_target` before machines read them.
- `arbiter.rs`: `WrapperRect { index, host, rect }` (+ `from_pose`), `hit_target(m, wrappers, has_stage, p)` with
  paint order controls → strip → slides (wrappers) → stage → Content itself, backdrop outside Content;
  `ArbiterHost` trait (recognisers + browser facts, implemented by `LightboxCore`); `Arbiter::{dispatch,
  pointer, touch, wheel, magnify, owner, active_pointers, reset}`. The arbiter emulates implicit capture,
  pull's `setPointerCapture`, native panning with `pointercancel` on claim, the native pinch guard, the morph
  guard's wheel-target latch (C-GUARD-2), View-Transition root hit-testing and the UI-404 click.
- Contract for I-BIND: the UI-404 scrim click is detected in core (`ArbiterHost::scrim_click` → close); the
  Content part's own scrim press must stop dispatching `Action::ContentScrimClick` once the binding feeds
  pointer input, or it closes twice (the Action stays for synthetic callers).

### 9.9 I-CORE (integrator)
- `zoom/engine.rs` (C-ZENGINE file, integrator change): `ZoomEngine::{session, gestures}` read accessors and
  `set_chrome_read_back(progress)` — Content's `--lightbox-zoom-progress` is shared by every slide's chrome binding,
  so the aggregate hands the DOM read-back (`zoom-chrome.ts:100-110`) to the active engine before `chrome()`.
- `LightboxCore` = `{ arbiter, core }`; `Core` implements `ArbiterHost`. Lifetimes follow the measured parts:
  Slides controller + scroller ⇔ `Measurements.slides`, zoom engine ⇔ `items[].zoom_host`, strip ⇔
  `Measurements.strip`, pull hook + placeholders ⇔ `RootView.mounted` (recreated on `RootOut::Unmounted`).
- Event loop as in §3.2 with these concrete slots: input/action = `set_frame_time(now)` on every pose player
  (C-SESSION-1 B) → Root timers + Slides watchdog due at `t` → dispatch → `flush_microtasks`. Frame = Root timers →
  pending Slides index commit → scroller steps (`Position`/`ScrollEnd` → controller) → Root rAF → zoom engines →
  Slides rAF → strip → pull → placeholders → skin → zoom chrome → `ViewState`. Pull wheel timers and recogniser
  timers fire inside their own `on_frame` (after the scroll steps) — see DEVIATIONS.md.
- Every machine output is applied synchronously until quiescent (`Core::pump`): `RootOut::IndexCommitted` detaches
  the old slide's recogniser, resets every engine and runs the Slides `activeIndex` layout effect once a geometry
  exists; Slides `AdoptIndex` → `set_active_index(Scroll)`; strip `Commit` → `set_active_index(source)` in the same
  dispatch; pull `RequestClose` → `set_open(false, Some(false))`, `SetCarouselScroll` → scroller.
- `RootFacts.content_animating` = Content's skin transition running, except after an internal (non-`set_config`)
  close: the Root sampled Content before the closed state committed (CLS-003, ICR C-ROOT-6).
- `navigate(i, source)` routes through a mounted strip (UI-005); `ViewState.items[].visible` uses
  `media::{item_distance, item_visible}` with `LightboxConfig.preload`; skin per §4.10 (`data-open` = `open`,
  insertion = `mounted` flipping on, `transition: none` while pulling, snap vars override the backdrop spec).

### 9.10 I-BIND (integrator)
- `LightboxState` owns the core from `new` (`for_test` drops it). Fields added: `lives`, `page_scroll` mirror,
  `InputClock`, `InputAdapter`, `deferred_at`/`framed_at` (the core `frame` runs once per clock value, deferred to
  the follow-up round while `tx.input_waiting()`), last-sent items/triggers/env/`Measurements` (sent only on change).
- `poll`: sync published pass → drain queued actions → (deferred) `frame` → effects (`Focus` → `tx.focus(key,
  visible ?? tx.focus_visible())`, `ScrollPageTo` → `tx.scroll_to_instant(keys::page())`, haptics none) → events →
  `Lives::publish`. Returns true when the view minus the Live-carried fields changed, or while a flight runs.
- `Measurements` assembly (`state.rs::assemble`): `cx.layout` boxes; slide/thumb `left` relative to the
  track; trigger `morph_rect` = layout − page scroll; `viewport` = `keys::page()` layout (always read by
  `Lb::begin`, ctx.rs change); `ImageState::Decoded` iff the registered `Pixels` have a non-zero size.
- Applied ICRs: B-CHROME-2/B-TRIGGER-1 (`LightboxState::dispatch(action, tx)`; `pending_actions` only without a
  core or for handle calls), B-OVERLAY-1/B-SLIDES-1/B-THUMBS-1/B-TRIGGER-3 (`live.rs` `Lives` + `Lb::lives()`;
  parts bind `live_opacity`/`live_offset`/`live_scale`, latched channels removed), B-OVERLAY-2
  (`Lb::{set_dialog_label, dialog_label}`), B-OVERLAY-3 (`LightboxState::{drag, wheel, magnify, key_preview, key}`;
  `OverlayInput` deleted), B-OVERLAY-4 (`LightboxState::page_wheel_guard`), B-SLIDES-2 (`ItemVisual.radii`),
  B-THUMBS-2 (`push_input`; thumbnails forward their captured drag to `LightboxState::drag`), B-TRIGGER-2
  (`TriggerGeometry` + `Lb::register_trigger_geometry`), W0-SPIKES-1/2/3 (`deferred_at`, `on_app_key`,
  `Lb::page_scroll_watch`), UI-404 contract of §9.8 (Content's scrim surface no longer dispatches
  `ContentScrimClick`).
- Keys: `key_preview` (Layer capture phase) sends every key to the core; returning true (core
  `preventDefault`) stops the target's `on_key` and Rune's modal dismiss. Tab is left to Rune's modal trap
  (Content `tab_index(-1)` + autofocus, B-OVERLAY test `layer_focuses_content_at_reveal_and_keeps_tab_containment_ui_202_foc_001`).
- `env.rs`: `has_gesture_events = false` everywhere (Chrome desktop reference); `low_end` from
  `navigator.{deviceMemory, hardwareConcurrency}` on wasm.

### 9.11 I-INPUT (integrator)
- `input.rs`: `pointer_kind(tx)` (S1 discriminator, also asks `tx.is_hovered(keys::content())` because the
  Content gesture surface is unkeyed); drag → pointer id 1 (+ touch counts), zero-travel Moves dropped;
  wheel `delta = −rune_delta`, `deltaMode` 0 (Rune converts lines at 40 pt), phases Contact/Momentum/Unknown;
  `MagnifyEvent{wheel}` → ctrl-wheel with the S8 inverses (notch detection native only); `MagnifyEvent`
  (trackpad) → Chromium synthetic ctrl-wheel `−100·ln(1+δ)` on every target (GES-633's Σ-vs-∏ question is moot:
  the WebKit `Magnify` path is not used, `Environment.has_gesture_events = false`); touch pinch → virtual
  pointers 2/3 (S2). `InputAdapter::on_key` returns `None` for modifier keys (`on_app_key` owns Control).
- `clock.rs`: `InputClock` per S3 (anchor = `Instant::now()` at each poll).

### 9.12 I-FLIGHT (integrator)
- `flight.rs`: `ramka/flight` = clip box at `FlightFrame.clip` with `corners`/`clip_corners` (circular
  `√(h·v)` per corner), children `ramka/flight-old`/`-new` at `FlightImage.rect` (clip-relative) and opacity;
  trigger endpoints draw the registered image `object-fit: cover` plus the decor at `content_scale`; item
  endpoints draw the media image (cover) or the placeholder. Rebuilt every frame while a flight runs, under
  `instant_changes()` + `Transition::none()` (S5).
- Shared-file changes needed to make the morph decide on a measured overlay: `Lb::finish(self, cx: &Cx<S>)`
  (ctx.rs; was `finish(self)`) reads keys first registered in the pass with `cx.layout`, so Rune re-runs the view
  in the same commit and the next poll measures them; `parts::item` computes ITM-002 visibility from
  `active_index`/`preload` for items the core has not registered yet (the overlay's mount pass), so the destination
  media exists in that first build; `LightboxState::poll` holds the core frame for the Rune frame in which the
  overlay mounted until its layout is measured (once per mount).

### 9.13 I-RAWINPUT (integrator)
- `raw_web.rs`: `install()` (lazily from the first wasm `poll`) adds passive `pointer*`/`wheel` listeners on
  `canvas[data-rune-canvas]` recording `pointerType`, `pointerId`, `timeStamp` into an `Rc<RefCell<RawTap>>`;
  `LightboxState::{drag, wheel}` take the Down kind and the event time from it (`performance.now()` anchored per
  poll). `raw_macos.rs` is a documented no-op (S10).

### 9.14 Demo end to end (integrator)
- `demo/src/app.rs`: `poll` runs `lb.poll` before `skin.poll` (D-SKIN-4); `on_key` forwards to
  `LightboxState::on_app_key` and the app enables `.modifier_keys()` (W0-SPIKES-2); `SCENES` (`pull`) for the
  snapshot lane; headless capture runs decode images up front.
- `page.rs`: `.on_scroll_offset(lb.page_scroll_watch())`, `.on_wheel(page_wheel_guard)`, `Lb::set_page_scroll_padding`.
- `gallery/viewer.rs`/`chrome.rs` consume the skin (`slides_layout`, `top_chrome(md)`, `bottom_chrome`,
  `strip_opacity`, `neighbour_dim`, `toggle_layout`) and `fixtures::item_meta` (D-SKIN-1, D-VIEWER-1/3,
  D-FIXTURES-1, D-CHROME-3/4); F-RTL-HANDLE overlay row (D-FIXTURES-4). `Skin::at_rest` (doc-hidden) for view tests.
- Binding changes found by the end-to-end run: `Root::set_triggers` is re-sent whenever a trigger's measured
  attachment changes (registration reads attachment; measure runs first); the close morph's "old root" is a
  **ghost**: after the core unmounts the overlay while a close View Transition runs, `LightboxState::view()`
  returns the last mounted view composed with the live morph/triggers, so the overlay stays on screen at
  `1 − r` (MOR-051) and the flight can render; overlay measurements are withheld from the core meanwhile.
- `LightboxState::queue_script` + `ScriptStep` (doc-hidden): timed synthetic touches/actions replayed by `poll`.
- Tests: `demo/tests/e2e.rs` (12). Snapshots: `docs/snaps/` (+ `render.sh`, README).

---

## Appendix A — Spec id → package

| Spec ids | Package |
|---|---|
| GES-001…012 | W0-SKEL (js) |
| GES-100…107 | C-GEOM |
| GES-110…130, 158 | C-SLIDES |
| GES-150…161 | C-SCROLLER (+ I-INPUT for 160/161 conversion) |
| GES-200…209, 641, 860 | I-ARBITER |
| GES-300…306, 700…713 | C-GMATH |
| GES-400…409 | C-POSE |
| GES-500…512 | C-SESSION |
| GES-600…640 | C-ZGEST |
| GES-750…760, 130c, 301…303 | C-ZENGINE |
| GES-800…860 | C-PULL (math: C-PULLMATH) |
| GES-900…903 | C-KEYS |
| GES-V1…V9 | L-LIVE, L-COMPARE |
| GEN, LIF-001…030, OPN, CLS-001…023, INT, EXT, LCK, FOC | C-ROOT (registry parts: C-REGISTRY) |
| IDX-001…009 | C-REGISTRY |
| STI-001…012 | C-STI (scheduling: C-ROOT) |
| MOR-001…072 | C-MORPHMATH (orchestration: C-ROOT; rendering: I-FLIGHT) |
| TRG-001…030 | B-TRIGGER (state: C-ROOT/C-REGISTRY) |
| ITM, MED, PLH | C-MEDIA (rendering: B-SLIDES) |
| VIR-001…010 | C-VIRTUAL |
| RTL-001…008 | C-GEOM, C-KEYS, B-OVERLAY |
| STY-001…040 | ViewState (W0) + owning machine |
| EMU-001…019 | L-LIVE, C-CSS, C-STI, C-GUARD |
| UI-001…006 | W0 (view.rs), I-CORE |
| UI-100…112 | C-KEYS, I-INPUT |
| UI-200…210 | C-KEYS (logic), B-OVERLAY (Rune) |
| UI-300…308 | B-* parts |
| UI-400…406 | B-CHROME, B-OVERLAY |
| UI-450…452 | B-CHROME |
| UI-500…515 | C-STRIP, C-GEOM, B-THUMBS |
| UI-600…630 | D-PAGE, D-CHROME, D-VIEWER, D-SKIN |
| UI-700…716, 790 | C-CSS, L-LIVE, D-* |
| UI-800…804 | B-*, D-FIXTURES |
| AT-*, H-* | T-*, T-HARNESS |

## Appendix B — ramka source file → package

| Source (`L/`) | Package |
|---|---|
| gesture-shared.ts | W0-SKEL |
| gesture-math.ts | C-GMATH |
| pull-math.ts | C-PULLMATH |
| use-pull-to-dismiss.ts, lightbox-pull-runtime.tsx | C-PULL |
| pose-controller.ts | C-POSE |
| zoom-session.ts | C-SESSION |
| use-zoom-gestures.ts | C-ZGEST |
| lightbox-zoom-runtime.tsx, lightbox-zoom.tsx, zoom-chrome.ts, lightbox-zoom-context.tsx, lightbox-zoom-in/out.tsx | C-ZENGINE (+ B-CHROME, B-SLIDES) |
| lightbox-slides-geometry.ts, lightbox-direction.ts, lightbox-thumbnail-strip-geometry.ts | C-GEOM |
| lightbox-slides.tsx, lightbox-slide.tsx | C-SLIDES, C-SCROLLER, B-SLIDES |
| lightbox-virtual-slides.tsx | C-VIRTUAL |
| lightbox-thumbnail-strip.tsx, -track.tsx, -context.tsx, lightbox-thumbnail(-group).tsx | C-STRIP, C-KEYS, B-THUMBS |
| lightbox-root.tsx, lightbox-store.ts, lightbox-context.tsx, lightbox-handle.ts | C-ROOT, C-REGISTRY, I-BIND |
| use-view-transition-morph.ts, lightbox-morph-runtime.ts, morph-target(-hide).ts | C-ROOT, C-MORPHMATH, B-TRIGGER |
| vt-composited-morph.ts, vt-timing.ts, vt-morph-radius.ts, vt-structural-styles.ts, vt-constants.ts | C-MORPHMATH |
| vt-input-guard.ts | C-GUARD |
| reveal-wait.ts, scroll-trigger.ts | C-STI, C-REGISTRY |
| use-content-keyboard.ts, lightbox-content.tsx (focus/guards) | C-KEYS, B-OVERLAY |
| lightbox-media.tsx, lightbox-placeholder.ts, lightbox-item.tsx | C-MEDIA, B-SLIDES |
| lightbox-trigger.tsx | B-TRIGGER, C-REGISTRY |
| lightbox-backdrop.tsx, lightbox-portal.tsx, lightbox-stage.tsx | B-OVERLAY, B-SLIDES |
| lightbox-close/previous/next/counter/caption.tsx | B-CHROME |
| haptics.ts | C-SESSION (event), I-BIND (platform) |
| lightbox-data-attributes.ts, lightbox-css-vars.ts, lightbox-state-attributes.ts | W0 (view.rs fields) |
| SKIP: ssr-*, use-server-paint.ts, lightbox-csp*, *style-sheets*, react-*, render/*, lazy loaders (*-loader.ts), schedule-warm-up.ts, is-firefox/android-blink, vt-name-isolation.ts, vt-capture-yield.ts (except EMU-019), use-native-pinch-guard.ts (→ GES-208 at host), use-touch-scroll-containment.ts, use-*-warning.ts | — |
