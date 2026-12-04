//! Tests for `slides::controller`: machine-level ports of the ramka cases in
//! `L/lightbox-slides.test.tsx` (jump, parked echo, lock/settle, idle fallback, speculative touch lock,
//! refit, preload) plus the spec ids on the package card (GES-110…130, 158, UI-003, UI-006, AT-E06/E07).
//!
//! The harness replaces React/jsdom with the real event-loop shape (PLAN §3.2): `Sim::frame_with` runs one
//! core frame — the new `FrameClock`, then a "position changed" event in the scroll steps (b), then the
//! controller's timers/rAF passes (c) — and applies the returned effects to the simulated core state the
//! way `LightboxCore` would (`JumpTo` is an instant scroller write, `AdoptIndex` a commit).

use super::*;
use crate::input::{HitTarget, TouchInput, TouchPhase};
use crate::types::{Dir, FrameClock};
use crate::view::{SlideBox, SlidesMeasure};

/// `SLIDE_TEST_WIDTH` (L/lightbox-slides-test-utils.tsx:16).
const W: f64 = 100.0;
/// Viewport height used by the measurements.
const H: f64 = 400.0;
/// Base viewport of the snug (aspect-fit) track below; every card and gap scales with the viewport.
const SNUG_BASE_VIEWPORT: f64 = 1280.0;
/// F-HOME-style snug card widths at [`SNUG_BASE_VIEWPORT`] (GES-100, AT-E07): non-uniform, so the snap
/// offsets are non-uniform too and the O(1) uniform path never applies.
const SNUG_WIDTHS: [f64; 12] = [
    420.0, 300.0, 560.0, 240.0, 380.0, 500.0, 320.0, 460.0, 280.0, 400.0, 360.0, 440.0,
];

/// A snug (media-width card) track with a 20 px gap, laid out at `client_width`. Card widths and the gap
/// scale with the viewport, exactly like the desktop homepage layout (docs/app/_components/
/// lightbox-chrome.tsx:282-290).
fn snug_measure(client_width: f64, client_height: f64) -> SlidesMeasure {
    let scale = client_width / SNUG_BASE_VIEWPORT;
    let gap = 20.0 * scale;
    let mut left = 0.0;
    let mut slides = Vec::with_capacity(SNUG_WIDTHS.len());
    for (index, base) in SNUG_WIDTHS.iter().enumerate() {
        let width = base * scale;
        slides.push(SlideBox { index, left, width });
        left += width + gap;
    }
    SlidesMeasure {
        client_width,
        client_height,
        scroll_width: left - gap,
        slides,
    }
}

/// Full-bleed slide boxes laid out the way the ramka test utilities mock them
/// (L/lightbox-slides-test-utils.tsx:64-86): slide `i` sits at `i*width` inside the track (LTR) or
/// `-i*width` (RTL), `scrollWidth = width * count`.
fn measurement(
    width: f64,
    count: usize,
    height: f64,
    scroll_width: f64,
    dir: Dir,
) -> SlidesMeasure {
    let slides = (0..count)
        .map(|i| SlideBox {
            index: i,
            left: if dir == Dir::Rtl {
                -(i as f64) * width
            } else {
                (i as f64) * width
            },
            width,
        })
        .collect();
    SlidesMeasure {
        client_width: width,
        client_height: height,
        scroll_width,
        slides,
    }
}

struct Sim {
    ctl: SlidesController,
    ctx: SlidesCtx,
    fc: FrameClock,
    /// The scroller's inline position `p` (GES-103).
    p: f64,
    width: f64,
    height: f64,
    scroll_width: f64,
    count: usize,
    dir: Dir,
}

impl Sim {
    fn new(count: usize, preload: usize, active: usize) -> Sim {
        Sim::build(count, preload, active, W, H, W * count as f64, Dir::Ltr)
    }

    fn with_dir(dir: Dir, count: usize, preload: usize, active: usize) -> Sim {
        Sim::build(count, preload, active, W, H, W * count as f64, dir)
    }

    fn build(
        count: usize,
        preload: usize,
        active: usize,
        width: f64,
        height: f64,
        scroll_width: f64,
        dir: Dir,
    ) -> Sim {
        let mut sim = Sim {
            ctl: SlidesController::new(preload),
            ctx: SlidesCtx {
                active_index: active,
                item_count: count,
                active_zoom: 1.0,
                dir,
                loop_: false,
            },
            fc: FrameClock { frame: 0, now: 0.0 },
            p: 0.0,
            width,
            height,
            scroll_width,
            count,
            dir,
        };
        // Mount: the layout effect measures, then the activeIndex effect commits (:486-525).
        assert_eq!(sim.measure(), Vec::new());
        sim.commit_at(active);
        sim
    }

    fn measurement(&self) -> SlidesMeasure {
        measurement(
            self.width,
            self.count,
            self.height,
            self.scroll_width,
            self.dir,
        )
    }

    /// Applies effects the way `LightboxCore` would.
    fn apply(&mut self, effects: Vec<SlidesEffect>) -> Vec<SlidesEffect> {
        for effect in &effects {
            match *effect {
                SlidesEffect::AdoptIndex(index) => self.ctx.active_index = index,
                SlidesEffect::JumpTo(p) => self.p = p,
                SlidesEffect::StopScroller => {}
            }
        }
        effects
    }

    fn measure(&mut self) -> Vec<SlidesEffect> {
        let m = self.measurement();
        self.measure_with(&m)
    }

    /// Hands the controller an arbitrary layout (snug tracks, item-count changes) the way `LightboxCore`
    /// passes `Measurements.slides`.
    fn measure_with(&mut self, m: &SlidesMeasure) -> Vec<SlidesEffect> {
        let effects = self.ctl.measure(m, &self.ctx, self.fc);
        self.apply(effects)
    }

    /// `setActiveIndex` + the layout effect that jumps (GES-110), bypassing the GES-124 drop.
    fn commit_at(&mut self, index: usize) -> Vec<SlidesEffect> {
        self.ctx.active_index = index;
        let effects = self.ctl.on_index_commit(&self.ctx, self.fc, self.p);
        self.apply(effects)
    }

    /// A discrete navigation request (keyboard/thumbnail/button): dropped while locked (GES-124, C-ROOT).
    fn click(&mut self, index: usize) -> Vec<SlidesEffect> {
        if self.ctl.locked() {
            return Vec::new();
        }
        self.commit_at(index)
    }

    /// One core frame: new `FrameClock`, optional "position changed" in the scroll steps (b), then the
    /// controller's timers and rAF passes (c).
    fn tick(&mut self, dt: f64, scroll: Option<f64>) -> Vec<SlidesEffect> {
        self.fc = FrameClock {
            frame: self.fc.frame + 1,
            now: self.fc.now + dt,
        };
        if let Some(p) = scroll {
            self.p = p;
            self.ctl.on_position(p, &self.ctx, self.fc);
        }
        let effects = self.ctl.on_frame(self.fc, &self.ctx, self.p);
        self.apply(effects)
    }

    fn frame(&mut self) -> Vec<SlidesEffect> {
        self.tick(16.0, None)
    }

    fn frame_with(&mut self, p: f64) -> Vec<SlidesEffect> {
        self.tick(16.0, Some(p))
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame();
        }
    }

    fn frames_ms(&mut self, n: usize, dt: f64) {
        for _ in 0..n {
            self.tick(dt, None);
        }
    }

    /// A "position changed" event dispatched between frames (the last processed frame is passed).
    fn scroll(&mut self, p: f64) {
        self.p = p;
        self.ctl.on_position(p, &self.ctx, self.fc);
    }

    fn scroll_end(&mut self) -> Vec<SlidesEffect> {
        let effects = self.ctl.on_scroll_end(&self.ctx);
        self.apply(effects)
    }

    fn touch(
        &mut self,
        phase: TouchPhase,
        touches: u32,
        x: f64,
        y: f64,
        t: f64,
    ) -> Vec<SlidesEffect> {
        let ev = TouchInput {
            phase,
            touches,
            cancelable: true,
            x,
            y,
            t,
            target: HitTarget::default(),
        };
        let effects = self.ctl.on_touch(&ev, &self.ctx, self.fc);
        self.apply(effects)
    }

    fn adoptions(effects: &[SlidesEffect]) -> Vec<usize> {
        effects
            .iter()
            .filter_map(|e| match e {
                SlidesEffect::AdoptIndex(i) => Some(*i),
                _ => None,
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------
// GES-101/104/110 — geometry and the initial jump
// ---------------------------------------------------------------------------

#[test]
fn ges_101_104_110_initial_commit_jumps_to_the_exact_snap_offset() {
    // "positions the viewport at the initial active index" (L/lightbox-slides.test.tsx:143-148):
    // defaultValue 3 => scrollLeft 3 x WIDTH.
    let sim = Sim::new(8, 8, 3);
    assert_eq!(sim.p, 300.0);
    assert_eq!(
        sim.ctl.geometry().offsets,
        vec![0.0, 100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0]
    );
    assert_eq!(sim.ctl.geometry().base, 0.0);
    assert_eq!(sim.ctl.geometry().step, 100.0);
    assert_eq!(sim.ctl.geometry().count, 8);
    // GES-104: pmax = max(0, scrollWidth - clientWidth).
    assert_eq!(sim.ctl.pmax(), 700.0);
    // Nothing locked by our own jump.
    assert!(!sim.ctl.locked());
}

#[test]
fn ges_110_skips_the_write_when_already_within_one_pixel() {
    // clamp(slideInlinePositionForIndex(index), 0, max > 0 ? max : 0) (:369-370): slide 3 of a track that
    // cannot reach its snap offset jumps to pmax 220.
    let mut sim = Sim::build(4, 4, 0, W, H, 320.0, Dir::Ltr);
    assert_eq!(sim.commit_at(3), vec![SlidesEffect::JumpTo(220.0)]);
    assert_eq!(sim.p, 220.0);

    // if (Math.abs(readInlineScroll(viewport) - target) < 1) return; (:371-373): a position 0.4 px off the
    // clamped target is already parked — no write, no programmatic window.
    sim.p = 220.4;
    sim.frames(2);
    assert_eq!(sim.commit_at(3), Vec::new());
    assert_eq!(sim.p, 220.4);
    // No programmatic window was opened: a user scroll locks immediately (GES-120).
    sim.scroll(260.0);
    sim.frame();
    assert!(sim.ctl.locked());
}

#[test]
fn ges_104_clamps_the_jump_target_to_the_reachable_range() {
    // scrollWidth 750 - clientWidth 100 => pmax 650: slide 7's snap offset 700 is unreachable (GES-104).
    let mut sim = Sim::build(8, 8, 0, W, H, 750.0, Dir::Ltr);
    assert_eq!(sim.ctl.pmax(), 650.0);
    assert_eq!(sim.commit_at(7), vec![SlidesEffect::JumpTo(650.0)]);
    assert_eq!(sim.p, 650.0);
}

// ---------------------------------------------------------------------------
// GES-106/GES-120 — swipe-derived index
// ---------------------------------------------------------------------------

#[test]
fn ges_106_rounds_a_partial_swipe_to_the_nearest_slide() {
    // L/lightbox-slides.test.tsx:520-536.
    let mut sim = Sim::new(8, 8, 0);
    sim.frame_with(160.0);
    assert_eq!(sim.ctx.active_index, 2);
    sim.frame_with(140.0);
    assert_eq!(sim.ctx.active_index, 1);
}

#[test]
fn ges_106_clamps_the_derived_index_to_the_slide_range() {
    // L/lightbox-slides.test.tsx:559-571: 99 x WIDTH with 4 slides derives index 3.
    let mut sim = Sim::new(4, 4, 0);
    let effects = sim.frame_with(99.0 * W);
    assert_eq!(effects, vec![SlidesEffect::AdoptIndex(3)]);
    assert_eq!(sim.ctx.active_index, 3);
}

#[test]
fn ges_120_adopts_mid_gesture_and_keeps_adopting_on_reverse() {
    // The marker changes the first frame the position crosses a midpoint, and changes back if the user
    // reverses (:603-638, GES-120).
    let mut sim = Sim::new(8, 8, 0);
    assert_eq!(sim.frame_with(260.0), vec![SlidesEffect::AdoptIndex(3)]);
    assert_eq!(sim.frame_with(240.0), vec![SlidesEffect::AdoptIndex(2)]);
    assert_eq!(sim.ctx.active_index, 2);
}

// ---------------------------------------------------------------------------
// UI-003/GES-121 — the navigation lock and settle
// ---------------------------------------------------------------------------

#[test]
fn ui_003_locks_discrete_navigation_until_scroll_end() {
    // L/lightbox-slides.test.tsx:538-566.
    let mut sim = Sim::new(8, 8, 0);
    sim.frame_with(300.0);
    assert_eq!(sim.ctx.active_index, 3);
    assert!(sim.ctl.locked());

    // A thumbnail jump mid-fling is dropped, not queued (GES-124).
    assert_eq!(sim.click(6), Vec::new());
    assert_eq!(sim.ctx.active_index, 3);

    // Once the scroll settles, navigation is allowed again and jumps instantly (UI-006).
    assert_eq!(sim.scroll_end(), Vec::new());
    assert!(!sim.ctl.locked());
    assert_eq!(sim.click(6), vec![SlidesEffect::JumpTo(600.0)]);
    assert_eq!(sim.p, 600.0);
}

#[test]
fn ges_121_settle_reconciles_the_marker_to_the_resting_position() {
    // L/lightbox-slides.test.tsx:568-582: a fling that coasts to rest between slides is reconciled on
    // scrollend, and the pending "process" frame is cancelled so it cannot re-adopt.
    let mut sim = Sim::new(8, 8, 0);
    sim.frame_with(300.0);
    assert_eq!(sim.ctx.active_index, 3);

    sim.scroll(500.0);
    assert_eq!(sim.scroll_end(), vec![SlidesEffect::AdoptIndex(5)]);
    assert_eq!(sim.ctx.active_index, 5);
    assert!(!sim.ctl.wants_frame());
    // The cancelled "process" pass never runs.
    assert_eq!(sim.frame(), Vec::new());
    assert_eq!(sim.ctx.active_index, 5);
}

#[test]
fn ges_121_settle_does_not_adopt_while_resizing() {
    // GES-127: while "resizing", no derived index is adopted — a resize never changes the active slide
    // (:557-559).
    let mut sim = Sim::new(8, 8, 3);
    sim.width = 50.0;
    assert_eq!(sim.measure(), vec![SlidesEffect::JumpTo(150.0)]);
    assert_eq!(sim.scroll_end(), Vec::new());
    assert_eq!(sim.ctx.active_index, 3);
}

// ---------------------------------------------------------------------------
// GES-110/GES-112 — the programmatic window
// ---------------------------------------------------------------------------

#[test]
fn ges_110_does_not_lock_navigation_from_its_own_jump() {
    // L/lightbox-slides.test.tsx:584-601: the jump's own scroll event lands inside the two-frame window.
    let mut sim = Sim::new(8, 8, 0);
    assert_eq!(sim.click(5), vec![SlidesEffect::JumpTo(500.0)]);
    sim.frame();
    assert!(!sim.ctl.locked());

    // Window still open (the follow-up frame closes it): the echo is ignored.
    assert_eq!(sim.frame_with(400.0), Vec::new());
    assert!(!sim.ctl.locked());

    // Window closed: a real user scroll takes the lock.
    sim.frame_with(450.0);
    assert!(sim.ctl.locked());
}

#[test]
fn ges_158_a_programmatic_jump_raises_position_changed_without_locking() {
    // GES-158: a programmatic jump also raises "position changed" (the scroller wrote `p`). The GES-110
    // window must swallow it — no lock, no adoption — and only the follow-up frame closes the window.
    let mut sim = Sim::new(8, 8, 0);
    assert_eq!(sim.click(5), vec![SlidesEffect::JumpTo(500.0)]);
    // The scroller reports the write in the same frame.
    assert_eq!(sim.frame_with(500.0), Vec::new());
    assert!(!sim.ctl.locked());
    assert_eq!(sim.ctx.active_index, 5);
    // Next frame: the window is closed; the same event would now be a user scroll.
    assert_eq!(sim.frame(), Vec::new());
    sim.frame_with(520.0);
    assert!(sim.ctl.locked());
    assert_eq!(sim.ctx.active_index, 5);
}

#[test]
fn ges_110_a_swipe_derived_index_change_never_re_scrolls() {
    // L/lightbox-slides.test.tsx:635-645: the derived index already equals the new active index, so the
    // activeIndex layout effect finds `derived === activeIndex` and does not write scrollLeft (:522-523).
    let mut sim = Sim::new(8, 8, 0);
    assert_eq!(sim.frame_with(4.0 * W), vec![SlidesEffect::AdoptIndex(4)]);
    assert_eq!(sim.ctx.active_index, 4);
    // The commit that follows adopts the same index: no jump, the user's momentum is untouched.
    assert_eq!(sim.commit_at(4), Vec::new());
    assert_eq!(sim.p, 400.0);
    assert!(sim.ctl.locked());
}

#[test]
fn ges_110_restore_frame_re_asserts_a_drifted_offset() {
    // L/lightbox-slides.tsx:394-400: the follow-up frame re-writes the target when the position drifted.
    let mut sim = Sim::new(8, 8, 0);
    assert_eq!(sim.click(5), vec![SlidesEffect::JumpTo(500.0)]);
    assert_eq!(sim.frame_with(0.0), vec![SlidesEffect::JumpTo(500.0)]);
    assert_eq!(sim.p, 500.0);
    // The follow-up frame clears the programmatic flag.
    assert_eq!(sim.frame(), Vec::new());
    sim.frame_with(450.0);
    assert!(sim.ctl.locked());
}

#[test]
fn ges_110_a_superseded_chains_follow_up_frame_does_not_close_the_window() {
    // Two jumps one frame apart: the first chain's follow-up frame is stale (:401-403), so the second
    // chain's programmatic window closes one frame after *its* restore frame, not earlier.
    let mut sim = Sim::new(8, 8, 0);
    assert_eq!(sim.click(5), vec![SlidesEffect::JumpTo(500.0)]);
    sim.frame(); // frame 1: the first chain's restore frame
    assert_eq!(sim.click(6), vec![SlidesEffect::JumpTo(600.0)]);
    assert_eq!(sim.frame(), Vec::new()); // frame 2: the second chain's restore frame
    // Frame 3: the first chain's follow-up is stale — the window is still open, so this scroll is ignored.
    sim.frame_with(450.0);
    assert!(!sim.ctl.locked());
    // Frame 4: the window closed at the end of frame 3.
    sim.frame_with(460.0);
    assert!(sim.ctl.locked());
}

#[test]
fn ges_112_parked_on_the_jump_target_never_locks() {
    // L/lightbox-slides.test.tsx:1416-1441: an open/snap echo on the first slide (jumpTarget 0) must not
    // stick the fling lock.
    let mut sim = Sim::new(8, 8, 0);
    sim.frame_with(0.0);
    assert!(!sim.ctl.locked());
    sim.frame();
    assert!(!sim.ctl.locked());
    assert_eq!(sim.ctx.active_index, 0);

    // The same goes for a sub-1 px echo of any jump target.
    sim.frames(3);
    assert_eq!(sim.commit_at(4), vec![SlidesEffect::JumpTo(400.0)]);
    sim.frames(2);
    sim.frame_with(400.5);
    assert!(!sim.ctl.locked());
}

#[test]
fn ges_110_the_window_closing_frame_still_adopts_a_fling_echo() {
    // The jump tail's follow-up frame (:401-403) and a fling's scroll echo can land in the same frame.
    // ramka's `process` is registered from that frame's scroll steps, so it runs *after* the follow-up:
    // the echo is read with `programmatic === false` and adopted (:635-637). A programmatic scroll does
    // not stop a Chromium fling anyway (:61-69), so this is the normal mid-fling imperative jump.
    let mut sim = Sim::new(8, 8, 0);
    sim.frame_with(300.0); // user fling: locked, active 3
    assert!(sim.ctl.locked());
    assert_eq!(sim.ctx.active_index, 3);

    // An always-passing source (imperative / trigger) jumps mid-fling (GES-124).
    assert_eq!(sim.commit_at(6), vec![SlidesEffect::JumpTo(600.0)]);
    assert_eq!(sim.frame(), Vec::new()); // the restore frame: the follow-up is now queued

    // Same frame: the follow-up closes the window first, then the fling echo is processed and adopted.
    assert_eq!(sim.frame_with(700.0), vec![SlidesEffect::AdoptIndex(7)]);
    assert_eq!(sim.ctx.active_index, 7);
    assert!(sim.ctl.locked());
}

#[test]
fn ges_110_scrub_keeps_accepting_jumps() {
    // L/lightbox-slides.test.tsx:603-627: rapid thumbnail jumps each followed by a snap-restore scroll.
    let mut sim = Sim::new(8, 8, 0);
    for i in 1..=5usize {
        assert_eq!(sim.click(i), vec![SlidesEffect::JumpTo(i as f64 * W)]);
        sim.frame();
        let p = sim.p;
        assert_eq!(sim.frame_with(p), Vec::new());
        assert_eq!(sim.p, i as f64 * W);
        assert!(!sim.ctl.locked());
    }
    assert_eq!(sim.ctx.active_index, 5);
}

// ---------------------------------------------------------------------------
// GES-127 — resize refit
// ---------------------------------------------------------------------------

#[test]
fn ges_127_refit_pins_the_active_index_across_a_resize() {
    // L/lightbox-slides.test.tsx:268-306.
    let mut sim = Sim::new(8, 8, 3);
    assert_eq!(sim.p, 300.0);

    // Layout shrink: slide widths and the viewport drop to 50, scrollLeft still reads 300 (which would
    // map to index 6 at the new step).
    sim.width = 50.0;
    sim.scroll_width = 50.0 * 8.0;
    assert_eq!(sim.measure(), vec![SlidesEffect::JumpTo(150.0)]);
    assert_eq!(sim.p, 150.0);

    // A mid-resize echo with a "wrong" scrollLeft must not update the marker.
    assert_eq!(
        sim.frame_with(6.0 * 50.0),
        vec![SlidesEffect::JumpTo(150.0)]
    );
    assert_eq!(sim.ctx.active_index, 3);

    // The inner re-pin frame: scrollToIndex(activeIndex) (already there) and resizing = false.
    assert_eq!(sim.frame(), Vec::new());
    assert_eq!(sim.ctx.active_index, 3);
    assert_eq!(sim.p, 150.0);

    // "resizing" is cleared: the next user scroll drives the marker again.
    sim.frame_with(250.0);
    assert!(sim.ctl.locked());
    assert_eq!(sim.ctx.active_index, 5);
}

#[test]
fn ges_127_a_scroll_from_a_resize_arriving_first_is_not_adopted() {
    // L/lightbox-slides.test.tsx:308-337: the browser re-centres slide 6 at 300 px, which the old 100 px
    // geometry reads as slide 3. refitIfResized (here: measure) must refit before the marker reads it.
    let mut sim = Sim::new(8, 8, 6);
    assert_eq!(sim.p, 600.0);

    sim.width = 50.0;
    sim.scroll_width = 50.0 * 8.0;
    // The scroll entry point refits first (GES-127) ...
    assert_eq!(sim.measure(), vec![SlidesEffect::JumpTo(300.0)]);
    // ... so the mid-resize echo is parked on the jump target instead of being read as a swipe.
    sim.frame_with(300.0);
    sim.frames(2);
    assert_eq!(sim.ctx.active_index, 6);
    assert_eq!(sim.p, 300.0);
}

#[test]
fn ges_127_height_only_resize_keeps_the_user_lock() {
    // L/lightbox-slides.test.tsx:339-362: full-width slides keep every offset, so a height change is not
    // a refit and the swipe stays the user's.
    let mut sim = Sim::new(8, 8, 0);
    sim.frame_with(300.0);
    assert!(sim.ctl.locked());

    sim.height = 600.0;
    assert_eq!(sim.measure(), Vec::new());
    assert!(sim.ctl.locked());
    assert_eq!(sim.click(6), Vec::new());
    assert_eq!(sim.ctx.active_index, 3);
    assert_eq!(sim.p, 300.0);
}

#[test]
fn ges_127_overlapping_resizes_converge_on_the_last_geometry() {
    // L/lightbox-slides.test.tsx:379-419, in machine terms: two refits before any frame drains.
    let mut sim = Sim::new(8, 8, 3);
    assert_eq!(sim.p, 300.0);

    sim.width = 50.0;
    sim.scroll_width = 50.0 * 8.0;
    assert_eq!(sim.measure(), vec![SlidesEffect::JumpTo(150.0)]);
    sim.width = 40.0;
    sim.scroll_width = 40.0 * 8.0;
    assert_eq!(sim.measure(), vec![SlidesEffect::JumpTo(120.0)]);
    assert_eq!(sim.p, 120.0);

    sim.frames(4);
    assert_eq!(sim.ctx.active_index, 3);
    assert_eq!(sim.p, 120.0);
    // The inner frame of the superseded chain did not clear "resizing"; the latest one did.
    sim.frame_with(200.0);
    assert!(sim.ctl.locked());
    assert_eq!(sim.ctx.active_index, 5);
}

#[test]
fn ges_127_an_item_count_change_refits_without_a_viewport_size_change() {
    // The measure layout effect re-runs on `itemCount` (:486-495) and the observer is re-observed, so its
    // initial callback sees the new geometry and refits (:430-435, :441). A matching viewport size proves
    // nothing (:230-235), so the resize window opens and a stale mid-layout echo is never adopted.
    let mut sim = Sim::new(8, 8, 3);
    assert_eq!(sim.p, 300.0);
    sim.frames(2); // the mount jump's two-frame window closes

    // 10 slides of the same 100 px stride: slide 3 is still centred at 300, but the geometry changed.
    sim.count = 10;
    sim.scroll_width = 1000.0;
    assert_eq!(sim.measure(), Vec::new());
    // A stale echo from the re-layout (500 px, which reads as slide 5) arrives mid-resize.
    assert_eq!(sim.frame_with(500.0), Vec::new());
    assert_eq!(sim.ctx.active_index, 3);

    // The inner re-pin frame restores the active slide; "resizing" is then cleared.
    assert_eq!(sim.frame(), vec![SlidesEffect::JumpTo(300.0)]);
    assert_eq!(sim.p, 300.0);
    sim.frames(2);
    assert_eq!(sim.ctx.active_index, 3);

    // Only a later, real scroll drives the marker again.
    sim.frame_with(500.0);
    assert_eq!(sim.ctx.active_index, 5);
}

// ---------------------------------------------------------------------------
// GES-122/GES-126 — the 140 ms watchdog
// ---------------------------------------------------------------------------

#[test]
fn ges_122_a_plain_scroll_waits_for_scrollend_in_the_chromium_profile() {
    // docs/DECISIONS.md: the reference engine is Chrome desktop, where scrollend is reliable — a quiet gap
    // must NOT unlock (a trackpad swipe that turns vertical stops emitting scroll mid-gesture).
    let mut sim = Sim::new(8, 8, 0);
    sim.frame_with(300.0);
    assert!(sim.ctl.locked());
    assert_eq!(sim.ctl.next_deadline(), None);
    sim.frames_ms(20, 16.0);
    assert!(sim.ctl.locked());
}

#[test]
fn ges_126_pinch_interrupt_arms_the_watchdog() {
    // L/lightbox-slides.test.tsx:1225-1291: a ctrl+wheel / gesturestart pinch mid-swipe often aborts the
    // scroll without scrollend; the fallback releases the lock 140 ms after the last event.
    let mut sim = Sim::new(8, 8, 0);
    sim.frame_with(300.0);
    let now = sim.fc.now;
    sim.ctl.on_pinch_interrupt(now);
    assert_eq!(sim.ctl.next_deadline(), Some(now + 140.0));
    assert!(sim.ctl.locked());
    sim.frames_ms(9, 16.0); // 144 ms
    assert!(!sim.ctl.locked());
    // Navigation works again.
    assert_eq!(sim.click(6), vec![SlidesEffect::JumpTo(600.0)]);
}

#[test]
fn ges_126_a_pinch_interrupt_at_rest_does_nothing() {
    // `onTrackpadPinch`: `if (!navigationLockedRef.current) return;` (:736) — outside a live scroll the
    // wheel/magnify belongs to Zoom and no timer is armed.
    let mut sim = Sim::new(8, 8, 0);
    sim.ctl.on_pinch_interrupt(sim.fc.now);
    assert_eq!(sim.ctl.next_deadline(), None);
    assert!(!sim.ctl.wants_frame());
}

#[test]
fn ges_122_touch_lift_while_locked_arms_the_watchdog() {
    // L/lightbox-slides.test.tsx:1583-1690 (iOS rubber-band): scrollend is dropped after an interrupted
    // bounce; the lift is the guaranteed release.
    let mut sim = Sim::new(8, 8, 0);
    sim.frame_with(300.0);
    assert!(sim.ctl.locked());

    sim.touch(TouchPhase::Start, 1, 200.0, 200.0, 40.0);
    assert_eq!(
        sim.touch(TouchPhase::End, 0, 200.0, 200.0, 60.0),
        Vec::new()
    );
    assert!(sim.ctl.locked());
    assert_eq!(sim.ctl.next_deadline(), Some(60.0 + 140.0));
    sim.frames_ms(14, 16.0);
    assert!(!sim.ctl.locked());
}

// ---------------------------------------------------------------------------
// GES-123/GES-204 — the speculative touch lock
// ---------------------------------------------------------------------------

#[test]
fn ges_123_locks_from_a_single_finger_slide_before_scroll_events() {
    // L/lightbox-slides.test.tsx:1443-1477 (iOS Safari compositor-scrolls without pointermove).
    let mut sim = Sim::new(8, 8, 0);
    sim.touch(TouchPhase::Start, 1, 100.0, 200.0, 10.0);
    assert!(!sim.ctl.locked());
    // Below TOUCH_LOCK_PX (10): nothing.
    sim.touch(TouchPhase::Move, 1, 105.0, 205.0, 12.0);
    assert!(!sim.ctl.locked());
    // 40 px horizontally dominant: the carousel owns the gesture.
    sim.touch(TouchPhase::Move, 1, 140.0, 200.0, 14.0);
    assert!(sim.ctl.locked());
    assert_eq!(sim.click(6), Vec::new());

    // No compositor scroll was seen, so lifting settles immediately (:716-718).
    assert_eq!(
        sim.touch(TouchPhase::End, 0, 140.0, 200.0, 20.0),
        Vec::new()
    );
    assert!(!sim.ctl.locked());
    assert_eq!(sim.click(6), vec![SlidesEffect::JumpTo(600.0)]);
}

#[test]
fn ges_123_vertical_or_short_travel_does_not_lock() {
    // Vertical drags are pull-to-dismiss and never take the carousel lock (:704, GES-203).
    let mut sim = Sim::new(8, 8, 0);
    sim.touch(TouchPhase::Start, 1, 100.0, 200.0, 10.0);
    sim.touch(TouchPhase::Move, 1, 101.0, 208.0, 12.0); // hypot 8.06 < 10
    assert!(!sim.ctl.locked());
    sim.touch(TouchPhase::Move, 1, 110.0, 240.0, 14.0); // |dy| > |dx|
    assert!(!sim.ctl.locked());
}

#[test]
fn ges_123_a_zoomed_slide_does_not_take_the_touch_lock() {
    // isAtRestZoom() (:666) and GES-130(d): while zoomed the touch belongs to the zoom recogniser.
    let mut sim = Sim::new(8, 8, 0);
    sim.ctx.active_zoom = 2.0;
    sim.touch(TouchPhase::Start, 1, 100.0, 200.0, 10.0);
    sim.touch(TouchPhase::Move, 1, 140.0, 200.0, 12.0);
    assert!(!sim.ctl.locked());

    // A second finger landing after the slide only locks at rest zoom (:671).
    sim.touch(TouchPhase::Start, 2, 150.0, 200.0, 14.0);
    assert!(!sim.ctl.locked());

    // At rest zoom the same second finger locks the already-slid single finger.
    let mut sim = Sim::new(8, 8, 0);
    sim.touch(TouchPhase::Start, 1, 100.0, 200.0, 10.0);
    sim.touch(TouchPhase::Move, 1, 140.0, 200.0, 12.0);
    assert!(sim.ctl.locked());
}

#[test]
fn ges_204_multi_touch_never_locks_from_a_leftover_finger() {
    // L/lightbox-slides.test.tsx:1478-1541: after a pinch, the leftover finger is not a swipe.
    let mut sim = Sim::new(8, 8, 0);
    sim.frame_with(300.0);
    assert!(sim.ctl.locked());

    sim.touch(TouchPhase::Start, 1, 100.0, 200.0, 20.0);
    sim.touch(TouchPhase::Move, 1, 140.0, 200.0, 22.0);
    sim.touch(TouchPhase::Start, 2, 140.0, 200.0, 24.0);
    // A finger lifts, leaving one behind (touches > 0: the flags are kept).
    assert_eq!(
        sim.touch(TouchPhase::End, 1, 140.0, 200.0, 26.0),
        Vec::new()
    );
    // The leftover finger is ignored (hadMultiTouch).
    sim.touch(TouchPhase::Move, 1, 240.0, 200.0, 28.0);
    assert!(sim.ctl.locked());

    // All fingers up: a real scroll was seen, so the lift arms the quiet gap.
    sim.touch(TouchPhase::End, 0, 240.0, 200.0, 30.0);
    assert!(sim.ctl.locked());
    assert_eq!(sim.ctl.next_deadline(), Some(30.0 + 140.0));
    sim.frames_ms(14, 16.0);
    assert!(!sim.ctl.locked());

    // A fresh single-finger sequence locks again (the flags were reset).
    sim.touch(TouchPhase::Start, 1, 100.0, 200.0, 400.0);
    sim.touch(TouchPhase::Move, 1, 140.0, 200.0, 402.0);
    assert!(sim.ctl.locked());
}

#[test]
fn ges_204_a_multi_touch_sequence_started_first_never_locks() {
    let mut sim = Sim::new(8, 8, 0);
    sim.touch(TouchPhase::Start, 1, 100.0, 200.0, 10.0);
    sim.touch(TouchPhase::Start, 2, 150.0, 200.0, 11.0); // hadMultiTouch, no slide yet
    sim.touch(TouchPhase::End, 1, 150.0, 200.0, 12.0);
    sim.touch(TouchPhase::Move, 1, 200.0, 200.0, 13.0);
    assert!(!sim.ctl.locked());
    sim.touch(TouchPhase::Cancel, 0, 200.0, 200.0, 14.0);
    assert!(!sim.ctl.locked());
}

// ---------------------------------------------------------------------------
// GES-128 — preload gating
// ---------------------------------------------------------------------------

#[test]
fn ges_128_preload_window_is_the_chebyshev_distance() {
    // L/lightbox-item.tsx:156-161.
    let sim = Sim::new(8, 1, 2);
    assert!(!sim.ctl.item_visible(0, &sim.ctx));
    for index in [1, 2, 3] {
        assert!(sim.ctl.item_visible(index, &sim.ctx));
    }
    assert!(!sim.ctl.item_visible(4, &sim.ctx));
}

#[test]
fn ges_128_preload_window_wraps_with_loop() {
    // loop && itemCount > 0 ? min(|d|, itemCount - |d|) : |d|.
    let mut sim = Sim::new(8, 1, 0);
    sim.ctx.loop_ = true;
    assert!(sim.ctl.item_visible(1, &sim.ctx));
    assert!(sim.ctl.item_visible(7, &sim.ctx));
    assert!(!sim.ctl.item_visible(2, &sim.ctx));
    // No wrap without loop.
    sim.ctx.loop_ = false;
    assert!(!sim.ctl.item_visible(7, &sim.ctx));
}

// ---------------------------------------------------------------------------
// RTL-002/GES-103 — the controller is inline-position agnostic
// ---------------------------------------------------------------------------

#[test]
fn rtl_002_geometry_and_jumps_use_inline_positions() {
    // The RTL test utilities put slide i at -i*width inside the track
    // (L/lightbox-slides-test-utils.tsx:64-86); inline offsets stay i*width (GES-101).
    let mut sim = Sim::with_dir(Dir::Rtl, 8, 8, 0);
    assert_eq!(
        sim.ctl.geometry().offsets,
        vec![0.0, 100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0]
    );
    assert_eq!(sim.p, 0.0);
    assert_eq!(sim.commit_at(3), vec![SlidesEffect::JumpTo(300.0)]);
    assert_eq!(sim.p, 300.0);
    // The jump's own two-frame window closes before the user scrolls.
    sim.frames(2);
    // Swipe-derived index from the inline position.
    sim.frame_with(500.0);
    assert_eq!(sim.ctx.active_index, 5);
}

// ---------------------------------------------------------------------------
// Frame bookkeeping
// ---------------------------------------------------------------------------

#[test]
fn wants_frame_and_next_deadline_track_pending_passes() {
    let mut sim = Sim::new(8, 8, 0);
    assert!(!sim.ctl.wants_frame());
    assert_eq!(sim.ctl.next_deadline(), None);

    // A "position changed" schedules the coalesced "process" pass for this frame.
    sim.scroll(300.0);
    assert!(sim.ctl.wants_frame());
    sim.frame();
    assert!(!sim.ctl.wants_frame());

    // A jump keeps both of its rAF passes pending.
    sim.frames(2);
    sim.commit_at(5);
    assert!(sim.ctl.wants_frame());
    sim.frame();
    assert!(sim.ctl.wants_frame());
    sim.frame();
    assert!(!sim.ctl.wants_frame());

    // The idle watchdog is a timer deadline.
    sim.frame_with(600.0);
    let now = sim.fc.now;
    sim.ctl.on_pinch_interrupt(now);
    assert_eq!(sim.ctl.next_deadline(), Some(now + 140.0));
    assert!(sim.ctl.wants_frame());
}

// ---------------------------------------------------------------------------
// AT-E06 — no transient index writes across a resize sequence
// ---------------------------------------------------------------------------

#[test]
fn at_e06_a_resize_sequence_never_writes_a_transient_index() {
    // docs/SPEC-ui-acceptance.md:501-503: the recorded index writes across the whole resize sequence are
    // empty. Each entry: the layout changed, the browser re-centred the active slide, then the resize
    // handler and the settle frame arrive. Index 20 of 48.
    let mut sim = Sim::new(48, 48, 20);
    assert_eq!(sim.p, 2000.0);
    let mut writes: Vec<usize> = Vec::new();

    for width in [92.1875, 82.8125, 73.4375, 82.8125, 100.0] {
        sim.width = width;
        sim.scroll_width = width * 48.0;
        // The refit re-pins to the new offset (GES-127) ...
        writes.extend(Sim::adoptions(&sim.measure()));
        // ... the browser's re-centring scroll arrives, parked on the jump target ...
        writes.extend(Sim::adoptions(&sim.frame_with(20.0 * width)));
        // ... and the double-rAF settle runs.
        for _ in 0..3 {
            writes.extend(Sim::adoptions(&sim.frame()));
        }
        writes.extend(Sim::adoptions(&sim.scroll_end()));
    }

    assert_eq!(writes, Vec::<usize>::new());
    assert_eq!(sim.ctx.active_index, 20);
    assert_eq!(sim.p, 2000.0);
}

// ---------------------------------------------------------------------------
// AT-E07 — the same, on the snug (aspect-fit) track
// ---------------------------------------------------------------------------

#[test]
fn at_e07_a_snug_resize_sequence_never_writes_a_transient_index() {
    // docs/SPEC-ui-acceptance.md:503 — F-HOME (snug, non-uniform geometry), index 9, the AT-E06 resize
    // sequence. Each step: the layout changed, the browser re-centred the active slide while the
    // pre-resize pixel offset was still in hand, then the settle frames ran. Recorded index writes = [].
    let mut sim = Sim::new(12, 3, 9);
    assert_eq!(sim.p, 900.0); // uniform mount geometry
    let mut writes: Vec<usize> = Vec::new();
    let mut stale = sim.p;

    for client_width in [1280.0, 1180.0, 1060.0, 940.0, 1060.0, 1280.0] {
        let m = snug_measure(client_width, 800.0);
        let effects = sim.measure_with(&m);
        // The refit re-pins slide 9's exact (now non-uniform) snap offset (GES-127).
        let target = sim.ctl.geometry().offsets[9];
        assert_eq!(effects, vec![SlidesEffect::JumpTo(target)]);
        assert_eq!(sim.p, target);

        // ... the browser's re-centring scroll still carries the stale pixel offset, which the new
        // geometry would read as another slide: parked on the jump target, re-asserted, never adopted ...
        writes.extend(Sim::adoptions(&sim.frame_with(stale)));
        for _ in 0..3 {
            writes.extend(Sim::adoptions(&sim.frame()));
        }
        assert_eq!(sim.p, target);
        stale = target;
    }

    assert_eq!(writes, Vec::<usize>::new());
    assert_eq!(sim.ctx.active_index, 9);
    // Final geometry is the snug one, not the O(1) uniform fallback.
    assert_eq!(sim.ctl.geometry().count, 12);
    assert_eq!(sim.ctl.geometry().offsets[9], 3200.0);
}
