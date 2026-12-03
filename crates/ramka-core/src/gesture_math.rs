//! Port of `L/gesture-math.ts` (all exports, constants and deprecated functions): rubber band / elastic
//! clamps, pan ranges, focal and pinch zoom math, two-finger intent, momentum velocity, the pan
//! physics integrator, and the settle / discrete-zoom path bakes.
//!
//! Spec: GES-300…306, GES-700, 701, 705, 710…713, Appendix A, B.2…B.8. Owner: **C-GMATH**.
//! `clamp`, `distance`, `round` are re-exported from [`crate::js`] (L/gesture-math.ts:17-18).
//!
//! Conventions: offsets are pre-zoom content px; velocities are offset-space px/s; `dt` is seconds
//! (as in the TS); durations are ms. Optional TS parameters with defaults are explicit arguments here
//! (pass the `*_DEFAULT`/constant shown in the doc).

use crate::types::{Axis, Point};

pub use crate::js::{clamp, distance, round_to as round};

/// Re-export of the shared gesture axis (L/gesture-math.ts:17).
pub type GestureAxis = Axis;

/// L/gesture-math.ts:25
pub const ELASTIC_FACTOR: f64 = 0.2;
/// L/gesture-math.ts:34
pub const RUBBER_BAND_CONSTANT: f64 = 0.28;
/// L/gesture-math.ts:41
pub const RUBBER_BAND_DIMENSION_FACTOR: f64 = 0.16;
/// L/gesture-math.ts:47
pub const RUBBER_BAND_DIMENSION_FACTOR_MOUSE: f64 = 0.09;
/// L/gesture-math.ts:136
pub const ZOOM_SNAPBACK_HAPTIC_MIN_OVERSHOOT: f64 = 0.01;
/// L/gesture-math.ts:396
pub const PINCH_ENGAGE_SPREAD: f64 = 10.0;
/// L/gesture-math.ts:399
pub const PINCH_ENGAGE_SPREAD_PAN: f64 = 28.0;
/// L/gesture-math.ts:402
pub const PINCH_ENGAGE_SPREAD_PAN_RATIO: f64 = 0.14;
/// L/gesture-math.ts:405
pub const PINCH_PAN_ALIGNMENT: f64 = 0.6;
/// L/gesture-math.ts:408
pub const PINCH_ALIGNMENT_MIN_TRAVEL: f64 = 10.0;
/// L/gesture-math.ts:411
pub const PINCH_PAN_TRAVEL: f64 = 14.0;
/// L/gesture-math.ts:414
pub const PINCH_PAN_DOMINANCE: f64 = 1.35;
/// L/gesture-math.ts:566 (s⁻¹)
pub const PAN_PHYSICS_FRICTION: f64 = 3.2;
/// L/gesture-math.ts:579 (s⁻¹)
pub const KEYBOARD_PAN_FRICTION: f64 = 5.0;
/// L/gesture-math.ts:590-593
pub const PAN_PHYSICS_SPRING_MOUSE: PanPhysicsSpring = PanPhysicsSpring {
    stiffness: 480.0,
    damping: 44.0,
};
/// L/gesture-math.ts:596-599
pub const PAN_PHYSICS_SPRING_TOUCH: PanPhysicsSpring = PanPhysicsSpring {
    stiffness: 210.0,
    damping: 30.0,
};
/// L/gesture-math.ts:615-618
pub const ZOOM_SNAP_SPRING: PanPhysicsSpring = PanPhysicsSpring {
    stiffness: 600.0,
    damping: 49.0,
};
/// L/gesture-math.ts:635
pub const ZOOM_SNAP_STOP_SPEED: f64 = 0.08;
/// L/gesture-math.ts:637
pub const ZOOM_SNAP_STOP_DISTANCE: f64 = 0.001;
/// L/gesture-math.ts:655 (seconds)
pub const SETTLE_BAKE_DT: f64 = 1.0 / 60.0;
/// L/gesture-math.ts:657 (private in TS)
pub const SETTLE_BAKE_MAX_FRAMES: usize = 720;
/// L/gesture-math.ts:668 (private in TS)
pub const SETTLE_BAKE_MAX_KEYFRAMES: usize = 64;
/// L/gesture-math.ts:897
pub const DISCRETE_ZOOM_EASE: crate::easing::CubicBezier = crate::easing::EASE_IN_OUT;
/// L/gesture-math.ts:899
pub const DISCRETE_ZOOM_BAKE_SAMPLES: usize = 32;
/// L/gesture-math.ts:904
pub const DISCRETE_ZOOM_MAX_CARRY_TANGENT: f64 = 4.0;
/// L/gesture-math.ts:906 (private in TS)
pub const DISCRETE_ZOOM_MIN_CARRY_TANGENT: f64 = 0.02;
/// L/gesture-math.ts:1010
pub const PAN_PHYSICS_STIFFNESS: f64 = PAN_PHYSICS_SPRING_MOUSE.stiffness;
/// L/gesture-math.ts:1012
pub const PAN_PHYSICS_DAMPING: f64 = PAN_PHYSICS_SPRING_MOUSE.damping;
/// L/gesture-math.ts:1014 (px/s)
pub const PAN_PHYSICS_STOP_SPEED: f64 = 12.0;
/// L/gesture-math.ts:1020 (px)
pub const PAN_PHYSICS_STOP_DISTANCE: f64 = 0.08;

/// `{ min, max, overflows }` pan range on one axis (also `SettleAxisGeometry`, L/gesture-math.ts:676).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AxisRange {
    pub min: f64,
    pub max: f64,
    pub overflows: bool,
}

/// `SettleAxisGeometry` (L/gesture-math.ts:676-680).
pub type SettleAxisGeometry = AxisRange;

/// `{ min, max }` ranges passed to `projectFocalZoom` / `stepPanPhysics2D`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MinMax {
    pub min: f64,
    pub max: f64,
}

/// `RectLike` (L/gesture-math.ts:237-244), client px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RectLike {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub width: f64,
    pub height: f64,
}

impl From<crate::types::Rect> for RectLike {
    fn from(r: crate::types::Rect) -> Self {
        RectLike {
            left: r.left,
            top: r.top,
            right: r.right(),
            bottom: r.bottom(),
            width: r.width,
            height: r.height,
        }
    }
}

/// Return of `clampOffsetToViewport` (L/gesture-math.ts:256).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClampedOffset {
    pub x: f64,
    pub y: f64,
    pub overflows_x: bool,
    pub overflows_y: bool,
}

/// Return of `projectFocalZoom` (L/gesture-math.ts:362).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProjectedZoom {
    pub zoom: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

/// Return of `pinchMotionComponents` (L/gesture-math.ts:452).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PinchMotion {
    pub spread: f64,
    pub pan: f64,
}

/// `ResolvePinchZoomInput` (L/gesture-math.ts:484-492).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResolvePinchZoomInput {
    pub initial_zoom: f64,
    /// Distance baseline — the contact span, or the slop-adjusted span after engage.
    pub initial_distance: f64,
    pub current_distance: f64,
    pub engaged: bool,
    pub alignment: Option<f64>,
    pub pan_travel: f64,
}

/// `ResolvedPinchZoom` (L/gesture-math.ts:494-498).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResolvedPinchZoom {
    pub zoom: f64,
    pub engaged: bool,
    pub baseline_distance: f64,
}

/// `MomentumSample` (L/gesture-math.ts:553-557): client px + ms timestamp.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MomentumSample {
    pub x: f64,
    pub y: f64,
    pub t: f64,
}

/// `MomentumVelocity` (L/gesture-math.ts:559-563): offset-space px/s (already divided by zoom).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MomentumVelocity {
    pub vx: f64,
    pub vy: f64,
}

/// `PanPhysicsSpring` (L/gesture-math.ts:581-584).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanPhysicsSpring {
    pub stiffness: f64,
    pub damping: f64,
}

/// `SettlePose` (L/gesture-math.ts:670-674). Same shape as [`crate::types::Pose`].
pub type SettlePose = crate::types::Pose;

/// `BakeSettleInput` (L/gesture-math.ts:682-711). Callbacks are borrowed closures (pure math over
/// cached layout rects).
pub struct BakeSettleInput<'a> {
    pub zoom: f64,
    pub min_zoom: f64,
    pub max_zoom: f64,
    /// Zoom-axis velocity carried from an interrupted live snap (zoom units/s). `None` ⇒ seed velocity.
    pub vz: Option<f64>,
    pub offset_x: f64,
    pub offset_y: f64,
    /// Release velocities, offset-space px/s.
    pub vx: f64,
    pub vy: f64,
    pub pan_spring: PanPhysicsSpring,
    /// Coast friction for the pan axes (`None` ⇒ `PAN_PHYSICS_FRICTION`).
    pub pan_friction: Option<f64>,
    /// `geometryAt(zoom) -> { x, y } | null`.
    pub geometry_at: &'a dyn Fn(f64) -> Option<(AxisRange, AxisRange)>,
    /// `restOffsetsAt(zoom, x, y) -> { x, y }`.
    pub rest_offsets_at: &'a dyn Fn(f64, f64, f64) -> Point,
    /// Last pinch/wheel focal (px from stage centre). `None` = absent (`??` semantics; 0 is valid).
    pub focal_x: Option<f64>,
    pub focal_y: Option<f64>,
}

/// `BakedSettle` (L/gesture-math.ts:713-727).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BakedSettle {
    /// Intermediate poses (final rest pose excluded), ≤ `SETTLE_BAKE_MAX_KEYFRAMES`.
    pub path: Vec<SettlePose>,
    /// Fractional keyframe time (0..1, exclusive) per pose, 1:1 with `path`.
    pub offsets: Vec<f64>,
    /// Total trajectory duration, ms.
    pub duration_ms: f64,
    pub zoom: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

/// `BakeDiscreteZoomInput` (L/gesture-math.ts:908-918).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BakeDiscreteZoomInput {
    pub from: SettlePose,
    pub to: SettlePose,
    /// Zoom velocity carried from an interrupted animation (zoom units/s). `None`/0 from rest.
    pub v_zoom: Option<f64>,
    /// Curve duration, ms.
    pub duration_ms: f64,
}

/// `BakedDiscreteZoom` (L/gesture-math.ts:920-927).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BakedDiscreteZoom {
    pub path: Vec<SettlePose>,
    pub offsets: Vec<f64>,
    pub duration_ms: f64,
}

/// `PanPhysicsAxisInput` (L/gesture-math.ts:1067-1074).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PanPhysicsAxisInput {
    pub position: f64,
    pub velocity: f64,
    pub min: f64,
    pub max: f64,
    /// When false, axis won't coast — only spring back if past rest.
    pub can_coast: bool,
}

/// `PanPhysicsAxisResult` (L/gesture-math.ts:1076-1080).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PanPhysicsAxisResult {
    pub position: f64,
    pub velocity: f64,
    pub settled: bool,
}

/// `PanPhysicsState` (L/gesture-math.ts:1145-1150) plus the `settled` flag of `stepPanPhysics2D`'s return.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PanPhysicsState {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub settled: bool,
}

/// L/gesture-math.ts:53-67. `factor` default `RUBBER_BAND_DIMENSION_FACTOR`.
pub fn rubber_band_pan_dimension(viewport_px: f64, zoom: f64, factor: f64) -> f64 {
    let _ = (viewport_px, zoom, factor);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:69-81. `constant` default `RUBBER_BAND_CONSTANT`. GES-701, B.2.
pub fn rubber_band_distance(overscroll: f64, dimension: f64, constant: f64) -> f64 {
    let _ = (overscroll, dimension, constant);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:83-98. B.2.
pub fn rubber_band_clamp(value: f64, min: f64, max: f64, dimension: f64, constant: f64) -> f64 {
    let _ = (value, min, max, dimension, constant);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:100-109. `factor` default `ELASTIC_FACTOR`. B.2.
pub fn elastic_clamp(value: f64, min: f64, max: f64, factor: f64) -> f64 {
    let _ = (value, min, max, factor);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:111-134. B.2.
pub fn invert_elastic_clamp(displayed: f64, min: f64, max: f64, factor: f64) -> f64 {
    let _ = (displayed, min, max, factor);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:144-155. B.2.
pub fn is_perceptible_zoom_snapback(zoom: f64, min_zoom: f64, max_zoom: f64) -> bool {
    let _ = (zoom, min_zoom, max_zoom);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:157-166 (deprecated in TS; ported anyway).
pub fn elastic_clamp_symmetric(value: f64, max: f64, factor: f64) -> f64 {
    let _ = (value, max, factor);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:168-187 (deprecated). B.3.
pub fn max_pan_offset(content_size: f64, container_size: f64, zoom: f64) -> f64 {
    let _ = (content_size, container_size, zoom);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:189-218. `min_zoom` default 1. GES-302, B.3.
pub fn pan_offset_range(
    content_size: f64,
    zoom: f64,
    viewport_start: f64,
    viewport_end: f64,
    stage_center: f64,
    min_zoom: f64,
) -> AxisRange {
    let _ = (
        content_size,
        zoom,
        viewport_start,
        viewport_end,
        stage_center,
        min_zoom,
    );
    todo!("C-GMATH")
}

/// L/gesture-math.ts:220-235 (deprecated). Returns `{ x, y }` as a [`Point`].
pub fn clamp_offset(
    offset_x: f64,
    offset_y: f64,
    content_w: f64,
    content_h: f64,
    container_w: f64,
    container_h: f64,
    zoom: f64,
) -> Point {
    let _ = (
        offset_x,
        offset_y,
        content_w,
        content_h,
        container_w,
        container_h,
        zoom,
    );
    todo!("C-GMATH")
}

/// L/gesture-math.ts:247-284. `min_zoom` default 1. GES-302, B.3.
#[allow(clippy::too_many_arguments)]
pub fn clamp_offset_to_viewport(
    offset_x: f64,
    offset_y: f64,
    content_w: f64,
    content_h: f64,
    zoom: f64,
    viewport: RectLike,
    stage: RectLike,
    min_zoom: f64,
) -> ClampedOffset {
    let _ = (
        offset_x, offset_y, content_w, content_h, zoom, viewport, stage, min_zoom,
    );
    todo!("C-GMATH")
}

/// L/gesture-math.ts:286-293. B.4.
pub fn scale_zoom(value: f64, delta: f64, factor: f64) -> f64 {
    let _ = (value, delta, factor);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:295-302. GES-634.
pub fn is_trackpad_pinch_wheel(ctrl_key: bool, physical_ctrl_held: bool) -> bool {
    let _ = (ctrl_key, physical_ctrl_held);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:304-324. GES-301, B.4.
pub fn compute_max_zoom(
    image_w: f64,
    image_h: f64,
    container_w: f64,
    container_h: f64,
    min_zoom: f64,
    fallback: f64,
) -> f64 {
    let _ = (
        image_w,
        image_h,
        container_w,
        container_h,
        min_zoom,
        fallback,
    );
    todo!("C-GMATH")
}

/// L/gesture-math.ts:326-339. B.4.
pub fn pinch_pan_offset(
    origin_offset: f64,
    origin_focal: f64,
    origin_zoom: f64,
    current_focal: f64,
    current_zoom: f64,
) -> f64 {
    let _ = (
        origin_offset,
        origin_focal,
        origin_zoom,
        current_focal,
        current_zoom,
    );
    todo!("C-GMATH")
}

/// L/gesture-math.ts:341-351. B.4.
pub fn focal_offset(current_offset: f64, focal: f64, from_zoom: f64, to_zoom: f64) -> f64 {
    let _ = (current_offset, focal, from_zoom, to_zoom);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:353-380. B.4.
#[allow(clippy::too_many_arguments)]
pub fn project_focal_zoom(
    current_zoom: f64,
    current_offset_x: f64,
    current_offset_y: f64,
    target_zoom: f64,
    focal_x: f64,
    focal_y: f64,
    range_x: MinMax,
    range_y: MinMax,
) -> ProjectedZoom {
    let _ = (
        current_zoom,
        current_offset_x,
        current_offset_y,
        target_zoom,
        focal_x,
        focal_y,
        range_x,
        range_y,
    );
    todo!("C-GMATH")
}

/// L/gesture-math.ts:382-394. B.4.
pub fn pinch_zoom(initial_zoom: f64, initial_distance: f64, current_distance: f64) -> f64 {
    let _ = (initial_zoom, initial_distance, current_distance);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:417-441. `min_travel` default `PINCH_ALIGNMENT_MIN_TRAVEL`. GES-700.
#[allow(clippy::too_many_arguments)]
pub fn pinch_finger_alignment(
    a0x: f64,
    a0y: f64,
    a1x: f64,
    a1y: f64,
    b0x: f64,
    b0y: f64,
    b1x: f64,
    b1y: f64,
    min_travel: f64,
) -> Option<f64> {
    let _ = (a0x, a0y, a1x, a1y, b0x, b0y, b1x, b1y, min_travel);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:443-465. GES-700.
#[allow(clippy::too_many_arguments)]
pub fn pinch_motion_components(
    a0x: f64,
    a0y: f64,
    a1x: f64,
    a1y: f64,
    b0x: f64,
    b0y: f64,
    b1x: f64,
    b1y: f64,
) -> PinchMotion {
    let _ = (a0x, a0y, a1x, a1y, b0x, b0y, b1x, b1y);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:467-475. GES-700.
pub fn is_two_finger_pan_intent(
    spread_delta: f64,
    pan_travel: f64,
    alignment: Option<f64>,
) -> bool {
    let _ = (spread_delta, pan_travel, alignment);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:477-482. GES-700.
pub fn pinch_engage_spread(initial_distance: f64, pan_intent: bool) -> f64 {
    let _ = (initial_distance, pan_intent);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:509-543. GES-700, B.4.
pub fn resolve_pinch_zoom(input: ResolvePinchZoomInput) -> ResolvedPinchZoom {
    let _ = input;
    todo!("C-GMATH")
}

/// L/gesture-math.ts:545-551. GES-621, B.4.
pub fn double_tap_target_zoom(zoom: f64, min_zoom: f64, max_zoom: f64, zoom_step: f64) -> f64 {
    let _ = (zoom, min_zoom, max_zoom, zoom_step);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:626-633. GES-711.
pub fn zoom_snap_seed_velocity(from: f64, target: f64) -> f64 {
    let _ = (from, target);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:736-895. GES-712, B.7. Returns `None` for TS `null`.
pub fn bake_settle_path(input: &BakeSettleInput<'_>) -> Option<BakedSettle> {
    let _ = input;
    todo!("C-GMATH")
}

/// Private `lerpSettlePoseMatrix` (L/gesture-math.ts:934-957), exposed for the pose controller.
pub fn lerp_settle_pose_matrix(a: SettlePose, b: SettlePose, t: f64) -> SettlePose {
    let _ = (a, b, t);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:959-1008. GES-713, B.8.
pub fn bake_discrete_zoom_path(input: BakeDiscreteZoomInput) -> Option<BakedDiscreteZoom> {
    let _ = input;
    todo!("C-GMATH")
}

/// L/gesture-math.ts:1027-1047. GES-705, B.5.
pub fn compute_momentum_velocity(
    samples: &[MomentumSample],
    zoom: f64,
    threshold: f64,
) -> Option<MomentumVelocity> {
    let _ = (samples, zoom, threshold);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:1049-1065 (deprecated). Returns `(target_x, target_y)`.
pub fn compute_momentum_target(
    samples: &[MomentumSample],
    current_x: f64,
    current_y: f64,
    zoom: f64,
    multiplier: f64,
    threshold: f64,
) -> Option<(f64, f64)> {
    let _ = (samples, current_x, current_y, zoom, multiplier, threshold);
    todo!("C-GMATH")
}

/// L/gesture-math.ts:1086-1143. `dt` in **seconds**. Defaults: friction `PAN_PHYSICS_FRICTION`, stiffness/
/// damping `PAN_PHYSICS_SPRING_MOUSE`, stop speed/distance `PAN_PHYSICS_STOP_*`. GES-710, B.6.
#[allow(clippy::too_many_arguments)]
pub fn step_pan_physics_axis(
    axis: PanPhysicsAxisInput,
    dt: f64,
    friction: f64,
    stiffness: f64,
    damping: f64,
    stop_speed: f64,
    stop_distance: f64,
) -> PanPhysicsAxisResult {
    let _ = (
        axis,
        dt,
        friction,
        stiffness,
        damping,
        stop_speed,
        stop_distance,
    );
    todo!("C-GMATH")
}

/// L/gesture-math.ts:1156-1199. `dt` seconds. Defaults: spring `PAN_PHYSICS_SPRING_MOUSE`, friction
/// `PAN_PHYSICS_FRICTION`. Input `state.settled` is ignored. GES-710, B.6.
#[allow(clippy::too_many_arguments)]
pub fn step_pan_physics_2d(
    state: PanPhysicsState,
    x_range: MinMax,
    y_range: MinMax,
    can_coast_x: bool,
    can_coast_y: bool,
    dt: f64,
    spring: PanPhysicsSpring,
    friction: f64,
) -> PanPhysicsState {
    let _ = (
        state,
        x_range,
        y_range,
        can_coast_x,
        can_coast_y,
        dt,
        spring,
        friction,
    );
    todo!("C-GMATH")
}

#[cfg(test)]
#[path = "gesture_math_tests.rs"]
mod tests;
