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

// JS writes "not greater than" as `!(x > 0)`, which also covers NaN (GES-003). Rewriting it as `x <= 0`
// would change behaviour for NaN, so the negated partial-order comparisons stay (and are intended).
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::js::{hypot, js_max, js_min, js_or, js_sign};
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
    if viewport_px <= 0.0 || zoom <= 0.0 {
        return 0.0;
    }
    (viewport_px * factor) / zoom
}

/// L/gesture-math.ts:69-81. `constant` default `RUBBER_BAND_CONSTANT`. GES-701, B.2.
pub fn rubber_band_distance(overscroll: f64, dimension: f64, constant: f64) -> f64 {
    if overscroll <= 0.0 || dimension <= 0.0 || constant <= 0.0 {
        return 0.0;
    }
    (overscroll * dimension * constant) / (dimension + constant * overscroll)
}

/// L/gesture-math.ts:83-98. B.2.
pub fn rubber_band_clamp(value: f64, min: f64, max: f64, dimension: f64, constant: f64) -> f64 {
    if value < min {
        return min - rubber_band_distance(min - value, dimension, constant);
    }
    if value > max {
        return max + rubber_band_distance(value - max, dimension, constant);
    }
    value
}

/// L/gesture-math.ts:100-109. `factor` default `ELASTIC_FACTOR`. B.2.
pub fn elastic_clamp(value: f64, min: f64, max: f64, factor: f64) -> f64 {
    if value < min {
        return min - (min - value) * factor;
    }
    if value > max {
        return max + (value - max) * factor;
    }
    value
}

/// L/gesture-math.ts:111-134. B.2.
pub fn invert_elastic_clamp(displayed: f64, min: f64, max: f64, factor: f64) -> f64 {
    if factor <= 0.0 {
        return if displayed < min {
            min
        } else if displayed > max {
            max
        } else {
            displayed
        };
    }
    if displayed < min {
        return min - (min - displayed) / factor;
    }
    if displayed > max {
        return max + (displayed - max) / factor;
    }
    displayed
}

/// L/gesture-math.ts:144-155. B.2.
pub fn is_perceptible_zoom_snapback(zoom: f64, min_zoom: f64, max_zoom: f64) -> bool {
    let bound = clamp(zoom, min_zoom, max_zoom);
    (zoom - bound).abs() > bound * ZOOM_SNAPBACK_HAPTIC_MIN_OVERSHOOT
}

/// L/gesture-math.ts:157-166 (deprecated in TS; ported anyway).
pub fn elastic_clamp_symmetric(value: f64, max: f64, factor: f64) -> f64 {
    let abs = value.abs();
    if abs <= max {
        return value;
    }
    (max + (abs - max) * factor) * js_sign(value)
}

/// L/gesture-math.ts:168-187 (deprecated). B.3.
pub fn max_pan_offset(content_size: f64, container_size: f64, zoom: f64) -> f64 {
    js_max((content_size * zoom - container_size) / 2.0 / zoom, 0.0)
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
    if zoom <= 0.0 || content_size <= 0.0 {
        return AxisRange {
            min: 0.0,
            max: 0.0,
            overflows: false,
        };
    }

    let viewport_size = viewport_end - viewport_start;
    let viewport_center = (viewport_start + viewport_end) / 2.0;
    let align_start = (viewport_start - stage_center) / zoom + content_size / 2.0;
    let align_end = (viewport_end - stage_center) / zoom - content_size / 2.0;

    if content_size * zoom <= viewport_size + 0.5 {
        let zoom_fit = viewport_size / content_size;
        if !(zoom_fit > min_zoom + 1e-6) || zoom <= min_zoom + 1e-6 {
            return AxisRange {
                min: 0.0,
                max: 0.0,
                overflows: false,
            };
        }
        let t = js_min(1.0, js_max(0.0, (zoom - min_zoom) / (zoom_fit - min_zoom)));
        let home = t * ((viewport_center - stage_center) / zoom_fit);
        return AxisRange {
            min: home,
            max: home,
            overflows: false,
        };
    }

    AxisRange {
        min: align_end,
        max: align_start,
        overflows: true,
    }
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
    let max_x = max_pan_offset(content_w, container_w, zoom);
    let max_y = max_pan_offset(content_h, container_h, zoom);
    Point {
        x: js_min(offset_x.abs(), max_x) * js_sign(offset_x),
        y: js_min(offset_y.abs(), max_y) * js_sign(offset_y),
    }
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
    let x_range = pan_offset_range(
        content_w,
        zoom,
        viewport.left,
        viewport.right,
        stage.left + stage.width / 2.0,
        min_zoom,
    );
    let y_range = pan_offset_range(
        content_h,
        zoom,
        viewport.top,
        viewport.bottom,
        stage.top + stage.height / 2.0,
        min_zoom,
    );
    ClampedOffset {
        x: clamp(offset_x, x_range.min, x_range.max),
        y: clamp(offset_y, y_range.min, y_range.max),
        overflows_x: x_range.overflows,
        overflows_y: y_range.overflows,
    }
}

/// L/gesture-math.ts:286-293. B.4.
pub fn scale_zoom(value: f64, delta: f64, factor: f64) -> f64 {
    value * js_min(1.0 + (delta / factor).abs(), 2.0).powf(js_sign(delta))
}

/// L/gesture-math.ts:295-302. GES-634.
pub fn is_trackpad_pinch_wheel(ctrl_key: bool, physical_ctrl_held: bool) -> bool {
    ctrl_key && !physical_ctrl_held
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
    if container_w == 0.0 || container_h == 0.0 {
        return fallback;
    }
    let natural = js_max(image_w / container_w, image_h / container_h);
    js_max(natural, min_zoom + 1.0)
}

/// L/gesture-math.ts:326-339. B.4.
pub fn pinch_pan_offset(
    origin_offset: f64,
    origin_focal: f64,
    origin_zoom: f64,
    current_focal: f64,
    current_zoom: f64,
) -> f64 {
    if !(origin_zoom > 0.0) || !(current_zoom > 0.0) {
        return origin_offset;
    }
    origin_offset + current_focal / current_zoom - origin_focal / origin_zoom
}

/// L/gesture-math.ts:341-351. B.4.
pub fn focal_offset(current_offset: f64, focal: f64, from_zoom: f64, to_zoom: f64) -> f64 {
    pinch_pan_offset(current_offset, focal, from_zoom, focal, to_zoom)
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
    if !(target_zoom > 0.0) || !(current_zoom > 0.0) {
        return ProjectedZoom {
            zoom: current_zoom,
            offset_x: current_offset_x,
            offset_y: current_offset_y,
        };
    }
    ProjectedZoom {
        zoom: target_zoom,
        offset_x: clamp(
            focal_offset(current_offset_x, focal_x, current_zoom, target_zoom),
            range_x.min,
            range_x.max,
        ),
        offset_y: clamp(
            focal_offset(current_offset_y, focal_y, current_zoom, target_zoom),
            range_y.min,
            range_y.max,
        ),
    }
}

/// L/gesture-math.ts:382-394. B.4.
pub fn pinch_zoom(initial_zoom: f64, initial_distance: f64, current_distance: f64) -> f64 {
    (initial_zoom / initial_distance) * current_distance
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
    let dax = a1x - a0x;
    let day = a1y - a0y;
    let dbx = b1x - b0x;
    let dby = b1y - b0y;
    let la = hypot(dax, day);
    let lb = hypot(dbx, dby);
    if la < min_travel || lb < min_travel {
        return None;
    }
    Some((dax * dbx + day * dby) / (la * lb))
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
    let axis_x = b0x - a0x;
    let axis_y = b0y - a0y;
    let axis_len = js_or(hypot(axis_x, axis_y), 1.0);
    let ux = axis_x / axis_len;
    let uy = axis_y / axis_len;
    let dax = a1x - a0x;
    let day = a1y - a0y;
    let dbx = b1x - b0x;
    let dby = b1y - b0y;
    let spread = (dbx * ux + dby * uy - (dax * ux + day * uy)).abs();
    PinchMotion {
        spread,
        pan: hypot((dax + dbx) / 2.0, (day + dby) / 2.0),
    }
}

/// L/gesture-math.ts:467-475. GES-700.
pub fn is_two_finger_pan_intent(
    spread_delta: f64,
    pan_travel: f64,
    alignment: Option<f64>,
) -> bool {
    if let Some(alignment) = alignment
        && alignment >= PINCH_PAN_ALIGNMENT
    {
        return true;
    }
    pan_travel >= PINCH_PAN_TRAVEL && pan_travel > spread_delta * PINCH_PAN_DOMINANCE
}

/// L/gesture-math.ts:477-482. GES-700.
pub fn pinch_engage_spread(initial_distance: f64, pan_intent: bool) -> f64 {
    if pan_intent {
        return js_max(
            PINCH_ENGAGE_SPREAD_PAN,
            initial_distance * PINCH_ENGAGE_SPREAD_PAN_RATIO,
        );
    }
    PINCH_ENGAGE_SPREAD
}

/// L/gesture-math.ts:509-543. GES-700, B.4.
pub fn resolve_pinch_zoom(input: ResolvePinchZoomInput) -> ResolvedPinchZoom {
    let ResolvePinchZoomInput {
        initial_zoom,
        initial_distance,
        current_distance,
        engaged,
        alignment,
        pan_travel,
    } = input;
    if !(initial_distance > 0.0) {
        return ResolvedPinchZoom {
            zoom: initial_zoom,
            engaged,
            baseline_distance: js_max(initial_distance, 1.0),
        };
    }

    let spread_delta = (current_distance - initial_distance).abs();
    let pan_intent = is_two_finger_pan_intent(spread_delta, pan_travel, alignment);
    let gate = pinch_engage_spread(initial_distance, pan_intent);

    if !engaged {
        if spread_delta <= gate {
            return ResolvedPinchZoom {
                zoom: initial_zoom,
                engaged: false,
                baseline_distance: initial_distance,
            };
        }
        let signed = current_distance - initial_distance;
        let baseline = if pan_intent {
            initial_distance + js_sign(js_or(signed, 1.0)) * gate
        } else {
            initial_distance
        };
        return ResolvedPinchZoom {
            zoom: pinch_zoom(initial_zoom, baseline, current_distance),
            engaged: true,
            baseline_distance: baseline,
        };
    }

    ResolvedPinchZoom {
        zoom: pinch_zoom(initial_zoom, initial_distance, current_distance),
        engaged: true,
        baseline_distance: initial_distance,
    }
}

/// L/gesture-math.ts:545-551. GES-621, B.4.
pub fn double_tap_target_zoom(zoom: f64, min_zoom: f64, max_zoom: f64, zoom_step: f64) -> f64 {
    if zoom > min_zoom {
        min_zoom
    } else {
        js_min(zoom_step, max_zoom)
    }
}

/// L/gesture-math.ts:626-633. GES-711.
pub fn zoom_snap_seed_velocity(from: f64, target: f64) -> f64 {
    (target - from) * ZOOM_SNAP_SPRING.stiffness.sqrt()
}

/// L/gesture-math.ts:736-895. GES-712, B.7. Returns `None` for TS `null`.
pub fn bake_settle_path(input: &BakeSettleInput<'_>) -> Option<BakedSettle> {
    let min_zoom = input.min_zoom;
    let max_zoom = input.max_zoom;
    let pan_spring = input.pan_spring;
    let geometry_at = input.geometry_at;
    let rest_offsets_at = input.rest_offsets_at;

    let mut z = input.zoom;
    let bound = clamp(z, min_zoom, max_zoom);
    let mut zoom_active = (z - bound).abs() > 1e-6;
    let mut vz = match input.vz {
        Some(v) => v,
        None => {
            if zoom_active {
                zoom_snap_seed_velocity(z, bound)
            } else {
                0.0
            }
        }
    };
    if !zoom_active {
        vz = 0.0;
    }

    let mut x = input.offset_x;
    let mut y = input.offset_y;
    let mut vx = input.vx;
    let mut vy = input.vy;

    let geo = geometry_at(z)?;
    let out_x = x < geo.0.min || x > geo.0.max;
    let out_y = y < geo.1.min || y > geo.1.max;
    if !geo.0.overflows && !out_x {
        vx = 0.0;
    }
    if !geo.1.overflows && !out_y {
        vy = 0.0;
    }
    let mut pan_active = out_x || out_y || hypot(vx, vy) >= PAN_PHYSICS_STOP_SPEED;

    if !zoom_active && !pan_active {
        return None;
    }

    let g_bound = geometry_at(bound);
    let glue_x = input.focal_x.is_some() && g_bound.is_some_and(|g| g.0.overflows);
    let glue_y = input.focal_y.is_some() && g_bound.is_some_and(|g| g.1.overflows);

    let mut path: Vec<SettlePose> = Vec::new();
    let mut frames: usize = 0;
    while (zoom_active || pan_active) && frames < SETTLE_BAKE_MAX_FRAMES {
        frames += 1;
        let z_prev = z;

        if zoom_active {
            let step = step_pan_physics_axis(
                PanPhysicsAxisInput {
                    position: z,
                    velocity: vz,
                    min: bound,
                    max: bound,
                    can_coast: false,
                },
                SETTLE_BAKE_DT,
                PAN_PHYSICS_FRICTION,
                ZOOM_SNAP_SPRING.stiffness,
                ZOOM_SNAP_SPRING.damping,
                ZOOM_SNAP_STOP_SPEED,
                ZOOM_SNAP_STOP_DISTANCE,
            );
            vz = step.velocity;
            z = step.position;
            if step.settled {
                zoom_active = false;
                vz = 0.0;
            }
        }

        if z_prev != z && (glue_x || glue_y) {
            if glue_x {
                x = focal_offset(x, input.focal_x.unwrap(), z_prev, z);
            }
            if glue_y {
                y = focal_offset(y, input.focal_y.unwrap(), z_prev, z);
            }
        }

        if pan_active {
            let Some(g) = geometry_at(z) else {
                break;
            };
            let next = step_pan_physics_2d(
                PanPhysicsState {
                    x,
                    y,
                    vx,
                    vy,
                    settled: false,
                },
                MinMax {
                    min: g.0.min,
                    max: g.0.max,
                },
                MinMax {
                    min: g.1.min,
                    max: g.1.max,
                },
                g.0.overflows,
                g.1.overflows,
                SETTLE_BAKE_DT,
                pan_spring,
                input.pan_friction.unwrap_or(PAN_PHYSICS_FRICTION),
            );
            x = next.x;
            y = next.y;
            vx = next.vx;
            vy = next.vy;
            if next.settled {
                pan_active = false;
            }
        } else if z_prev != z {
            let rest = rest_offsets_at(bound, x, y);
            if rest.x != x || rest.y != y {
                let denom = z_prev - bound;
                let f = if denom != 0.0 {
                    js_min(1.0, js_max(0.0, (z_prev - z) / denom))
                } else {
                    1.0
                };
                x += (rest.x - x) * f;
                y += (rest.y - y) * f;
            }
        }

        path.push(SettlePose {
            zoom: z,
            offset_x: x,
            offset_y: y,
        });
    }

    if z != bound && (glue_x || glue_y) {
        if glue_x {
            x = focal_offset(x, input.focal_x.unwrap(), z, bound);
        }
        if glue_y {
            y = focal_offset(y, input.focal_y.unwrap(), z, bound);
        }
    }
    let rest = rest_offsets_at(bound, x, y);

    let total = path.len() + 1;
    let duration_ms = total as f64 * SETTLE_BAKE_DT * 1000.0;

    let (kept_path, offsets) = if path.len() > SETTLE_BAKE_MAX_KEYFRAMES {
        let stride = (path.len() as f64 / SETTLE_BAKE_MAX_KEYFRAMES as f64).ceil() as usize;
        let mut kept: Vec<SettlePose> = Vec::new();
        let mut offs: Vec<f64> = Vec::new();
        let mut i = stride - 1;
        while i + 1 < path.len() {
            kept.push(path[i]);
            offs.push((i + 1) as f64 / total as f64);
            i += stride;
        }
        kept.push(path[path.len() - 1]);
        offs.push(path.len() as f64 / total as f64);
        (kept, offs)
    } else {
        let offs = path
            .iter()
            .enumerate()
            .map(|(i, _)| (i + 1) as f64 / total as f64)
            .collect();
        (path, offs)
    };

    Some(BakedSettle {
        path: kept_path,
        offsets,
        duration_ms,
        zoom: bound,
        offset_x: rest.x,
        offset_y: rest.y,
    })
}

/// Private `lerpSettlePoseMatrix` (L/gesture-math.ts:934-957), exposed for the pose controller.
pub fn lerp_settle_pose_matrix(a: SettlePose, b: SettlePose, t: f64) -> SettlePose {
    let z = a.zoom + (b.zoom - a.zoom) * t;
    if !(z > 0.0) {
        return b;
    }
    let e = a.zoom * a.offset_x + (b.zoom * b.offset_x - a.zoom * a.offset_x) * t;
    let f = a.zoom * a.offset_y + (b.zoom * b.offset_y - a.zoom * a.offset_y) * t;
    SettlePose {
        zoom: z,
        offset_x: e / z,
        offset_y: f / z,
    }
}

/// L/gesture-math.ts:959-1008. GES-713, B.8.
pub fn bake_discrete_zoom_path(input: BakeDiscreteZoomInput) -> Option<BakedDiscreteZoom> {
    let BakeDiscreteZoomInput {
        from,
        to,
        v_zoom,
        duration_ms,
    } = input;
    if !(from.zoom > 0.0) || !(to.zoom > 0.0) || !(duration_ms > 0.0) {
        return None;
    }

    let zoom_delta = to.zoom - from.zoom;
    if zoom_delta.abs() < 1e-9 {
        return None;
    }

    let raw_tangent = (v_zoom.unwrap_or(0.0) * (duration_ms / 1000.0)) / zoom_delta;
    let m0 = clamp(
        raw_tangent,
        -DISCRETE_ZOOM_MAX_CARRY_TANGENT,
        DISCRETE_ZOOM_MAX_CARRY_TANGENT,
    );

    let n = DISCRETE_ZOOM_BAKE_SAMPLES;
    let mut path: Vec<SettlePose> = Vec::new();
    let mut offsets: Vec<f64> = Vec::new();

    if m0.abs() < DISCRETE_ZOOM_MIN_CARRY_TANGENT {
        let easing = DISCRETE_ZOOM_EASE;
        for i in 1..n {
            let t = i as f64 / n as f64;
            let omt = 1.0 - t;
            let b1 = 3.0 * omt * omt * t;
            let b2 = 3.0 * omt * t * t;
            let t3 = t * t * t;
            let x = b1 * easing.x1 + b2 * easing.x2 + t3;
            let y = b1 * easing.y1 + b2 * easing.y2 + t3;
            offsets.push(x);
            path.push(lerp_settle_pose_matrix(from, to, y));
        }
    } else {
        for i in 1..n {
            let t = i as f64 / n as f64;
            let t2 = t * t;
            let t3 = t2 * t;
            let s = m0 * (t3 - 2.0 * t2 + t) + (3.0 * t2 - 2.0 * t3);
            offsets.push(t);
            path.push(lerp_settle_pose_matrix(from, to, s));
        }
    }

    Some(BakedDiscreteZoom {
        path,
        offsets,
        duration_ms,
    })
}

/// L/gesture-math.ts:1027-1047. GES-705, B.5.
pub fn compute_momentum_velocity(
    samples: &[MomentumSample],
    zoom: f64,
    threshold: f64,
) -> Option<MomentumVelocity> {
    if samples.len() < 2 || zoom <= 0.0 {
        return None;
    }
    let first = samples[0];
    let last = samples[samples.len() - 1];
    let dt = last.t - first.t;
    if dt <= 0.0 {
        return None;
    }

    let vx_screen = ((last.x - first.x) / dt) * 1000.0;
    let vy_screen = ((last.y - first.y) / dt) * 1000.0;
    if hypot(vx_screen, vy_screen) <= threshold {
        return None;
    }

    Some(MomentumVelocity {
        vx: vx_screen / zoom,
        vy: vy_screen / zoom,
    })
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
    let vel = compute_momentum_velocity(samples, zoom, threshold)?;
    let factor = multiplier / 1000.0;
    Some((current_x + vel.vx * factor, current_y + vel.vy * factor))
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
    let PanPhysicsAxisInput {
        position,
        velocity,
        min,
        max,
        can_coast,
    } = axis;
    let mut x = position;
    let mut v = velocity;
    if dt <= 0.0 {
        return PanPhysicsAxisResult {
            position: x,
            velocity: v,
            settled: true,
        };
    }

    let out = x < min || x > max;
    if out {
        let target = if x < min { min } else { max };
        let a = (target - x) * stiffness - v * damping;
        v += a * dt;
        x += v * dt;
        if x >= min && x <= max {
            if !can_coast {
                return PanPhysicsAxisResult {
                    position: clamp(x, min, max),
                    velocity: 0.0,
                    settled: true,
                };
            }
            if v.abs() < stop_speed {
                return PanPhysicsAxisResult {
                    position: clamp(x, min, max),
                    velocity: 0.0,
                    settled: true,
                };
            }
            return PanPhysicsAxisResult {
                position: clamp(x, min, max),
                velocity: v,
                settled: false,
            };
        }
        let dist = (x - target).abs();
        if v.abs() < stop_speed && dist < stop_distance {
            return PanPhysicsAxisResult {
                position: x,
                velocity: 0.0,
                settled: true,
            };
        }
        return PanPhysicsAxisResult {
            position: x,
            velocity: v,
            settled: false,
        };
    }

    if !can_coast {
        return PanPhysicsAxisResult {
            position: x,
            velocity: 0.0,
            settled: true,
        };
    }

    v *= (-friction * dt).exp();
    x += v * dt;

    if x < min || x > max {
        return PanPhysicsAxisResult {
            position: x,
            velocity: v,
            settled: false,
        };
    }
    if v.abs() < stop_speed {
        return PanPhysicsAxisResult {
            position: x,
            velocity: 0.0,
            settled: true,
        };
    }
    PanPhysicsAxisResult {
        position: x,
        velocity: v,
        settled: false,
    }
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
    let x_step = step_pan_physics_axis(
        PanPhysicsAxisInput {
            position: state.x,
            velocity: state.vx,
            min: x_range.min,
            max: x_range.max,
            can_coast: can_coast_x,
        },
        dt,
        friction,
        spring.stiffness,
        spring.damping,
        PAN_PHYSICS_STOP_SPEED,
        PAN_PHYSICS_STOP_DISTANCE,
    );
    let y_step = step_pan_physics_axis(
        PanPhysicsAxisInput {
            position: state.y,
            velocity: state.vy,
            min: y_range.min,
            max: y_range.max,
            can_coast: can_coast_y,
        },
        dt,
        friction,
        spring.stiffness,
        spring.damping,
        PAN_PHYSICS_STOP_SPEED,
        PAN_PHYSICS_STOP_DISTANCE,
    );
    PanPhysicsState {
        x: x_step.position,
        y: y_step.position,
        vx: x_step.velocity,
        vy: y_step.velocity,
        settled: x_step.settled && y_step.settled,
    }
}

#[cfg(test)]
#[path = "gesture_math_tests.rs"]
mod tests;
