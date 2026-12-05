//! Root state machine and morph flows of `L/lightbox-root.tsx` and `L/use-view-transition-morph.ts`:
//! `performOpen`/`setOpen`/`setOpenNow` prologue, plain and morph open/close, prepare/reveal at the frame
//! boundary, decode wait, `onBeforeOpen` (sync result API), generations and interruption table, controlled
//! `open`, scroll-lock bookkeeping, focus effects, STI moments and the 120 ms `onChange` timer, morph state
//! tokens, trigger hide transitions (via `css`), placeholder settle signal.
//!
//! Spec: LIF-001…030, OPN-001…041, CLS-001…023, INT-001…004, EXT-001…003, LCK-001…003, FOC-001…004,
//! STI-002…004, MOR-060…071, TRG-020…023, GEN-001…005. Owner: **C-ROOT**. Fields private; `Clone + Debug`.

use std::collections::{BTreeMap, BTreeSet};

use super::registry::{ItemSpec, Registry, TriggerSpec};
use crate::css::{Transition, TransitionSpec};
use crate::easing::{Easing, ROOT_FADE};
use crate::input::FocusTarget;
use crate::input_guard::{GuardHold, GuardMorph, InputGuard};
use crate::morph::composited::{endpoint_from_rects, should_use_crossfade};
use crate::morph::radius::resolve_morph_border_radius;
use crate::morph::timing::resolve_view_transition_timing;
use crate::morph::{Endpoint, MorphPlan, MorphRun};
use crate::reveal_wait::{RevealStatus, RevealWait};
use crate::scroll_into_view::{
    ResolvedScrollTrigger, ScrollBehavior, ScrollIntoViewInput, ScrollMoment, ScrollOption,
    SmoothScroll, resolve_scroll_trigger_option, scroll_into_view_target,
};
use crate::timers::{FrameRequest, Timer, earliest_all};
use crate::types::{
    Dir, FrameClock, ImageState, ItemId, MorphPreset, MorphTo, Ms, NavDirection, NavSource, Point,
    Radii, Rect, TriggerId,
};
use crate::view::{
    Effect, FlightFrame, FlightSource, InputBlock, ItemMeasure, LightboxEvent, Measurements,
    MorphPhase, MorphView, TriggerMeasure, TriggerView,
};

/// Root props (UI-801).
#[derive(Clone, Debug, PartialEq)]
pub struct RootConfig {
    pub default_open: bool,
    /// Controlled `open` (None = uncontrolled).
    pub open: Option<bool>,
    pub loop_: bool,
    /// `viewTransition`: `None` = false (plain fade path); `Some(preset)` (true = `Default`).
    pub view_transition: Option<MorphPreset>,
    pub scroll_trigger_into_view: Vec<ScrollOption>,
    pub morph_to: MorphTo,
    /// `awaitImageDecode`: ms cap (true = 200, false = 0).
    pub decode_max_wait_ms: f64,
    /// `None` = no `dir` attribute (LTR behaviour).
    pub dir: Option<Dir>,
    pub default_value: Option<ItemId>,
    /// Controlled `value`.
    pub value: Option<ItemId>,
    pub item_ids: Option<Vec<ItemId>>,
    /// `onBeforeOpen` is provided (OPN-022): after the prepared overlay is measured and the decode wait
    /// settles, the morph waits for [`Root::resolve_before_open`].
    pub before_open: bool,
}

impl Default for RootConfig {
    /// UI-801 defaults: closed, uncontrolled, no loop, `viewTransition: true`, no STI, `morphTo: active`,
    /// `awaitImageDecode: true` (200 ms).
    fn default() -> Self {
        RootConfig {
            default_open: false,
            open: None,
            loop_: false,
            view_transition: Some(MorphPreset::Default),
            scroll_trigger_into_view: Vec::new(),
            morph_to: MorphTo::Active,
            decode_max_wait_ms: 200.0,
            dir: None,
            default_value: None,
            value: None,
            item_ids: None,
            before_open: false,
        }
    }
}

/// Facts the root reads from measurements and other machines.
#[derive(Clone, Copy, Debug)]
pub struct RootFacts<'a> {
    pub m: &'a Measurements,
    pub reduced_motion: bool,
    pub low_end: bool,
    /// "Animations running on Content" (skin transitions; OPN-011, CLS-002/003, EXT-001).
    pub content_animating: bool,
    pub nav_locked: bool,
    /// The active item's morph element as painted: its rect with the zoom wrapper's and the pull's transforms
    /// (a View Transition captures the old element with its transforms; GES-850/MOR-051 close flights start
    /// where the pull left the image). `None` = untransformed.
    pub active_visual: Option<Rect>,
}

/// Root outputs, drained by `take_out` and applied by `LightboxCore`.
#[derive(Clone, Debug, PartialEq)]
pub enum RootOut {
    Effect(Effect),
    Event(LightboxEvent),
    IndexCommitted {
        prev: usize,
        next: usize,
        source: NavSource,
    },
    /// `open` flipped true (pull reset GES-810, guard, focus).
    OpenEdge,
    CloseStart,
    Unmounted,
    MorphStarted,
    MorphEnded,
}

/// Root observables for `ViewState` assembly.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RootView {
    pub mounted: bool,
    pub preparing: bool,
    pub open: bool,
    pub dir: Dir,
    pub active_index: usize,
    pub direction: NavDirection,
    pub item_count: usize,
    pub scroll_locked: bool,
    pub morph: MorphView,
    pub input_block: InputBlock,
    /// TRG-020…022 hide opacity per trigger.
    pub trigger_opacity: Vec<(TriggerId, f64)>,
    pub opening_trigger: Option<TriggerId>,
    /// Open transition settled (placeholder gate, INT-004).
    pub open_settled: bool,
    /// `onBeforeOpen` is in flight (the prepared overlay waits before the View Transition starts).
    pub before_open_pending: bool,
    pub vt_duration_ms: f64,
    pub vt_easing: Easing,
}

/// `DEFAULT_DECODE_MAX_WAIT` (L/vt-constants.ts:5): `awaitImageDecode: true` cap, ms.
pub const DEFAULT_DECODE_MAX_WAIT: f64 = 200.0;
/// STI-003 idle debounce of the `onChange` scroll moment (L/lightbox-root.tsx:547).
pub const SCROLL_SYNC_DEBOUNCE_MS: f64 = 120.0;
/// TRG-020: `transition: opacity 200ms cubic-bezier(0.16, 1, 0.3, 1)` of the morph-target hide rule
/// (L/morph-target-hide.ts:34-39).
pub const MORPH_TARGET_HIDE_MS: f64 = 200.0;
/// `navigator.maxTouchPoints > 0` for the selection guard (LCK-003). No core fact carries it; the guard
/// is SKP-015 for the port's pages, so it never arms.
const CAN_TOUCH: bool = false;

/// `applyMorphState` document-level state (MOR-060, STY-040).
#[derive(Clone, Copy, Debug, PartialEq)]
struct MorphDocState {
    phase: MorphPhase,
    preset: MorphPreset,
    crossfade: bool,
}

/// Where an open morph is between `commitPrepare` and `startViewTransition` (VM:793-952).
#[derive(Clone, Copy, Debug, PartialEq)]
enum OpenPrepStage {
    /// The prepared (hidden) overlay is laid out and measured in the next frame (OPN-020.5).
    AwaitPrepared,
    /// `waitForImageDecode` in flight (OPN-021): settles on decode/failure or at `deadline`.
    Decode { deadline: Ms },
    /// `onBeforeOpen` in flight (OPN-022): waits for [`Root::resolve_before_open`].
    BeforeOpen,
}

/// Outcome of the consumer's `onBeforeOpen` (OPN-022), delivered through
/// [`Root::resolve_before_open`]. An abort caused by a newer open/close is not a result: the newer
/// generation owns the tree and the pending prep bails at its next generation check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeforeOpenResult {
    /// The returned promise resolved (or returned `undefined`): continue the open.
    Resolved,
    /// The callback threw or its promise rejected: tear the prepare down, fire no callbacks.
    Threw,
}

/// The synchronous part of `open()` (VM:738-793) carried to the frame where the prepared overlay can be
/// read (port timing: ramka's `flushSync(commitPrepare)` lays the overlay out inside the click).
#[derive(Clone, Copy, Debug)]
struct OpenPrep {
    generation: u64,
    hold: GuardHold,
    stage: OpenPrepStage,
    prepared: FrameRequest,
    trigger: Option<TriggerId>,
    use_crossfade: bool,
    from_radius: Option<Radii>,
    /// Time of the open (the decode `setTimeout(settle, maxWait)` starts here, VM:158).
    start: Ms,
}

#[derive(Clone, Copy, Debug)]
enum VtKind {
    /// VM:967-1026.
    Open {
        trigger: Option<TriggerId>,
        from_radius: Option<Radii>,
        to_radius: Option<Radii>,
    },
    /// VM:1061-1160. `trigger` = `triggerAt(closeTargetIndex())` as `(element, standIn)`.
    Close {
        trigger: Option<(TriggerId, bool)>,
        from_radius: Option<Radii>,
        to_radius: Option<Radii>,
        close_scroll: Option<ResolvedScrollTrigger>,
    },
}

/// One document View Transition: pending (capture at the next frame boundary) or running.
#[derive(Clone, Debug)]
struct Vt {
    kind: VtKind,
    generation: u64,
    hold: GuardHold,
    token: u64,
    can_morph: bool,
    crossfade: bool,
    /// `None` while the update callback has not run yet (EMU-001 "capture old → update → capture new").
    run: Option<MorphRun>,
    /// The old-state capture: the frame Chrome rendered it in and the `from` endpoint it saw. Chrome
    /// captures the old state in the first rendering update after `startViewTransition`, runs the update
    /// callback after that frame and starts the animations (p = 0) in the next one (MOR-close-escape-0:
    /// "closing" with the old state on the first frame after the key, p = 0 on the second).
    captured: Option<Captured>,
    /// The update callback's result (plan endpoints and sources): it runs after the capture frame was
    /// rendered, before any later task (the next task or frame boundary, whichever comes first).
    update: Option<UpdateResult>,
    /// Frames from the capture frame to the first animated frame (p = 0): 1 for a close; for an open, ramka.dev's
    /// modal count — React's render and the capture paint keep its main thread busy and no frame is produced
    /// in between (8 idle click runs: 3 frames in 6, 4 in 2; 3 tap runs: 2 frames in 2, 3 in 1).
    start_frames: u64,
}

#[derive(Clone, Copy, Debug)]
struct Captured {
    frame: u64,
    from: Option<Endpoint>,
}

type UpdateResult = (
    Option<Endpoint>,
    Option<Endpoint>,
    Option<FlightSource>,
    Option<FlightSource>,
);

/// What a `runAfterAnimations` continuation does once Content's animations settle (R:307-320).
#[derive(Clone, Copy, Debug, PartialEq)]
enum AnimWait {
    /// R:1226-1230.
    PlainOpen,
    /// R:1243-1249.
    PlainClose { trigger: Option<TriggerId> },
    /// R:1377-1380 (EXT-001).
    ExternalClose,
}

#[derive(Clone, Copy, Debug)]
struct AnimationWait {
    generation: u64,
    kind: AnimWait,
    /// Checked in frames after this one (`Promise.allSettled(...)` resolves after the animations end).
    since_frame: u64,
}

/// The Root state machine (`LightboxRoot` + the view-transition morph runtime).
///
/// Port notes (see `docs/icr/C-ROOT.md`):
/// - React state / refs are plain fields; `after_update` re-runs the render-phase derivations and the
///   effects whose deps changed (STI-003 scroll sync, EXT-001 external open sync, Content focus, hot-state
///   trigger hide), in that order, after every public entry point.
/// - ramka lays the prepared overlay out synchronously (`flushSync(commitPrepare)`); here the prepared
///   tree is built and measured by the binding before the next `on_frame`, so the decode check, the
///   `canMorph` decision and the morph start happen at that frame boundary (OPN-025/026).
/// - `onBeforeOpen` is represented by [`RootConfig::before_open`] plus [`Root::resolve_before_open`]
///   (the consumer resolves it; C-ROOT-4). A `reveal` flag behaves as a callback that returns
///   `undefined` (no wait), so CLS-021's stable-trigger wait still runs.
#[derive(Clone, Debug)]
pub struct Root {
    cfg: RootConfig,
    /// The pointer of the activation that opens next was a touch (open morph start, `Vt::start_frames`).
    activation_touch: bool,
    /// `Vt::start_frames` of an open activated by a mouse / keyboard and by a touch: 1 (the reference's own
    /// timing) unless the host emulates ramka.dev's main-thread stall ([`Root::set_open_start_frames`]).
    open_start_frames: [u64; 2],
    registry: Registry,
    /// The morph input guard (one per LightboxCore; OPN-040/041).
    guard: InputGuard,
    /// Last known lightbox clock (frame = last processed frame, now = latest time seen).
    clock: FrameClock,
    uncontrolled_open: bool,
    last_internal_open: bool,
    mounted: bool,
    preparing: bool,
    /// `closeGenRef` (GEN / INT-001).
    generation: u64,
    position_index: usize,
    position_item: Option<ItemId>,
    nav_meta_index: usize,
    nav_direction: NavDirection,
    resolving_open: bool,
    pending_open_item: Option<ItemId>,
    pending_open_source: NavSource,
    /// `openingItemIdRef`.
    opening_item: Option<ItemId>,
    /// `openingTriggerIndexRef` (initialised 0, R:842).
    opening_trigger_index: usize,
    close_focus_visible: Option<bool>,
    close_focus_item: Option<ItemId>,
    open_transition_pending: bool,
    scroll_locked: bool,
    selection_guard: bool,
    // ── effects ───────────────────────────────────────────────────────────────
    sti_deps: (MorphTo, bool, usize),
    scroll_sync: (bool, usize),
    scroll_sync_timer: Timer,
    scroll_sync_index: usize,
    ext_prev_open: bool,
    prev_open: bool,
    prev_mount: (bool, bool),
    last_active: usize,
    commit_source: NavSource,
    // ── async continuations ───────────────────────────────────────────────────
    plain_open_raf: Option<(FrameRequest, u64)>,
    anim_waits: Vec<AnimationWait>,
    /// Settled-now `runAfterAnimations` continuations (`Promise.allSettled([]).then`): run after the
    /// current task, see [`Root::flush_microtasks`].
    microtasks: Vec<(u64, AnimWait)>,
    focus_rafs: Vec<(FrameRequest, Option<TriggerId>)>,
    /// The frame whose rAF callbacks returned focus (a sampler rAF registered earlier reads the old focus).
    raf_focus_frame: Option<u64>,
    reveal_wait: Option<(RevealWait, Option<bool>)>,
    open_prep: Option<OpenPrep>,
    vt: Option<Vt>,
    morph_doc: Option<MorphDocState>,
    /// `morphStateOwner` (VM:545).
    morph_owner: u64,
    /// Last sampled frame of the running morph: `(flight, root fade r)`.
    morph_sample: Option<(Option<FlightFrame>, f64)>,
    smooth: Option<SmoothScroll>,
    skip_fade: BTreeSet<usize>,
    /// Per trigger: `(morph-target flag, opacity transition)` (TRG-020…022).
    trigger_hide: BTreeMap<TriggerId, (bool, Transition)>,
    /// Hide transitions started outside a frame: their start moves to the frame time of the n-th frame
    /// boundary from now (GES-120 index timing). A task's style change is first rendered (and its
    /// composited opacity transition started) at the next frame; a scroll-derived index commit, which ramka
    /// makes in a React render after the `process()` frame with nothing forcing style, one frame later.
    /// The transition holds its start value until it starts.
    trigger_hide_start: BTreeMap<TriggerId, u8>,
    /// Set while [`Root::commit_scroll_index`] runs.
    unforced_commit: bool,
    /// Frames a plain open's late first frame delays the CSS transitions it creates ([`Root::set_plain_open_start_frames`]).
    plain_open_start_frames: u64,
    /// Frame at which the transitions created by a plain open's commit start (`None`: no hold).
    style_hold_until: Option<u64>,
    /// Last synced registrations: `(itemId, overflow, attached)` (IDX-008 re-sync detection).
    synced_triggers: BTreeMap<TriggerId, (ItemId, Vec<ItemId>, bool)>,
    in_frame: bool,
    outs: Vec<RootOut>,
}

fn find_item(m: &Measurements, index: usize) -> Option<&ItemMeasure> {
    m.items.iter().find(|item| item.index == index)
}

fn find_trigger_measure(m: &Measurements, id: TriggerId) -> Option<&TriggerMeasure> {
    m.triggers.iter().find(|t| t.id == id)
}

/// `resolveMorphBorderRadius(triggerTarget)` from the measured px radii and the rendered box (MOR-040).
fn trigger_radius(m: &Measurements, id: TriggerId) -> Radii {
    match find_trigger_measure(m, id) {
        Some(t) => {
            let rect = t.morph_rect.unwrap_or_default();
            resolve_morph_border_radius(t.morph_radii, rect.width, rect.height)
        }
        None => [0.0; 4],
    }
}

fn item_radius(m: &Measurements, index: usize) -> Radii {
    match find_item(m, index) {
        Some(item) => {
            let rect = item.morph_target.unwrap_or_default();
            resolve_morph_border_radius(item.morph_radii, rect.width, rect.height)
        }
        None => [0.0; 4],
    }
}

/// MOR-010 endpoint of a trigger morph node; `shift` = page scroll applied since the measurement.
fn trigger_endpoint(
    m: &Measurements,
    id: TriggerId,
    radii: Radii,
    shift: Point,
) -> Option<Endpoint> {
    let t = find_trigger_measure(m, id)?;
    let rect = t.morph_rect?;
    let layout = t.morph_size.unwrap_or(rect.size());
    let rendered = Rect::new(
        rect.left - shift.x,
        rect.top - shift.y,
        rect.width,
        rect.height,
    );
    Some(endpoint_from_rects(rendered, layout, radii))
}

/// MOR-010 endpoint of the item morph target (layout size = untransformed Media box when measured).
fn item_endpoint(m: &Measurements, index: usize, radii: Radii) -> Option<Endpoint> {
    let item = find_item(m, index)?;
    let rect = item.morph_target?;
    let layout = item.media.map(|r| r.size()).unwrap_or(rect.size());
    Some(endpoint_from_rects(rect, layout, radii))
}

fn morph_target_hide_spec() -> TransitionSpec {
    TransitionSpec {
        duration_ms: MORPH_TARGET_HIDE_MS,
        easing: Easing::Bezier(ROOT_FADE),
        delay_ms: 0.0,
        starting_style: None,
    }
}

impl Root {
    // L/lightbox-root.tsx:342-460 (initial state), :648-652 (mounted/preparing), :818, :1386-1391 (EXT-002)
    /// The next open's activation came from a touch (true) or a mouse / the keyboard (false).
    pub fn set_activation_touch(&mut self, touch: bool) {
        self.activation_touch = touch;
    }

    /// Frames from an open's capture frame to its first animated frame, for a mouse / keyboard activation and a
    /// touch one (both ≥ 1).
    pub fn set_open_start_frames(&mut self, mouse: u64, touch: u64) {
        self.open_start_frames = [mouse.max(1), touch.max(1)];
    }

    /// Frames after a plain open's first frame at which the CSS transitions its commit created start (0: at
    /// that frame, the reference's timing). ramka.dev renders the plain open's overlay in the click task and
    /// its first frame commits ~33 ms late (OPN-reduced-motion-open, 3/3 repeats: the overlay frame's rAF runs
    /// 33 ms after its vsync), so its transitions' start time resolves to the vsync two frames on.
    pub fn set_plain_open_start_frames(&mut self, frames: u64) {
        self.plain_open_start_frames = frames;
    }

    /// The CSS transitions created by a plain open's commit have not started yet ([`Root::set_plain_open_start_frames`]):
    /// they hold their start values until the frame that starts them.
    pub fn transitions_held(&self) -> bool {
        self.style_hold_until.is_some_and(|f| self.clock.frame < f)
    }

    pub fn new(cfg: RootConfig) -> Self {
        let mut registry = Registry::new();
        registry.set_item_ids(cfg.item_ids.clone());
        let uncontrolled_open = cfg.default_open;
        let open = cfg.open.unwrap_or(uncontrolled_open);
        // LIF-003: `isControlledOpen ? Boolean(openProp) : defaultOpen`.
        let mounted = match cfg.open {
            Some(o) => o,
            None => cfg.default_open,
        };
        // LIF-004: `Math.max(0, resolveItemIndex(value ?? defaultValue))`.
        let requested = cfg.value.clone().or_else(|| cfg.default_value.clone());
        let resolved = match &requested {
            Some(id) => registry.resolve_item_index(id, None),
            None => -1,
        };
        let position_index = if resolved > 0 { resolved as usize } else { 0 };
        let mut root = Root {
            registry,
            guard: InputGuard::new(),
            clock: FrameClock::default(),
            uncontrolled_open,
            last_internal_open: open,
            mounted,
            preparing: false,
            generation: 0,
            position_index,
            position_item: requested,
            nav_meta_index: 0,
            nav_direction: NavDirection::Forward,
            resolving_open: false,
            pending_open_item: None,
            pending_open_source: NavSource::Trigger,
            opening_item: None,
            opening_trigger_index: 0,
            close_focus_visible: None,
            close_focus_item: None,
            open_transition_pending: false,
            scroll_locked: false,
            selection_guard: false,
            sti_deps: (cfg.morph_to, open, 0),
            scroll_sync: (open, 0),
            scroll_sync_timer: Timer::new(),
            scroll_sync_index: 0,
            ext_prev_open: open,
            prev_open: open,
            prev_mount: (mounted, false),
            last_active: 0,
            commit_source: NavSource::Imperative,
            plain_open_raf: None,
            anim_waits: Vec::new(),
            microtasks: Vec::new(),
            focus_rafs: Vec::new(),
            raf_focus_frame: None,
            reveal_wait: None,
            open_prep: None,
            vt: None,
            morph_doc: None,
            morph_owner: 0,
            morph_sample: None,
            smooth: None,
            skip_fade: BTreeSet::new(),
            trigger_hide: BTreeMap::new(),
            trigger_hide_start: BTreeMap::new(),
            unforced_commit: false,
            plain_open_start_frames: 0,
            style_hold_until: None,
            synced_triggers: BTreeMap::new(),
            in_frame: false,
            outs: Vec::new(),
            cfg,
            activation_touch: false,
            open_start_frames: [1, 1],
        };
        let active = root.active_index();
        // `navMeta` initial `{ index: activeIndex, direction: 'forward' }` (R:451-454).
        root.nav_meta_index = active;
        root.last_active = active;
        root.sti_deps = (root.cfg.morph_to, open, active);
        root.scroll_sync = (open, active);
        // EXT-002 (R:1386-1391): initially-open Root locks once.
        if root.mounted && !root.preparing {
            root.lock_scroll(false);
            // EXT-003 / FOC-001: Content focuses itself on its first painted frame (CNT:173-177).
            root.push_effect(Effect::Focus {
                target: FocusTarget::Content,
                visible: None,
            });
        }
        root
    }

    pub fn set_config(&mut self, cfg: RootConfig, f: &RootFacts, fc: FrameClock) {
        self.set_clock(fc);
        self.registry.set_item_ids(cfg.item_ids.clone());
        self.cfg = cfg;
        self.commit_source = NavSource::Imperative;
        self.after_update(f);
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// Direct registry access. Item/trigger registration should go through [`Root::set_items`] /
    /// [`Root::set_triggers`] so IDX-002/003/008 run (ICR C-ROOT-2).
    pub fn registry_mut(&mut self) -> &mut Registry {
        &mut self.registry
    }

    /// `performOpen(requestedItemId?, options?, origin?)` (LIF-023). `origin` = the activated trigger.
    // L/lightbox-root.tsx:1410-1484
    pub fn perform_open(
        &mut self,
        item: Option<ItemId>,
        origin: Option<TriggerId>,
        f: &RootFacts,
        fc: FrameClock,
    ) {
        self.set_clock(fc);
        self.flush_vt_update(f);
        let mut element: Option<TriggerId> = origin;
        // `handle.open()` without an id reopens at the current item.
        let item_id = item.or_else(|| self.active_item_id());
        let mut resolved_index: Option<usize> = if item_id.is_none() {
            Some(self.active_index())
        } else {
            None
        };
        // Opening with no trigger element: morph from that item's mounted trigger.
        if element.is_none()
            && let Some(id) = &item_id
            && let Some((found, _stand_in)) = self.registry.find_trigger(id)
        {
            element = Some(found);
        }
        self.opening_item = item_id.clone();
        // `options.payload` is not modelled: `payloadChanged` is always false (no payload API).
        let payload_changed = false;
        self.pending_open_item = None;
        if resolved_index.is_none()
            && let Some(id) = &item_id
        {
            let known = if payload_changed {
                -1
            } else {
                self.registry.resolve_item_index(id, None)
            };
            if known >= 0 {
                resolved_index = Some(known as usize);
            } else {
                self.pending_open_item = Some(id.clone());
                // Not mounted at all: `itemIndexByIdRef.current.has(itemId)` is registry-only.
                if !self.registry.items().iter().any(|spec| &spec.id == id) {
                    self.resolving_open = true;
                }
            }
        }
        let source = if origin.is_some() {
            NavSource::Trigger
        } else {
            NavSource::Imperative
        };
        self.pending_open_source = source;
        if let Some(index) = resolved_index {
            self.opening_trigger_index = index;
            let prev_item = self.active_item_id();
            self.set_active_index_inner(index, source, prev_item, f);
        }
        let opening = if element.is_some() {
            element
        } else if let Some(index) = resolved_index {
            // Associate with the registered trigger at this index when present.
            self.registry.trigger_at(index).map(|(id, _)| id)
        } else {
            None
        };
        self.registry
            .set_opening(opening, self.opening_item.clone());
        // Prefetch (SKP-014) is not ported.
        self.set_open_inner(true, None, f);
        self.after_update(f);
    }

    /// `setOpen(next, { focusVisible })`.
    // L/lightbox-root.tsx:1310-1344
    pub fn set_open(
        &mut self,
        next: bool,
        focus_visible: Option<bool>,
        f: &RootFacts,
        fc: FrameClock,
    ) {
        self.set_clock(fc);
        self.flush_vt_update(f);
        self.set_open_inner(next, focus_visible, f);
        self.after_update(f);
    }

    /// A scroll-derived index (`process()` / `settle` → `setActiveIndex(derived, 'scroll')`), committed by the
    /// binding in the task after the frame that derived it (React renders a non-discrete update in a
    /// scheduler task: ramka.dev shows the new index one frame after the scroll crossed the midpoint and
    /// starts the trigger fade one frame after that — GES-V4/V1 pixel recordings, flip +1, fade +2 frames).
    pub fn commit_scroll_index(&mut self, i: usize, f: &RootFacts) -> bool {
        self.unforced_commit = true;
        let committed = self.set_active_index(i, NavSource::Scroll, f);
        self.unforced_commit = false;
        committed
    }

    /// LIF-013 / UI-003 / UI-004. Returns true if committed (false = dropped by the navigation lock).
    pub fn set_active_index(&mut self, i: usize, source: NavSource, f: &RootFacts) -> bool {
        let prev_item = self.active_item_id();
        let committed = self.set_active_index_inner(i, source, prev_item, f);
        self.after_update(f);
        committed
    }

    /// LIF-014 (R:1487-1497): `goTo(itemId)` = `setActiveIndex(indexOfItemId(itemId), 'imperative')`.
    pub fn go_to(&mut self, item: &ItemId, f: &RootFacts) {
        let index = self.registry.resolve_item_index(item, None);
        if index >= 0 {
            let prev_item = self.active_item_id();
            self.set_active_index_inner(index as usize, NavSource::Imperative, prev_item, f);
        }
        // else: dev warning only (SKP-017).
        self.after_update(f);
    }

    /// One frame (PLAN §3.2): due timers, then the root's animation-frame work (VT capture, morph sampling
    /// and finish, open prepare/decode, plain-path rAFs, animation settles, focus return, reveal wait,
    /// smooth page scroll), then effects.
    pub fn on_frame(&mut self, fc: FrameClock, f: &RootFacts) {
        self.set_clock(fc);
        self.on_timers(fc.now, f);
        self.in_frame = true;
        self.flush_microtasks(f);
        // A pending transition captures the old state at the first frame boundary and starts (update callback,
        // new capture, p = 0) at the next one (EMU-001, OPN-025, CLS-010.6).
        match self
            .vt
            .as_ref()
            .filter(|vt| vt.run.is_none())
            .map(|vt| vt.captured)
        {
            Some(None) => self.capture_pending_vt(f),
            Some(Some(c))
                if c.frame + self.vt.as_ref().map_or(1, |vt| vt.start_frames) <= fc.frame =>
            {
                self.start_pending_vt(f)
            }
            _ => {}
        }
        // (the update callback of a transition captured in an earlier frame ran in `on_timers` above)
        self.sample_morph(f);
        self.step_open_prep(f);
        // R:1224-1231: the plain open's settle starts in the next frame.
        if let Some((req, generation)) = self.plain_open_raf.as_mut()
            && req.take(fc)
        {
            let generation = *generation;
            self.plain_open_raf = None;
            if self.generation == generation {
                self.run_after_animations(generation, AnimWait::PlainOpen, f);
            }
        }
        self.step_animation_waits(f);
        self.step_focus_rafs();
        self.step_reveal_wait(f);
        self.step_smooth_scroll();
        // Items that are not mounted have no element to carry `data-skip-fade` (STY-014).
        if !self.mounted {
            self.skip_fade.clear();
        } else if !self.preparing {
            let items = &f.m.items;
            self.skip_fade
                .retain(|index| items.iter().any(|item| item.index == *index));
        }
        let now = self.clock.now;
        let spec = morph_target_hide_spec();
        let starts = std::mem::take(&mut self.trigger_hide_start);
        for (id, n) in starts {
            if n > 1 {
                self.trigger_hide_start.insert(id, n - 1);
            } else if let Some((_, transition)) = self.trigger_hide.get_mut(&id) {
                transition.restart_at(now, &spec);
            }
        }
        for (_, transition) in self.trigger_hide.values_mut() {
            transition.on_frame(now);
        }
        self.flush_microtasks(f);
        self.in_frame = false;
        self.after_update(f);
    }

    /// Focus was returned by a `requestAnimationFrame` callback of the current frame, or by the morph close's
    /// `finished` settling in it: the page's own rAF callbacks registered before it (ramka.dev's sampler) still
    /// saw the previous focus.
    pub fn focus_returned_in_raf(&self) -> bool {
        self.raf_focus_frame == Some(self.clock.frame)
    }

    pub fn view(&self) -> RootView {
        let open = self.open();
        let active = self.active_index();
        let direction = if active != self.nav_meta_index {
            if active > self.nav_meta_index {
                NavDirection::Forward
            } else {
                NavDirection::Backward
            }
        } else {
            self.nav_direction
        };
        let timing = resolve_view_transition_timing(self.cfg.view_transition);
        let mut morph = MorphView::default();
        if let Some(doc) = self.morph_doc {
            morph.phase = doc.phase;
            morph.preset = doc.preset;
            morph.crossfade = doc.crossfade;
        } else {
            morph.preset = self.cfg.view_transition.unwrap_or_default();
        }
        if let (Some(vt), Some((flight, r))) = (&self.vt, &self.morph_sample) {
            morph.flight = *flight;
            morph.layer_opacity = match vt.kind {
                VtKind::Open { .. } => *r,
                VtKind::Close { .. } => 1.0 - *r,
            };
        }
        let now = self.clock.now;
        RootView {
            mounted: self.mounted,
            preparing: self.preparing,
            open,
            dir: self.cfg.dir.unwrap_or_default(),
            active_index: active,
            direction,
            item_count: self.item_count(),
            scroll_locked: self.scroll_locked,
            morph,
            input_block: InputBlock {
                pointer: self.vt.is_some(),
                wheel: self.guard.is_attached(),
                touch_pan: self.guard.is_attached(),
            },
            trigger_opacity: self
                .registry
                .triggers()
                .iter()
                .map(|spec| {
                    let opacity = self
                        .trigger_hide
                        .get(&spec.id)
                        .map_or(1.0, |(_, transition)| transition.value(now));
                    (spec.id, opacity)
                })
                .collect(),
            opening_trigger: self.registry.opening_trigger(),
            open_settled: !self.open_transition_pending,
            before_open_pending: matches!(
                self.open_prep,
                Some(OpenPrep {
                    stage: OpenPrepStage::BeforeOpen,
                    ..
                })
            ),
            vt_duration_ms: timing.duration,
            vt_easing: Easing::Bezier(timing.css_easing),
        }
    }

    pub fn take_out(&mut self) -> Vec<RootOut> {
        std::mem::take(&mut self.outs)
    }

    pub fn next_deadline(&self) -> Option<Ms> {
        let decode = match self.open_prep {
            Some(OpenPrep {
                stage: OpenPrepStage::Decode { deadline },
                ..
            }) => Some(deadline),
            _ => None,
        };
        earliest_all([
            decode,
            self.scroll_sync_timer.due(),
            self.guard.next_deadline(),
        ])
    }

    pub fn wants_frame(&self) -> bool {
        let now = self.clock.now;
        self.vt.is_some()
            || self.open_prep.is_some()
            || self.plain_open_raf.is_some()
            || !self.anim_waits.is_empty()
            || !self.microtasks.is_empty()
            || !self.focus_rafs.is_empty()
            || self.reveal_wait.is_some()
            || self.smooth.is_some()
            || !self.trigger_hide_start.is_empty()
            || self
                .trigger_hide
                .values()
                .any(|(_, transition)| transition.is_running(now))
    }

    // ── additive API (ICR C-ROOT) ─────────────────────────────────────────────

    /// Advance the Root's clock before dispatching an input/action (`fc.frame` = last processed frame,
    /// `fc.now` = event time). Entry points without a `FrameClock` (`set_active_index`, `go_to`) use it.
    pub fn set_clock(&mut self, fc: FrameClock) {
        if fc.frame >= self.clock.frame {
            self.clock.frame = fc.frame;
        }
        if fc.now >= self.clock.now {
            self.clock.now = fc.now;
        }
    }

    /// Fire due timers (decode cap, 120 ms `onChange` scroll, guard wheel quiet) — call before dispatching
    /// input at `now` (PLAN §3.2 step 1); `on_frame` calls it first.
    pub fn on_timers(&mut self, now: Ms, f: &RootFacts) {
        self.flush_vt_update(f);
        if now >= self.clock.now {
            self.clock.now = now;
        }
        self.guard.on_timers(now);
        loop {
            let decode = match self.open_prep {
                Some(OpenPrep {
                    stage: OpenPrepStage::Decode { deadline },
                    ..
                }) if deadline <= now => Some(deadline),
                _ => None,
            };
            let sti = self.scroll_sync_timer.due().filter(|due| *due <= now);
            match (decode, sti) {
                (None, None) => break,
                (Some(d), Some(s)) if s < d => self.fire_scroll_sync(now, f),
                (Some(_), _) => {
                    // `setTimeout(settle, maxWait)` (VM:158).
                    self.continue_open(f);
                }
                (None, Some(_)) => self.fire_scroll_sync(now, f),
            }
        }
        self.flush_microtasks(f);
    }

    /// Run the microtasks queued by the current task (the `.then` of an already-settled
    /// `Promise.allSettled`, R:317-319). I-CORE calls it after each input/action dispatch; `on_frame` and
    /// `on_timers` flush their own.
    pub fn flush_microtasks(&mut self, f: &RootFacts) {
        while !self.microtasks.is_empty() {
            let queued = std::mem::take(&mut self.microtasks);
            for (generation, kind) in queued {
                // `if (genRef.current === gen) onSettled()`.
                if self.generation == generation {
                    self.settle_animation_wait(kind, f);
                }
            }
        }
        if !self.in_frame {
            self.after_update(f);
        }
    }

    /// Items registered this pass (IDX-001/002/003). Wraps [`Registry::set_items`].
    // L/lightbox-root.tsx:1613-1675 (`resolveOpenIndex`, `registerItemId`, the pending-open layout effect)
    pub fn set_items(&mut self, items: &[ItemSpec], f: &RootFacts) {
        let prev: BTreeMap<usize, ItemId> = self
            .registry
            .items()
            .iter()
            .map(|spec| (spec.index, spec.id.clone()))
            .collect();
        self.commit_source = NavSource::Imperative;
        // Refs as of the render that mounted these items (registration runs in its layout phase).
        let ref_index = self.active_index();
        let ref_item = self.active_item_id();
        let _events = self.registry.set_items(items);
        let fresh: Vec<(usize, ItemId)> = self
            .registry
            .items()
            .iter()
            .filter(|spec| prev.get(&spec.index) != Some(&spec.id))
            .map(|spec| (spec.index, spec.id.clone()))
            .collect();
        for (index, item_id) in fresh {
            // `registerItemId(itemId, index)` (R:1624-1641).
            if self.pending_open_item.as_ref() == Some(&item_id) {
                self.pending_open_item = None;
                self.resolve_open_index(index, ref_index, &ref_item, f);
            } else if Some(&item_id) == ref_item.as_ref() && ref_index != index {
                // `value` / `defaultValue` named an item that mounted after Root rendered.
                self.position_index = index;
                self.position_item = Some(item_id);
            }
        }
        // IDX-003 (R:1658-1675): a pending `itemId` open after the commit settled.
        if let Some(pending) = self.pending_open_item.clone()
            && self.mounted
        {
            self.pending_open_item = None;
            let index = self.registry.resolve_item_index(&pending, None);
            if index >= 0 {
                self.resolve_open_index(index as usize, ref_index, &ref_item, f);
            }
            // else: dev warning only.
        }
        if self.resolving_open && self.pending_open_item.is_none() {
            self.resolving_open = false;
        }
        self.after_update(f);
    }

    /// Triggers registered this pass. Wraps [`Registry::set_triggers`] (attachment from `f.m.triggers`)
    /// and runs IDX-008 adoption for every registration that (re-)synced while open.
    // L/lightbox-root.tsx:1499-1529 (`syncTrigger`)
    pub fn set_triggers(&mut self, t: &[TriggerSpec], f: &RootFacts) {
        let attached = |id: TriggerId| find_trigger_measure(f.m, id).is_some_and(|m| m.attached);
        let mut resynced: Vec<TriggerId> = Vec::new();
        let mut next: BTreeMap<TriggerId, (ItemId, Vec<ItemId>, bool)> = BTreeMap::new();
        for spec in t {
            let now_attached = attached(spec.id);
            let changed = match self.synced_triggers.get(&spec.id) {
                None => true,
                Some((item, overflow, was_attached)) => {
                    item != &spec.item
                        || overflow != &spec.overflow
                        || (!was_attached && now_attached)
                }
            };
            if changed {
                resynced.push(spec.id);
            }
            next.insert(
                spec.id,
                (spec.item.clone(), spec.overflow.clone(), now_attached),
            );
        }
        self.synced_triggers = next;
        self.registry.set_triggers(t, &f.m.triggers);
        if self.open() {
            for id in resynced {
                self.registry.adopt_opening_trigger(id);
            }
        }
        self.after_update(f);
    }

    /// The morph input guard (OPN-040/041); the arbiter consults it for wheel/touch verdicts.
    pub fn input_guard(&self) -> &InputGuard {
        &self.guard
    }

    pub fn input_guard_mut(&mut self) -> &mut InputGuard {
        &mut self.guard
    }

    /// `data-skip-fade` on the item element (STY-014).
    pub fn skip_fade(&self, index: usize) -> bool {
        self.skip_fade.contains(&index)
    }

    /// `resolvingOpen` (ITM-001/002 gate).
    pub fn resolving_open(&self) -> bool {
        self.resolving_open
    }

    /// `openingTriggerIndexRef` (PLH-002).
    pub fn opening_trigger_index(&self) -> usize {
        self.opening_trigger_index
    }

    /// The close target index (CLS-020).
    pub fn close_target(&self) -> usize {
        self.close_target_index()
    }

    /// TRG-002 trigger state + TRG-020…022 hide opacity, one per registration.
    // L/lightbox-trigger.tsx:223-234 (`readBits`)
    pub fn trigger_views(&self) -> Vec<TriggerView> {
        let open = self.open();
        let active = self.active_index();
        let morph_target = if open {
            self.close_target_element()
        } else {
            None
        };
        let opening = self.registry.opening_trigger();
        let now = self.clock.now;
        self.registry
            .triggers()
            .iter()
            .map(|spec| {
                let resolved = self.registry.resolve_item_index(&spec.item, None);
                let (popup_open, is_active, is_target) = if !open || resolved < 0 {
                    (false, false, false)
                } else {
                    (
                        opening == Some(spec.id),
                        active == resolved as usize,
                        morph_target == Some(spec.id),
                    )
                };
                TriggerView {
                    id: spec.id,
                    item: spec.item.clone(),
                    popup_open,
                    active: is_active,
                    morph_target: is_target,
                    opacity: self
                        .trigger_hide
                        .get(&spec.id)
                        .map_or(1.0, |(_, transition)| transition.value(now)),
                    expanded: popup_open,
                }
            })
            .collect()
    }

    // ── derived state ─────────────────────────────────────────────────────────

    /// LIF-002.
    fn open(&self) -> bool {
        self.cfg.open.unwrap_or(self.uncontrolled_open)
    }

    fn is_controlled_open(&self) -> bool {
        self.cfg.open.is_some()
    }

    /// LIF-005 (R:442-443).
    pub(crate) fn active_index(&self) -> usize {
        let controlled = match &self.cfg.value {
            Some(value) => self.registry.resolve_item_index(value, None),
            None => -1,
        };
        if controlled >= 0 {
            controlled as usize
        } else {
            self.position_index
        }
    }

    /// LIF-005 (R:444).
    fn active_item_id(&self) -> Option<ItemId> {
        if self.cfg.value.is_some() {
            self.cfg.value.clone()
        } else {
            self.registry
                .item_id_at(self.position_index)
                .or_else(|| self.position_item.clone())
        }
    }

    /// LIF-009.
    fn item_count(&self) -> usize {
        self.registry.effective_item_count(None, false)
    }

    /// R:959-969.
    fn close_target_index(&self) -> usize {
        let count = self.item_count();
        let registered = self.registry.items().len();
        let n = if registered > count {
            registered
        } else {
            count
        };
        self.registry.close_target_index(
            self.cfg.morph_to,
            self.active_index(),
            Some(self.opening_trigger_index),
            n,
        )
    }

    /// R:971-974.
    fn close_target_element(&self) -> Option<TriggerId> {
        self.registry
            .trigger_at(self.close_target_index())
            .map(|(id, _)| id)
    }

    /// OPN-001 (R:1172-1175): checked at every open/close.
    fn will_use_view_transition(&self, f: &RootFacts) -> bool {
        self.cfg.view_transition.is_some() && !f.reduced_motion && !f.low_end
    }

    fn crossfade_of(&self, id: TriggerId) -> Option<crate::types::Crossfade> {
        self.registry
            .triggers()
            .iter()
            .find(|spec| spec.id == id)
            .and_then(|spec| spec.crossfade)
    }

    fn push_event(&mut self, ev: LightboxEvent) {
        self.outs.push(RootOut::Event(ev));
    }

    fn push_effect(&mut self, effect: Effect) {
        self.outs.push(RootOut::Effect(effect));
    }

    // ── navigation ────────────────────────────────────────────────────────────

    // L/lightbox-root.tsx:469-486 (LIF-013)
    /// `prev_item` = `activeItemIdRef.current` (the value of the last render).
    fn set_active_index_inner(
        &mut self,
        index: usize,
        source: NavSource,
        prev_item: Option<ItemId>,
        f: &RootFacts,
    ) -> bool {
        if f.nav_locked
            && matches!(
                source,
                NavSource::Keyboard | NavSource::Thumbnail | NavSource::Button
            )
        {
            return false;
        }
        let item_id = self.registry.item_id_at(index);
        if !(self.position_index == index && self.position_item == item_id) {
            self.position_index = index;
            self.position_item = item_id.clone();
        }
        self.commit_source = source;
        if let Some(item) = item_id
            && Some(&item) != prev_item.as_ref()
        {
            self.push_event(LightboxEvent::ValueChange {
                item,
                index,
                source,
            });
        }
        true
    }

    // L/lightbox-root.tsx:1613-1623 (IDX-004)
    /// `ref_index` / `ref_item` = `activeIndexRef.current` / `activeItemIdRef.current` (the render that
    /// mounted the registering items, i.e. before this pass's registrations).
    fn resolve_open_index(
        &mut self,
        index: usize,
        ref_index: usize,
        ref_item: &Option<ItemId>,
        f: &RootFacts,
    ) {
        self.opening_trigger_index = index;
        // Another gallery's item can sit at the active index: same index, new item.
        if ref_index != index || *ref_item != self.registry.item_id_at(index) {
            let source = self.pending_open_source;
            self.set_active_index_inner(index, source, ref_item.clone(), f);
        }
        self.resolving_open = false;
    }

    // ── scroll lock (LCK) ─────────────────────────────────────────────────────

    // L/lightbox-root.tsx:767-804
    fn lock_scroll(&mut self, defer_selection_guard: bool) {
        if self.scroll_locked {
            return;
        }
        // Scrollbar-gutter compensation is the binding's (overlay scrollbars: none, LCK-001).
        self.scroll_locked = true;
        if !defer_selection_guard {
            self.apply_selection_guard();
        }
    }

    // L/lightbox-root.tsx:746-766 — touch-capable documents only (`navigator.maxTouchPoints > 0`). The
    // port's pages carry no selectable text (SKP-015), so the `user-select` write is bookkeeping only.
    fn apply_selection_guard(&mut self) {
        // Only while the scroll lock is held — a deferred application must not land after an interrupted
        // open already unlocked.
        if self.selection_guard || !self.scroll_locked {
            return;
        }
        if !CAN_TOUCH {
            return;
        }
        self.selection_guard = true;
    }

    // L/lightbox-root.tsx:805-810
    fn unlock_scroll(&mut self) {
        self.selection_guard = false;
        self.scroll_locked = false;
    }

    // L/lightbox-root.tsx:713-716 (INT-004)
    fn settle_open_transition(&mut self) {
        self.open_transition_pending = false;
    }

    // L/lightbox-root.tsx:833-841
    fn notify_before_close(&mut self) {
        self.push_event(LightboxEvent::BeforeClose);
    }

    // L/lightbox-root.tsx:667-695 (FOC-003)
    fn focus_return_target(&mut self, target: Option<TriggerId>) {
        let close_item = self.close_focus_item.take();
        let opening = self.registry.opening_trigger();
        let el = self
            .registry
            .focus_return_target(target, close_item, opening);
        match el {
            None => {
                self.close_focus_visible = None;
            }
            Some(id) => {
                let visible = self.close_focus_visible.take();
                self.push_effect(Effect::Focus {
                    target: FocusTarget::Trigger(id),
                    visible,
                });
            }
        }
    }

    // ── scroll trigger into view (STI) ────────────────────────────────────────

    /// `scrollTriggerEl(el, options)` (ST:101-122) on the page scroller. Returns the instant scroll delta.
    fn scroll_trigger_el(
        &mut self,
        el: Option<TriggerId>,
        options: ResolvedScrollTrigger,
        f: &RootFacts,
    ) -> Option<Point> {
        let id = el?;
        let t = find_trigger_measure(f.m, id)?;
        let element = t.morph_rect?;
        let m = f.m;
        let input = ScrollIntoViewInput {
            element,
            margin: t.scroll_margin,
            scrollport: Rect::new(0.0, 0.0, m.viewport.width, m.viewport.height),
            padding: m.page_scroll_padding,
            scroll: m.page_scroll,
            scroll_max: m.page_scroll_max,
            dir: self.cfg.dir.unwrap_or_default(),
        };
        let target = scroll_into_view_target(&input, options.block, options.inline);
        match options.behavior {
            ScrollBehavior::Instant => {
                self.smooth = None;
                if target != m.page_scroll {
                    self.push_effect(Effect::ScrollPageTo {
                        x: target.x,
                        y: target.y,
                    });
                }
                Some(Point::new(
                    target.x - m.page_scroll.x,
                    target.y - m.page_scroll.y,
                ))
            }
            ScrollBehavior::Smooth => {
                let from = match &self.smooth {
                    Some(running) => running.sample(self.clock.now).0,
                    None => m.page_scroll,
                };
                self.smooth = Some(SmoothScroll::new(from, target, self.clock.now));
                None
            }
        }
    }

    // L/lightbox-root.tsx:997-1013 (STI-002)
    fn scroll_trigger_for_moment(&mut self, moment: ScrollMoment, f: &RootFacts) {
        let Some(scroll) =
            resolve_scroll_trigger_option(&self.cfg.scroll_trigger_into_view, moment)
        else {
            return;
        };
        let el = self.close_target_element();
        if el.is_some() {
            self.scroll_trigger_el(el, scroll, f);
        }
        // else: `if (!scroll.reveal) return;` then `reveal({...})` — reveal callbacks are not supported in v1
        // (C-STI): there is nothing to call out to either way.
    }

    // L/lightbox-root.tsx:544-547 (the timer body)
    fn fire_scroll_sync(&mut self, now: Ms, f: &RootFacts) {
        if !self.scroll_sync_timer.fire(now) {
            return;
        }
        let index = self.scroll_sync_index;
        if !self.scroll_sync.0 || self.scroll_sync.1 != index {
            return;
        }
        self.scroll_trigger_for_moment(ScrollMoment::OnChange, f);
    }

    // ── open / close ──────────────────────────────────────────────────────────

    // L/lightbox-root.tsx:1310-1344 (LIF-024)
    fn set_open_inner(&mut self, next: bool, focus_visible: Option<bool>, f: &RootFacts) {
        if !next && self.reveal_wait.is_some() {
            return;
        }
        if let Some((mut wait, _)) = self.reveal_wait.take() {
            wait.abort();
        }
        if next || !self.open() || self.close_target_element().is_some() {
            self.set_open_now(next, focus_visible, f);
            return;
        }
        let reveal = resolve_scroll_trigger_option(
            &self.cfg.scroll_trigger_into_view,
            ScrollMoment::OnClose,
        )
        .is_some_and(|option| option.reveal);
        // `requestReveal` (R:979-993): null when the active index has no itemId; the callback itself is
        // unsupported, so it returns `undefined` ⇒ `{ wait: null }`.
        let request = if reveal {
            self.registry.item_id_at(self.active_index()).map(|_| ())
        } else {
            None
        };
        if request.is_none() || !self.will_use_view_transition(f) {
            self.set_open_now(false, focus_visible, f);
            return;
        }
        // `void wait()` → `waitForStableTrigger` (first tick next frame).
        self.reveal_wait = Some((RevealWait::new(self.clock.frame), focus_visible));
    }

    // L/lightbox-root.tsx:1177-1298 (LIF-030)
    fn set_open_now(&mut self, next: bool, focus_visible: Option<bool>, f: &RootFacts) {
        self.generation += 1;
        self.close_focus_visible = if next { None } else { focus_visible };
        // `beforeOpenAbortRef`: `onBeforeOpen` is never provided (ICR C-ROOT-4).
        self.last_internal_open = next;
        if next {
            self.open_transition_pending = true;
            self.close_focus_item = None;
        } else {
            self.settle_open_transition();
            self.outs.push(RootOut::CloseStart);
            self.notify_before_close();
            self.close_focus_item = self.registry.item_id_at(self.close_target_index());
        }
        if self.will_use_view_transition(f) {
            // The runtime is always resident (no lazy chunk): `startMorph` runs synchronously.
            if next {
                self.morph_open(f);
            } else {
                self.morph_close(f);
            }
        } else {
            self.run_without_view_transition(next, f);
        }
    }

    // L/lightbox-root.tsx:1218-1251
    fn run_without_view_transition(&mut self, next: bool, f: &RootFacts) {
        if next {
            self.commit_open();
            // The commit is first rendered at the next frame; its transitions start `plain_open_start_frames` on.
            self.style_hold_until = (self.plain_open_start_frames > 0)
                .then(|| self.clock.frame + 1 + self.plain_open_start_frames);
            let generation = self.generation;
            let mut req = FrameRequest::new();
            req.request(self.clock.frame);
            self.plain_open_raf = Some((req, generation));
        } else {
            let close_trigger = self.close_target_element();
            if let Some(close_scroll) = resolve_scroll_trigger_option(
                &self.cfg.scroll_trigger_into_view,
                ScrollMoment::OnClose,
            ) {
                self.scroll_trigger_el(close_trigger, close_scroll, f);
            }
            if !self.is_controlled_open() {
                self.uncontrolled_open = false;
            }
            self.push_event(LightboxEvent::OpenChange(false));
            let generation = self.generation;
            self.run_after_animations(
                generation,
                AnimWait::PlainClose {
                    trigger: close_trigger,
                },
                f,
            );
        }
    }

    /// `runAfterAnimations(dialogElementRef.current, generation, closeGenRef, onSettled)` (R:307-320), sampling
    /// Content's animations now.
    fn run_after_animations(&mut self, generation: u64, kind: AnimWait, f: &RootFacts) {
        // No Content element (not mounted) or nothing running on it ⇒ settles right away (the
        // `Promise.allSettled([])` microtask).
        if !self.mounted || !f.content_animating {
            self.microtasks.push((generation, kind));
            return;
        }
        self.anim_waits.push(AnimationWait {
            generation,
            kind,
            since_frame: self.clock.frame,
        });
    }

    fn step_animation_waits(&mut self, f: &RootFacts) {
        if self.anim_waits.is_empty() {
            return;
        }
        let frame = self.clock.frame;
        let waits = std::mem::take(&mut self.anim_waits);
        for wait in waits {
            if wait.since_frame >= frame {
                self.anim_waits.push(wait);
                continue;
            }
            if self.mounted && f.content_animating {
                self.anim_waits.push(wait);
                continue;
            }
            if self.generation == wait.generation {
                self.settle_animation_wait(wait.kind, f);
            }
        }
    }

    fn settle_animation_wait(&mut self, kind: AnimWait, f: &RootFacts) {
        match kind {
            // R:1226-1230
            AnimWait::PlainOpen => {
                self.scroll_trigger_for_moment(ScrollMoment::OnOpenComplete, f);
                self.settle_open_transition();
                self.push_event(LightboxEvent::OpenChangeComplete(true));
            }
            // R:1243-1249
            AnimWait::PlainClose { trigger } => {
                self.mounted = false;
                self.unlock_scroll();
                let mut req = FrameRequest::new();
                req.request(self.clock.frame);
                self.focus_rafs.push((req, trigger));
                self.push_event(LightboxEvent::OpenChangeComplete(false));
            }
            // R:1377-1380
            AnimWait::ExternalClose => {
                self.mounted = false;
                self.unlock_scroll();
            }
        }
    }

    fn step_focus_rafs(&mut self) {
        if self.focus_rafs.is_empty() {
            return;
        }
        let fc = self.clock;
        let rafs = std::mem::take(&mut self.focus_rafs);
        for (mut req, target) in rafs {
            if req.take(fc) {
                self.raf_focus_frame = Some(fc.frame);
                self.focus_return_target(target);
            } else {
                self.focus_rafs.push((req, target));
            }
        }
    }

    // L/lightbox-root.tsx:1329-1341 + L/reveal-wait.ts (CLS-021)
    fn step_reveal_wait(&mut self, f: &RootFacts) {
        let rect = self
            .close_target_element()
            .and_then(|id| find_trigger_measure(f.m, id))
            .and_then(|t| t.morph_rect);
        let fc = self.clock;
        let Some((wait, focus_visible)) = self.reveal_wait.as_mut() else {
            return;
        };
        if wait.on_frame(fc, rect) == RevealStatus::Settled {
            let focus_visible = *focus_visible;
            self.reveal_wait = None;
            self.set_open_now(false, focus_visible, f);
        }
    }

    fn step_smooth_scroll(&mut self) {
        let Some(smooth) = self.smooth else {
            return;
        };
        let (position, done) = smooth.sample(self.clock.now);
        self.push_effect(Effect::ScrollPageTo {
            x: position.x,
            y: position.y,
        });
        if done {
            self.smooth = None;
        }
    }

    // L/lightbox-root.tsx:1043-1050
    fn commit_open(&mut self) {
        self.mounted = true;
        self.lock_scroll(false);
        if !self.is_controlled_open() {
            self.uncontrolled_open = true;
        }
        self.push_event(LightboxEvent::OpenChange(true));
    }

    // L/lightbox-root.tsx:1060-1063
    fn commit_prepare(&mut self) {
        self.mounted = true;
        self.preparing = true;
    }

    // L/lightbox-root.tsx:1068-1082
    fn commit_reveal(&mut self) {
        self.preparing = false;
        self.mounted = true;
        self.lock_scroll(true);
        if !self.is_controlled_open() {
            self.uncontrolled_open = true;
        }
        self.push_event(LightboxEvent::OpenChange(true));
    }

    // L/lightbox-root.tsx:1086-1089 (tear down a prepare that never revealed)
    fn commit_abort_prepare(&mut self) {
        self.preparing = false;
        self.mounted = false;
    }

    // L/lightbox-root.tsx:1091-1111 (Android hold SKP-003)
    fn commit_close(&mut self) {
        if !self.is_controlled_open() {
            self.uncontrolled_open = false;
        }
        self.push_event(LightboxEvent::OpenChange(false));
        self.mounted = false;
    }

    // L/lightbox-root.tsx:1113-1119
    fn handle_open_complete(&mut self) {
        self.apply_selection_guard();
        self.settle_open_transition();
        self.push_event(LightboxEvent::OpenChangeComplete(true));
    }

    // L/lightbox-root.tsx:1121-1143 (heavy-document focus yield SKP-004)
    fn handle_close_complete(&mut self, trigger: Option<TriggerId>) {
        self.unlock_scroll();
        self.preparing = false;
        self.mounted = false;
        if self.in_frame {
            // The morph's `finished` settles in the frame's animation update, after its rAF callbacks: the
            // page's rAF code (ramka.dev's sampler) reads the returned focus a frame later, as for a rAF return.
            self.raf_focus_frame = Some(self.clock.frame);
        }
        self.focus_return_target(trigger);
        self.push_event(LightboxEvent::OpenChangeComplete(false));
    }

    // ── morph (L/use-view-transition-morph.ts) ────────────────────────────────

    // VM:558-592 (MOR-060)
    fn apply_morph_state(&mut self, phase: MorphPhase, crossfade: bool) -> u64 {
        self.morph_doc = Some(MorphDocState {
            phase,
            preset: self.cfg.view_transition.unwrap_or_default(),
            crossfade,
        });
        self.morph_owner += 1;
        self.morph_owner
    }

    // VM:622-631 (MOR-061)
    fn clear_morph_state(&mut self, owner: u64) {
        if owner != self.morph_owner {
            return;
        }
        self.morph_doc = None;
    }

    // VM:738-793 (OPN-020 steps 1–5)
    fn morph_open(&mut self, f: &RootFacts) {
        let generation = self.generation;
        let hold = self.guard.acquire(GuardMorph::Open, self.clock.now);
        let trigger_idx = self.opening_trigger_index;
        let trigger_el = self
            .registry
            .opening_trigger()
            .or_else(|| self.registry.trigger_at(trigger_idx).map(|(id, _)| id));
        let use_crossfade = should_use_crossfade(
            trigger_el.and_then(|id| self.crossfade_of(id)),
            MorphPhase::Opening,
        );
        // Read the trigger's radius now, before any write (VM:777-783).
        let from_radius = trigger_el.map(|id| trigger_radius(f.m, id));
        self.commit_prepare();
        let mut prepared = FrameRequest::new();
        prepared.request(self.clock.frame);
        if let Some(old) = self.open_prep.take() {
            // The superseded open bails at its next check (generation changed) releasing only its hold.
            self.guard.release(old.hold);
        }
        self.open_prep = Some(OpenPrep {
            generation,
            hold,
            stage: OpenPrepStage::AwaitPrepared,
            prepared,
            trigger: trigger_el,
            use_crossfade,
            from_radius,
            start: self.clock.now,
        });
    }

    /// The prepared overlay is measured: decode check (OPN-021), `onBeforeOpen` (OPN-022), then
    /// decide/start (OPN-024).
    // VM:813-837, VM:842-866
    fn step_open_prep(&mut self, f: &RootFacts) {
        let fc = self.clock;
        let active = self.active_index();
        let image = find_item(f.m, active).map(|item| item.image);
        let max_wait = self.cfg.decode_max_wait_ms;
        let Some(pending_generation) = self.open_prep.map(|prep| prep.generation) else {
            return;
        };
        if pending_generation != self.generation {
            // A newer open/close owns the tree: release the stale guard hold and drop the prep
            // (INT-001). Nothing was committed yet, so there is no teardown.
            let prep = self.open_prep.take().expect("checked above");
            self.guard.release(prep.hold);
            return;
        }
        let prep = self.open_prep.as_mut().expect("checked above");
        match prep.stage {
            OpenPrepStage::AwaitPrepared => {
                if !prep.prepared.take(fc) {
                    return;
                }
                // `getPendingDecodeImage`: an image that is not `complete && naturalWidth > 0`. A failed
                // image is complete with zero size: `decode()` rejects at once and the wait settles.
                if max_wait > 0.0 && image == Some(ImageState::Pending) {
                    let deadline = prep.start + max_wait;
                    if let Some(prep) = self.open_prep.as_mut() {
                        prep.stage = OpenPrepStage::Decode { deadline };
                    }
                    if deadline <= fc.now {
                        self.after_decode_waits(f);
                    }
                    return;
                }
                self.after_decode_waits(f);
            }
            OpenPrepStage::Decode { .. } => {
                if image != Some(ImageState::Pending) {
                    // `img.decode().then(settle, settle)`.
                    self.after_decode_waits(f);
                }
            }
            // Waiting on the consumer's `onBeforeOpen` promise.
            OpenPrepStage::BeforeOpen => {}
        }
    }

    /// After the decode wait: start `onBeforeOpen` when the consumer provided one (the open waits for
    /// [`Root::resolve_before_open`]), otherwise run the decide step.
    // VM:842-885
    fn after_decode_waits(&mut self, f: &RootFacts) {
        if self.cfg.before_open {
            if let Some(prep) = self.open_prep.as_mut() {
                prep.stage = OpenPrepStage::BeforeOpen;
            }
            return;
        }
        self.continue_open(f);
    }

    /// `onBeforeOpen` settled (OPN-022, VM:842-885): `Resolved` continues the open; `Threw` tears the
    /// prepare down (unmount, no callbacks) and releases the morph guard. A stale generation is handled
    /// by the prep's own generation check.
    pub fn resolve_before_open(&mut self, result: BeforeOpenResult, f: &RootFacts) {
        let Some(prep) = self.open_prep.as_ref() else {
            return;
        };
        if prep.stage != OpenPrepStage::BeforeOpen {
            return;
        }
        match result {
            BeforeOpenResult::Resolved => self.continue_open(f),
            BeforeOpenResult::Threw => {
                let prep = self.open_prep.take().expect("checked above");
                if self.generation == prep.generation {
                    // `flushSync(commitAbortPrepare)`: unmount the prepared tree; no OpenChange.
                    self.commit_abort_prepare();
                }
                self.guard.release(prep.hold);
            }
        }
    }

    // VM:827-1001 (OPN-021 bail, OPN-022 n/a, OPN-024 decide, `startViewTransition`)
    fn continue_open(&mut self, f: &RootFacts) {
        let Some(prep) = self.open_prep.take() else {
            return;
        };
        if self.generation != prep.generation {
            // A newer open/close owns the tree: bail without teardown (INT-001).
            self.guard.release(prep.hold);
            return;
        }
        let active = self.active_index();
        let dest = find_item(f.m, active).and_then(|item| item.morph_target);
        // `isMorphTargetSizeResolvable` (VM:200-204).
        let can_morph =
            prep.trigger.is_some() && dest.is_some_and(|r| r.width > 0.0 && r.height > 0.0);
        let to_radius = if can_morph {
            Some(item_radius(f.m, active))
        } else {
            None
        };
        let crossfade = if can_morph { prep.use_crossfade } else { true };
        let token = self.apply_morph_state(MorphPhase::Opening, crossfade);
        let vt = Vt {
            kind: VtKind::Open {
                trigger: prep.trigger,
                from_radius: prep.from_radius,
                to_radius,
            },
            generation: prep.generation,
            hold: prep.hold,
            token,
            can_morph,
            crossfade,
            run: None,
            captured: None,
            update: None,
            start_frames: self.open_start_frames[usize::from(self.activation_touch)],
        };
        self.start_view_transition(vt, f);
    }

    // VM:1029-1146 (CLS-010 steps 1–6, synchronous part)
    fn morph_close(&mut self, f: &RootFacts) {
        let generation = self.generation;
        let hold = self.guard.acquire(GuardMorph::Close, self.clock.now);
        // (heavy-document yield SKP-004)
        let active = self.active_index();
        let item_target = find_item(f.m, active).and_then(|item| item.morph_target);
        let trigger = self.registry.trigger_at(self.close_target_index());
        let trigger_target = trigger.map(|(id, _)| id);
        // No size check on close (VM:1088).
        let can_morph = trigger_target.is_some() && item_target.is_some();
        let use_crossfade = if can_morph {
            trigger.is_some_and(|(_, stand_in)| stand_in)
                || should_use_crossfade(
                    trigger_target.and_then(|id| self.crossfade_of(id)),
                    MorphPhase::Closing,
                )
        } else {
            true
        };
        let from_radius = if can_morph {
            Some(item_radius(f.m, active))
        } else {
            None
        };
        let to_radius = match (can_morph, trigger_target) {
            (true, Some(id)) => Some(trigger_radius(f.m, id)),
            _ => None,
        };
        let token = self.apply_morph_state(MorphPhase::Closing, use_crossfade);
        // (Firefox zoom reset SKP-006, capture inset SKP-005)
        let close_scroll = resolve_scroll_trigger_option(
            &self.cfg.scroll_trigger_into_view,
            ScrollMoment::OnClose,
        );
        let vt = Vt {
            kind: VtKind::Close {
                trigger,
                from_radius,
                to_radius,
                close_scroll,
            },
            generation,
            hold,
            token,
            can_morph,
            crossfade: use_crossfade,
            run: None,
            captured: None,
            update: None,
            start_frames: 1,
        };
        self.start_view_transition(vt, f);
    }

    /// `document.startViewTransition`: a running/pending transition is skipped (its update callback still
    /// runs if it had not, its animation is discarded, its `finished` settles → finalizer), INT-002/EMU-001.
    fn start_view_transition(&mut self, vt: Vt, f: &RootFacts) {
        if let Some(old) = self.vt.take() {
            if old.run.is_none() && old.update.is_none() {
                self.run_update_callback(&old, f);
            }
            self.morph_sample = None;
            self.finalize_vt(old, f);
        }
        self.vt = Some(vt);
        if self.in_frame {
            self.capture_pending_vt(f);
        }
    }

    /// Run the update callback of a transition whose capture frame has been rendered (Chrome invokes it
    /// after the capture frame, before later tasks; the new state is captured at the next frame).
    fn flush_vt_update(&mut self, f: &RootFacts) {
        // Delayed opens (`start_frames` > 1): ramka.dev's main thread produces no frame until React's render and
        // the capture are done, so the callback's effects start with the first animated frame.
        let due = self.vt.as_ref().is_some_and(|vt| {
            let lag = vt.start_frames.saturating_sub(1);
            vt.run.is_none()
                && vt.update.is_none()
                && vt.captured.is_some_and(|c| {
                    c.frame + lag < self.clock.frame || (lag == 0 && !self.in_frame)
                })
        });
        if !due {
            return;
        }
        let Some(vt) = self.vt.take() else {
            return;
        };
        let update = self.run_update_callback(&vt, f);
        let mut vt = vt;
        vt.update = Some(update);
        // A callback can start another transition (it never does here); keep the first.
        if self.vt.is_none() {
            self.vt = Some(vt);
        }
        // `flushSync(commitReveal / commitClose)`: the commit's effects run before the next task.
        self.after_update(f);
    }

    /// The old-state capture of a pending transition (this frame still shows the old state).
    fn capture_pending_vt(&mut self, f: &RootFacts) {
        let Some(vt) = self.vt.as_ref() else {
            return;
        };
        let from = self.capture_old(vt, f);
        let frame = self.clock.frame;
        if let Some(vt) = self.vt.as_mut() {
            vt.captured = Some(Captured { frame, from });
        }
    }

    /// The old snapshot's endpoint: the trigger as painted (open), the item with its zoom/pull transforms
    /// (close).
    fn capture_old(&self, vt: &Vt, f: &RootFacts) -> Option<Endpoint> {
        if !vt.can_morph {
            return None;
        }
        match vt.kind {
            VtKind::Open {
                trigger,
                from_radius,
                ..
            } => trigger.and_then(|id| {
                trigger_endpoint(f.m, id, from_radius.unwrap_or([0.0; 4]), Point::ZERO)
            }),
            VtKind::Close { from_radius, .. } => {
                let index = self.active_index();
                let radii = from_radius.unwrap_or([0.0; 4]);
                match (f.active_visual, find_item(f.m, index)) {
                    (Some(rendered), Some(item)) => {
                        let layout = item
                            .media
                            .or(item.morph_target)
                            .map_or(rendered.size(), |r| r.size());
                        Some(endpoint_from_rects(rendered, layout, radii))
                    }
                    _ => item_endpoint(f.m, index, radii),
                }
            }
        }
    }

    /// The update callback (VM:967-995 open, VM:1126-1140 close). Returns the plan endpoints.
    fn run_update_callback(
        &mut self,
        vt: &Vt,
        f: &RootFacts,
    ) -> (
        Option<Endpoint>,
        Option<Endpoint>,
        Option<FlightSource>,
        Option<FlightSource>,
    ) {
        match vt.kind {
            VtKind::Open {
                trigger, to_radius, ..
            } => {
                // Capture old: the trigger as painted in the capture frame.
                let from = match vt.captured {
                    Some(c) => c.from,
                    None => self.capture_old(vt, f),
                };
                self.commit_reveal();
                let active = self.active_index();
                if find_item(f.m, active).is_some() {
                    self.skip_fade.insert(active);
                }
                // Capture new: the live destination.
                let to = if vt.can_morph {
                    item_endpoint(f.m, active, to_radius.unwrap_or([0.0; 4]))
                } else {
                    None
                };
                let (old_source, new_source) = if vt.can_morph {
                    (
                        trigger.map(FlightSource::Trigger),
                        Some(FlightSource::Item(active)),
                    )
                } else {
                    (None, None)
                };
                (from, to, old_source, new_source)
            }
            VtKind::Close {
                trigger,
                to_radius,
                close_scroll,
                ..
            } => {
                let active = self.active_index();
                // Capture old: the item as painted in the capture frame (zoom/pull transforms included).
                let from = match vt.captured {
                    Some(c) => c.from,
                    None => self.capture_old(vt, f),
                };
                self.commit_close();
                let trigger_el = trigger.map(|(id, _)| id);
                let shift = match close_scroll {
                    Some(option) => self
                        .scroll_trigger_el(trigger_el, option, f)
                        .unwrap_or(Point::ZERO),
                    None => Point::ZERO,
                };
                // Capture new: the live trigger after the `onClose` scroll.
                let to = match (vt.can_morph, trigger_el) {
                    (true, Some(id)) => {
                        trigger_endpoint(f.m, id, to_radius.unwrap_or([0.0; 4]), shift)
                    }
                    _ => None,
                };
                let (old_source, new_source) = if vt.can_morph {
                    (
                        Some(FlightSource::Item(active)),
                        trigger_el.map(FlightSource::Trigger),
                    )
                } else {
                    (None, None)
                };
                (from, to, old_source, new_source)
            }
        }
    }

    /// Capture + update + capture, then the animation begins at this frame (p = 0).
    fn start_pending_vt(&mut self, f: &RootFacts) {
        let Some(vt) = self.vt.take() else {
            return;
        };
        let (from, to, old_source, new_source) = match vt.update {
            Some(update) => update,
            None => self.run_update_callback(&vt, f),
        };
        let phase = match vt.kind {
            VtKind::Open { .. } => MorphPhase::Opening,
            VtKind::Close { .. } => MorphPhase::Closing,
        };
        let plan = MorphPlan {
            phase,
            preset: self.cfg.view_transition.unwrap_or_default(),
            can_morph: vt.can_morph,
            crossfade: vt.crossfade,
            from,
            to,
            old_source,
            new_source,
        };
        let mut vt = vt;
        vt.run = Some(MorphRun::new(plan, self.clock.now));
        self.vt = Some(vt);
        self.outs.push(RootOut::MorphStarted);
    }

    /// Sample the running morph; the first frame with `t ≥ D` shows the live state and runs the finalizer
    /// (MOR-007, OPN-027, CLS-010.7).
    fn sample_morph(&mut self, f: &RootFacts) {
        let Some(vt) = &self.vt else {
            self.morph_sample = None;
            return;
        };
        let Some(run) = &vt.run else {
            return;
        };
        let (flight, r, done) = run.sample(self.clock.now);
        if done {
            self.morph_sample = None;
            if let Some(vt) = self.vt.take() {
                self.finalize_vt(vt, f);
            }
        } else {
            self.morph_sample = Some((flight, r));
        }
    }

    /// `transition.finished.finally(...)` (VM:1003-1026 open, VM:1148-1159 close).
    fn finalize_vt(&mut self, vt: Vt, f: &RootFacts) {
        self.guard.release(vt.hold);
        if vt.run.is_some() {
            self.outs.push(RootOut::MorphEnded);
        }
        match vt.kind {
            VtKind::Open { .. } => {
                if self.generation != vt.generation {
                    return;
                }
                self.clear_morph_state(vt.token);
                self.scroll_trigger_for_moment(ScrollMoment::OnOpenComplete, f);
                self.handle_open_complete();
            }
            VtKind::Close { trigger, .. } => {
                self.clear_morph_state(vt.token);
                if self.generation == vt.generation {
                    self.handle_close_complete(trigger.map(|(id, _)| id));
                }
            }
        }
    }

    // ── effects ───────────────────────────────────────────────────────────────

    /// Post-update: render-phase derivations and the effects whose deps changed.
    fn after_update(&mut self, _f: &RootFacts) {
        let open = self.open();
        let active = self.active_index();
        // Same-commit direction (R:451-459, LIF-006).
        if active != self.nav_meta_index {
            self.nav_direction = if active > self.nav_meta_index {
                NavDirection::Forward
            } else {
                NavDirection::Backward
            };
            self.nav_meta_index = active;
        }
        if active != self.last_active {
            self.outs.push(RootOut::IndexCommitted {
                prev: self.last_active,
                next: active,
                source: self.commit_source,
            });
            self.last_active = active;
        }
        // STI-003 (R:534-551): deps `[morphTo, open, activeIndex]`.
        let deps = (self.cfg.morph_to, open, active);
        if deps != self.sti_deps {
            self.sti_deps = deps;
            // Cleanup of the previous run.
            self.scroll_sync_timer.clear();
            let prev = self.scroll_sync;
            self.scroll_sync = (open, active);
            let wants_scroll = resolve_scroll_trigger_option(
                &self.cfg.scroll_trigger_into_view,
                ScrollMoment::OnChange,
            )
            .is_some();
            if wants_scroll && open && prev.0 && prev.1 != active {
                self.scroll_sync_index = active;
                self.scroll_sync_timer
                    .start(self.clock.now, SCROLL_SYNC_DEBOUNCE_MS);
            }
        }
        // EXT-001 (R:1361-1381): deps `[open]`.
        if open != self.ext_prev_open {
            self.ext_prev_open = open;
            if open != self.last_internal_open {
                self.last_internal_open = open;
                if open {
                    self.registry.set_opening(None, self.opening_item.clone());
                    self.mounted = true;
                    self.lock_scroll(false);
                } else {
                    self.generation += 1;
                    let generation = self.generation;
                    self.outs.push(RootOut::CloseStart);
                    self.notify_before_close();
                    // Sampled after the closed state commits: the skin's exit transition is running from
                    // the next frame on (first check next frame).
                    self.anim_waits.push(AnimationWait {
                        generation,
                        kind: AnimWait::ExternalClose,
                        since_frame: self.clock.frame,
                    });
                }
            }
        }
        if open && !self.prev_open {
            self.outs.push(RootOut::OpenEdge);
        }
        self.prev_open = open;
        // Content focus (CNT:173-177, FOC-001/EXT-003): deps `[mounted, preparing]`.
        let mount = (self.mounted, self.preparing);
        if mount != self.prev_mount {
            if self.prev_mount.0 && !self.mounted {
                self.outs.push(RootOut::Unmounted);
            }
            if self.mounted && !self.preparing {
                self.push_effect(Effect::Focus {
                    target: FocusTarget::Content,
                    visible: None,
                });
            }
            self.prev_mount = mount;
        }
        self.sync_trigger_hide();
    }

    /// TRG-020…022: `[data-morph-target]{opacity:0; transition: opacity 200ms (0.16,1,0.3,1)}`,
    /// `:root[data-ramka-view-transition] [data-morph-target]{transition:none}` (L/morph-target-hide.ts).
    fn sync_trigger_hide(&mut self) {
        let now = self.clock.now;
        let target = if self.open() {
            self.close_target_element()
        } else {
            None
        };
        let vt_state = self.morph_doc.is_some();
        let ids: Vec<TriggerId> = self.registry.triggers().iter().map(|t| t.id).collect();
        self.trigger_hide.retain(|id, _| ids.contains(id));
        let spec = morph_target_hide_spec();
        // A plain open's transitions start at its hold frame (`set_plain_open_start_frames`).
        let held_frames = self
            .style_hold_until
            .filter(|_| self.transitions_held())
            .map(|f| u8::try_from(f - self.clock.frame).unwrap_or(u8::MAX));
        for id in ids {
            let on = target == Some(id);
            let entry = self
                .trigger_hide
                .entry(id)
                .or_insert_with(|| (false, Transition::new(1.0)));
            if on {
                if vt_state {
                    // `transition: none` while a morph runs: instant (TRG-021, MOR-062).
                    entry.1.snap(0.0);
                    self.trigger_hide_start.remove(&id);
                } else if !entry.0 || entry.1.target() != 0.0 {
                    entry.1.set_target(0.0, Some(&spec), now);
                    if !self.in_frame && entry.1.is_running(now) {
                        let frames = match held_frames {
                            Some(n) => n,
                            None if self.unforced_commit => 2,
                            None => 1,
                        };
                        // Not started yet: the tile keeps its opacity until the frame that starts it.
                        entry.1.restart_at(f64::INFINITY, &spec);
                        self.trigger_hide_start.insert(id, frames);
                    }
                }
            } else if entry.0 || entry.1.target() != 1.0 {
                // The rule no longer matches: its transition is gone with it (TRG-022).
                entry.1.snap(1.0);
                self.trigger_hide_start.remove(&id);
            }
            entry.0 = on;
        }
    }
}

#[cfg(test)]
#[path = "lifecycle_tests.rs"]
mod tests;
