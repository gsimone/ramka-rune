# ICR C-SESSION-1: WAAPI animation start time is one frame early in the port's model

- Package: C-SESSION (reported by; the change belongs to C-POSE / I-CORE)
- File/symbol: crates/ramka-core/src/pose.rs :: `PoseController::{settle, discrete}` (`start_ms: self.frame_time`)
- Kind: change
- Why: In a browser, an `el.animate()` created between frames resolves its `startTime` on the **next**
  animation frame, so the first rendered frame samples `currentTime = 0`. In the port, a command dispatched
  between frames runs with `frame_time` = the **last** processed frame's `now` (PLAN §9.2: handlers pass the
  last processed frame number), and `settle`/`discrete` store that as `start_ms`. At the next
  `on_frame(fc)` the sampled time is therefore the frame interval (~16.7 ms), not 0: a 300 ms discrete zoom
  lands one frame early and every first-frame sample (`getLiveAnimatedZoom`, `visual_pose`, the
  `zoomChanges` chrome sample, a mid-flight retarget's carried `vZoom`) is ~1 frame ahead of ramka
  (GES-409, GES-505/507/510).
- Proposed signature (no signature change; pick one):
  ```rust
  // Option A (C-POSE): pin a between-frames start to the first frame that samples the animation
  // (store `start_ms: Option<Ms>`, resolve it in `on_frame`), so the first sample is t = 0.
  // Option B (I-CORE, preferred — matches HTML: input handlers run before the frame's rAF): call
  // `set_frame_time(now)` on every player at the start of the frame's *input phase* (now is already
  // known from `tx.clock()` in the poll), before dispatching that poll's inputs, so the animation
  // created by an input is sampled at t = 0 by the same frame's `frame(now)`.
  ```
- Workaround in place: none possible from `zoom::session.rs` (it must not own the controller's clock). My
  package passes the `FrameClock` straight through and its own tests set `set_frame_time` explicitly
  (which is also how ramka's tests drive the fake animation's `currentTime`), so C-SESSION's numbers are
  unaffected; only frame-for-frame playback against ramka would show the 1-frame lead.
- Affected packages: C-POSE (owner of the fix), I-CORE (if option B), C-ZENGINE, C-ZGEST, L-COMPARE
  (frame alignment of GES-V2/V8 tracks). Severity: cosmetic on a 60 Hz clock, but it shifts every
  discrete-zoom finish by one frame — worth a decision before sign-off.

# ICR C-SESSION-2: gate blockers outside this package (`root::registry` cls_020, `golden_pose`)

- Package: C-SESSION (reported by; the failure is in C-REGISTRY / C-STI)
- File/symbol: crates/ramka-core/src/root/registry_tests.rs:609 (test), code in
  `root/registry.rs::close_target_index` / `scroll_into_view.rs::resolve_trigger_index`
- Kind: change
- Why: `cargo test -p ramka-core` (the package gate) has two failures, both pre-existing at HEAD
  `b9648bc` and unrelated to this package (the zoom/session and golden zoom_session suites are green):

  1. the lib test
  ```
  root::registry::tests::cls_020_origin_and_active_ignore_trigger_availability
  Registry::close_target_index: left 18446744073709551615 (NO_TRIGGER_INDEX), right 0
  ```
  — the same defect described in `docs/icr/C-POSE.md` ICR C-POSE-4: for `MorphTo::Origin` with no
  opening index the root's `openingTriggerIndexRef` defaults to 0 (L/lightbox-root.tsx:842) and is only
  ever assigned a resolved index (R:1459, R:1615), so `resolve_trigger_index` must return
  `opening_index.unwrap_or(0)`, not `NO_TRIGGER_INDEX`. Exact patch for the C-STI owner:
  ```rust
  // crates/ramka-core/src/scroll_into_view.rs:115-118
  if morph_to == MorphTo::Origin {
      return opening_index.unwrap_or(0);
  }
  ```
  C-STI's own pin at `scroll_into_view_tests.rs:93-97` (`Origin` + `None` -> `NO_TRIGGER_INDEX`,
  `assert_ne!(NO_TRIGGER_INDEX, 0)`) encodes the same wrong premise and must change with it; the
  reference has no `None` path (`openingIndex: number`).

  2. the integration test `golden_pose` (7 of 64 cases), the O-ORACLE defect of `docs/icr/C-POSE.md`
  ICR C-POSE-5: `tools/oracle/gen.ts` drops `matrixInterp` from `live_pose_on_path` goldens, so the JSON
  records the TS's component lerp while the Rust replay correctly runs `lerpPoseMatrix`
  (e.g. #26 expected −25, got −100/3). Regenerating with `info.matrixInterp = c.matrixInterp` fixes it.
  Not fixable from `zoom/session.rs`; `crates/ramka-core/tests/golden/pose.json` + `tools/oracle` are
  O-ORACLE's files.
- Proposed signature: none (behaviour only). `Registry::close_target_index(MorphTo::Origin, 2, None, 3)`
  must return `0`.
- Workaround in place: impossible from C-SESSION's files (`zoom/session.rs`, `zoom/session_tests.rs`).
  I did not edit `root/registry.rs`, `root/registry_tests.rs`, `scroll_into_view.rs`, `tools/oracle/**`
  or `tests/golden/**` (none owned). With those two excluded the gate is green:
  lib tests 692 passed / 0 failed / 7 ignored (the 7 are other packages' W0 placeholders; C-SESSION has
  none), and the golden runner passes every module including `golden_zoom_session` (9 scenarios, all
  samples) — only `golden_pose` fails, as above.
- Affected packages: C-REGISTRY, C-STI (owner of `resolve_trigger_index`); O-ORACLE (owner of
  `gen.ts`/`pose.json`).

# Notes — no interface change requested (recorded for the integrator)

- **deps mapping.** `ZoomSessionDeps` (frozen) carries `min_zoom`, `max_zoom`, `reduced_motion`,
  `layout`; the TS `ZoomSessionDeps` fields map as: `measureStageLayout()` -> `layout` (`None` = TS
  `null`), `measurePanGeometry(z)` -> `pan_offset_range` over that layout exactly as
  `lightbox-zoom-runtime.tsx:218-235` does, `clampOffsets` -> `clamp_offset_to_viewport` over the same
  rects (`{0,0}` when no layout), `isDragging` -> `ZoomSession::dragging`, `setDraggingUi` ->
  `SessionEvent::Dragging(bool)` (emitted on every `set_dragging` call, like the TS setter),
  `invalidateLayoutCache` -> the binding's own cache (the deps layout is already the frame-scoped
  snapshot), `zoomStep` -> the explicit `step` argument of `zoom_in`/`zoom_out` (PLAN §9.3: TS
  optional/default parameters become explicit arguments; C-ZENGINE must pass `ZoomProps::zoom_step`,
  GES-300 = 2).
- **Synchronous finishes** follow ICR C-POSE-2's workaround: a `discrete` call whose phase is not
  `Discrete` afterwards ran ramka's `onFinish` inline, so the single-slot waiter is flushed right there.
- **Controller attachment.** `ZoomSession::new` attaches its `PoseController` immediately (ramka's runtime
  attaches the wrapper in a layout effect on mount, before any input can reach the session, so no reachable
  state differs). Without that, `settle`/`discrete` would silently no-op for every caller that does not
  know to call `controller_mut().set_attached(true)` — which is also what the O-ORACLE golden runner
  (`tests/golden.rs::run_zoom_scenario`) assumes when it compares against the TS vectors. Callers that
  model an unmounted wrapper can still `set_attached(false)`; the one case ramka does not flush for
  ("no element") then stays indistinguishable from the no-op, as ICR C-POSE-2 notes.
- **Default discrete duration** is the GES-401 constant 300 ms (`DEFAULT_DISCRETE_DURATION` in
  `zoom/session.rs`), per ICR C-POSE-1's workaround; switch to
  `controller.get_default_discrete_duration()` when that ICR lands.
- **Frame request from a command.** `start_zoom_snap` is called between frames and the frozen signature
  has no `FrameClock`; the session requests the rAF against the last frame it saw in `on_frame` (PLAN §9.2
  "handlers pass the last processed frame number"), so the first tick runs in the next frame.
