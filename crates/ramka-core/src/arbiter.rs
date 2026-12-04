//! Input arbiter: GES-200…209 dispatch order and consumption between pull, carousel and zoom, pointercancel
//! on claim, capture semantics, multi-touch gating, platform-default suppression flags, and geometric
//! `hit_target` (transformed zoom wrapper bounds, stage, strip, controls). Replaces DOM propagation.
//!
//! Spec: GES-200…209, 641, 860, UI-404. Owner: **I-ARBITER** (integrator). Fields private; `Clone + Debug`.
//!
//! # Model
//!
//! ramka's recognisers are DOM listeners at different depths (SPEC-gestures §2.5):
//! - zoom pointer listeners on the active slide's Zoom host (bubble) + a document capture listener that
//!   finalises tracked pointers (`L/use-zoom-gestures.ts:933-961`); zoom wheel/gesture listeners in capture
//!   on Stage (else Content) (`:963-1078`);
//! - pull pointer/touchmove/wheel listeners on Content (bubble, `L/use-pull-to-dismiss.ts:812-819`);
//! - the carousel's capture touch/wheel/gesture observers on the Slides scrollport
//!   (`L/lightbox-slides.tsx:745-753`) and the browser's own scroll-snap panning;
//! - the document-level native pinch guard (`L/use-native-pinch-guard.ts:29-83`) and the morph input guard
//!   (`L/vt-input-guard.ts`, document capture).
//!
//! The [`Arbiter`] replays that propagation on DOM-shaped [`Input`]s: it decides which listener sees each
//! event, in which order, with which (effective) target, and turns a carousel claim into `pointercancel`
//! for the other recognisers (GES-202). The recognisers themselves are reached through [`ArbiterHost`],
//! which `LightboxCore` implements over its sub-machines (each call builds that machine's context at the
//! moment of the call, so a recogniser sees the state the previous listener left, like synchronous DOM
//! dispatch).
//!
//! Emulated browser facts (not ramka code):
//! - **Implicit capture** (GES-206): touch and pen pointers keep their pointerdown target for the whole
//!   stream; mouse moves are hit-tested per event (the zoom host only sees moves over it).
//! - `setPointerCapture` by pull retargets the pointer to Content: the zoom host no longer sees its moves.
//! - **Native panning** (GES-151/201/203/204): a touch starting inside the scrollport is offered to the
//!   [`crate::slides::Scroller`] after its `touchmove` was dispatched; `may_claim` is false when any listener
//!   `preventDefault`ed the move (pull vertical lock, pinch guard, morph guard), when the start target lies in
//!   the active Zoom host while `zoom > minZoom` (`touch-action: none`), or for multi-touch sequences. On the
//!   first claim every recogniser tracking the pointer gets `pointercancel` and the browser sends no further
//!   pointer events for it.
//! - **Wheel scrolling**: after the listeners ran, the horizontal delta scrolls the carousel when the target is
//!   inside the scrollport, no listener `preventDefault`ed it and it is not a ctrl (pinch) wheel.
//! - **Click** (UI-404): `pointerdown` and `pointerup` both on Content itself (primary button, no
//!   pointercancel; a touch must stay within the tap slop) is a scrim click.
//! - **Hit-testing during a View Transition** (OPN-040/041, EMU-018): pointer input reaches nobody; a wheel
//!   stream that starts while the morph covers the screen targets the root for its whole run (latched across
//!   gaps < 50 ms, ICR C-GUARD-2).

use crate::input::{
    HitTarget, Input, MagnifyInput, MagnifyPhase, PointerInput, PointerPhase, ScrollPhase,
    TouchInput, TouchPhase, WheelInput,
};
use crate::input_guard::{WHEEL_STREAM_GAP_MS, WheelVerdict};
use crate::js::{hypot, js_max};
use crate::slides::scroller::Claim;
use crate::types::{Dir, Ms, Point, PointerKind, Rect};
use crate::view::Measurements;
use crate::zoom::gestures::Propagation;

/// Rendered zoom geometry of one slide (client px): the host box and the wrapper's *transformed* box
/// (GES-207). The wrapper is the host-sized box under `scale(z) translate(ox, oy)` about its centre.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WrapperRect {
    pub index: usize,
    /// Zoom host box (rendered, untransformed by the pose).
    pub host: Rect,
    /// Transformed wrapper bounds.
    pub rect: Rect,
}

impl WrapperRect {
    /// The wrapper (`width/height: 100%` of the host, `transform-origin: center`) under
    /// `scale(zoom) translate(offset_x px, offset_y px)` (L/pose-controller.ts:64-66, lightbox-zoom.tsx:360-378).
    pub fn from_pose(index: usize, host: Rect, zoom: f64, offset_x: f64, offset_y: f64) -> Self {
        let c = host.center();
        let w = host.width * zoom;
        let h = host.height * zoom;
        let cx = c.x + zoom * offset_x;
        let cy = c.y + zoom * offset_y;
        WrapperRect {
            index,
            host,
            rect: Rect::new(cx - w / 2.0, cy - h / 2.0, w, h),
        }
    }
}

/// Geometric hit test of `p` (client px) against the last measurements: the port's `event.target`.
///
/// Paint order of the lightbox subtree (top first): chrome controls, the docked strip, the Slides scrollport
/// (whose zoom wrappers may be enlarged by zoom but are clipped by the scrollport), Stage, Content itself.
/// Outside Content the point is on the Backdrop. Nothing is hit while Content is not measured.
pub fn hit_target(
    m: &Measurements,
    wrappers: &[WrapperRect],
    has_stage: bool,
    p: Point,
) -> HitTarget {
    let mut hit = HitTarget {
        has_stage,
        ..HitTarget::default()
    };
    let Some(content) = m.content else {
        return hit;
    };
    if !content.contains(p) {
        hit.backdrop = true;
        return hit;
    }
    hit.in_content = true;
    hit.in_stage = has_stage && m.stage.is_some_and(|r| r.contains(p));
    // Interactive chrome sits above the slides (GES-801: `button`, `[role=…]`).
    if m.controls.iter().any(|(_, r)| r.contains(p)) {
        hit.no_pull = true;
        return hit;
    }
    // The docked strip lives inside the scrollport (UI-619); its thumbnails are `role="tab"` buttons.
    if m.strip_rect.is_some_and(|r| r.contains(p)) {
        hit.strip = true;
        hit.no_pull = true;
        hit.slides = m.slides_rect.is_some_and(|r| r.contains(p));
        return hit;
    }
    let in_slides = m.slides_rect.is_some_and(|r| r.contains(p));
    if in_slides {
        hit.slides = true;
        // Topmost wrapper under the point: a raised (larger-scale) wrapper paints over its neighbours, later
        // slides over earlier ones otherwise (DOM order).
        let mut best: Option<(f64, &WrapperRect)> = None;
        for w in wrappers {
            if !w.rect.contains(p) {
                continue;
            }
            let scale = if w.host.width > 0.0 {
                w.rect.width / w.host.width
            } else {
                1.0
            };
            if best.is_none_or(|(s, _)| scale >= s) {
                best = Some((scale, w));
            }
        }
        if let Some((_, w)) = best {
            hit.zoom_wrapper = Some(w.index);
            // The wrapper is a DOM descendant of its host: the host subtree contains the point.
            hit.zoom_host = Some(w.index);
        } else if let Some(w) = wrappers.iter().rev().find(|w| w.host.contains(p)) {
            hit.zoom_host = Some(w.index);
        }
        return hit;
    }
    if hit.in_stage {
        return hit;
    }
    hit.content_self = true;
    hit
}

/// Which recogniser owns the current pointer stream.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Owner {
    #[default]
    None,
    Pull,
    Carousel,
    Zoom,
}

/// The recognisers and browser facts the arbiter dispatches to (implemented by `LightboxCore`).
pub trait ArbiterHost {
    /// Active slide whose Zoom recogniser is attached (GES-130a, GES-209). `None` = no Zoom mounted there.
    fn zoom_slide(&self) -> Option<usize>;
    /// The active Zoom host has `touch-action: none` (`zoom > minZoom`, GES-201).
    fn zoom_blocks_touch_pan(&self) -> bool;
    /// A View Transition is pending or running: pointer input hit-tests to the root (OPN-040).
    fn pointer_blocked(&self) -> bool;
    /// A View Transition covers the screen now (a wheel stream starting now targets the root, OPN-041).
    fn vt_covers(&self) -> bool;
    /// Slides direction (inline sign of horizontal wheel deltas).
    fn dir(&self) -> Dir;

    fn zoom_pointer_down(&mut self, ev: &PointerInput) -> Propagation;
    fn zoom_pointer_move(&mut self, ev: &PointerInput) -> Propagation;
    /// `pointerup` and `pointercancel` (GES-620); the recogniser ignores untracked ids.
    fn zoom_pointer_up(&mut self, ev: &PointerInput);
    fn zoom_wheel(&mut self, ev: &WheelInput) -> Propagation;
    fn zoom_magnify(&mut self, ev: &MagnifyInput) -> Propagation;

    fn pull_pointer_down(&mut self, ev: &PointerInput);
    /// Returns true when pull called `setPointerCapture` during this move.
    fn pull_pointer_move(&mut self, ev: &PointerInput) -> bool;
    fn pull_pointer_up(&mut self, ev: &PointerInput);
    fn pull_pointer_cancel(&mut self, ev: &PointerInput);
    /// GES-806: true ⇒ `preventDefault` (only effective on a cancelable move).
    fn pull_touch_move(&mut self, ev: &TouchInput) -> bool;
    fn pull_wheel(&mut self, ev: &WheelInput);

    /// Slides capture touch observers (GES-123).
    fn slides_touch(&mut self, ev: &TouchInput);
    /// Slides trackpad-pinch observer while locked (GES-126).
    fn slides_pinch_interrupt(&mut self, t: Ms);
    fn scroller_touch_start(&mut self, id: u32, x: f64, y: f64, t: Ms);
    fn scroller_touch_move(&mut self, id: u32, x: f64, y: f64, t: Ms, may_claim: bool) -> Claim;
    fn scroller_touch_end(&mut self, id: u32, t: Ms);
    fn scroller_touch_cancel(&mut self, id: u32);
    /// Native horizontal scrolling of the scrollport (GES-156). True if the scroller used the delta.
    fn scroller_wheel(
        &mut self,
        inline_delta: f64,
        phase: ScrollPhase,
        precise: bool,
        t: Ms,
    ) -> bool;

    fn guard_touch_start(&mut self);
    fn guard_touch_move(&mut self, cancelable: bool) -> bool;
    fn guard_touch_settled(&mut self, touches: u32);
    fn guard_wheel(&mut self, t: Ms, targets_root: bool) -> WheelVerdict;

    /// UI-404: a click whose pointerdown and target are Content itself.
    fn scrim_click(&mut self, t: Ms);
}

/// Chrome's touch tap slop: a touch that travelled further is a pan and produces no `click`
/// (docs/LIVE-MEASUREMENTS.md §1.2, 15 px Aura slop).
const TAP_SLOP_PX: f64 = 15.0;

/// One pointer the browser is tracking (`pointerdown` seen, no `pointerup`/`pointercancel` yet).
#[derive(Clone, Copy, Debug, PartialEq)]
struct PointerRec {
    id: u32,
    kind: PointerKind,
    /// The pointerdown target (implicit capture target for touch/pen, GES-206).
    down_target: HitTarget,
    down: Point,
    last: Point,
    /// Furthest distance from the down point (tap vs pan for `click`).
    travel: f64,
    /// The carousel claimed it: the browser sent `pointercancel` and sends nothing more (GES-202).
    cancelled: bool,
    /// `setPointerCapture` by pull: events retarget to Content.
    pull_captured: bool,
    /// Zoom stopped propagation on this pointer's last down/move (zoomed pan, pinch).
    zoom_owned: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Arbiter {
    pointers: Vec<PointerRec>,
    /// The touch whose start began the current touch sequence (the carousel's finger).
    primary_touch: Option<u32>,
    /// `touchstart` target of the current sequence (touch events keep it, like implicit capture).
    touch_target: Option<HitTarget>,
    /// Latest touch pointer to go down (the finger a `touchstart` describes).
    last_touch_down: Option<u32>,
    /// `pinchGestureActive` of the native pinch guard (L/use-native-pinch-guard.ts:32-46).
    pinch_guard_active: bool,
    /// The carousel claimed the current touch sequence.
    carousel_claimed: bool,
    /// `touch-action: none` of the sequence's start target (active Zoom host while `zoom > minZoom`),
    /// resolved at `touchstart` like the browser does (GES-201).
    touch_pan_blocked: bool,
    /// Last wheel time and the latched "targets the root" of its stream (ICR C-GUARD-2).
    wheel_last_t: Option<Ms>,
    wheel_targets_root: bool,
}

impl Arbiter {
    pub fn new() -> Self {
        Arbiter::default()
    }

    /// Owner of the most recent live pointer stream (diagnostics, tests).
    pub fn owner(&self) -> Owner {
        if self.carousel_claimed {
            return Owner::Carousel;
        }
        let Some(rec) = self.pointers.last() else {
            return Owner::None;
        };
        if rec.pull_captured {
            Owner::Pull
        } else if rec.zoom_owned {
            Owner::Zoom
        } else {
            Owner::None
        }
    }

    /// Pointers the browser still tracks (down, not up/cancelled).
    pub fn active_pointers(&self) -> usize {
        self.pointers.iter().filter(|p| !p.cancelled).count()
    }

    /// Forget every stream (Content unmounted: its listeners and captures are gone).
    pub fn reset(&mut self) {
        *self = Arbiter::default();
    }

    /// Dispatch one pointer/touch/wheel/magnify input (other inputs are ignored and return the default).
    pub fn dispatch(&mut self, ev: &Input, host: &mut dyn ArbiterHost) -> Propagation {
        match ev {
            Input::Pointer(p) => self.pointer(p, host),
            Input::Touch(t) => self.touch(t, host),
            Input::Wheel(w) => self.wheel(w, host),
            Input::Magnify(m) => self.magnify(m, host),
            _ => Propagation::default(),
        }
    }

    /// GES-200 pointer order: zoom (active host subtree only) → pull (Content), with `stopPropagation`.
    pub fn pointer(&mut self, ev: &PointerInput, host: &mut dyn ArbiterHost) -> Propagation {
        match ev.phase {
            PointerPhase::Down => self.pointer_down(ev, host),
            PointerPhase::Move => self.pointer_move(ev, host),
            PointerPhase::Up | PointerPhase::Cancel => self.pointer_end(ev, host),
        }
    }

    fn rec_index(&self, id: u32) -> Option<usize> {
        self.pointers.iter().position(|p| p.id == id)
    }

    fn pointer_down(&mut self, ev: &PointerInput, host: &mut dyn ArbiterHost) -> Propagation {
        // A stale record with the same id (missed up) is replaced: the browser reuses ids only after up.
        if let Some(i) = self.rec_index(ev.id) {
            self.pointers.remove(i);
        }
        // OPN-040: during a View Transition every pointer hits the root — no lightbox listener runs, and
        // the stream belongs to nobody (its later events are dropped too).
        let blocked = host.pointer_blocked();
        let pt = Point::new(ev.x, ev.y);
        self.pointers.push(PointerRec {
            id: ev.id,
            kind: ev.kind,
            down_target: if blocked {
                HitTarget::default()
            } else {
                ev.target
            },
            down: pt,
            last: pt,
            travel: 0.0,
            cancelled: blocked,
            pull_captured: false,
            zoom_owned: false,
        });
        if ev.kind == PointerKind::Touch {
            self.last_touch_down = Some(ev.id);
        }
        if blocked {
            return Propagation::default();
        }
        let target = ev.target;
        let mut prop = Propagation::default();
        // (1) Zoom host listener (bubble): the target is inside the active slide's host subtree.
        if let Some(active) = host.zoom_slide()
            && target.zoom_host == Some(active)
        {
            let zev = zoom_event(ev, active);
            prop = host.zoom_pointer_down(&zev);
            if prop.stop {
                if let Some(i) = self.rec_index(ev.id) {
                    self.pointers[i].zoom_owned = true;
                }
                return prop;
            }
        }
        // (2) Pull listener on Content (bubble).
        if target.in_content {
            host.pull_pointer_down(ev);
        }
        prop
    }

    fn pointer_move(&mut self, ev: &PointerInput, host: &mut dyn ArbiterHost) -> Propagation {
        let Some(i) = self.rec_index(ev.id) else {
            // Hover moves of an untracked pointer: nobody tracks it (Rune only reports pressed drags).
            return Propagation::default();
        };
        let pt = Point::new(ev.x, ev.y);
        {
            let rec = &mut self.pointers[i];
            rec.last = pt;
            rec.travel = js_max(rec.travel, hypot(pt.x - rec.down.x, pt.y - rec.down.y));
        }
        let rec = self.pointers[i];
        if rec.cancelled {
            return Propagation::default();
        }
        // Effective target: pull capture → Content; touch/pen implicit capture → the down target; mouse →
        // the element under the pointer now (GES-206).
        let target = if rec.pull_captured {
            HitTarget {
                in_content: true,
                content_self: true,
                has_stage: ev.target.has_stage,
                ..HitTarget::default()
            }
        } else if rec.kind == PointerKind::Mouse {
            ev.target
        } else {
            rec.down_target
        };
        let ev2 = PointerInput { target, ..*ev };
        let mut prop = Propagation::default();
        if let Some(active) = host.zoom_slide()
            && target.zoom_host == Some(active)
        {
            prop = host.zoom_pointer_move(&zoom_event(&ev2, active));
            self.pointers[i].zoom_owned = prop.stop;
            if prop.stop {
                return prop;
            }
        }
        if target.in_content && host.pull_pointer_move(&ev2) {
            self.pointers[i].pull_captured = true;
        }
        prop
    }

    fn pointer_end(&mut self, ev: &PointerInput, host: &mut dyn ArbiterHost) -> Propagation {
        let Some(i) = self.rec_index(ev.id) else {
            return Propagation::default();
        };
        let rec = self.pointers.remove(i);
        if rec.cancelled {
            // The browser already sent `pointercancel` (carousel claim) or the stream was blocked.
            return Propagation::default();
        }
        let up_target = if rec.pull_captured {
            HitTarget {
                in_content: true,
                content_self: true,
                has_stage: ev.target.has_stage,
                ..HitTarget::default()
            }
        } else if rec.kind == PointerKind::Mouse {
            ev.target
        } else {
            rec.down_target
        };
        let ev2 = PointerInput {
            target: up_target,
            ..*ev
        };
        // (1) Zoom: the document capture listener finalises every tracked pointer, wherever it is.
        if host.zoom_slide().is_some() {
            host.zoom_pointer_up(&ev2);
        }
        // (2) Pull on Content.
        if up_target.in_content {
            match ev.phase {
                PointerPhase::Cancel => host.pull_pointer_cancel(&ev2),
                _ => host.pull_pointer_up(&ev2),
            }
        }
        // UI-404 click: down and up on Content itself, primary button, a tap for touch.
        if ev.phase == PointerPhase::Up
            && rec.down_target.content_self
            && up_target.content_self
            && !rec.pull_captured
            && (rec.kind != PointerKind::Touch || rec.travel <= TAP_SLOP_PX)
            && (rec.kind != PointerKind::Mouse || ev.button <= 0)
        {
            host.scrim_click(ev.t);
        }
        Propagation::default()
    }

    /// Touch events: morph guard (document capture) → slides observers (scrollport capture) → pull
    /// (Content) → native pinch guard (document) → native panning (GES-151, 201-204).
    pub fn touch(&mut self, ev: &TouchInput, host: &mut dyn ArbiterHost) -> Propagation {
        match ev.phase {
            TouchPhase::Start => {
                if ev.touches <= 1 || self.touch_target.is_none() {
                    // A new sequence: its touches keep the start target. During a View Transition the
                    // touch hit-tests to the root (OPN-040): no lightbox listener sees the sequence.
                    let target = if host.pointer_blocked() {
                        HitTarget::default()
                    } else {
                        ev.target
                    };
                    self.touch_target = Some(target);
                    self.carousel_claimed = false;
                    self.primary_touch = Some(self.last_touch_down.unwrap_or(1));
                    self.touch_pan_blocked = target.zoom_host.is_some()
                        && target.zoom_host == host.zoom_slide()
                        && host.zoom_blocks_touch_pan();
                }
                let target = self.touch_target.unwrap_or(ev.target);
                let ev2 = TouchInput { target, ..*ev };
                host.guard_touch_start();
                if target.slides {
                    host.slides_touch(&ev2);
                }
                if ev.touches > 1 {
                    self.pinch_guard_active = true;
                }
                if target.slides {
                    let primary = self.primary_touch.unwrap_or(1);
                    let id = if ev.touches > 1 {
                        // The new finger: a different id refuses a pending carousel touch (GES-204).
                        match self.last_touch_down {
                            Some(id) if id != primary => id,
                            _ => primary.wrapping_add(1000),
                        }
                    } else {
                        primary
                    };
                    host.scroller_touch_start(id, ev.x, ev.y, ev.t);
                }
                Propagation::default()
            }
            TouchPhase::Move => {
                let target = self.touch_target.unwrap_or(ev.target);
                let ev2 = TouchInput { target, ..*ev };
                let mut prevented = host.guard_touch_move(ev.cancelable);
                if target.slides {
                    host.slides_touch(&ev2);
                }
                if target.in_content && host.pull_touch_move(&ev2) && ev.cancelable {
                    prevented = true;
                }
                // `preventTouchPinch` (document, non-passive).
                if (ev.touches > 1 || self.pinch_guard_active) && ev.cancelable {
                    prevented = true;
                }
                if target.slides {
                    let primary = self.primary_touch.unwrap_or(1);
                    let at = if ev.touches <= 1 {
                        Point::new(ev.x, ev.y)
                    } else {
                        self.rec_index(primary)
                            .map(|i| self.pointers[i].last)
                            .unwrap_or(Point::new(ev.x, ev.y))
                    };
                    // `touch-action` of the start target (GES-201) and the move's default action.
                    let may_claim = !prevented && !self.touch_pan_blocked && ev.touches <= 1;
                    let claim = host.scroller_touch_move(primary, at.x, at.y, ev.t, may_claim);
                    if claim == Claim::Claimed && !self.carousel_claimed {
                        self.carousel_claimed = true;
                        self.cancel_for_claim(primary, ev.t, host);
                    }
                }
                Propagation {
                    stop: false,
                    prevent_default: prevented,
                }
            }
            TouchPhase::End | TouchPhase::Cancel => {
                let target = self.touch_target.unwrap_or(ev.target);
                let ev2 = TouchInput { target, ..*ev };
                host.guard_touch_settled(ev.touches);
                if target.slides {
                    host.slides_touch(&ev2);
                }
                if ev.touches == 0 {
                    self.pinch_guard_active = false;
                }
                if target.slides && ev.touches == 0 {
                    let primary = self.primary_touch.unwrap_or(1);
                    if ev.phase == TouchPhase::Cancel {
                        host.scroller_touch_cancel(primary);
                    } else {
                        host.scroller_touch_end(primary, ev.t);
                    }
                }
                if ev.touches == 0 {
                    self.touch_target = None;
                    self.primary_touch = None;
                    self.last_touch_down = None;
                    self.carousel_claimed = false;
                    self.touch_pan_blocked = false;
                }
                Propagation::default()
            }
        }
    }

    /// GES-202: the carousel began native panning — every recogniser tracking the pointer gets
    /// `pointercancel`; the browser then stops sending its pointer events.
    fn cancel_for_claim(&mut self, id: u32, t: Ms, host: &mut dyn ArbiterHost) {
        let Some(i) = self.rec_index(id) else {
            return;
        };
        let rec = self.pointers[i];
        if rec.cancelled {
            return;
        }
        self.pointers[i].cancelled = true;
        let target = if rec.pull_captured {
            HitTarget {
                in_content: true,
                content_self: true,
                has_stage: rec.down_target.has_stage,
                ..HitTarget::default()
            }
        } else {
            rec.down_target
        };
        let cancel = PointerInput {
            phase: PointerPhase::Cancel,
            id,
            kind: rec.kind,
            is_primary: true,
            button: -1,
            x: rec.last.x,
            y: rec.last.y,
            t,
            target,
        };
        if host.zoom_slide().is_some() {
            host.zoom_pointer_up(&cancel);
        }
        if target.in_content {
            host.pull_pointer_cancel(&cancel);
        }
    }

    /// GES-200 wheel order: morph guard (document capture, may swallow) → carousel pinch observer
    /// (GES-126) → zoom (capture on Stage/Content; may stop) → pull (Content) → native carousel scrolling.
    pub fn wheel(&mut self, ev: &WheelInput, host: &mut dyn ArbiterHost) -> Propagation {
        // ICR C-GUARD-2: the browser latches a wheel stream's target at its first event (gap ≥ 50 ms).
        let new_stream = self
            .wheel_last_t
            .is_none_or(|last| ev.t - last >= WHEEL_STREAM_GAP_MS);
        self.wheel_last_t = Some(ev.t);
        if new_stream {
            self.wheel_targets_root = host.vt_covers();
        }
        if host.guard_wheel(ev.t, self.wheel_targets_root) == WheelVerdict::Swallow {
            return Propagation {
                stop: true,
                prevent_default: true,
            };
        }
        // A root-targeted stream (it began over the morph) never reaches the lightbox subtree.
        if self.wheel_targets_root {
            return Propagation::default();
        }
        let target = ev.target;
        if target.slides && (ev.ctrl || ev.meta) {
            host.slides_pinch_interrupt(ev.t);
        }
        let mut prop = Propagation::default();
        let zoom_listens = if target.has_stage {
            target.in_stage
        } else {
            target.in_content
        };
        if zoom_listens && host.zoom_slide().is_some() {
            prop = host.zoom_wheel(ev);
            if prop.stop {
                return prop;
            }
        }
        if target.in_content {
            host.pull_wheel(ev);
        }
        // The native pinch guard prevents ctrl+wheel page zoom; a ctrl wheel never scrolls.
        if ev.ctrl {
            prop.prevent_default = true;
        }
        if target.slides && !prop.prevent_default {
            let inline = match host.dir() {
                Dir::Ltr => ev.delta_x,
                Dir::Rtl => -ev.delta_x,
            };
            if host.scroller_wheel(inline, ev.phase, ev.precise, ev.t) {
                prop.prevent_default = true;
            }
        }
        prop
    }

    /// Safari `gesture*` (trackpad pinch): carousel observer (GES-126) → zoom (GES-633).
    pub fn magnify(&mut self, ev: &MagnifyInput, host: &mut dyn ArbiterHost) -> Propagation {
        if host.pointer_blocked() {
            return Propagation {
                stop: false,
                prevent_default: true,
            };
        }
        let target = ev.target;
        if target.slides && matches!(ev.phase, MagnifyPhase::Begin | MagnifyPhase::Change) {
            host.slides_pinch_interrupt(ev.t);
        }
        let zoom_listens = if target.has_stage {
            target.in_stage
        } else {
            target.in_content
        };
        let mut prop = Propagation {
            stop: false,
            // The native pinch guard swallows every gesture event while mounted (GES-208).
            prevent_default: true,
        };
        if zoom_listens && host.zoom_slide().is_some() {
            let z = host.zoom_magnify(ev);
            prop.stop = z.stop;
        }
        prop
    }
}

/// The event as the active Zoom host sees it: `wrapperRef.contains(target)` only for its own wrapper.
fn zoom_event(ev: &PointerInput, active: usize) -> PointerInput {
    let mut target = ev.target;
    if target.zoom_wrapper != Some(active) {
        target.zoom_wrapper = None;
    }
    PointerInput { target, ..*ev }
}

#[cfg(test)]
#[path = "arbiter_tests.rs"]
mod tests;
