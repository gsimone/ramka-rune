# ICR C-POSE-1: no accessor for the default discrete duration (300 ms)

- Package: C-POSE
- File/symbol: crates/ramka-core/src/pose.rs :: `PoseController::new`
- Kind: add
- Why: `L/pose-controller.ts:187-189` exposes `getDefaultDiscreteDuration()`; C-SESSION calls it
  when baking a discrete zoom (`zoom-session.ts:266-276`, `durationMs: controller.getDefaultDiscreteDuration()`)
  and GES-401 fixes the value at 300 ms. `PoseController::new(min_zoom, reduced_motion)` has no
  argument for it and no getter is frozen, so a caller cannot read the controller's value.
- Proposed signature:
  ```rust
  /// L/pose-controller.ts:187-189 (GES-401 default 300 ms).
  pub fn get_default_discrete_duration(&self) -> f64;
  /// L/pose-controller.ts:151-160: optional override (default 300).
  pub fn set_default_discrete_duration(&mut self, ms: f64);
  ```
- Workaround in place: `new` hardcodes `DEFAULT_DISCRETE_DURATION = 300.0` (GES-401); C-SESSION should use
  its own 300 ms constant for `bakeDiscreteZoomPath` until this lands. Behaviour is identical as long as
  nobody overrides the duration (the TS default is also 300).
- Affected packages: C-SESSION (`startDiscreteZoom`), C-ZENGINE (construction options).

# ICR C-POSE-2: `onFinish` callbacks are not representable; synchronous finishes are ambiguous

- Package: C-POSE
- File/symbol: crates/ramka-core/src/pose.rs :: `SettleSpec`, `DiscreteSpec`, `PoseController::{settle, discrete}`
- Kind: add
- Why: ramka's `SettleSpec.onFinish`/`DiscreteSpec.onFinish` are invoked **synchronously** in the
  no-op and reduced-motion/zero-duration paths (POSE:335-348, :377-387, :451-457, :462-469, :525-533) and
  from WAAPI `onfinish` otherwise. C-SESSION depends on that for `whenZoomAnimationSettled`'s single-slot
  waiters and `syncPoseRefs(to)` (`zoom-session.ts:133-157, :266-286, :554-562`, GES-501). The frozen spec
  structs have no `on_finish` field and the bool returns conflate "no element", "no-op" and
  "finished synchronously" (`discrete` returns true for the reduced-motion/zero-duration synchronous
  finish, false for the no-op finish).
- Proposed signature (pick one; no closure in `Clone + Debug + PartialEq` spec types):
  ```rust
  /// Some = the finish already happened inside the call (TS onFinish ran synchronously).
  /// None = an animation is running (report it from on_frame) — or, when the bool is false and the
  /// phase stayed idle, the call was rejected.
  pub fn settle(&mut self, spec: SettleSpec) -> (bool, Option<PoseFinish>);
  pub fn discrete(&mut self, spec: DiscreteSpec) -> (bool, Option<PoseFinish>);
  // or keep the bools and add:
  pub fn is_attached(&self) -> bool;   // separates "rejected: no element" from "finished synchronously"
  ```
- Workaround in place: a running animation is `phase() == Settling` (settle) / `Discrete` (discrete) and is
  reported by `on_frame -> Some(PoseFinish)`. **Callers must treat `phase() != the started phase` right
  after the call as a synchronous finish and run their `onFinish` work immediately** (GES-407/408
  no-op, reduced-motion and 0 ms paths). The "no element" rejection is the one case ramka does *not*
  call `onFinish` for; the port cannot distinguish it from the no-op, so the binding must attach the
  controller before any gesture (which the zoom engine/runtime does).
- Affected packages: C-SESSION (`when_zoom_animation_settled`, `startDiscreteZoom`, `startPanPhysics`),
  C-ZENGINE (commit sync after reduced-motion steps).

# ICR C-POSE-3: `poseTransform` / `poseMatrix` / `getSnapshot` are missing from the frozen API

- Package: C-POSE
- File/symbol: crates/ramka-core/src/pose.rs :: (private) `pose_transform`, `pose_matrix`; `PoseSnapshot`
- Kind: add
- Why: `L/pose-controller.ts:64-78` exports `poseTransform` and `poseMatrix` (Appendix B.9 asserts their
  exact strings), and `:192-192` exposes `getSnapshot()` (the commit-store pose + phase + animatesZoom
  used by React chrome). The frozen `pose.rs` interface lists only `lerp_pose_matrix`/`live_pose_on_path`.
  The B.9 rows need the two strings, and an external consumer that wants "the committed snapshot, not the
  live write" currently has to approximate it from `get_pose`/`phase`/`animates_zoom` (which differ mid-settle).
- Proposed signature:
  ```rust
  pub fn pose_transform(p: Pose) -> String;   // "scale(z) translate(xpx, ypx)"
  pub fn pose_matrix(p: Pose) -> String;      // "matrix(z, 0, 0, z, z*x, z*y)"
  #[derive(Clone, Copy, Debug, Default, PartialEq)]
  pub struct PoseSnapshot { pub zoom: f64, pub offset_x: f64, pub offset_y: f64,
                            pub phase: PosePhase, pub animates_zoom: bool }
  pub fn snapshot(&self) -> PoseSnapshot;
  ```
- Workaround in place: `pose_transform`/`pose_matrix` are private helpers (used for the TS
  `from === to` string comparisons) and the B.9 string vector is asserted from the in-module tests; the
  commit snapshot is a private field updated by `notify_commit` and asserted from the tests. No other
  core package needs them today (B-SLIDES renders from `visual_pose`/`get_pose`).
- Affected packages: I-BIND (React-style snapshot for chrome), none otherwise.

# ICR C-POSE-4 (cross-package, not a pose bug): CLS-020 `origin` without an opening index

- Package: C-STI (owner of the fix); reported by C-POSE because it is the only failure in the
  `cargo test -p ramka-core` gate on this branch.
- File/symbol: crates/ramka-core/src/scroll_into_view.rs :: `resolve_trigger_index`
- Kind: change
- Why: `root::registry::tests::cls_020_origin_and_active_ignore_trigger_availability` fails
  (`Registry::close_target_index(MorphTo::Origin, 2, None, 3)` returns `usize::MAX` = `NO_TRIGGER_INDEX`,
  CLS-020 expects `0`). The reference Root's `openingTriggerIndexRef` is `React.useRef(0)` (R:842) and is
  only ever assigned a resolved item index (R:1459, R:1615), so the TS never returns `-1` here; the
  C-STI ICR's premise does not hold for the reference checkout.
- Proposed change: in `resolve_trigger_index`, `MorphTo::Origin` returns `opening_index.unwrap_or(0)`
  (`None` = the Root's `0` default). `NO_TRIGGER_INDEX` may stay exported. No signature change.
- Workaround in place: none possible from `pose.rs` / `pose_tests.rs`; files outside C-POSE were left
  untouched. All pose tests and `golden_pose` pass.
- Affected packages: C-STI, C-REGISTRY.

# ICR C-POSE-5 (O-ORACLE bug, not a pose bug): `live_pose_on_path` goldens drop `matrixInterp`

- Package: O-ORACLE (owner of the fix); reported by C-POSE.
- File/symbol: tools/oracle/gen.ts (the `pathCases` loop, ~:1029-1034) and the generated
  crates/ramka-core/tests/golden/pose.json.
- Kind: change
- Why: `golden_pose` fails 7 checks in 4 cases (#26, #31, #38, #55), all with `matrix_interp: true`. The
  loop builds `const info: any = { poses: c.poses, duration: c.duration }` (+ offsets) and never copies
  `c.matrixInterp`, so the reference `livePoseOnPath` runs the component lerp, while the JSON records
  `matrix_interp: true` and the Rust replay (correctly) runs `lerpPoseMatrix`. Case #26 is exactly
  ramka's own test "matrixInterp mid-zoom matches focal-stable matrix lerp (not component lerp)"
  (pose-controller.test.ts:374-387): it expects offsetX = -50/1.5 ≈ -33.333 and explicitly *not* -25,
  but the golden says -25. The port matches the TS and ramka's test.
- Proposed change: in gen.ts add `if (c.matrixInterp) info.matrixInterp = true;` (or
  `info.matrixInterp = c.matrixInterp`) next to the offsets line, then regenerate
  (`RAMKA_REF=… bun tools/oracle/gen.ts`). No Rust interface change.
- Workaround in place: none possible from `pose.rs`/`pose_tests.rs` without breaking TS fidelity;
  the in-module test `live_pose_on_path_matrix_interp_mid_zoom_matches_focal_stable_matrix_lerp` asserts
  the correct value.
- Affected packages: O-ORACLE.
