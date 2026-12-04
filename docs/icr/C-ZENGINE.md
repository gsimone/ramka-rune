# ICR C-ZENGINE-1: no accessor for the committed pose snapshot (extends C-POSE-3)

- Package: C-ZENGINE (the change belongs to C-POSE; C-POSE-3 already asks for most of it)
- File/symbol: crates/ramka-core/src/pose.rs :: `PoseController` (commit store, `L/pose-controller.ts:19-24, :192, :589-596`)
- Kind: add
- Why: three things this package ports read `controller.getSnapshot()`, i.e. the pose **as of the last
  commit**, which is neither `get_pose()` (live sample while settling, `:174-180`) nor the pose after a
  pan-only write (`setPose` without a zoom change moves the pose without committing, `:273-298`):
  1. GES-750 `state()` — `zoom`, `offset_x`, `offset_y`, and the `canZoomIn/canZoomOut` gates that UI-402 /
     GES-754 wire to the ZoomIn/ZoomOut buttons and UI-105 to the arrow keys;
  2. GES-752 `chrome()` — `committedProgress` and the "binding is re-created on every committed zoom change"
     rule (`L/lightbox-zoom-runtime.tsx:298-308`), which resets `holdZoomed`;
  3. GES-750 `onZoomChange(zoom)` — fires on every committed zoom **value** change, not on pan frames.
- Proposed signature (exactly C-POSE-3's, repeated here because C-ZENGINE needs the pose, not only the zoom):
  ```rust
  #[derive(Clone, Copy, Debug, Default, PartialEq)]
  pub struct PoseSnapshot { pub zoom: f64, pub offset_x: f64, pub offset_y: f64,
                            pub phase: PosePhase, pub animates_zoom: bool }
  pub fn snapshot(&self) -> PoseSnapshot;
  ```
  A smaller `pub fn snapshot_pose(&self) -> Pose` would be enough for this package.
- Workaround in place: `ZoomEngine` keeps `committed: Pose`, refreshed by `sync_committed()` (drains
  `take_notify()` at every `&mut` entry, `on_frame` and `chrome`) plus phase rules that reproduce the TS
  commit points (`docs` in `zoom/engine.rs::committed_pose`):
  - `Discrete` → `get_pose()`: the stored pose *is* the committed target of the tween (`discrete()`
    commits it before the visual notify, `:426-534`), so `canZoomIn/Out` flip at the animation's start;
  - `Settling` → the mirror: a settle's commit is deferred to its finish (`:313-419`);
  - `Idle`/`Tracking` → the live pose **iff** the live zoom differs from the mirror (only a zoom-changing
    `setPose` commits, and it commits the whole pose), else the mirror.
  Residual error, all inside one task (before the next frame ≤16.7 ms): a commit immediately followed by a
  pan-only write in the same task reports the panned offsets instead of the commit's, and an explicit
  `commitPose()` whose zoom did not change is picked up at the next frame instead of immediately. Every
  spec-level observable (buttons, `data-zoom`, chrome hold/progress, `onZoomChange` cadence and value) is
  exact, and `zoom::engine`'s tests assert them.
- Affected packages: I-CORE (`LightboxEvent::ZoomChange`, ViewState assembly), I-BIND. Severity: low; gone
  entirely once C-POSE-3 lands.

# ICR C-ZENGINE-2 (note, no interface change): the recogniser is created on first `split()`

- Package: C-ZENGINE
- File/symbol: crates/ramka-core/src/zoom/engine.rs :: `ZoomEngine::{new, split}`
- Kind: change (an implementation detail C-ZENGINE can revert once C-ZGEST lands)
- Why: ramka mounts `useZoomGestures(...)` with the engine (`L/lightbox-zoom-runtime.tsx:324-341`), so
  `ZoomEngine::new` would construct a `ZoomGestures`. At HEAD `zoom/gestures.rs` is still W0's stub, whose
  `new()` is `todo!("C-ZGEST")`; constructing it in `new()` panics for every engine test, so the engine
  field is `Option<ZoomGestures>` and `split()` creates it on first use.
- Why that is exact today: a fresh recogniser has no armed timer and no pointer state, and every entry
  point that can reach it goes through `split()` (pointer/wheel/magnify dispatch). `SessionEvent::RunDeferred`
  jobs are only ever queued by the recogniser (`whenZoomAnimationSettled`), so it exists whenever one
  arrives; the engine forwards them to it.
- Requested after the C-ZGEST merge: re-open C-ZENGINE for a one-line change (`gestures: ZoomGestures`,
  `new` constructs it, `split` just borrows). No behaviour change either way; keeping it lazy is fine.
- Affected packages: none.

# Notes for the integrator (no interface change requested)

- **Output channel.** The frozen `ZoomEngine` has no `take_events()`, so `EngineEvent`s are produced by
  `on_frame()` only: `Haptic` from the session, and `ZoomChange(committed zoom)` on the first frame
  (GES-750's mount value) and after every committed zoom value change. I-CORE should drain the returned
  `Vec` after `engine.on_frame(...)`. The TS calls `onZoomChange` from a React effect, i.e. also after a
  commit that happened between frames — the port reports it in the following frame.
- **`chrome()` cadence.** Call `engine.chrome(true)` once per frame for the active slide (ramka's
  visual-notification + rAF `tick()` loop, `zoom-chrome.ts:104-150`) after `on_frame`, and `chrome(false)` for
  the others; `ChromeOut` = "changed this frame", so I-CORE applies `Some` only and keeps `None` untouched
  (`zoomed` → `data-zoomed` on Content, `progress` → `--lightbox-zoom-progress`; `Some(None)` removes the var).
  The "read the var back from the DOM" quirk (`zoom-chrome.ts:100-110`) is emulated as "the value we last
  applied"; the only way ramka's read-back matters is a Content re-render wiping the inline var, which the
  binding's ViewState publishing makes impossible.
- **Active bridge (GES-753).** The engine exposes the published slice as data: `state().can_zoom_in/can_zoom_out`,
  `props().keyboard_pan_distance`, `session_mut()` (`zoom_in`/`zoom_out`/`reset`/`pan_by`), and
  `session_mut().get_zoom()` for `getZoom` (live during a settle, target during a discrete tween, GES-404).
  The publish/unpublish bookkeeping ("unpublishes only if it is still the published one") is I-CORE's, keyed
  on the active index — the engine is per slide and stateless about it.
- **`ZoomSessionDeps` mapping** (see also ICR C-SESSION-1): `measureStageLayout()` → `layout` (always `Some`:
  the host element exists while the Zoom part is mounted, and an unmeasured host is 0×0), `minZoom`/`maxZoom`/
  `reducedMotion` → the fields, `zoomStep` → the explicit `step` argument C-ZENGINE passes from
  `props().zoom_step`.
- **Where `reset on active index change` lives**: the TS effect (`:285-289`) runs for every mounted engine and
  depends on the active index value only, so `on_active_index_change(active)` resets unconditionally
  (`dispose` → `replacePose({minZoom,0,0})` → `setImageDimensions(null)`); the argument is informational.
  I-CORE must call it on **every** engine when the index changes, and only then (there is no reset on close,
  GES-755).
- **`ZoomMeasure::content` / `image_changed`** now have their contract spelled out in `zoom/engine.rs`'s module
  docs: `content` is the binding-resolved `[data-ramka-media]` → `img` layout size (GES-302; the host-rect
  fallback is applied in core), and `image_changed` must be set for the passes on which ramka's `detect()`
  would run (mount, `img` load, wrapper child-list mutation, active-index change) — not merely when `src`
  changed, otherwise the GES-301 auto-maxZoom ratio never becomes reachable.

# Gate fix applied to O-ORACLE (pre-existing defect at HEAD `1431524`)

The gate was red only on the integration test `golden_pose`: 7 of 64 cases (`live_pose_on_path` #26, #31,
#38, #55) expected the TS's component lerp while the Rust replay correctly runs `lerpPoseMatrix` — the
O-ORACLE defect of `docs/icr/C-POSE.md` ICR C-POSE-5 (`tools/oracle/gen.ts` built its `info` without
`matrixInterp`, so `crates/ramka-core/tests/golden/pose.json` recorded the wrong expectation; ramka's own
test `matrixInterp mid-zoom matches focal-stable matrix lerp` expects `-50/1.5`). It failed identically
before any C-ZENGINE edit.

Because the gate must be green and no in-package workaround exists, I applied exactly the fix proposed in
ICR C-POSE-5, touching only O-ORACLE's two artifacts (no C-ZENGINE interface change):

- `tools/oracle/gen.ts` (`pathCases` loop, `gen.ts:1029-1034`): added `info.matrixInterp = c.matrixInterp;`
  before `pc.livePoseOnPath(info, c.time)`.
- Regenerated with `RAMKA_REF=<repo>/reference/ramka bun tools/oracle/gen.ts` (deterministic: an unmodified
  run reproduces every golden byte-for-byte; the fix changes only `pose.json`, 5 expectations).

The `pose.json` diff touches 6 of the 64 cases: #26 (`-25` → `-33.333333333333336`), #31, #38 and #55
gain the focal-stable offsets, and #36 / #43 change only in the last digits (matrix and component lerp
agree to within a few ulps there). C-POSE's
`live_pose_on_path_matrix_interp_mid_zoom_matches_focal_stable_matrix_lerp` already asserts the corrected
value; the Rust `live_pose_on_path` in `pose.rs` was already right and is unchanged.

Gate after the fix: lib tests 834 passed / 0 failed / 4 ignored (other packages' W0 placeholders; C-ZENGINE
has none) and all 13 golden modules pass. No C-ZENGINE behaviour changed; `zoom/engine.rs` and
`zoom/engine_tests.rs` are untouched by this fix.
