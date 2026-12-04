//! Per-slide zoom runtime: props/defaults, auto maxZoom + GES-301 quirk, content size and stage layout, reset
//! on index change, commits/`onZoomChange`, host attributes, chrome progress/hold (zoom-chrome), active bridge.
//! Ports `L/lightbox-zoom-runtime.tsx`, `L/lightbox-zoom.tsx`, `L/zoom-chrome.ts`.
//!
//! Spec: GES-130c, GES-300…303, GES-750…755, UI-104, UI-402. Owner: **C-ZENGINE**. Fields private; type stays
//! `Clone + Debug`.
//!
//! Emulation notes (no DOM, no React in core):
//! - The engine owns one `ZoomSession` (C-SESSION) and, lazily, one recogniser (C-ZGEST). `split()` hands the
//!   recogniser and the session out together, like `useZoomGestures(…, session.actions, …)` does at mount.
//! - `state()` is GES-750's committed snapshot (`poseSnap` from `useSyncExternalStore(controller.subscribeCommit,
//!   controller.getSnapshot)`); `view()` is what `Lightbox.Zoom` renders (host attributes, GES-751). The
//!   store itself (React re-render counting) is SKIP; only the commit points the specs name survive.
//! - `onZoomChange(zoom)` (`:291-293`) becomes `EngineEvent::ZoomChange` on every committed zoom value change,
//!   the mount value included; it is reported from `on_frame`, the only output channel the frozen API has.
//! - `bindZoomChrome` (`zoom-chrome.ts:44-138`) becomes `chrome()`: the DOM writes (`data-zoomed`, the
//!   `--lightbox-zoom-progress` inline var) are `ChromeOut` = "changed this frame". The binding is re-created on
//!   every committed zoom change and on min/max/active changes (`:298-308`), resetting `holdZoomed` and forcing
//!   the next publish to rewrite the attribute — required for parity (GES-752).
//! - The stage layout (`measureStageLayout`, GES-303) is a frame-scoped cache over the last `measure()`: a
//!   value built in one frame is reused until the next frame (the `layoutCacheRafRef` rAF) and is also busted
//!   at every drag start. A window resize has no core event; it reaches the engine as a new `measure()` and is
//!   visible from the next frame — the same frame in which ramka's rAF would have dropped the cache.
//! - The image detection effect (`:141-169`) is `ZoomMeasure::image_natural` + `:image_changed`: the binding
//!   sets `image_changed` on the passes where `detect()` would run (mount, an `img` load, a child-list mutation
//!   inside the wrapper, an active-index change). The content size (`resolveContentSize`, GES-302) arrives
//!   resolved, with ramka's host-rect fallback applied here.
//! - `controller.getSnapshot()` has no accessor yet (ICR C-POSE-3 / C-ZENGINE-1): `committed_pose` mirrors the
//!   commit store from `take_notify()` and the phase rules of `pose-controller.ts:174-180, :273-419`.
//! - Active bridge (GES-753): `state().can_zoom_in/can_zoom_out` + `props().keyboard_pan_distance` +
//!   `session_mut()`'s actions; `getZoom` is `ZoomSession::get_zoom` (`getPose().zoom`: live during a settle,
//!   target during a discrete tween, GES-404).

// JS writes "not greater than" as `!(x > y)`, which also covers NaN (GES-003). The touch-action gate is
// exactly that expression, so the negated partial-order comparison stays.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use std::cell::Cell;

use super::gestures::{GestureCtx, ZoomGestures};
use super::session::{SessionEvent, StageLayout, ZoomSession, ZoomSessionDeps};
use crate::gesture_math::compute_max_zoom;
use crate::js::{js_max, js_min};
use crate::pose::PosePhase;
use crate::types::{FrameClock, Ms, Pose, Rect, Size};
use crate::view::{ZoomCursor, ZoomState, ZoomView};

/// L/lightbox-zoom-runtime.tsx:36. Auto-maxZoom fallback (GES-301).
const DEFAULT_MAX_ZOOM_FALLBACK: f64 = 4.0;

/// Zoom part props (UI-801). `Default` = GES-300 defaults (implemented by W0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomProps {
    pub min_zoom: f64,
    /// `None` = auto (image natural px ÷ container; fallback 4).
    pub max_zoom: Option<f64>,
    pub zoom_step: f64,
    pub scroll_to_zoom: bool,
    pub wheel_sensitivity: f64,
    /// Content px.
    pub keyboard_pan_distance: f64,
    /// ms.
    pub double_click_delay: f64,
}

impl Default for ZoomProps {
    /// L/lightbox-zoom.tsx:113-118: 1, auto (fallback 4), 2, false, 100, 50, 300 ms.
    fn default() -> Self {
        ZoomProps {
            min_zoom: 1.0,
            max_zoom: None,
            zoom_step: 2.0,
            scroll_to_zoom: false,
            wheel_sensitivity: 100.0,
            keyboard_pan_distance: 50.0,
            double_click_delay: 300.0,
        }
    }
}

/// Layout facts for one slide's zoom engine (client px).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZoomMeasure {
    pub host: Rect,
    pub viewport: Rect,
    /// Untransformed media size.
    pub content: Size,
    pub image_natural: Option<Size>,
    /// The image source changed since the last measure.
    pub image_changed: bool,
}

/// `bindZoomChrome` output; outer `Some` = changed this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChromeOut {
    pub zoomed: Option<bool>,
    pub progress: Option<Option<f64>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EngineEvent {
    /// `onZoomChange(zoom)` (committed).
    ZoomChange(f64),
    Haptic,
}

/// L/zoom-chrome.ts:24-27: `clamp((scale − min) / (min(max, min + 1) − min), 0, 1)`.
pub fn zoom_progress_from_scale(scale: f64, min_zoom: f64, max_zoom: f64) -> f64 {
    // `const range = Math.max(0.01, Math.min(maxZoom, minZoom + 1) - minZoom);`
    let range = js_max(0.01, js_min(max_zoom, min_zoom + 1.0) - min_zoom);
    // `return Math.min(1, Math.max(0, (scale - minZoom) / range));`
    js_min(1.0, js_max(0.0, (scale - min_zoom) / range))
}

/// `bindZoomChrome`'s closure state (L/zoom-chrome.ts:56-138).
#[derive(Clone, Debug, Default)]
struct ChromeBind {
    /// A binding exists for the current `isActive` epoch.
    bound: bool,
    /// The committed zoom / min / max the binding was created at (:298-308).
    zoom: Option<f64>,
    min: Option<f64>,
    max: Option<f64>,
    /// `holdZoomed`.
    hold: bool,
    /// `writtenZoomed` (`null` = never written `data-zoomed`).
    written_zoomed: Option<bool>,
    /// `el.style.getPropertyValue(progressVar)` read back before each write (:100-110).
    applied_progress: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct ZoomEngine {
    /// `createZoomSession(() => sessionDepsRef.current)` (:250-285).
    session: ZoomSession,
    /// `useZoomGestures(...)` (:324-341). Created on the first `split()`; see `docs/icr/C-ZENGINE.md`.
    gestures: Option<ZoomGestures>,
    props: ZoomProps,
    /// `prefers-reduced-motion` sampled once at render (:62-68, GES-401).
    reduced_motion: bool,
    /// `containerRef` rect — the `stage` of the layout (GES-303).
    host: Rect,
    /// `stageElementRef ?? dialogElementRef` rect (GES-303).
    viewport: Rect,
    /// Resolved untransformed media size (GES-302).
    content: Size,
    /// `containerSize` state (`ResizeObserver`, :108-139).
    container_size: Option<Size>,
    /// `imageDimensions` state (`detect()`, :141-169).
    image_dims: Option<Size>,
    /// `layoutCacheRef` (:91-97, :190-216): frame-scoped, busted at the next frame / drag start.
    layout_cache: Cell<Option<StageLayout>>,
    /// `poseSnap` (`controller.getSnapshot()`, GES-750) mirrored from the commit notifications.
    committed: Pose,
    /// The committed zoom last reported as `onZoomChange` (`:291-293`).
    reported_zoom: Option<f64>,
    /// `bindZoomChrome` state (GES-752).
    chrome_bind: ChromeBind,
}

impl ZoomEngine {
    /// L/lightbox-zoom-runtime.tsx:60-266. The pose controller starts at `{minZoom, 0, 0}` (:63-71).
    ///
    /// `index` is the slide this engine belongs to. ramka only reads `activeIndex` through the slide-reset
    /// effect (:285-289), which resets **every** mounted engine (GES-130c), so nothing here is keyed on it.
    pub fn new(index: usize, props: ZoomProps, reduced_motion: bool) -> Self {
        let _ = index;
        ZoomEngine {
            session: ZoomSession::new(props.min_zoom, reduced_motion),
            gestures: None,
            props,
            reduced_motion,
            host: Rect::default(),
            viewport: Rect::default(),
            content: Size::default(),
            container_size: None,
            image_dims: None,
            layout_cache: Cell::new(None),
            committed: Pose::new(props.min_zoom, 0.0, 0.0),
            reported_zoom: None,
            chrome_bind: ChromeBind::default(),
        }
    }

    /// L/lightbox-zoom.tsx:113-118 props live for the component's whole life; the engine reads them per
    /// call. `minZoom` is a dependency of the slide reset (:285-289) and `maxZoom` of the chrome bind
    /// (:298-308).
    pub fn set_props(&mut self, props: ZoomProps) {
        let min_changed = props.min_zoom != self.props.min_zoom;
        self.props = props;
        if min_changed {
            self.reset_for_slide_change();
        }
    }

    /// The binding's measurement pass: host/stage/viewport rects, the resolved media size (GES-302) and the
    /// image-detection result (:141-169).
    pub fn measure(&mut self, m: &ZoomMeasure) {
        self.host = m.host;
        self.viewport = m.viewport;
        self.content = m.content;
        // `measure()` (:113-127): the host rect size, on mount and on every host resize. Sticky once set.
        let container = Size::new(m.host.width, m.host.height);
        if self.container_size != Some(container) {
            self.container_size = Some(container);
        }
        // `detect()` (:145-152): the first image with `naturalWidth > 0`; no image leaves the previous
        // dimensions in place (that is what keeps the GES-301 quirk reachable).
        if m.image_changed
            && let Some(natural) = m.image_natural.filter(|natural| natural.width > 0.0)
        {
            self.image_dims = Some(natural);
        }
    }

    /// `replacePose` reset + GES-301 quirk. L/lightbox-zoom-runtime.tsx:283-289: every mounted engine
    /// resets on *any* active-index change (GES-130c), and the same effect clears `imageDimensions` — which
    /// leaves the auto `maxZoom` at 4 until the next image load or DOM mutation (GES-301 quirk, GES-V9).
    pub fn on_active_index_change(&mut self, active: usize) {
        // `active` is informational: the effect's dependency is the value, not this slide's index.
        let _ = active;
        self.reset_for_slide_change();
    }

    /// `sessionDepsRef.current` (:255-276): a fresh deps snapshot per call, the layout being the
    /// frame-scoped `measureStageLayout()` (GES-303).
    pub fn deps(&self) -> ZoomSessionDeps {
        ZoomSessionDeps {
            min_zoom: self.props.min_zoom,
            max_zoom: self.max_zoom(),
            reduced_motion: self.reduced_motion,
            layout: self.measure_stage_layout(),
        }
    }

    pub fn session_mut(&mut self) -> &mut ZoomSession {
        &mut self.session
    }

    /// `useZoomGestures(...)` holds both halves: the recogniser drives the session's actions.
    pub fn split(&mut self) -> (&mut ZoomGestures, &mut ZoomSession) {
        let gestures = self.gestures.get_or_insert_with(ZoomGestures::new);
        (gestures, &mut self.session)
    }

    pub fn props(&self) -> ZoomProps {
        self.props
    }

    /// GES-750: the public Zoom state as of the last **commit**. `zoom` is the committed zoom (a discrete
    /// step commits its target immediately, so `can_zoom_in/out` flip at the animation's start), offsets
    /// lag during pan-only gestures (`setPose` commits only on a zoom change or an explicit commit).
    pub fn state(&self) -> ZoomState {
        let committed = self.committed_pose();
        let max_zoom = self.max_zoom();
        ZoomState {
            zoom: committed.zoom,
            max_zoom,
            offset_x: committed.offset_x,
            offset_y: committed.offset_y,
            can_zoom_in: committed.zoom < max_zoom,
            can_zoom_out: committed.zoom > self.props.min_zoom,
            dragging: self.session.dragging(),
        }
    }

    /// What `Lightbox.Zoom` renders for this slide (GES-751): the wrapper's live pose (`getPose`/the WAAPI
    /// visual), `data-zoom`, the cursor and the emulated `touch-action`.
    pub fn view(&self) -> ZoomView {
        let committed = self.state();
        let min_zoom = self.props.min_zoom;
        ZoomView {
            visual: self.session.controller().visual_pose(),
            committed,
            // `zoom: (value) => value > 1 ? { 'data-zoom': '' } : null` (lightbox-zoom.tsx:83-92):
            // the literal 1, not `minZoom` (GES-751).
            data_zoom: committed.zoom > 1.0,
            // `cursor: dragging ? 'grabbing' : zoom > 1 ? 'grab' : undefined` (:390-398).
            cursor: if committed.dragging {
                ZoomCursor::Grabbing
            } else if committed.zoom > 1.0 {
                ZoomCursor::Grab
            } else {
                ZoomCursor::Default
            },
            // `touchAction: zoom > minZoom ? 'none' : 'pan-x pan-y'` (:395, GES-201) — here `minZoom`.
            touch_pan_allowed: !(committed.zoom > min_zoom),
        }
    }

    /// GES-752 hold logic for the active slide's dialog chrome (`bindZoomChrome`, zoom-chrome.ts:44-138).
    /// Call once per frame for the active engine; `ChromeOut` carries only what changed.
    pub fn chrome(&mut self, is_active: bool) -> ChromeOut {
        // `if (!isActive || !el) return () => {};` (:56). The dialog element exists whenever Content is
        // mounted, so only the active gate remains; the cleanup unsubscribes and leaves the DOM as written.
        if !is_active {
            self.chrome_bind.bound = false;
            return ChromeOut::default();
        }
        self.sync_committed();
        let min_zoom = self.props.min_zoom;
        let max_zoom = self.max_zoom();
        let committed_zoom = self.committed_pose().zoom;
        // `useEffect(..., [isActive, minZoom, maxZoom, dialogElementRef, controller, zoom, wrapperRef])`
        // (:298-308): a new binding resets `holdZoomed` and `writtenZoomed` (:63-66).
        let rebind = !self.chrome_bind.bound
            || self.chrome_bind.zoom != Some(committed_zoom)
            || self.chrome_bind.min != Some(min_zoom)
            || self.chrome_bind.max != Some(max_zoom);
        if rebind {
            self.chrome_bind.bound = true;
            self.chrome_bind.zoom = Some(committed_zoom);
            self.chrome_bind.min = Some(min_zoom);
            self.chrome_bind.max = Some(max_zoom);
            self.chrome_bind.hold = false;
            self.chrome_bind.written_zoomed = None;
        }
        // `zoomAnimates()` (:113-116) then `tick()`/:115-137: sample the live animated zoom; the wrapper
        // computed-transform fallback recovers the very value the controller wrote, so `live ?? minZoom`
        // is the whole of it here.
        let (scale, animating) = {
            let controller = self.session.controller();
            let animates = matches!(
                controller.phase(),
                PosePhase::Settling | PosePhase::Discrete
            ) && controller.animates_zoom();
            if animates {
                (
                    controller.get_live_animated_zoom().unwrap_or(min_zoom),
                    true,
                )
            } else {
                (controller.get_pose().zoom, false)
            }
        };
        self.publish_chrome(scale, animating, min_zoom, max_zoom, committed_zoom)
    }

    /// Frame step: the recogniser's timers, then the session's rAF work, then the committed-zoom report.
    pub fn on_frame(&mut self, fc: FrameClock, gctx: &GestureCtx) -> Vec<EngineEvent> {
        // The layout cache only lives for the current frame: the `layoutCacheRafRef` callback that nulls it
        // runs at the frame boundary (:190-216, GES-303).
        self.layout_cache.set(None);
        let mut out = Vec::new();
        // (a) `zoomingTimerRef` / `wheelPinchSnapTimerRef` are setTimeouts (use-zoom-gestures.ts:273, :867),
        // which fire before the frame's rAF work; (c) the session's snap/pan-physics steps and the pose
        // player's finish detection follow.
        if let Some(gestures) = self.gestures.as_mut() {
            gestures.on_frame(fc, &mut self.session, gctx);
        }
        let deps = self.deps();
        let mut events = self.session.on_frame(fc, &deps);
        // `whenZoomAnimationSettled(cb)` runs its job synchronously inside `onfinish` (GES-501, ICR
        // C-POSE-2); anything that job writes comes back as fresh session events in the same task.
        while !events.is_empty() {
            let mut deferred = Vec::new();
            for event in events {
                match event {
                    SessionEvent::Haptic => out.push(EngineEvent::Haptic),
                    // `setDraggingUi` (:167-183) is the React flag `state()` reads from the session;
                    // its `invalidateLayoutCache` is the cache bust already done at the frame boundary.
                    SessionEvent::Dragging(_) => {}
                    SessionEvent::RunDeferred(job) => deferred.push(job),
                }
            }
            for job in deferred {
                // Only the recogniser queues these, so it exists whenever one arrives.
                if let Some(gestures) = self.gestures.as_mut() {
                    gestures.run_deferred(job, &mut self.session, gctx);
                }
            }
            events = self.session.take_events();
        }
        self.sync_committed();
        // `useEffect(() => onZoomChangeRef.current?.(zoom), [zoom])` (:291-293): after every committed zoom
        // value change, including the mount value (GES-750).
        let zoom = self.committed_pose().zoom;
        if self.reported_zoom != Some(zoom) {
            self.reported_zoom = Some(zoom);
            out.push(EngineEvent::ZoomChange(zoom));
        }
        out
    }

    /// Earliest armed recogniser timer (the 350 ms `zooming` clear / 120 ms wheel-pinch end). The session owns
    /// only rAF work, so there is nothing else to report.
    pub fn next_deadline(&self) -> Option<Ms> {
        self.gestures
            .as_ref()
            .and_then(|gestures| gestures.next_deadline())
    }

    pub fn wants_frame(&self) -> bool {
        self.session.wants_frame()
    }

    // ----- private -----

    /// `session.dispose()` + `controller.replacePose({zoom: minZoom, offsetX: 0, offsetY: 0})` +
    /// `setImageDimensions(null)`, in that order (L/lightbox-zoom-runtime.tsx:285-289).
    fn reset_for_slide_change(&mut self) {
        self.session.stop_zoom_snap();
        let pose = Pose::new(self.props.min_zoom, 0.0, 0.0);
        self.session.controller_mut().replace_pose(pose, None);
        self.committed = pose;
        // The GES-301 quirk: the reset runs after the detection effect and drops the image dimensions.
        self.image_dims = None;
    }

    /// `maxZoom` (L/lightbox-zoom-runtime.tsx:128-139).
    fn max_zoom(&self) -> f64 {
        if let Some(max_zoom) = self.props.max_zoom {
            return max_zoom;
        }
        let (Some(image), Some(container)) = (self.image_dims, self.container_size) else {
            return DEFAULT_MAX_ZOOM_FALLBACK;
        };
        compute_max_zoom(
            image.width,
            image.height,
            container.width,
            container.height,
            self.props.min_zoom,
            DEFAULT_MAX_ZOOM_FALLBACK,
        )
    }

    /// `controller.getSnapshot()` (L/pose-controller.ts:589-596) for the frozen pose API (ICR C-POSE-3 /
    /// C-ZENGINE-1). Exact while idle, during tracking and for a discrete tween; during a settle the commit is
    /// deferred to the finish (:313-419) so the mirrored snapshot stays where the settle started.
    fn committed_pose(&self) -> Pose {
        let controller = self.session.controller();
        match controller.phase() {
            // `getPose()` is the stored pose, i.e. the committed target of a discrete tween (:174-180,
            // GES-404).
            PosePhase::Discrete => controller.get_pose(),
            // Idle/tracking: pan-only writes do not commit (:273-298), so the mirror holds — unless the live
            // zoom moved, which only a zoom-changing `setPose` can do and that commits the whole pose.
            PosePhase::Idle | PosePhase::Tracking => {
                let live = controller.get_pose();
                if live.zoom != self.committed.zoom {
                    live
                } else {
                    self.committed
                }
            }
            // A settle commits at its finish (:313-419): the mirror stays where the settle started.
            PosePhase::Settling => self.committed,
        }
    }

    /// Drain the commit notifications into the snapshot mirror (ICR C-ZENGINE-1).
    fn sync_committed(&mut self) {
        if !self.session.controller_mut().take_notify().committed {
            return;
        }
        // A settle never commits before it finishes, so a notification can only describe the stored pose.
        if self.session.controller().phase() != PosePhase::Settling {
            self.committed = self.session.controller().get_pose();
        }
    }

    /// `measureStageLayout()` (L/lightbox-zoom-runtime.tsx:190-207) over the frame-scoped cache.
    fn measure_stage_layout(&self) -> Option<StageLayout> {
        if let Some(cached) = self.layout_cache.get() {
            return Some(cached);
        }
        // `containerRef.current?.getBoundingClientRect() ?? null`: the host exists while the Zoom part is
        // mounted, so the layout is never `null` (an unmeasured host is 0×0).
        let content = self.resolve_content_size();
        let layout = StageLayout {
            stage: self.host,
            viewport: self.viewport,
            content_width: content.width,
            content_height: content.height,
        };
        self.layout_cache.set(Some(layout));
        Some(layout)
    }

    /// `resolveContentSize(fallbackRect)` (L/lightbox-zoom-runtime.tsx:172-188): the media / first-image
    /// layout size when its width is non-zero, else the host rect. The binding resolves the
    /// `[data-ramka-media]` → `img` order (GES-302); ramka's own `fallbackRect` is the host rect.
    fn resolve_content_size(&self) -> Size {
        if self.content.width > 0.0 {
            self.content
        } else {
            Size::new(self.host.width, self.host.height)
        }
    }

    /// `publish(scale, phaseAnimatingZoom)` (L/zoom-chrome.ts:68-111).
    fn publish_chrome(
        &mut self,
        scale: f64,
        animating: bool,
        min_zoom: f64,
        max_zoom: f64,
        committed_zoom: f64,
    ) -> ChromeOut {
        let progress = zoom_progress_from_scale(scale, min_zoom, max_zoom);
        let committed_progress = zoom_progress_from_scale(committed_zoom, min_zoom, max_zoom);
        let mut out = ChromeOut::default();
        let (zoomed, progress_value) = if progress > 0.0 || committed_progress > 0.0 {
            self.chrome_bind.hold = true;
            (true, Some(progress))
        } else if animating && self.chrome_bind.hold {
            (true, Some(0.0))
        } else {
            self.chrome_bind.hold = false;
            (false, None)
        };
        if self.chrome_bind.written_zoomed != Some(zoomed) {
            self.chrome_bind.written_zoomed = Some(zoomed);
            out.zoomed = Some(zoomed);
        }
        // `const desired = progressValue ?? ''; if (desired !== applied)`: `applied` is the inline var read
        // back from the DOM, so a Content re-render that wipes it cannot swallow an update. The binding
        // applies `ChromeOut` itself, so the emulated read-back is the value last asked for.
        if self.chrome_bind.applied_progress != progress_value {
            self.chrome_bind.applied_progress = progress_value;
            out.progress = Some(progress_value);
        }
        out
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
