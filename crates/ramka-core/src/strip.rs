//! Port of `L/lightbox-thumbnail-strip.tsx`: measure/padding/remeasure (0.5 px rule), zero-latency coupling to
//! the slides position, `selectIndex` guard, 450 ms `STRIP_SCRUB` scrub, hold-then-jump, interruption from the
//! live x, reduced motion, zoom interplay.
//!
//! Spec: UI-504…514, AT-T02/T03/T07. Owner: **C-STRIP**. Fields private; type stays `Clone + Debug`.
//!
//! Browser-only machinery of the TS module is SKIP and collapses into pure-data equivalents:
//! - the native `ScrollTimeline` link (`startLinkAnimation`, L:232-303) does not exist in core; the JS scroll
//!   mirror (`syncNow`, L:204-214) is the one coupling path, evaluated every frame from the inline slide
//!   position — exactly the zero-latency mapping UI-504 requires;
//! - `track.animate`/WAAPI becomes the [`Scrub`] sample on the lightbox clock (same 450 ms + STRIP_SCRUB curve);
//! - `commitStyles`, `link.ready.then` and the two-rAF `dropScrub` handoff (L:576-611) only keep a native
//!   ScrollTimeline from painting keyframe 0 under the scrub; with no timeline the release is the JS path
//!   (L:612-619): pin the destination, re-enable the coupling, show the coupled position;
//! - the SSR shift stand-in bail, `ResizeObserver` registration, `MutationObserver` zoom watch and unmount
//!   cleanup are DOM plumbing (S-04 / SSR, SKP); the observable rules they enforce are kept (UI-505…511);
//! - `thumbTravelsEqual`'s 0.5 px rule (L/lightbox-thumbnail-strip-geometry.ts:86-93) only decides whether a
//!   native ScrollTimeline effect must be rebuilt; the JS mirror always recomputes from the travels, so the
//!   observable "rebuild from the live position without a jump" (UI-505) holds by construction;
//! - `wrapSelectCommit` is a consumer hook for demo WAAPI (the indicator scrub). The core returns
//!   [`StripEffect::Commit`] instead; the binding applies it synchronously (flushSync, L:649-650) so the index,
//!   the slides cut, counter/caption and thumb selection all land before the scrub's first frame (UI-509.3).
//!
//! Reading direction: travels are inline distances (C-GEOM measures them with the sign); the physical
//! `translateX` is `inlineTrackTranslateX(travel, dir)` (UI-503, UI-512).

use crate::direction::inline_track_translate_x;
use crate::easing::STRIP_SCRUB;
use crate::js::js_max;
use crate::slides_geometry::{SlidesGeometry, slides_scroll_progress_at};
use crate::strip_geometry::{measure_thumb_travels, midline_padding, thumb_travel_at_progress};
use crate::types::{Dir, FrameClock, Ms, NavSource};
use crate::view::{StripMeasure, StripView, ThumbBox};

/// Baked discrete-nav scrub duration (L/lightbox-thumbnail-strip.tsx:60; UI-509.4).
const SCRUB_DURATION_MS: f64 = 450.0;

/// Facts the strip reads each call.
#[derive(Clone, Copy, Debug)]
pub struct StripCtx<'a> {
    pub locked: bool,
    pub reduced_motion: bool,
    pub dir: Dir,
    pub active_index: usize,
    /// Slides inline position `p` (GES-103).
    pub slides_inline: f64,
    pub slides_geometry: &'a SlidesGeometry,
    pub zoomed: bool,
}

/// Cross-machine writes requested by the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripEffect {
    /// `commit()` → `setActiveIndex(index, source)` (possibly deferred by hold-then-jump).
    Commit { index: usize, source: NavSource },
}

/// One running WAAPI scrub: `track.animate([from, to], { duration: 450, easing: STRIP_SCRUB, fill: 'forwards' })`
/// (L/lightbox-thumbnail-strip.tsx:556-572).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Scrub {
    /// Physical `translateX` the scrub started from (`readComputedTranslateX` at dispatch time).
    from_x: f64,
    /// `inlineTrackTranslateX(travels[index] ?? 0, dir)` — the mirrored destination.
    to_x: f64,
    /// WAAPI start time: `None` while the animation is *pending* (created in an event handler, its start time is
    /// resolved at the next animation frame, so the first rendered frame shows `currentTime = 0`, L-COMPARE
    /// `FID-thumb-click-desk`/`UI-110-key-repeat`: ramka.dev holds the from value for one frame after the click),
    /// then that frame's time.
    start: Option<Ms>,
}

/// Headless scroll-linked thumbnail-strip controller (L/lightbox-thumbnail-strip.tsx).
#[derive(Clone, Debug)]
pub struct Strip {
    /// `scrubOnSelect` prop (default true, L:70).
    scrub_on_select: bool,
    /// The track (and strip root) registered through [`Strip::measure`] — `trackRef.current != null`.
    has_track: bool,
    /// `data-positioned` (UI-506): set by the first successful positioning, never cleared.
    positioned: bool,
    /// `thumbTravelsRef` — inline travel per ordinal thumb position (UI-501).
    travels: Vec<f64>,
    /// Midline padding, logical (UI-502).
    pad_start: f64,
    pad_end: f64,
    /// `--lightbox-thumbnail-strip-travel` (UI-503).
    travel_var: f64,
    /// Physical `translateX` currently shown (inline style / WAAPI / link).
    track_x: f64,
    /// `scrubbing` state attr (UI-509.4).
    scrubbing: bool,
    /// `scrubHoldRef` — coupling and remeasure suspended while a scrub owns the transform.
    hold: bool,
    /// The in-flight scrub (L:561).
    scrub: Option<Scrub>,
    /// Measurement received during the hold; applied at release (UI-505, UI-509.5).
    pending_measure: Option<StripMeasure>,
    /// Last applied measurement, kept for direction rebases (the TS effect re-runs on `[dir]`).
    measure: Option<StripMeasure>,
    /// Direction the travels were measured in.
    dir: Dir,
    /// `activeIndexRef` (L:110): the strip's *synchronous* active index, kept until the caller has applied
    /// the commit it was handed (UI-507, UI-514).
    committed: Option<usize>,
}

impl Strip {
    /// `scrubOnSelect` prop (default true).
    pub fn new(scrub_on_select: bool) -> Self {
        Self {
            scrub_on_select,
            has_track: false,
            positioned: false,
            travels: Vec::new(),
            pad_start: 0.0,
            pad_end: 0.0,
            travel_var: 0.0,
            track_x: 0.0,
            scrubbing: false,
            hold: false,
            scrub: None,
            pending_measure: None,
            measure: None,
            dir: Dir::Ltr,
            committed: None,
        }
    }

    /// `scrubOnSelect` prop change (L:70, re-read on every render); takes effect for the next
    /// [`Strip::select_index`] (ICR C-STRIP-1).
    pub fn set_scrub_on_select(&mut self, on: bool) {
        self.scrub_on_select = on;
    }

    /// The ThumbnailStrip part unmounted (UI-514): the effect cleanups cancel the scrub and the link and drop
    /// the hold (L:402-420), and every ref/state of the component goes with it, so a later mount starts from a
    /// fresh strip (ICR C-STRIP-3).
    pub fn unmount(&mut self) {
        *self = Strip::new(self.scrub_on_select);
    }

    /// `measureThumbs` (L:170-200): rebuild travels, rewrite the midline padding and the published travel
    /// value, then re-place the track through the coupling.
    // L/lightbox-thumbnail-strip.tsx:170-200
    fn apply_measure(&mut self, m: &StripMeasure, c: &StripCtx) {
        // `orderedThumbs` (L/lightbox-thumbnail-strip-geometry.ts:133-139): registered thumbs sorted by index.
        let mut thumbs: Vec<ThumbBox> = m.thumbs.clone();
        thumbs.sort_by_key(|thumb| thumb.index);
        let ordered = StripMeasure {
            root_client_width: m.root_client_width,
            thumbs,
        };

        let measured = measure_thumb_travels(&ordered, c.dir);
        self.travels = measured.travels;
        // Padding is rewritten on every remeasure while the first thumb has a width (UI-502). A zero width
        // leaves the previous inline padding untouched (`if (root && firstWidth > 0)`).
        if let Some((pad_start, pad_end)) =
            midline_padding(ordered.root_client_width, &measured.widths)
        {
            self.pad_start = pad_start;
            self.pad_end = pad_end;
        }

        // `travels[travels.length - 1] ?? 0`, published as a physical distance (UI-503).
        let end_travel = self.travels.last().copied().unwrap_or(0.0);
        self.travel_var = inline_track_translate_x(end_travel, c.dir);

        self.measure = Some(ordered);
        self.dir = c.dir;
        self.has_track = true;
        // `refresh` succeeded: the track really was positioned (UI-506).
        self.positioned = true;
        self.sync_coupling(c);
    }

    /// `syncNow` (L:204-214): map the live inline slide position onto the track transform.
    ///
    /// The ScrollTimeline half of UI-504 is a browser primitive and is not ported; this piecewise-linear
    /// mirror is the same mapping (it is also ramka's own fallback for non-uniform tracks, zoomed content and
    /// browsers without ScrollTimeline) and is evaluated once per frame, never rAF-latched.
    // L/lightbox-thumbnail-strip.tsx:204-214
    fn sync_coupling(&mut self, c: &StripCtx) {
        // `if (scrubAnimRef.current) return;` / `if (!track || !slides) return;`
        if self.scrub.is_some() || self.hold || !self.has_track {
            return;
        }
        // UI-511: progress comes from the slide *snap* offsets, never from a scroll extent inflated by zoom.
        let progress = slides_scroll_progress_at(c.slides_inline, c.slides_geometry);
        let travel = thumb_travel_at_progress(&self.travels, progress);
        self.track_x = inline_track_translate_x(travel, c.dir);
    }

    /// Sample the running scrub at `now`; complete it once the 450 ms have elapsed.
    // L/lightbox-thumbnail-strip.tsx:547-572, 576-619
    fn sample_scrub(&mut self, now: Ms, c: &StripCtx) {
        let Some(scrub) = self.scrub else {
            return;
        };
        let Some(start) = scrub.start else {
            // Still pending: the animation shows its first keyframe.
            self.track_x = scrub.from_x;
            return;
        };
        let elapsed = now - start;
        if elapsed >= SCRUB_DURATION_MS {
            self.finish_scrub(c);
            return;
        }
        // `SCRUB_EASING` applied to `currentTime / duration` (playback clamps at 0).
        let progress = STRIP_SCRUB.eval(js_max(0.0, elapsed) / SCRUB_DURATION_MS);
        self.track_x = scrub.from_x + (scrub.to_x - scrub.from_x) * progress;
    }

    /// Scrub release (L:576-619): remeasure, re-enable the coupling and show the coupled position. If the
    /// slides were scrolled during the hold the track jumps here (UI-509.5).
    fn finish_scrub(&mut self, c: &StripCtx) {
        let Some(scrub) = self.scrub.take() else {
            return;
        };
        // `fill: 'forwards'` holds the destination up to the release.
        self.track_x = scrub.to_x;
        self.hold = false;
        self.scrubbing = false;
        // `measureThumbs()` on completion (UI-505: remeasure is suspended while the scrub is active).
        if let Some(m) = self.pending_measure.take() {
            self.apply_measure(&m, c);
        }
        self.sync_coupling(c);
    }

    /// The TS `[dir]` dependency re-runs the measure effect (through the identities of `measureThumbs`,
    /// `startLinkAnimation`, `syncNow` and `scheduleSync`, all `useCallback([dir])`). Its cleanup cancels
    /// any in-flight scrub and clears the hold (L:402-431); the re-run then measures with the new direction and
    /// re-places the track in the same commit (`attach()` → `refreshAndMark(true)`, L:442-447). Mirror that:
    /// a direction flip kills the scrub outright and applies the newest known layout with the new direction
    /// immediately — it never keeps animating on the old 0→toX curve and never waits for the release.
    fn rebase_dir(&mut self, c: &StripCtx) {
        if self.dir == c.dir {
            return;
        }
        // Cleanup half of the TS effect: `scrubHoldRef.current = false`, `scrubAnimRef.current?.cancel()`,
        // `scrubAnimRef.current = null`. The cancelled scrub can no longer report completion (the TS release
        // handlers bail on the cleared ref), so it is not in flight any more. Ramka quirk kept on purpose: the
        // cleanup never calls `setScrubbing(false)` and the rejected `finished` handler bails
        // (`scrubAnimRef.current !== scrubAnim`, L:629), so `data-scrubbing` stays set until a later scrub
        // completes.
        if self.hold || self.scrub.is_some() {
            self.scrub = None;
            self.hold = false;
        }
        // Effect re-run half: `measureThumbs()` reads the live (now new-direction) layout. The newest layout
        // received during the hold is the closest headless equivalent; otherwise re-use the last measurement.
        let measure = self.pending_measure.take().or_else(|| self.measure.clone());
        match measure {
            Some(m) => self.apply_measure(&m, c),
            None => self.dir = c.dir,
        }
    }

    pub fn measure(&mut self, m: &StripMeasure, c: &StripCtx) {
        // `refresh` bails while the scrub owns the strip (L:322-325); the release remeasures (UI-505).
        if self.hold || self.scrub.is_some() {
            // Keep the newest layout so the release does not use a stale one.
            self.pending_measure = Some(m.clone());
            return;
        }
        self.apply_measure(m, c);
    }

    /// `selectIndex(i, { source })` (UI-005 routing target).
    ///
    /// `fc.now` must be the **input dispatch** timestamp on the lightbox clock (the `timeStamp` of the DOM
    /// event), never the last processed frame: the scrub start and the interrupted-scrub origin are sampled
    /// from WAAPI's `currentTime` at that instant (AT-T03/AT-T07).
    // L/lightbox-thumbnail-strip.tsx:522-667
    pub fn select_index(
        &mut self,
        i: usize,
        source: NavSource,
        c: &StripCtx,
        fc: FrameClock,
    ) -> Vec<StripEffect> {
        // L:523-526 — "returns immediately, with no side effects" (UI-507). The strip's active index is
        // `c.active_index`, unless a commit handed out by an earlier call has not reached the caller yet
        // (`activeIndexRef`, L:110): every click sees the previous click's committed index (UI-514).
        let active = match self.committed {
            Some(pending) if pending != c.active_index => pending,
            _ => {
                self.committed = None;
                c.active_index
            }
        };
        if i == active || c.locked {
            return Vec::new();
        }

        // The `[dir]` layout effect has already re-measured before a click can land in the browser.
        self.rebase_dir(c);

        // WAAPI's computed transform at dispatch time is the running animation sampled at that instant, not
        // the last frame's value (AT-T07: −294.24 at 100 ms).
        if self.scrub.is_some() {
            self.sample_scrub(fc.now, c);
        }

        // L:536-537 — both physical translateX values; direction only enters through the destination travel.
        let from_x = if self.has_track { self.track_x } else { 0.0 };
        let to_x = inline_track_translate_x(self.travels.get(i).copied().unwrap_or(0.0), c.dir);
        // L:538-543. `typeof track.animate === 'function'` holds in every real browser.
        let can_scrub = self.scrub_on_select
            && !c.reduced_motion
            && self.has_track
            && (from_x - to_x).abs() >= 0.5;

        if can_scrub {
            // L:547-559 — a new scrub cancels the old one outright (its completion handlers become stale).
            self.hold = true;
            // Pin the live translate before owning the transform.
            self.track_x = from_x;
            self.scrub = Some(Scrub {
                from_x,
                to_x,
                start: None,
            });
            self.scrubbing = true;
        }

        // L:649-663 — commit synchronously (wrapSelectCommit defaults to invoking `commit` immediately), then
        // the scrub runs; the caller applies the effect in this dispatch (flushSync semantics).
        self.committed = Some(i);
        vec![StripEffect::Commit { index: i, source }]
    }

    pub fn on_frame(&mut self, fc: FrameClock, c: &StripCtx) -> Vec<StripEffect> {
        // A frame's ctx already carries every commit the caller accepted (a controlled parent may reject
        // one), so the pending mirror is only needed inside the dispatch that produced it.
        self.committed = None;
        self.rebase_dir(c);
        if let Some(scrub) = &mut self.scrub
            && scrub.start.is_none()
        {
            // The pending animation becomes ready at this frame.
            scrub.start = Some(fc.now);
        }
        if self.scrub.is_some() {
            self.sample_scrub(fc.now, c);
        }
        // Coupling runs on every rendered frame (UI-504); a scrub or the hold owns the transform meanwhile.
        if self.scrub.is_none() && !self.hold {
            self.sync_coupling(c);
        }
        Vec::new()
    }

    pub fn view(&self) -> StripView {
        StripView {
            track_x: self.track_x,
            pad_start: self.pad_start,
            pad_end: self.pad_end,
            travel_var: self.travel_var,
            scrubbing: self.scrubbing,
            positioned: self.positioned,
        }
    }

    pub fn wants_frame(&self) -> bool {
        // A scrub samples on frames until its 450 ms are up (L:556-572). Not `scrubbing`: that attribute can
        // outlive a cancelled scrub (see `rebase_dir`).
        self.scrub.is_some()
    }
}

#[cfg(test)]
#[path = "strip_tests.rs"]
mod tests;
