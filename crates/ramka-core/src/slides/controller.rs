//! Port of `L/lightbox-slides.tsx` behaviour: programmatic jump (two-frame window), scroll observation +
//! `process()`, settle, navigation lock + 140 ms watchdog, speculative touch lock, pinch interrupt, refit
//! generations, preload gating.
//!
//! Spec: GES-110…130, 158, UI-003, UI-006, AT-E06/E07. Owner: **C-SLIDES**. Position `p` is the inline
//! position (GES-103) owned by the [`super::Scroller`]; jumps are requested via `SlidesEffect::JumpTo`.
//! Fields private; type stays `Clone + Debug`.
//!
//! Card ids that belong to other machines (cited so the card's list is fully accounted for): GES-111
//! (loop is index-level — C-KEYS/C-ROOT wrap the index, this module only ever jumps across the track),
//! GES-124 (the discrete-navigation gate lives in C-ROOT; this module exposes [`SlidesController::locked`]
//! for it), GES-125 (direction is C-ROOT's commit), GES-129 (the pull scroll lock is C-PULL's) and GES-130
//! (a/b/c live in C-ZENGINE; this module only consumes `active_zoom` at rest and never touches zoom).
//!
//! Browser workarounds ported as bookkeeping only (they have no core analogue — the port's instant
//! `JumpTo` is not subject to snap and WebKit's tile re-raster is the binding's business):
//! - the `scrollSnapType: 'none'` suppression around a jump (:379-392) — the depth counter is kept as the
//!   record of open suppress slots, but nothing reads it: the port's `JumpTo` is a plain write the emulated
//!   scroller never snaps, so the `depth === 0` restore (:390-392) has no analogue;
//! - the `REPAINT_IDLE_MS` slide re-raster after a jump settles (:401-409, :163);
//! - `ssrSlideShift` / server-paint handoff (:512-525, :274-301) — no server paint in core;
//! - `notifySlidesViewport()` — the view is rebuilt from this controller every frame.
//!
//! Environment: the reference engine is Chrome desktop (docs/DECISIONS.md), so `scrollend` is reliable
//! (:572) and the 140 ms quiet-gap fallback only arms after a trackpad pinch interrupt or a touch that lifted
//! while the lock was held (GES-122).

use crate::input::{TouchInput, TouchPhase};
use crate::js::{clamp_slides, hypot, js_max, js_min};
use crate::slides_geometry::{
    SlidesGeometry, measure_slides_geometry, slide_index_from_inline_position,
    slide_inline_position_for_index, slides_geometry_equal,
};
use crate::timers::{FrameRequest, Timer};
use crate::types::{Dir, FrameClock, Ms};
use crate::view::SlidesMeasure;

/// Quiet gap (ms without a scroll event) after which a user scroll counts as finished, in engines
/// without a *reliable* `scrollend` (L/lightbox-slides.tsx:156, GES-122).
pub const SCROLL_IDLE_MS: f64 = 140.0;

/// Safari half-decoded-tile fix debounce (L/lightbox-slides.tsx:163). DOM-only; kept for the record.
pub const REPAINT_IDLE_MS: f64 = 120.0;

/// Touch travel (px) at which a single finger locks navigation speculatively (:660, GES-123).
pub const TOUCH_LOCK_PX: f64 = 10.0;

/// `'onscrollend' in window && !isFirefox()` (L/lightbox-slides.tsx:572) with the reference engine
/// (Chrome desktop, docs/DECISIONS.md): reliable.
pub const SCROLLEND_RELIABLE: bool = true;

/// Facts the controller reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlidesCtx {
    pub active_index: usize,
    pub item_count: usize,
    /// Active slide committed zoom (GES-130).
    pub active_zoom: f64,
    pub dir: Dir,
    pub loop_: bool,
}

/// Cross-machine writes requested by the controller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SlidesEffect {
    /// `setActiveIndex(i, 'scroll')`.
    AdoptIndex(usize),
    /// Instant scroller write of inline position `p` (programmatic jump, GES-110).
    JumpTo(f64),
    /// Stop scroller motion (GES-155/126).
    StopScroller,
}

/// L/lightbox-slides.tsx:172-174 private `clamp` is [`crate::js::clamp_slides`] (GES-011).
#[derive(Clone, Debug)]
pub struct SlidesController {
    /// `preload` prop (LightboxSlidesPreloadContext, :89, :185): neighbours whose Item content mounts
    /// (GES-128).
    preload: usize,
    /// `geometryRef` (context `slidesGeometryRef`, :208).
    geometry: SlidesGeometry,
    /// `measuredSizeRef` (:236) — only its "has anything been measured yet" half is needed: the size
    /// comparison of `refitIfResized` (:476-483) is subsumed by the geometry comparison below, which is
    /// stricter (a matching viewport size never implies a matching layout, :230-235). `false` until the
    /// first [`Self::measure`].
    measured: bool,
    /// `viewport.scrollWidth` / `clientWidth` at the last measure (:369).
    scroll_width: f64,
    client_width: f64,
    /// `programmaticRef` (:214): the two-frame window of our own jump.
    programmatic: bool,
    /// `jumpTargetRef` (:215), initial `0`.
    jump_target: f64,
    /// `jumpGenRef` (:217).
    jump_gen: u64,
    /// `snapSuppressDepthRef` (:223) — DOM-only (see module doc).
    snap_suppress_depth: i32,
    /// `resizingRef` (:229).
    resizing: bool,
    /// `resizeGenRef` (:238).
    resize_gen: u64,
    /// Generation captured when `refit`'s outer frame ran, for the inner frame's stale check (:456-459).
    resize_inner_gen: u64,
    /// Generation captured by the jump tail for the follow-up frame's stale check (:401-403).
    jump_clear_gen: u64,
    /// `sawScrollSinceLock` (:541).
    saw_scroll_since_lock: bool,
    /// `navigationLockedRef` (UI-003).
    navigation_locked: bool,
    /// `pinchInterruptedRef` (:252, GES-126).
    pinch_interrupted: bool,
    /// `touchLiftedWhileLockedRef` (:269, GES-123).
    touch_lifted_while_locked: bool,
    /// `touchStartX/Y` (:661).
    touch_start_x: f64,
    touch_start_y: f64,
    /// `sawSingleFinger` (:663).
    saw_single_finger: bool,
    /// `singleFingerSlid` (:664).
    single_finger_slid: bool,
    /// `hadMultiTouch` (:665).
    had_multi_touch: bool,
    /// The coalesced `process` frame (`frame`, :542/:650).
    process_frame: FrameRequest,
    /// `scrollToIndex`'s first rAF (:385).
    jump_restore_frame: FrameRequest,
    /// `scrollToIndex`'s follow-up rAF (:401).
    jump_clear_frame: FrameRequest,
    /// `refit`'s outer rAF (:453).
    resize_outer_frame: FrameRequest,
    /// `refit`'s inner rAF (:454).
    resize_inner_frame: FrameRequest,
    /// `idleTimerRef` (:243).
    idle_timer: Timer,
    /// Last observed inline position — `readInlineScroll(viewport, dir)` at the last event (:330).
    position: f64,
}

impl SlidesController {
    /// Slides `preload` prop (default 1).
    pub fn new(preload: usize) -> Self {
        SlidesController {
            preload,
            geometry: SlidesGeometry::default(),
            measured: false,
            scroll_width: 0.0,
            client_width: 0.0,
            programmatic: false,
            jump_target: 0.0,
            jump_gen: 0,
            snap_suppress_depth: 0,
            resizing: false,
            resize_gen: 0,
            resize_inner_gen: 0,
            jump_clear_gen: 0,
            saw_scroll_since_lock: false,
            navigation_locked: false,
            pinch_interrupted: false,
            touch_lifted_while_locked: false,
            touch_start_x: 0.0,
            touch_start_y: 0.0,
            saw_single_finger: false,
            single_finger_slid: false,
            had_multi_touch: false,
            process_frame: FrameRequest::new(),
            jump_restore_frame: FrameRequest::new(),
            jump_clear_frame: FrameRequest::new(),
            resize_outer_frame: FrameRequest::new(),
            resize_inner_frame: FrameRequest::new(),
            idle_timer: Timer::new(),
            position: 0.0,
        }
    }

    /// Refit on geometry change (GES-127). L/lightbox-slides.tsx:415-421 (`measure`) + :436-466
    /// (`refit`) + :476-483 (`refitIfResized`).
    ///
    /// This is the only entry point that receives layout, so it also performs the `refitIfResized` check
    /// the TS repeats at every scroll entry point (ICR C-SLIDES-1): the caller must hand it the frame's
    /// [`SlidesMeasure`] before that frame's index commit and before its "position changed" / "scroll end"
    /// events are dispatched.
    pub fn measure(
        &mut self,
        m: &SlidesMeasure,
        c: &SlidesCtx,
        fc: FrameClock,
    ) -> Vec<SlidesEffect> {
        let prev = self.geometry.clone();
        // `const prev = geometryRef.current; measure(viewport);` (:417-419) — `measure` itself (:415-421)
        // stores `measuredSizeRef` and `geometryRef` before anything is compared.
        let first = !self.measured;
        self.measured = true;
        self.scroll_width = m.scroll_width;
        self.client_width = m.client_width;
        self.geometry = measure_slides_geometry(m, c.dir);
        if first {
            // The mount layout effect measures without re-pinning (:486-490); the jump is the activeIndex
            // effect's job (:513-525), so the ResizeObserver's initial callback finds equal geometry and
            // returns (:430-435).
            return Vec::new();
        }
        // `if (prev && slidesGeometryEqual(prev, geometryRef.current)) return;` (:441). This is the guard
        // `refit` itself uses, so the `refitIfResized` size comparison (:476-483) can only *schedule* a
        // refit, never change its decision: a matching viewport size proves nothing (:230-235) and a size
        // change with equal geometry (e.g. height-only) re-pins nothing, leaving the user's swipe the
        // user's. Item-count changes re-measure through the observer being re-observed (:492-494) and land
        // here with a different geometry.
        if slides_geometry_equal(&prev, &self.geometry) {
            return Vec::new();
        }
        self.refit(c, fc)
    }

    /// L/lightbox-slides.tsx:436-466 `refit` (GES-127). Re-pins `activeIndex` and holds scroll→index
    /// updates until the double-rAF settle.
    fn refit(&mut self, c: &SlidesCtx, fc: FrameClock) -> Vec<SlidesEffect> {
        self.resize_gen += 1;
        self.resizing = true;
        self.pinch_interrupted = false;
        self.touch_lifted_while_locked = false;
        self.navigation_locked = false;
        self.idle_timer.clear();

        // `notifySlidesViewport()` (:451) — the view is rebuilt from this controller every frame.
        let mut effects = Vec::new();
        if let Some(target) = self.scroll_to_index(c.active_index as i64, self.position, fc) {
            // `writeInlineScroll` (:450 → :384).
            self.position = target;
            effects.push(SlidesEffect::JumpTo(target));
        }

        // `requestAnimationFrame(() => requestAnimationFrame(() => {…}))` (:453-463).
        self.resize_outer_frame.request(fc.frame);
        effects
    }

    /// L/lightbox-slides.tsx:362-413 `scrollToIndex`: jump to a slide's exact snap offset (GES-110,
    /// UI-006). Returns the written inline position, or `None` when already parked (< 1 px, no
    /// programmatic window).
    fn scroll_to_index(&mut self, index: i64, p: f64, fc: FrameClock) -> Option<f64> {
        // `const max = viewport.scrollWidth - viewport.clientWidth;` (:369).
        let max = self.scroll_width - self.client_width;
        // `clamp(slideInlinePositionForIndex(index, geometryRef.current), 0, max > 0 ? max : 0)` (:370).
        let target = clamp_slides(
            slide_inline_position_for_index(index, &self.geometry),
            0.0,
            if max > 0.0 { max } else { 0.0 },
        );
        if (p - target).abs() < 1.0 {
            return None;
        }

        self.programmatic = true;
        self.jump_target = target;
        self.jump_gen += 1;
        // `if (snapSuppressDepthRef.current === 0) viewport.style.scrollSnapType = 'none';` (:379-382)
        // is DOM-only: the port's `JumpTo` is an instant write the emulated scroller does not snap.
        self.snap_suppress_depth += 1;

        // `writeInlineScroll(viewport, dir, target)` (:384, GES-103): the caller applies `JumpTo`.

        // `requestAnimationFrame(() => {…})` (:385).
        self.jump_restore_frame.request(fc.frame);
        Some(target)
    }

    /// `activeIndex` committed (same frame, before paint): GES-110 jump (:513-525).
    pub fn on_index_commit(
        &mut self,
        c: &SlidesCtx,
        fc: FrameClock,
        position: f64,
    ) -> Vec<SlidesEffect> {
        self.position = position;
        // `const derived = indexFromScroll(viewport);` (:522).
        let derived = slide_index_from_inline_position(position, &self.geometry);
        // `if (derived !== activeIndex) scrollToIndex(activeIndex);` (:523).
        if derived == c.active_index {
            return Vec::new();
        }
        if let Some(target) = self.scroll_to_index(c.active_index as i64, position, fc) {
            self.position = target;
            return vec![SlidesEffect::JumpTo(target)];
        }
        Vec::new()
    }

    /// "position changed" (≙ `scroll`), GES-120. L/lightbox-slides.tsx:639-651. The event itself is the
    /// GES-158 contract: one per frame in which `p` changes for any reason, programmatic jumps included —
    /// the GES-110 window (`programmatic` / parked on the jump target) is what keeps those from locking.
    pub fn on_position(&mut self, p: f64, _c: &SlidesCtx, fc: FrameClock) {
        self.position = p;
        // `refitIfResized()` (:645) — performed by [`Self::measure`] (ICR C-SLIDES-1).
        if !self.programmatic && !self.resizing && !self.is_parked_on_jump_target(p) {
            self.lock_user_scroll(fc.now);
            self.saw_scroll_since_lock = true;
        }
        // `if (frame === 0) frame = requestAnimationFrame(process);` (:650) — a scroll listener runs in
        // the frame's scroll steps, before its animation-frame callbacks (PLAN §3.2).
        self.process_frame.request_in_scroll_step(fc);
    }

    /// `scrollend` (≙ "scroll end"), GES-121 in the GES-158 event pair (the scroller raises it at rest).
    /// L/lightbox-slides.tsx:543-562 `settle`.
    pub fn on_scroll_end(&mut self, c: &SlidesCtx) -> Vec<SlidesEffect> {
        self.settle(c)
    }

    /// Touch start/move/end on the scrollport (GES-123 speculative lock). L/lightbox-slides.tsx:660-729.
    pub fn on_touch(
        &mut self,
        ev: &TouchInput,
        c: &SlidesCtx,
        _fc: FrameClock,
    ) -> Vec<SlidesEffect> {
        // The TS touch listeners schedule no frames (they only lock / arm the idle timer).
        match ev.phase {
            TouchPhase::Start => {
                if ev.touches > 1 {
                    self.had_multi_touch = true;
                    if self.saw_single_finger && self.single_finger_slid && is_at_rest_zoom(c) {
                        self.lock_user_scroll(ev.t);
                    }
                    return Vec::new();
                }
                if ev.touches == 1 {
                    self.saw_single_finger = true;
                    self.single_finger_slid = false;
                    self.touch_start_x = ev.x;
                    self.touch_start_y = ev.y;
                    self.touch_lifted_while_locked = false;
                }
                Vec::new()
            }
            TouchPhase::Move => {
                self.on_touch_move(ev, c);
                Vec::new()
            }
            TouchPhase::End | TouchPhase::Cancel => self.on_touch_end(ev, c),
        }
    }

    /// L/lightbox-slides.tsx:690-707 `onTouchMove`.
    fn on_touch_move(&mut self, ev: &TouchInput, c: &SlidesCtx) {
        // A leftover finger after a pinch is not a gallery swipe (:694).
        if self.had_multi_touch {
            return;
        }
        if ev.touches != 1 || !self.saw_single_finger || self.single_finger_slid {
            return;
        }
        let dx = ev.x - self.touch_start_x;
        let dy = ev.y - self.touch_start_y;
        if hypot(dx, dy) < TOUCH_LOCK_PX {
            return;
        }
        self.single_finger_slid = true;
        // Horizontal slide → gallery swipe. Vertical → pull-to-dismiss (:704).
        if is_at_rest_zoom(c) && dx.abs() >= dy.abs() {
            self.lock_user_scroll(ev.t);
        }
    }

    /// L/lightbox-slides.tsx:708-729 `onTouchEnd` (`touchend` + `touchcancel`).
    fn on_touch_end(&mut self, ev: &TouchInput, c: &SlidesCtx) -> Vec<SlidesEffect> {
        if ev.touches > 0 {
            return Vec::new();
        }
        self.saw_single_finger = false;
        self.single_finger_slid = false;
        self.had_multi_touch = false;
        if self.navigation_locked && !self.saw_scroll_since_lock {
            // Speculative touch lock with no compositor scroll: nothing will emit `scrollend` (:716-718).
            self.settle(c)
        } else if self.navigation_locked {
            // Real scroll seen and every finger is up: arm the quiet-gap release (:726-727).
            self.touch_lifted_while_locked = true;
            self.arm_idle_fallback(ev.t);
            Vec::new()
        } else {
            Vec::new()
        }
    }

    /// Trackpad pinch / ctrl-or-meta wheel during a locked scroll (GES-126). L/lightbox-slides.tsx:735-743.
    pub fn on_pinch_interrupt(&mut self, now: Ms) {
        if !self.navigation_locked {
            return;
        }
        self.pinch_interrupted = true;
        self.arm_idle_fallback(now);
    }

    /// Timers (140 ms watchdog) then rAF passes (`process()`, jump second frame, refit).
    pub fn on_frame(&mut self, fc: FrameClock, c: &SlidesCtx, position: f64) -> Vec<SlidesEffect> {
        let mut p = position;
        self.position = p;
        let mut effects = Vec::new();

        // (a) `setTimeout(settle, SCROLL_IDLE_MS)` (:587).
        if self.idle_timer.fire(fc.now) {
            effects.extend(self.settle(c));
        }

        // (c2) `scrollToIndex`'s rAF (:385-400).
        if self.jump_restore_frame.take(fc) {
            // `snapSuppressDepthRef.current = Math.max(0, snapSuppressDepthRef.current - 1);` (:389);
            // the `=== 0` restore is DOM-only (:390-392).
            self.snap_suppress_depth = if self.snap_suppress_depth > 0 {
                self.snap_suppress_depth - 1
            } else {
                0
            };
            // `if (!vp || gen !== jumpGenRef.current) return;` (:393): a superseded chain never writes,
            // so this slot always represents the *latest* chain (see the module doc).
            if (p - self.jump_target).abs() >= 1.0 {
                // Keep the programmatic window open through the restore write (:396-399).
                self.programmatic = true;
                let target = self.jump_target;
                self.position = target;
                p = target;
                effects.push(SlidesEffect::JumpTo(target));
            }
            // A superseded chain's follow-up frame is a no-op in the TS (stale gen, :401-403); drop it
            // so the latest chain's follow-up lands one frame after *this* frame.
            self.jump_clear_frame.cancel();
            self.jump_clear_gen = self.jump_gen;
            self.jump_clear_frame.request(fc.frame);
        }
        // …and its follow-up frame (:401-409).
        if self.jump_clear_frame.take(fc) && self.jump_gen == self.jump_clear_gen {
            self.programmatic = false;
            // `repaintTimerRef = setTimeout(repaintSlide, REPAINT_IDLE_MS)` (:404-408): DOM-only.
        }

        // (c3) `refit`'s double rAF (:453-463).
        if self.resize_outer_frame.take(fc) {
            // Same collapse of a superseded chain's inner frame (:456-459).
            self.resize_inner_frame.cancel();
            self.resize_inner_gen = self.resize_gen;
            self.resize_inner_frame.request(fc.frame);
        }
        if self.resize_inner_frame.take(fc) && self.resize_inner_gen == self.resize_gen {
            // Second pin after UA snap-after-layout / anchoring has settled (:458-459).
            if let Some(target) = self.scroll_to_index(c.active_index as i64, p, fc) {
                self.position = target;
                p = target;
                effects.push(SlidesEffect::JumpTo(target));
            }
            self.resizing = false;
        }

        // (c1) `process()` (:603-638) — last: it is the only callback registered from the *current*
        // frame's scroll steps (:650), so every other slot above was registered before it (HTML runs the
        // frame's animation-frame callbacks in registration order). Running it later matters when the jump
        // tail's follow-up frame (:401-403) clears `programmatic` in the same frame as a fling's scroll
        // event: the TS sees `programmatic === false` here and adopts the derived index, which the
        // "programmatic wins" order would lose.
        if self.process_frame.take(fc) {
            effects.extend(self.process(c, p));
        }

        self.position = p;
        effects
    }

    /// `navigationLocked` (UI-003).
    pub fn locked(&self) -> bool {
        self.navigation_locked
    }

    pub fn geometry(&self) -> &SlidesGeometry {
        &self.geometry
    }

    /// `pmax = max(0, scrollWidth - clientWidth)` (GES-104).
    pub fn pmax(&self) -> f64 {
        js_max(0.0, self.scroll_width - self.client_width)
    }

    /// ITM-002 / GES-128 visibility window. L/lightbox-item.tsx:156-161.
    pub fn item_visible(&self, index: usize, c: &SlidesCtx) -> bool {
        let linear_dist = (index as f64 - c.active_index as f64).abs();
        let distance = if c.loop_ && c.item_count > 0 {
            js_min(linear_dist, c.item_count as f64 - linear_dist)
        } else {
            linear_dist
        };
        distance <= self.preload as f64
    }

    pub fn next_deadline(&self) -> Option<Ms> {
        self.idle_timer.due()
    }

    pub fn wants_frame(&self) -> bool {
        self.process_frame.pending()
            || self.jump_restore_frame.pending()
            || self.jump_clear_frame.pending()
            || self.resize_outer_frame.pending()
            || self.resize_inner_frame.pending()
            || self.idle_timer.is_armed()
    }

    /// L/lightbox-slides.tsx:589-599 `lockUserScroll`.
    fn lock_user_scroll(&mut self, now: Ms) {
        if self.programmatic {
            return;
        }
        if !self.navigation_locked {
            self.saw_scroll_since_lock = false;
        }
        self.navigation_locked = true;
        self.arm_idle_fallback(now);
    }

    /// L/lightbox-slides.tsx:573-588 `armIdleFallback` (GES-122).
    fn arm_idle_fallback(&mut self, now: Ms) {
        self.idle_timer.clear();
        // `scrollend` is the settle signal when it is reliable and no pinch/touch-lift defeated it.
        if SCROLLEND_RELIABLE && !self.pinch_interrupted && !self.touch_lifted_while_locked {
            return;
        }
        self.idle_timer.start(now, SCROLL_IDLE_MS);
    }

    /// L/lightbox-slides.tsx:603-638 `process`: adopt a swipe-derived index (GES-120).
    fn process(&mut self, c: &SlidesCtx, p: f64) -> Vec<SlidesEffect> {
        if self.programmatic || self.resizing {
            // Undo a false fling lock taken earlier in the same frame (:609-620).
            self.clear_lock();
            return Vec::new();
        }
        if self.is_parked_on_jump_target(p) {
            // Late echo after the programmatic flag cleared (:624-632).
            self.clear_lock();
            return Vec::new();
        }
        // `scrollend` already settled (:635).
        if !self.navigation_locked {
            return Vec::new();
        }
        let derived = slide_index_from_inline_position(p, &self.geometry);
        if derived != c.active_index {
            return vec![SlidesEffect::AdoptIndex(derived)];
        }
        Vec::new()
    }

    /// L/lightbox-slides.tsx:543-562 `settle` (GES-121).
    fn settle(&mut self, c: &SlidesCtx) -> Vec<SlidesEffect> {
        // `if (frame !== 0) { cancelAnimationFrame(frame); frame = 0; }` (:544-547).
        self.process_frame.cancel();
        self.clear_lock();
        self.programmatic = false;
        // `refitIfResized()` (:555) — performed by [`Self::measure`] (ICR C-SLIDES-1).
        // Resize re-snap owns the marker — don't adopt a stale mid-layout index (:557-559).
        if self.resizing {
            return Vec::new();
        }
        let derived = slide_index_from_inline_position(self.position, &self.geometry);
        if derived != c.active_index {
            vec![SlidesEffect::AdoptIndex(derived)]
        } else {
            Vec::new()
        }
    }

    /// The shared "release the fling lock and its timers" block (:548-554, :611-619, :624-631).
    fn clear_lock(&mut self) {
        self.idle_timer.clear();
        self.saw_scroll_since_lock = false;
        self.pinch_interrupted = false;
        self.touch_lifted_while_locked = false;
        self.navigation_locked = false;
    }

    /// `isParkedOnJumpTarget()` (:601, GES-112).
    fn is_parked_on_jump_target(&self, p: f64) -> bool {
        (p - self.jump_target).abs() < 1.0
    }
}

/// `isAtRestZoom()`: `(activeZoomRef.current?.getZoom() ?? 1) <= 1 + 1e-6` (:666, GES-123).
fn is_at_rest_zoom(c: &SlidesCtx) -> bool {
    c.active_zoom <= 1.0 + 1e-6
}

#[cfg(test)]
#[path = "controller_tests.rs"]
mod tests;
