//! Shared value types for every core module (docs/PLAN.md §4.1). **Frozen (W0-SKEL).**
//!
//! Units: lengths are CSS px = Rune logical points (1:1), always `f64`. Time is milliseconds on the
//! lightbox clock (`Ms`). Coordinates are window-relative (client coordinates), y down, unless a
//! field says otherwise.

use std::fmt;
use std::rc::Rc;

/// Milliseconds on the lightbox clock (`tx.clock() * 1000.0`, virtual in headless runs).
/// Core never reads a wall clock (PLAN §1.1 rule 8); every call receives `now: Ms` or an event `t: Ms`.
pub type Ms = f64;

/// A point in CSS px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const ZERO: Point = Point { x: 0.0, y: 0.0 };
    pub const fn new(x: f64, y: f64) -> Self {
        Point { x, y }
    }
}

/// A size in CSS px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Size { width, height }
    }
}

/// An axis-aligned rectangle in CSS px (DOMRect shape: `left/top/width/height`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(left: f64, top: f64, width: f64, height: f64) -> Self {
        Rect {
            left,
            top,
            width,
            height,
        }
    }
    /// `left + width` (DOMRect.right).
    pub fn right(&self) -> f64 {
        self.left + self.width
    }
    /// `top + height` (DOMRect.bottom).
    pub fn bottom(&self) -> f64 {
        self.top + self.height
    }
    /// Centre point `(left + width / 2, top + height / 2)`.
    pub fn center(&self) -> Point {
        Point {
            x: self.left + self.width / 2.0,
            y: self.top + self.height / 2.0,
        }
    }
    /// Inclusive containment on all four edges (`left <= x <= right && top <= y <= bottom`), the
    /// shape ramka's `clientX >= rect.left && clientX <= rect.right` checks use.
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.left && p.x <= self.right() && p.y >= self.top && p.y <= self.bottom()
    }
    /// From a Rune layout/presented rect `[x, y, w, h]` in logical points (f32 → f64 at the boundary).
    pub fn from_xywh(a: [f32; 4]) -> Rect {
        Rect {
            left: a[0] as f64,
            top: a[1] as f64,
            width: a[2] as f64,
            height: a[3] as f64,
        }
    }
    /// Back to a Rune rect `[x, y, w, h]` (f64 → f32, binding boundary only).
    pub fn to_xywh(&self) -> [f32; 4] {
        [
            self.left as f32,
            self.top as f32,
            self.width as f32,
            self.height as f32,
        ]
    }
    /// Rectangle size.
    pub fn size(&self) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }
}

/// Edge insets in CSS px (scroll-margin, scroll-padding, safe areas, letterbox insets).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

/// Corner radii in px, order `[top-left, top-right, bottom-right, bottom-left]` (CSS order).
pub type Radii = [f64; 4];

/// Zoom pose: `zoom` scale and pre-zoom content-px offsets. Rendered as `scale(z) translate(x, y)` about
/// the wrapper centre, so screen displacement = `z * offset` (GES-005).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub zoom: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

impl Pose {
    /// `{ zoom: 1, offsetX: 0, offsetY: 0 }`.
    pub const IDENTITY: Pose = Pose {
        zoom: 1.0,
        offset_x: 0.0,
        offset_y: 0.0,
    };
    pub const fn new(zoom: f64, offset_x: f64, offset_y: f64) -> Self {
        Pose {
            zoom,
            offset_x,
            offset_y,
        }
    }
}

impl Default for Pose {
    fn default() -> Self {
        Pose::IDENTITY
    }
}

/// Text direction (`TextDirection`, L/lightbox-direction.ts:18).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Dir {
    #[default]
    Ltr,
    Rtl,
}

/// `GestureAxis` (L/gesture-shared.ts:7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Axis {
    #[default]
    None,
    Vertical,
    Horizontal,
}

/// Navigation source of an index change (UI-002, L/lightbox-context.tsx:19).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NavSource {
    Trigger,
    Keyboard,
    Thumbnail,
    Button,
    Scroll,
    Imperative,
}

/// `slides.direction`: `Forward` if the new index > previous, else `Backward`; initial `Forward`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NavDirection {
    #[default]
    Forward,
    Backward,
}

/// DOM `PointerEvent.pointerType`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PointerKind {
    #[default]
    Mouse,
    Touch,
    Pen,
}

/// Opaque item identity (ramka `itemId`). Cheap to clone.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(pub Rc<str>);

impl ItemId {
    pub fn new(id: &str) -> Self {
        ItemId(Rc::from(id))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for ItemId {
    fn from(s: &str) -> Self {
        ItemId::new(s)
    }
}

impl From<String> for ItemId {
    fn from(s: String) -> Self {
        ItemId(Rc::from(s))
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Identity of one mounted Trigger part. Chosen by the app (stable across builds); `u64` so the
/// registration order (`TriggerId` ordering) is deterministic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TriggerId(pub u64);

/// Trigger `crossfade` prop (TRG-030, MOR-034). `None` (absent) = hard cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Crossfade {
    Open,
    Close,
    Both,
}

/// Root `morphTo` (CLS-020). Default `Active`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MorphTo {
    #[default]
    Active,
    Origin,
    Closest,
}

/// `viewTransition` preset (MOR-001). `true`/unknown = `Default`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MorphPreset {
    #[default]
    Default,
    Snappy,
    Relaxed,
    Spring,
}

/// Reference engine profile for [BROWSER-EMULATED] scroll behaviour (GES-006). Default Chromium: the reference
/// engine is Chrome desktop (docs/DECISIONS.md).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScrollProfile {
    WebKit,
    #[default]
    Chromium,
}

/// Image readiness (MED-010): loading, decoded (natural size known separately), failed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageState {
    #[default]
    Pending,
    Decoded,
    Failed,
}

/// The frame being processed: monotonically increasing frame number and its time.
/// `frame` starts at 1 for the first `LightboxCore::frame` call (0 = "before any frame").
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameClock {
    pub frame: u64,
    pub now: Ms,
}
