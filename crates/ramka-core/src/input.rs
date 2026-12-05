//! DOM-shaped input the binding feeds to [`crate::lightbox::LightboxCore::input`] and
//! [`crate::lightbox::LightboxCore::action`] (GES-007, PLAN §3.4, §4.3). **Frozen data (W0-SKEL).**
//!
//! Coordinates: client (window) CSS px, y down. Timestamps: `t` in ms on the lightbox clock (the
//! binding maps `tx.input_time()` via `ramka::clock::InputClock`, falling back to `now`). Wheel
//! deltas use the **DOM** sign convention (`+delta_y` = "scroll down" = content moves up), already
//! converted to pixels (`delta_mode = 0`, 40 px per line, GES-161) unless the adapter could not.

use crate::types::{ItemId, Ms, PointerKind, TriggerId};

/// Which lightbox regions contain the event point (computed by `LightboxCore::hit_target` from
/// geometry, the port's replacement for DOM `event.target` / `contains` checks).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HitTarget {
    /// Inside the Content element's subtree (any descendant region).
    pub in_content: bool,
    /// The Content element itself (no descendant region with its own handlers/visuals: the scrim).
    pub content_self: bool,
    /// The Backdrop element.
    pub backdrop: bool,
    /// A Stage part is mounted.
    pub has_stage: bool,
    /// Inside the Stage element.
    pub in_stage: bool,
    /// Inside the Slides scrollport.
    pub slides: bool,
    /// Slide index whose *transformed* zoom wrapper contains the point (GES-207).
    pub zoom_wrapper: Option<usize>,
    /// Slide index whose zoom host contains the point (GES-201).
    pub zoom_host: Option<usize>,
    /// Interactive control or explicit no-pull region (GES-801, `PULL_IGNORED_TARGET_SELECTOR`).
    pub no_pull: bool,
    /// Inside the docked thumbnail strip (UI-619).
    pub strip: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
    Cancel,
}

/// A DOM PointerEvent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerInput {
    pub phase: PointerPhase,
    /// `pointerId`. Rune drags use 1; synthesized pinch pointers use 2 and 3 (PLAN §3.4).
    pub id: u32,
    pub kind: PointerKind,
    pub is_primary: bool,
    /// `button`: 0 primary, -1 none (moves), 1 middle, 2 secondary.
    pub button: i8,
    pub x: f64,
    pub y: f64,
    pub t: Ms,
    pub target: HitTarget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    Start,
    Move,
    End,
    Cancel,
}

/// A DOM TouchEvent reduced to what ramka reads: the phase, `touches.length` after the event, and the
/// changed touch's point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchInput {
    pub phase: TouchPhase,
    /// `event.touches.length` (fingers still down after this event).
    pub touches: u32,
    /// `event.cancelable`: false once the browser has committed the touch to a native scroll (Chrome sends
    /// such `touchmove`s uncancelable). The Rune adapter has no native scroll under Content, so `true`
    /// (ICR C-GUARD-1).
    pub cancelable: bool,
    pub x: f64,
    pub y: f64,
    pub t: Ms,
    pub target: HitTarget,
}

/// Wheel scroll phase (GES-160). `Unknown` on the web (Rune exposes none there).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollPhase {
    Contact,
    Momentum,
    #[default]
    Unknown,
}

/// A DOM WheelEvent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelInput {
    pub delta_x: f64,
    /// DOM sign: `+y` = "scroll down".
    pub delta_y: f64,
    /// `deltaMode` (0 = pixels). The adapter converts lines to pixels, so this is 0 in practice.
    pub delta_mode: u8,
    pub ctrl: bool,
    pub meta: bool,
    pub phase: ScrollPhase,
    /// Point-precise deltas (trackpad, pixel wheel; Rune `WheelEvent::precise`) rather than line/notch steps.
    /// Chromium picks the directional scroll-end snap for non-precise wheels (GES-156, ICR C-SCROLLER-2).
    pub precise: bool,
    pub x: f64,
    pub y: f64,
    pub t: Ms,
    pub target: HitTarget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MagnifyPhase {
    Begin,
    Change,
    End,
}

/// Safari `GestureEvent` (trackpad pinch; GES-633).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MagnifyInput {
    pub phase: MagnifyPhase,
    /// Cumulative scale (`GestureEvent.scale`), 1.0 at begin.
    pub scale: Option<f64>,
    pub x: f64,
    pub y: f64,
    pub t: Ms,
    pub target: HitTarget,
}

/// `KeyboardEvent.key` as ramka matches it (by produced character for `+ = - _ 0`: `Char`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Escape,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Home,
    End,
    Tab,
    Enter,
    Space,
    /// The physical Control key itself (GES-634 physical-ctrl tracking).
    Control,
    Char(char),
    Other,
}

/// Library chrome controls (and app-defined ones) for focus targets and hit-testing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ControlId {
    Close,
    Previous,
    Next,
    ZoomIn,
    ZoomOut,
    /// Demo layout toggle (UI-616).
    LayoutToggle,
    Custom(u32),
}

/// What holds keyboard focus (the port's `document.activeElement`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FocusTarget {
    /// Nothing / body (focus lost, UI-205).
    #[default]
    None,
    /// The Content (dialog) element itself.
    Content,
    Trigger(TriggerId),
    /// Thumbnail tab by index.
    Thumb(usize),
    Control(ControlId),
    /// A typing surface inside Content (UI-101 step 5, UI-112).
    TextField,
    /// Some other element (outside the lightbox, or a non-library element).
    Other,
}

/// A DOM KeyboardEvent as seen by Content's key handler (UI-100…112).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyInput {
    pub key: Key,
    pub shift: bool,
    pub ctrl: bool,
    pub meta: bool,
    pub alt: bool,
    pub repeat: bool,
    pub t: Ms,
    /// `event.target` (the focused element).
    pub focus: FocusTarget,
    /// The focused element is inside the Stage (UI-102).
    pub focus_in_stage: bool,
    /// Already `preventDefault`-ed by a consumer/descendant handler (UI-100, UI-101 step 3).
    pub handled: bool,
}

/// Everything `LightboxCore::input` accepts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Pointer(PointerInput),
    Touch(TouchInput),
    Wheel(WheelInput),
    Magnify(MagnifyInput),
    KeyDown(KeyInput),
    KeyUp(KeyInput),
    /// `window blur` (resets physical-ctrl tracking, GES-634).
    WindowBlur,
    /// Focus moved (the binding observed `tx.focused()` change) — drives UI-205/206.
    FocusChanged(FocusTarget),
}

/// How a button/trigger was activated (ramka `MouseEvent.detail === 0` ⇒ keyboard, UI-111).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activation {
    Pointer,
    Keyboard,
}

/// Imperative handle calls (UI-802).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandleCall {
    /// `open(itemId?)`: `None` = current item.
    Open {
        item: Option<ItemId>,
    },
    Close,
    GoTo(ItemId),
}

/// Semantic activations from parts (button presses, scrim clicks, handle calls).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    ActivateTrigger {
        trigger: TriggerId,
        how: Activation,
    },
    CloseButton {
        how: Activation,
    },
    BackdropClick,
    /// Click on the Content element itself (UI-404 scrim rule).
    ContentScrimClick,
    Previous,
    Next,
    ZoomIn,
    ZoomOut,
    SelectThumb {
        index: usize,
        how: Activation,
    },
    Handle(HandleCall),
}

/// What the core did with an `Input` (tells the binding whether to consume the Rune event).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Consumed {
    pub prevent_default: bool,
    pub stop_propagation: bool,
}

/// Chromium: how far past a vsync (ms) a wheel's timestamp may lie and still be dispatched in that vsync's main
/// frame (ramka's non-passive wheel listener makes every wheel a rAF-aligned main-thread event). Single wheels
/// bound it to (0.1, 1.9) ms (GES-156-wheel-notch-600 / notch-100); GES-V8-ctrl-wheel-pinch's merged pair
/// (0.4 ms past a vsync, dispatched with the wheel before it) to ≥ 0.4. Two wheels sharing a dispatch frame
/// merge into one update.
pub const WHEEL_DISPATCH_SLACK_MS: f64 = 0.5;
