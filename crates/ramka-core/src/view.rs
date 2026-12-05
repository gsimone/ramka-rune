//! Measurements in, view state / effects / events out (PLAN §4.4, UI-001). **Frozen data (W0-SKEL).**
//!
//! Units: CSS px (= Rune points), client (window) coordinates unless a field says "physical inside
//! the track" etc.; ms for durations. `ViewState` is rebuilt by `LightboxCore::frame` (PLAN §3.2 step d)
//! and is what the binding publishes to `Live` channels and what headless tests assert on.

use std::rc::Rc;

use crate::easing::Easing;
use crate::input::ControlId;
use crate::input::FocusTarget;
use crate::types::{
    Dir, ImageState, Insets, ItemId, MorphPreset, Ms, NavDirection, NavSource, Point, Pose, Radii,
    Rect, Size, TriggerId,
};

/// One build pass's layout reads, assembled by the binding (`ramka::state`) from Rune layout.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Measurements {
    /// Window size.
    pub viewport: Size,
    /// Page scroll offset (STI-010) and its maximum.
    pub page_scroll: Point,
    pub page_scroll_max: Point,
    /// Document `scroll-padding` (UI-627: 56 px top <md, 0 ≥md).
    pub page_scroll_padding: Insets,
    /// Content element rect (None while not mounted).
    pub content: Option<Rect>,
    pub stage: Option<Rect>,
    pub slides: Option<SlidesMeasure>,
    /// One per mounted (visible) Item.
    pub items: Vec<ItemMeasure>,
    /// One per registered Trigger.
    pub triggers: Vec<TriggerMeasure>,
    pub strip: Option<StripMeasure>,
    /// Rects of mounted chrome controls (hit-testing `no_pull`).
    pub controls: Vec<(ControlId, Rect)>,
    /// Slides scrollport rect (client coords; hit-testing `HitTarget::slides`, PLAN §9.8).
    pub slides_rect: Option<Rect>,
    /// Thumbnail strip root rect (client coords; hit-testing `HitTarget::strip`, UI-619).
    pub strip_rect: Option<Rect>,
}

/// Slides scrollport + track layout (unzoomed, GES-159).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlidesMeasure {
    pub client_width: f64,
    pub client_height: f64,
    /// Laid-out track extent (`scrollWidth`).
    pub scroll_width: f64,
    pub slides: Vec<SlideBox>,
}

/// One slide box. `left` = physical layout x inside the track (≙ `offsetLeft` at `scrollLeft = 0`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlideBox {
    pub index: usize,
    pub left: f64,
    pub width: f64,
}

/// One mounted Item.
///
/// Rect contract (PLAN §9.8): the binding hands `cx.layout` boxes, i.e. client coords **with the slides track
/// translate and the zoom/pull transforms excluded**. `LightboxCore::measure` adds the current
/// `SlidesView::track_translate_x` to `zoom_host`, `media` and `morph_target` before any machine reads them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ItemMeasure {
    pub index: usize,
    /// Zoom host content box (client coords), if a Zoom part is mounted.
    pub zoom_host: Option<Rect>,
    /// Media box, untransformed (layout, client coords).
    pub media: Option<Rect>,
    pub image_natural: Option<Size>,
    pub image: ImageState,
    /// Morph destination rect (rendered, client coords; MOR-010).
    pub morph_target: Option<Rect>,
    /// Resolved morph radii (px, MOR-040 input).
    pub morph_radii: Radii,
}

/// One registered Trigger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriggerMeasure {
    pub id: TriggerId,
    /// The trigger element is currently in the tree (laid out).
    pub attached: bool,
    /// Rendered morph rect, viewport coords.
    pub morph_rect: Option<Rect>,
    /// Untransformed layout size of the morph node.
    pub morph_size: Option<Size>,
    pub morph_radii: Radii,
    /// CSS `scroll-margin` of the trigger (UI-627: 48 px block on the homepage).
    pub scroll_margin: Insets,
    pub image_natural: Option<Size>,
    pub image: ImageState,
}

/// Thumbnail strip layout.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StripMeasure {
    /// Strip root `clientWidth`.
    pub root_client_width: f64,
    pub thumbs: Vec<ThumbBox>,
}

/// One thumbnail: physical layout x inside the track, and width.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThumbBox {
    pub index: usize,
    pub left: f64,
    pub width: f64,
}

/// Everything observable about the lightbox after a frame (UI-001).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewState {
    /// Content present (open or animating closed).
    pub mounted: bool,
    /// Morph "preparing": mounted but hidden and not hit-testable (OPN-020).
    pub preparing: bool,
    pub open: bool,
    /// `onBeforeOpen` is in flight (OPN-022; the prepared overlay waits for the consumer).
    pub before_open_pending: bool,
    pub dir: Dir,
    pub active_index: usize,
    pub direction: NavDirection,
    pub item_count: usize,
    /// Slides navigation lock (UI-003).
    pub nav_locked: bool,
    pub slides: SlidesView,
    /// One per registered item (index order).
    pub items: Vec<ItemView>,
    /// One per registered trigger.
    pub triggers: Vec<TriggerView>,
    pub content: ContentView,
    pub controls: ControlsView,
    pub caption: Option<Rc<str>>,
    /// At least one registered Item has a `caption` (`captionsRef.current.size > 0`, L/lightbox-root.tsx:631-636).
    /// The Caption part shows its fallback only while this is false (UI-451, ICR B-CHROME-1).
    pub captions_registered: bool,
    /// `(current = active + 1, total)`.
    pub counter: (usize, usize),
    pub strip: StripView,
    pub morph: MorphView,
    pub input_block: InputBlock,
    /// Page scroll locked (UI-001 `page.scroll_locked`, LCK-001).
    pub scroll_locked: bool,
    /// `--lightbox-vt-duration` / `--lightbox-vt-easing` (STY-030).
    pub vt_duration_ms: f64,
    pub vt_easing: Easing,
    /// Content/Backdrop skin transitions run by core (PLAN §4.10).
    pub skin: SkinView,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlidesView {
    /// Inline scroll position `p` (GES-103).
    pub inline_position: f64,
    /// Physical track translation (`−p` LTR, `+p` RTL), what the binding binds to `live_offset`.
    pub track_translate_x: f64,
    pub user_scroll_enabled: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemView {
    pub index: usize,
    pub item_id: Option<ItemId>,
    /// Content mounted (ITM-002).
    pub visible: bool,
    pub active: bool,
    pub inert: bool,
    pub skip_fade: bool,
    pub zoom: Option<ZoomView>,
    pub pull: Option<PullTransformView>,
    /// Placeholder bridge showing (PLH).
    pub placeholder: bool,
    /// Lifted out by the morph (MOR-031): render at opacity 0.
    pub hidden_for_morph: bool,
    pub role_tabpanel: bool,
}

/// Committed zoom state (GES-750).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomState {
    pub zoom: f64,
    pub max_zoom: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub can_zoom_in: bool,
    pub can_zoom_out: bool,
    pub dragging: bool,
}

impl Default for ZoomState {
    fn default() -> Self {
        ZoomState {
            zoom: 1.0,
            max_zoom: 4.0,
            offset_x: 0.0,
            offset_y: 0.0,
            can_zoom_in: true,
            can_zoom_out: false,
            dragging: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ZoomCursor {
    #[default]
    Default,
    Grab,
    Grabbing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZoomView {
    /// What the wrapper transform shows now (binding: `live_scale(z)` + `live_offset([z·ox, z·oy])`).
    pub visual: Pose,
    pub committed: ZoomState,
    /// `data-zoom` (visual scale > 1).
    pub data_zoom: bool,
    pub cursor: ZoomCursor,
    pub touch_pan_allowed: bool,
}

/// Pull drag-target transform: `translate(x, y) scale(s)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PullTransformView {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

impl Default for PullTransformView {
    fn default() -> Self {
        PullTransformView {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TriggerView {
    pub id: TriggerId,
    pub item: ItemId,
    pub popup_open: bool,
    pub active: bool,
    pub morph_target: bool,
    /// TRG-020…022 hide opacity.
    pub opacity: f64,
    pub expanded: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ContentView {
    pub zoomed: bool,
    pub zooming: bool,
    pub pulling: bool,
    pub pull_snapping: bool,
    pub pull_dismissing: bool,
    /// `--lightbox-zoom-progress` (None = unset).
    pub zoom_progress: Option<f64>,
    /// `--lightbox-pull-progress`.
    pub pull_progress: Option<f64>,
    /// `--lightbox-pull-snap-duration` (ms) + `--lightbox-pull-snap-easing`.
    pub pull_snap: Option<(f64, Easing)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ControlsView {
    pub prev_disabled: bool,
    pub next_disabled: bool,
    pub zoom_in_disabled: bool,
    pub zoom_out_disabled: bool,
}

/// Thumbnail strip observables (UI-001, §7 of SPEC-ui).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StripView {
    /// Physical track translateX.
    pub track_x: f64,
    pub pad_start: f64,
    pub pad_end: f64,
    /// `--lightbox-thumbnail-strip-travel`.
    pub travel_var: f64,
    pub scrubbing: bool,
    pub positioned: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MorphPhase {
    #[default]
    None,
    Opening,
    Closing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorphView {
    pub phase: MorphPhase,
    pub preset: MorphPreset,
    pub crossfade: bool,
    /// Root crossfade factor applied to `ramka/layer` (MOR-050/051); 1 when no morph runs.
    pub layer_opacity: f64,
    pub flight: Option<FlightFrame>,
}

impl Default for MorphView {
    fn default() -> Self {
        MorphView {
            phase: MorphPhase::None,
            preset: MorphPreset::Default,
            crossfade: false,
            layer_opacity: 1.0,
            flight: None,
        }
    }
}

/// One sampled morph frame (MOR-021), viewport coords.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightFrame {
    pub clip: Rect,
    /// Horizontal / vertical screen radii per corner (approximated by per-corner circular radii in Rune).
    pub radii_h: Radii,
    pub radii_v: Radii,
    pub old: Option<FlightImage>,
    pub new: Option<FlightImage>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightSource {
    Trigger(TriggerId),
    Item(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightImage {
    pub source: FlightSource,
    /// Where the endpoint content is drawn (may exceed `clip`; clipped by it).
    pub rect: Rect,
    pub opacity: f64,
    /// Horizontal natural→drawn scale of the endpoint content (`rect.width / endpoint.w`): the cover-fit `k` for
    /// a hard cut; under a crossfade (`object-fit: fill`, MOR-034) the vertical factor may differ, so decor
    /// re-rendered there should use both axis factors (ICR C-MORPHMATH-2).
    pub content_scale: f64,
}

/// OPN-040 input blocking during a morph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputBlock {
    pub pointer: bool,
    pub wheel: bool,
    pub touch_pan: bool,
}

/// Skin opacities run by core (PLAN §4.10).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SkinView {
    pub content_opacity: f64,
    pub backdrop_opacity: f64,
    /// The CSS transitions a plain open's commit created have not started (ramka.dev's late first frame,
    /// `Root::set_plain_open_start_frames`): skin fades inserted with it hold their start values until then.
    pub transitions_held: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HapticPattern {
    Snap,
}

/// Side effects the binding executes after `input`/`action`/`frame`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    /// Instant page scroll to absolute offsets (STI, `tx.scroll_to_instant`).
    ScrollPageTo {
        x: f64,
        y: f64,
    },
    /// Move focus; `visible` = focus-ring hint (UI-207), `None` = platform heuristic.
    Focus {
        target: FocusTarget,
        visible: Option<bool>,
    },
    Haptic(HapticPattern),
}

/// Consumer callbacks as data (ramka `on*` props).
#[derive(Clone, Debug, PartialEq)]
pub enum LightboxEvent {
    OpenChange(bool),
    OpenChangeComplete(bool),
    ValueChange {
        item: ItemId,
        index: usize,
        source: NavSource,
    },
    BeforeClose,
    ZoomChange {
        index: usize,
        zoom: f64,
    },
}

/// Result of `LightboxCore::frame`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameOut {
    /// Something animates: request the next frame (`tx.wake_after(ZERO)`).
    pub animating: bool,
    /// Something the *view* structure reads changed (mount/unmount, roles): `poll` returns true.
    pub structural: bool,
    /// Earliest armed timer (`tx.wake_at`), lightbox-clock ms.
    pub deadline: Option<Ms>,
}
