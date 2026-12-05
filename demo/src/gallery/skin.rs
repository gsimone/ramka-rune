//! Demo skin state (UI-607, 608, 616, 621…624, 701, 710): every [DEMO] state-driven transition through
//! `ramka::core::css` (chrome hide recipe 200 ms ease + visibility delay, zoomed/pull chrome rules, snug
//! neighbour dimming, backdrop `1 − 0.6·pull`), the Content/Backdrop 360 ms fades declared to core as
//! `SkinTransitions`, strip fade-in when positioned, and the layout toggle (persisted under
//! `ramka-docs-slides-layout`: prefs file natively / `localStorage` on web; 250 ms full-viewport crossfade).
//! Owner: **D-SKIN**. Time: `poll`'s `now` is seconds; `css` wants ms.
//!
//! Ported from the docs app's demo chrome, which is consumer code rather than library API:
//! `D/_components/lightbox-chrome.tsx:184-200, 341-366, 408-617`, `D/lightbox-demo/open-close.css`,
//! `D/lightbox-demo/pull-progress.css`, `D/lightbox-demo/thumbnail-strip-scroll-link.css:84-93`.
//!
//! # What runs here and what runs in core
//!
//! Backdrop and Content belong to the libramka root: their fades are CSS on elements the library mounts,
//! and ramka's plain-path open/close waits (OPN-011, CLS-002/003, EXT-001) observe them. They are therefore
//! *declared* to core by [`skin_transitions`] (PLAN §4.10) and sampled by core's `css::Transition`; the skin
//! only owns the declaration (360 ms `cubic-bezier(0.16,1,0.3,1)` from `@starting-style` 0, backdrop
//! `1 − 0.6·pull`). Everything else below is a demo-owned element, so this module runs its transitions
//! itself.
//!
//! # Chrome hide recipe (UI-621, UI-701)
//!
//! `.lightbox-demo-chrome-hide { opacity: 1; visibility: visible; transition: opacity 200ms,
//! visibility 0s linear 0s }` with `@starting-style { opacity: 0 }`, and while
//! `[data-pulling]`/`[data-pull-dismissing]` `{ opacity: 0; visibility: hidden; transition: opacity 200ms,
//! visibility 0s linear 200ms }`. So a hidden element stays visible (hit-testable/tabbable) for the whole
//! 200 ms fade, showing is immediate, and a committed dismiss drops the transition so a half-faded flick
//! reaches 0 at once. `opacity 200ms` with no timing function is CSS `ease`
//! (`cubic-bezier(0.25,0.1,0.25,1)`), as is the neighbour dim's fallback.
//!
//! Two transition tracks model the four hideable elements:
//!
//! * [`Skin::top_chrome`] — the top row (`.lightbox-demo-chrome-top`). It fades while pulling/dismissing
//!   at every width, and *also* while zoomed below `md` (`@media (max-width: 767px)`, UI-622). Because
//!   `poll` cannot see the viewport (PLAN §4.8's `poll(s, now, tx)` has no `Cx`), the `md` condition is
//!   the caller's: at `md` the row follows its own track, below `md` it follows the bottom track, whose
//!   target is exactly the row's target in that width range (`pulling || dismissing || zoomed`). Both
//!   tracks share the same recipe, so this is exact for a fixed width (see `docs/icr/D-SKIN.md`).
//! * [`Skin::bottom_chrome`] — the placard (`.lightbox-demo-chrome-bottom`), the docked strip dock
//!   (`.lightbox-demo-strip-dock`) and the layout toggle (`.lightbox-demo-zoom-hide`): all three hide
//!   while pulling/dismissing or zoomed, with the same recipe.
//!
//! # Snug neighbours (UI-624)
//!
//! `md`+ only, inactive items: `opacity: calc(1 − 0.85·pull)` transitioned with the pull-snap
//! duration/easing when those vars are set (fallback 500 ms `cubic-bezier(0.16,1,0.3,1)`), and a
//! *never-transitioned* `filter: opacity(1 − m) blur(6·m px)` with `m = max(pull, zoom-progress)`. While
//! pulling/dismissing the opacity transition is `none` (it only exists for the snap-back). The active item
//! opts out of both. The caller applies this only in the snug `md` layout ([`Skin::item_dim`]).
//!
//! # Strip fade (UI-620)
//!
//! `.lightbox-demo-thumbnail-strip:not([data-positioned]) { opacity: 0 }` (no transition) and
//! `[data-positioned] { opacity: 1; transition: opacity 200ms ease-out }`. The strip's layout effect
//! measures the thumbs (`refresh` → `measureThumbs`, a forced style + layout while the attribute is still
//! absent: opacity 0) and only then sets `positioned`, so the re-render before paint transitions 0 → 1:
//! every inserted strip fades in over 200 ms `ease-out`, starting with the frame that first shows it, in
//! the same style recalc as the dock's `@starting-style` fade. ramka.dev: the strip's chain opacity is
//! `ease(p) · ease-out(p)` frame for frame (MOR-open-click-0, MOR-open-tap-narrow, UI-710-layout-toggle).
//!
//! # Layout toggle (UI-616, UI-710)
//!
//! Flip snug ⇄ bleed, persist under `ramka-docs-slides-layout` (`snug|bleed`, failures ignored, read once
//! at mount, default snug for the homepage; a gallery without the toggle ignores storage and uses its
//! `slidesLayout` prop, i.e. bleed here), and present the keyed track swap as the browser's default View
//! Transition: the whole viewport's old frame fades out while the new one fades in, both 250 ms `ease`,
//! blended additively so the composite stays at opacity 1 (old `1 − e`, new `e`). Reduced motion (or no
//! API) swaps instantly. The track rebuild itself is D-VIEWER's; [`Skin::toggle_layout`] commits with
//! `tx.instant()` so it carries no geometry animation.

use ramka::LightboxState;
use ramka::core::css::{SkinTransitions, Transition, TransitionSpec, VisibilityTransition};
use ramka::core::easing::{CSS_EASE_OUT, EASE, ROOT_FADE};
use ramka::core::js::{clamp, js_max};
use ramka::core::{Easing, Ms, ViewState};
use rune::Tx;

use crate::fixtures::Fixture;

/// Chrome hide recipe duration (UI-621, `pull-progress.css:61-130`): `opacity 200ms`.
const CHROME_FADE_MS: f64 = 200.0;
/// Content/Backdrop fade (UI-607/608, `open-close.css`): `--lightbox-vt-duration` = the 360 ms default preset.
const CONTENT_FADE_MS: f64 = 360.0;
/// Neighbour opacity fallback when no pull-snap vars are published (UI-624): `500ms`.
const NEIGHBOUR_FADE_MS: f64 = 500.0;
/// Snug neighbour pull dimming factor (UI-624): `opacity: 1 − 0.85·pull`.
const NEIGHBOUR_OPACITY_FACTOR: f64 = 0.85;
/// Snug neighbour zoom blur at `m = 1` (UI-624): `blur(6·m px)`.
const NEIGHBOUR_BLUR_PX: f64 = 6.0;
/// Strip fade duration and curve (UI-620): `transition: opacity 200ms ease-out`.
const STRIP_FADE_MS: f64 = 200.0;
/// Backdrop dimming coefficient (UI-607): `opacity: 1 − 0.6·pull`.
const BACKDROP_PULL_FACTOR: f64 = 0.6;
/// Browser default View Transition crossfade (UI-710): `0.25s ease`, plus-lighter.
const LAYOUT_CROSSFADE_MS: f64 = 250.0;
/// Persisted layout key (UI-616): the reference's `localStorage` key, values `snug|bleed`.
const LAYOUT_KEY: &str = "ramka-docs-slides-layout";
/// Native settings store id: `<config>/ramka-docs/prefs.json`, holding [`LAYOUT_KEY`].
#[cfg(not(target_arch = "wasm32"))]
const PREFS_APP: &str = "ramka-docs";

/// Slides layout (UI-616).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SlidesLayout {
    #[default]
    Snug,
    Bleed,
}

impl SlidesLayout {
    /// The persisted spelling (UI-616: `snug|bleed`).
    pub const fn as_str(self) -> &'static str {
        match self {
            SlidesLayout::Snug => "snug",
            SlidesLayout::Bleed => "bleed",
        }
    }

    /// Parse a stored value; anything else is not a layout (the reference's
    /// `value === 'snug' || value === 'bleed' ? value : null`).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "snug" => Some(SlidesLayout::Snug),
            "bleed" => Some(SlidesLayout::Bleed),
            _ => None,
        }
    }
}

/// Persisted demo preferences.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prefs {
    pub slides_layout: SlidesLayout,
}

impl Prefs {
    /// Read once at mount (UI-616); storage failures and unknown values ⇒ defaults (snug).
    pub fn load() -> Self {
        Prefs {
            slides_layout: ISOLATED
                .with(|store| *store.borrow())
                .unwrap_or_else(read_layout)
                .unwrap_or_default(),
        }
    }

    /// Persist (failures ignored).
    pub fn save(&self) {
        let isolated = ISOLATED.with(|store| match store.borrow_mut().as_mut() {
            Some(value) => {
                *value = Some(self.slides_layout);
                true
            }
            None => false,
        });
        if !isolated {
            write_layout(self.slides_layout);
        }
    }
}

thread_local! {
    /// This thread's in-memory preference store once [`isolate_prefs`] ran (`Some(stored value)`); `None`
    /// routes to the real store. Unit tests start isolated.
    static ISOLATED: std::cell::RefCell<Option<Option<SlidesLayout>>> =
        const { std::cell::RefCell::new(if cfg!(test) { Some(None) } else { None }) };
}

/// Route this thread's [`Prefs::load`]/[`Prefs::save`] to an in-memory store (empty on the first call; later
/// calls keep it), so headless runs (acceptance harness, e2e tests, the replay tool) never read or rewrite the
/// developer's real preferences (`<config>/ramka-docs/prefs.json` natively, `localStorage` on web). Saves
/// round-trip within the thread, so a second mount reads what the first one stored.
pub fn isolate_prefs() {
    ISOLATED.with(|store| {
        store.borrow_mut().get_or_insert(None);
    });
}

/// UI-616: `localStorage` on the web under the exact reference key; a small prefs file natively.
#[cfg(target_arch = "wasm32")]
fn read_layout() -> Option<SlidesLayout> {
    let storage = web_sys::window()?.local_storage().ok().flatten()?;
    let raw = storage.get_item(LAYOUT_KEY).ok().flatten()?;
    SlidesLayout::parse(&raw)
}

#[cfg(target_arch = "wasm32")]
fn write_layout(layout: SlidesLayout) {
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = storage.set_item(LAYOUT_KEY, layout.as_str());
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn read_layout() -> Option<SlidesLayout> {
    read_layout_from(&rune::prefs::Prefs::open(PREFS_APP))
}

#[cfg(not(target_arch = "wasm32"))]
fn write_layout(layout: SlidesLayout) {
    write_layout_to(&mut rune::prefs::Prefs::open(PREFS_APP), layout);
}

#[cfg(not(target_arch = "wasm32"))]
fn read_layout_from(store: &rune::prefs::Prefs) -> Option<SlidesLayout> {
    let raw: String = store.get(LAYOUT_KEY)?;
    SlidesLayout::parse(&raw)
}

#[cfg(not(target_arch = "wasm32"))]
fn write_layout_to(store: &mut rune::prefs::Prefs, layout: SlidesLayout) {
    let _ = store.set(LAYOUT_KEY, layout.as_str());
}

/// Opacity + `visibility` of one hideable chrome element at the last poll (UI-621…623).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChromeVisibility {
    /// `opacity`, 0…1.
    pub opacity: f32,
    /// `visibility` step: hit-testable and tabbable while true (kept through the 200 ms hide).
    pub visible: bool,
}

impl ChromeVisibility {
    /// The resting value of a chrome element that is not hidden.
    pub const REST: ChromeVisibility = ChromeVisibility {
        opacity: 1.0,
        visible: true,
    };
}

/// One item's snug dim at the last poll (UI-624). Rest is `opacity 1, filter_opacity 1, blur 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemDim {
    /// The transitioned `opacity` (inactive items only).
    pub opacity: f32,
    /// The untransitioned `filter: opacity(…)` factor, `1 − max(pull, zoom-progress)`.
    pub filter_opacity: f32,
    /// The untransitioned `filter: blur(…px)`, `6·max(pull, zoom-progress)`.
    pub blur: f32,
}

impl ItemDim {
    /// No dimming (the active item, or a layout without snug neighbours).
    pub const REST: ItemDim = ItemDim {
        opacity: 1.0,
        filter_opacity: 1.0,
        blur: 0.0,
    };
}

/// The 250 ms full-viewport layout crossfade (UI-710), additively blended so the composite stays opaque.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutCrossfade {
    /// The old frame: `1 − ease(t)`.
    pub old_opacity: f32,
    /// The new frame: `ease(t)`.
    pub new_opacity: f32,
}

/// One media box of the frame the layout toggle replaced (UI-710's "old" root snapshot): where it was drawn, at
/// what opacity, and with which corner radius. Rune has no viewport snapshot, so the viewer re-renders these
/// boxes as the outgoing frame of the crossfade (the rest of the old frame — backdrop, chrome, placard, strip —
/// is identical in both layouts, so its plus-lighter crossfade is invisible).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GhostMedia {
    pub index: usize,
    /// Content-relative `[x, y, w, h]`.
    pub rect: [f32; 4],
    pub opacity: f32,
    pub radius: f32,
}

/// The active crossfade's start time and the outgoing frame.
#[derive(Clone, Debug, PartialEq)]
struct Crossfade {
    start_ms: Ms,
    ghost: Vec<GhostMedia>,
}

/// The hideable chrome's target for one frame (UI-621…623).
#[derive(Clone, Copy, Debug, PartialEq)]
struct ChromeTargets {
    top: f64,
    bottom: f64,
    dismissing: bool,
}

/// Skin transition state (fields owned by D-SKIN).
#[derive(Clone, Debug)]
pub struct Skin {
    /// Live layout (UI-616): the stored preference merged with the toggle.
    layout: SlidesLayout,
    /// The running layout crossfade (UI-710), if any.
    crossfade: Option<Crossfade>,
    /// A layout toggle waiting for its View Transition: `(outgoing frame, capture frame rendered)`.
    pub pending_layout: Option<(Vec<GhostMedia>, bool)>,
    /// Time of the last poll (ms); accessors sample at it.
    now_ms: Ms,
    /// The gallery's Content was mounted at the last poll (UI-701 insertion).
    mounted: bool,
    /// Top-row opacity (hideable while pulling/dismissing at every width, UI-621/623).
    top: Transition,
    /// Bottom chrome opacity: placard, strip dock and layout toggle (UI-622/623).
    bottom: Transition,
    /// Top-row `visibility` step.
    top_visibility: VisibilityTransition,
    /// Bottom chrome `visibility` step.
    bottom_visibility: VisibilityTransition,
    /// Strip opacity: 1 once the track is positioned (UI-620).
    strip: Transition,
    /// Inactive snug neighbour opacity (UI-624).
    neighbour: Transition,
    /// UI-710: the strip dock's own mount fade. The layout toggle remounts ramka.dev's Slides subtree, so the
    /// dock (`lightbox-demo-chrome-hide` + `@starting-style`) and the strip (`data-positioned`) fade in again
    /// (L-COMPARE `UI-710-layout-toggle`: strip chain opacity 0 → 1 over 200 ms after the click).
    dock_mount: Transition,
    /// The insertion fades wait for the frame that starts a plain open's transitions
    /// (`SkinView::transitions_held`).
    held: bool,
    /// `--lightbox-pull-progress` at the last poll (0 when unset).
    pull_progress: f64,
    /// `--lightbox-zoom-progress` at the last poll (0 when unset).
    zoom_progress: f64,
    /// Values of the last poll, so `poll` reports a rebuild only on a visible change.
    sample: Sample,
}

impl Default for Skin {
    fn default() -> Self {
        Skin {
            layout: SlidesLayout::default(),
            crossfade: None,
            pending_layout: None,
            now_ms: 0.0,
            mounted: false,
            top: Transition::new(0.0),
            bottom: Transition::new(0.0),
            top_visibility: VisibilityTransition::new(true),
            bottom_visibility: VisibilityTransition::new(true),
            strip: Transition::new(0.0),
            neighbour: Transition::new(1.0),
            dock_mount: Transition::new(1.0),
            held: false,
            pull_progress: 0.0,
            zoom_progress: 0.0,
            sample: Sample::rest(),
        }
    }
}

impl Skin {
    pub fn new(fixture: &Fixture, prefs: &Prefs) -> Self {
        // UI-616 (reference `:341-344`): with the toggle on, the persisted choice wins over the
        // `slidesLayout` prop; without it the prop is authoritative and the stored value is ignored. The
        // only prop value the fixtures use here is bleed (UI-804 default, UI-484 F-PHOTOS).
        let layout = if fixture.gallery.layout_toggle {
            prefs.slides_layout
        } else {
            SlidesLayout::Bleed
        };
        Skin {
            layout,
            ..Skin::default()
        }
    }

    /// A skin whose chrome and strip are at rest (opacity 1, visible), for view tests that never poll.
    #[doc(hidden)]
    pub fn at_rest(fixture: &Fixture, prefs: &Prefs) -> Self {
        Skin {
            top: Transition::new(1.0),
            bottom: Transition::new(1.0),
            strip: Transition::new(1.0),
            ..Skin::new(fixture, prefs)
        }
    }

    /// Advance skin transitions from the lightbox view; true when the view must rebuild.
    ///
    /// `now_s` is the Rune frame clock in seconds (PLAN §3.2): the same clock `poll` receives. The skin
    /// reads the lightbox's published content/strip state and steps every demo transition with
    /// `ramka_core::css` semantics; while something animates it asks for the next frame. `app::poll` runs
    /// this before `LightboxState::poll`, so the targets are the last published view's (one frame of lag on
    /// the style-change instant only; see `docs/icr/D-SKIN.md` D-SKIN-4).
    pub fn poll(&mut self, now_s: f64, lb: &LightboxState, tx: &mut Tx) -> bool {
        let now = now_s * 1000.0;
        self.now_ms = now;
        let view = lb.view();

        if !view.mounted {
            // Between closes the elements are absent; reset so the next open replays UI-701's first frame.
            if self.mounted {
                self.mounted = false;
                self.reset();
                self.sample = self.sample_values();
                return true;
            }
            self.sample = self.sample_values();
            return false;
        }

        // An open's prepared overlay is not rendered until its commit reveals it (`open` flips there; a morph
        // open's View Transition update callback): its `@starting-style` fades start then (MOR-open-click-0 on ramka.dev: chrome and
        // strip start with the reveal, not at the overlay's mount three frames earlier).
        if !self.mounted && !view.open {
            self.sample = self.sample_values();
            return false;
        }
        let inserting = !self.mounted;
        self.mounted = true;
        if inserting {
            self.insert(now, view);
        } else if lb.framed_now() {
            self.release(now, view);
            self.step(now, view);
        }
        // Otherwise the poll ran no lightbox frame: CSS sees a style change at the next style recalc, so a change
        // an input made after the frame starts its transition at the next frame (the elements' insertion is
        // styled at once: `@starting-style`, UI-701).

        let running = self.animating(now);
        self.finish_frame(now);
        let sample = self.sample_values();
        let changed = sample != self.sample;
        self.sample = sample;
        if running {
            tx.wake_after(std::time::Duration::ZERO);
        }
        changed || inserting
    }

    /// UI-616: the live layout (the stored preference merged with the toggle).
    pub fn slides_layout(&self) -> SlidesLayout {
        self.layout
    }

    /// UI-621…623: the top row. At `md` and above it only fades for pulls; below `md` it also hides while
    /// zoomed (UI-622's max-width media query), which is exactly [`Self::bottom_chrome`]'s target there.
    pub fn top_chrome(&self, md: bool) -> ChromeVisibility {
        if md {
            self.chrome_visibility(&self.top, &self.top_visibility)
        } else {
            self.bottom_chrome()
        }
    }

    /// UI-621…623: the placard, the docked strip dock and the layout toggle — one recipe, one target.
    pub fn bottom_chrome(&self) -> ChromeVisibility {
        self.chrome_visibility(&self.bottom, &self.bottom_visibility)
    }

    /// UI-620: the strip's own opacity (`opacity 200ms ease-out` once positioned; 0 before that).
    pub fn strip_opacity(&self) -> f32 {
        self.strip.value(self.now_ms) as f32
    }

    /// UI-710: the strip dock's remount fade (1 at rest).
    pub fn dock_opacity(&self) -> f32 {
        self.dock_mount.value(self.now_ms) as f32
    }

    /// UI-624: an inactive snug neighbour's dim at the last poll. Apply only in the snug `md` layout;
    /// [`Self::item_dim`] is the per-item form.
    pub fn neighbour_dim(&self) -> ItemDim {
        let m = js_max(self.pull_progress, self.zoom_progress);
        ItemDim {
            opacity: self.neighbour.value(self.now_ms) as f32,
            filter_opacity: (1.0 - m) as f32,
            blur: (NEIGHBOUR_BLUR_PX * m) as f32,
        }
    }

    /// UI-624: the dim of one item; the active item opts out of both the opacity and the filter.
    pub fn item_dim(&self, active: bool) -> ItemDim {
        if active {
            ItemDim::REST
        } else {
            self.neighbour_dim()
        }
    }

    /// UI-710: the running layout crossfade's two opacities, `None` outside the 250 ms window.
    pub fn layout_crossfade(&self) -> Option<LayoutCrossfade> {
        self.crossfade
            .as_ref()
            .map(|cf| self.crossfade_at(cf.start_ms, self.now_ms))
    }

    /// UI-710: the outgoing frame's media boxes while the crossfade runs (empty otherwise).
    pub fn layout_ghost(&self) -> &[GhostMedia] {
        self.crossfade.as_ref().map_or(&[], |cf| &cf.ghost)
    }

    /// UI-616/710: flip snug ⇄ bleed, persist it and present the swap as the browser's default
    /// full-viewport crossfade (instant under reduced motion). The keyed track rebuild is the viewer's; the
    /// commit is made instant so it carries no geometry animation (the toggle is hidden while zoomed).
    pub fn toggle_layout(
        &mut self,
        prefs: &mut Prefs,
        reduced_motion: bool,
        ghost: Vec<GhostMedia>,
        now_ms: f64,
        tx: &mut Tx,
    ) {
        let next = match prefs.slides_layout {
            SlidesLayout::Snug => SlidesLayout::Bleed,
            SlidesLayout::Bleed => SlidesLayout::Snug,
        };
        prefs.slides_layout = next;
        self.layout = next;
        prefs.save();
        // UI-616: "rebuild the slide track at the active index (no geometry animation)".
        tx.instant();
        self.crossfade = if reduced_motion {
            None
        } else {
            Some(Crossfade {
                start_ms: now_ms,
                ghost,
            })
        };
        // The remounted dock and strip fade in again, in the same style recalc (UI-620/701; the demo CSS has
        // no reduced-motion override).
        self.dock_mount = Transition::mount(1.0, &chrome_mount(), now_ms);
        self.strip = Transition::mount(self.strip.target(), &strip_mount(), now_ms);
        if self.crossfade.is_some() {
            tx.wake_after(std::time::Duration::ZERO);
        }
    }

    /// UI-701: the first painted frame after mount starts at opacity 0 (the `@starting-style` rule) and
    /// transitions to the resting target; a positioned strip fades in from its measured unpositioned style
    /// (UI-620).
    fn insert(&mut self, now: Ms, view: &ViewState) {
        self.read_progress(view);
        let targets = chrome_targets(view);
        let spec = chrome_mount();
        self.top = Transition::mount(targets.top, &spec, now);
        self.bottom = Transition::mount(targets.bottom, &spec, now);
        // `visibility` has no `@starting-style` declaration: an inserted element takes the after-change
        // value with no transition (unlike opacity, UI-701).
        self.top_visibility = VisibilityTransition::new(targets.top != 0.0);
        self.bottom_visibility = VisibilityTransition::new(targets.bottom != 0.0);
        // UI-620: `positioned` lands after the layout effect's measure styled the strip unpositioned.
        self.strip = Transition::mount(
            if view.strip.positioned { 1.0 } else { 0.0 },
            &strip_mount(),
            now,
        );
        self.neighbour = Transition::new(1.0 - NEIGHBOUR_OPACITY_FACTOR * self.pull_progress);
        self.crossfade = None;
        self.held = view.skin.transitions_held;
        if self.held {
            self.top.restart_at(f64::INFINITY, &spec);
            self.bottom.restart_at(f64::INFINITY, &spec);
            self.strip.restart_at(f64::INFINITY, &strip_mount());
        }
    }

    /// The frame that renders a plain open's commit starts the fades its insertion created.
    fn release(&mut self, now: Ms, view: &ViewState) {
        if self.held && !view.skin.transitions_held {
            self.held = false;
            let spec = chrome_mount();
            self.top.restart_at(now, &spec);
            self.bottom.restart_at(now, &spec);
            self.strip.restart_at(now, &strip_mount());
        }
    }

    /// One steady-state frame: every target and spec from the reference's CSS cascade.
    fn step(&mut self, now: Ms, view: &ViewState) {
        self.read_progress(view);
        let targets = chrome_targets(view);
        // UI-623: `[data-pull-dismissing] … { transition: none }` — a flick that releases before the fade
        // above finishes must reach 0 at once. Every other hide/show is the 200 ms recipe.
        let chrome_spec = if targets.dismissing {
            None
        } else {
            Some(chrome_fade())
        };
        self.top.set_target(targets.top, chrome_spec.as_ref(), now);
        self.bottom
            .set_target(targets.bottom, chrome_spec.as_ref(), now);
        self.step_visibility(now, targets);

        // UI-620: `[data-positioned] { opacity: 1; transition: opacity 200ms ease-out }`, and the
        // unpositioned rule declares no transition (a removal snaps to 0).
        let (strip_target, strip_spec) = if view.strip.positioned {
            (1.0, Some(strip_fade()))
        } else {
            (0.0, None)
        };
        self.strip
            .set_target(strip_target, strip_spec.as_ref(), now);

        // UI-624: inactive snug neighbours dim with pull; the transition only serves the snap-back, so
        // pulling/dismissing declares none.
        let neighbour_target = 1.0 - NEIGHBOUR_OPACITY_FACTOR * self.pull_progress;
        let neighbour_spec = if view.content.pulling || targets.dismissing {
            None
        } else {
            Some(neighbour_fade(view))
        };
        self.neighbour
            .set_target(neighbour_target, neighbour_spec.as_ref(), now);

        if let Some(cf) = &self.crossfade
            && now >= cf.start_ms + LAYOUT_CROSSFADE_MS
        {
            self.crossfade = None;
        }
    }

    fn step_visibility(&mut self, now: Ms, targets: ChromeTargets) {
        set_visibility(
            &mut self.top_visibility,
            targets.top != 0.0,
            targets.dismissing,
            now,
        );
        set_visibility(
            &mut self.bottom_visibility,
            targets.bottom != 0.0,
            targets.dismissing,
            now,
        );
    }

    fn read_progress(&mut self, view: &ViewState) {
        self.pull_progress = view.content.pull_progress.unwrap_or(0.0);
        self.zoom_progress = view.content.zoom_progress.unwrap_or(0.0);
    }

    fn chrome_visibility(
        &self,
        opacity: &Transition,
        visibility: &VisibilityTransition,
    ) -> ChromeVisibility {
        ChromeVisibility {
            opacity: opacity.value(self.now_ms) as f32,
            visible: visibility.visible(self.now_ms),
        }
    }

    fn crossfade_at(&self, start_ms: Ms, now: Ms) -> LayoutCrossfade {
        let p = clamp((now - start_ms) / LAYOUT_CROSSFADE_MS, 0.0, 1.0);
        let e = EASE.eval(p);
        LayoutCrossfade {
            old_opacity: (1.0 - e) as f32,
            new_opacity: e as f32,
        }
    }

    /// Something still steps: any transition not at its end time, or a running crossfade.
    fn animating(&self, now: Ms) -> bool {
        let crossfading = self
            .crossfade
            .as_ref()
            .is_some_and(|cf| now < cf.start_ms + LAYOUT_CROSSFADE_MS);
        crossfading
            || self.top.is_running(now)
            || self.bottom.is_running(now)
            || self.strip.is_running(now)
            || self.dock_mount.is_running(now)
            || self.neighbour.is_running(now)
    }

    /// Drop finished transitions (≙ `transitionend`; the value is already the target).
    fn finish_frame(&mut self, now: Ms) {
        self.top.on_frame(now);
        self.bottom.on_frame(now);
        self.strip.on_frame(now);
        self.neighbour.on_frame(now);
        self.dock_mount.on_frame(now);
    }

    fn sample_values(&self) -> Sample {
        let now = self.now_ms;
        let neighbour = self.neighbour.value(now);
        let m = js_max(self.pull_progress, self.zoom_progress);
        Sample {
            top: self.top.value(now) as f32,
            top_visible: self.top_visibility.visible(now),
            bottom: self.bottom.value(now) as f32,
            bottom_visible: self.bottom_visibility.visible(now),
            strip: (self.strip.value(now) * self.dock_mount.value(now)) as f32,
            neighbour: neighbour as f32,
            filter_opacity: (1.0 - m) as f32,
            blur: (NEIGHBOUR_BLUR_PX * m) as f32,
            crossfade: self
                .crossfade
                .as_ref()
                .map(|cf| self.crossfade_at(cf.start_ms, now)),
        }
    }

    fn reset(&mut self) {
        self.crossfade = None;
        self.top = Transition::new(0.0);
        self.bottom = Transition::new(0.0);
        self.top_visibility = VisibilityTransition::new(true);
        self.bottom_visibility = VisibilityTransition::new(true);
        self.strip = Transition::new(0.0);
        self.neighbour = Transition::new(1.0);
        self.pull_progress = 0.0;
        self.zoom_progress = 0.0;
    }
}

/// Content/Backdrop fades declared to core (UI-607/608): 360 ms `ROOT_FADE` from 0, backdrop `1 − 0.6·pull`.
pub fn skin_transitions() -> SkinTransitions {
    let fade = TransitionSpec {
        duration_ms: CONTENT_FADE_MS,
        easing: Easing::Bezier(ROOT_FADE),
        delay_ms: 0.0,
        starting_style: Some(0.0),
    };
    SkinTransitions {
        content: Some(fade.clone()),
        // The backdrop's `@starting-style { [data-open] { opacity: 0 } }` (open-close.css) loses the cascade
        // to pull-progress.css's later `.lightbox-demo-backdrop[data-open] { opacity: calc(1 − p·0.6) }`
        // (same specificity, imported after it by lightbox-demo/index.css), so its starting style is the
        // resting value and it does not fade in. Live: reduced-motion open on ramka.dev shows the backdrop
        // opaque on its first frame while Content fades (OPN-reduced-motion-open).
        backdrop: Some(TransitionSpec {
            starting_style: None,
            ..fade
        }),
        backdrop_target,
    }
}

/// UI-607: `opacity: calc(1 − var(--lightbox-pull-progress, 0) * 0.6)`.
fn backdrop_target(pull_progress: f64) -> f64 {
    1.0 - BACKDROP_PULL_FACTOR * pull_progress
}

/// UI-621: `.lightbox-demo-chrome-hide`'s `opacity 200ms` (CSS `ease`).
fn chrome_fade() -> TransitionSpec {
    TransitionSpec {
        duration_ms: CHROME_FADE_MS,
        easing: Easing::Bezier(EASE),
        delay_ms: 0.0,
        starting_style: None,
    }
}

/// UI-621/701: the same recipe plus `@starting-style { opacity: 0 }` at insertion.
fn chrome_mount() -> TransitionSpec {
    TransitionSpec {
        starting_style: Some(0.0),
        ..chrome_fade()
    }
}

/// UI-621: showing declares `visibility 0s linear 0s` (immediate), hiding `… linear 200ms` (kept visible
/// through the fade).
fn visibility_step(delay_ms: f64) -> TransitionSpec {
    TransitionSpec {
        duration_ms: 0.0,
        easing: Easing::Linear,
        delay_ms,
        starting_style: None,
    }
}

/// UI-620: `transition: opacity 200ms ease-out`.
fn strip_fade() -> TransitionSpec {
    TransitionSpec {
        duration_ms: STRIP_FADE_MS,
        easing: Easing::Bezier(CSS_EASE_OUT),
        delay_ms: 0.0,
        starting_style: None,
    }
}

/// UI-620: the strip's fade from the unpositioned style its layout effect measured (opacity 0).
fn strip_mount() -> TransitionSpec {
    TransitionSpec {
        starting_style: Some(0.0),
        ..strip_fade()
    }
}

/// UI-624: the pull-snap vars when published, else `500ms cubic-bezier(0.16,1,0.3,1)`.
fn neighbour_fade(view: &ViewState) -> TransitionSpec {
    match &view.content.pull_snap {
        Some((duration_ms, easing)) => TransitionSpec {
            duration_ms: *duration_ms,
            easing: easing.clone(),
            delay_ms: 0.0,
            starting_style: None,
        },
        None => TransitionSpec {
            duration_ms: NEIGHBOUR_FADE_MS,
            easing: Easing::Bezier(ROOT_FADE),
            delay_ms: 0.0,
            starting_style: None,
        },
    }
}

/// UI-621…623: which hideable chrome groups target 0 this frame.
fn chrome_targets(view: &ViewState) -> ChromeTargets {
    let pulling = view.content.pulling;
    let dismissing = view.content.pull_dismissing;
    let zoomed = view.content.zoomed;
    ChromeTargets {
        top: if pulling || dismissing { 0.0 } else { 1.0 },
        bottom: if pulling || dismissing || zoomed {
            0.0
        } else {
            1.0
        },
        dismissing,
    }
}

/// Apply the `visibility` step with the cascade's per-state declarations (UI-621/623).
fn set_visibility(visibility: &mut VisibilityTransition, visible: bool, dismissing: bool, now: Ms) {
    if dismissing {
        // UI-623: `transition: none` once the dismiss commits.
        visibility.set_visible(visible, None, now);
    } else if visible {
        visibility.set_visible(true, Some(&visibility_step(0.0)), now);
    } else {
        visibility.set_visible(false, Some(&visibility_step(CHROME_FADE_MS)), now);
    }
}

/// The values `poll` compares to decide whether the view must rebuild.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    top: f32,
    top_visible: bool,
    bottom: f32,
    bottom_visible: bool,
    strip: f32,
    neighbour: f32,
    filter_opacity: f32,
    blur: f32,
    crossfade: Option<LayoutCrossfade>,
}

impl Sample {
    fn rest() -> Self {
        Sample {
            top: 0.0,
            top_visible: true,
            bottom: 0.0,
            bottom_visible: true,
            strip: 0.0,
            neighbour: 1.0,
            filter_opacity: 1.0,
            blur: 0.0,
            crossfade: None,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]

    use super::*;

    use crate::fixtures::FixtureKind;
    use ramka::core::js::lerp;

    /// The lightbox view with the gallery mounted and open.
    fn mounted() -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            item_count: 14,
            ..ViewState::default()
        }
    }

    /// One `poll` at `ms` on the virtual frame clock (seconds in, like `AppSpec::poll`).
    fn poll(skin: &mut Skin, ms: f64, view: &ViewState) -> bool {
        let state = LightboxState::for_test(view.clone());
        let mut tx = Tx::default();
        skin.poll(ms / 1000.0, &state, &mut tx)
    }

    fn home_skin() -> Skin {
        Skin::new(
            &crate::fixtures::fixture(FixtureKind::Home),
            &Prefs::default(),
        )
    }

    /// A computed value, asserted at the precision the easing math is exact to.
    fn approx(got: f32, want: f64) -> bool {
        near(got, want, 1e-6)
    }

    /// A spec sample (AT-H07 quotes three decimals), asserted at the spec's 1e-3 tolerance.
    fn approx_spec(got: f32, want: f64) -> bool {
        near(got, want, 1e-3)
    }

    fn near(got: f32, want: f64, tol: f64) -> bool {
        (f64::from(got) - want).abs() <= tol
    }

    /// UI-607/608/702, AT-H07: the declared Content/Backdrop fades are the 360 ms `ROOT_FADE` fades from
    /// 0, and the backdrop rests at `1 − 0.6·pull`.
    #[test]
    fn ui_607_608_skin_transitions_are_the_360ms_expo_fades() {
        let declared = skin_transitions();
        let fade = TransitionSpec {
            duration_ms: 360.0,
            easing: Easing::Bezier(ROOT_FADE),
            delay_ms: 0.0,
            starting_style: Some(0.0),
        };
        assert_eq!(declared.content, Some(fade.clone()));
        // The backdrop's @starting-style loses the cascade (see `skin_transitions`): no fade-in.
        assert_eq!(
            declared.backdrop,
            Some(TransitionSpec {
                starting_style: None,
                ..fade.clone()
            })
        );

        for (pull, want) in [(0.0, 1.0), (0.25, 0.85), (0.6, 0.64), (1.0, 0.4)] {
            assert!(
                ((declared.backdrop_target)(pull) - want).abs() <= 1e-12,
                "backdrop at pull {pull}"
            );
        }

        // AT-H07: 0.826 at 90 ms, 0.972 at 180 ms over 360 ms.
        let mut opacity = Transition::mount(1.0, &fade, 0.0);
        assert!(approx_spec(opacity.value(90.0) as f32, 0.826));
        assert!(approx_spec(opacity.value(180.0) as f32, 0.972));
        assert_eq!(opacity.value(360.0), 1.0);
        assert!(opacity.on_frame(360.0));
    }

    /// UI-621/701, AT-H07: chrome is inserted at opacity 0 and fades in over 200 ms `ease`
    /// (0.802 at 100 ms); the bottom chrome follows the same recipe.
    #[test]
    fn ui_621_701_chrome_fades_in_over_200ms_ease() {
        let mut skin = home_skin();
        let view = mounted();
        assert!(poll(&mut skin, 0.0, &view), "insertion rebuilds");
        assert_eq!(skin.top_chrome(true).opacity, 0.0);
        assert_eq!(skin.bottom_chrome().opacity, 0.0);
        assert!(skin.top_chrome(true).visible);

        poll(&mut skin, 100.0, &view);
        assert!(approx_spec(skin.top_chrome(true).opacity, 0.802));
        assert!(approx_spec(skin.bottom_chrome().opacity, 0.802));

        poll(&mut skin, 200.0, &view);
        assert_eq!(skin.top_chrome(true).opacity, 1.0);
        assert_eq!(skin.bottom_chrome(), ChromeVisibility::REST);
    }

    /// UI-621/623: pulling hides with `opacity 200ms` and flips `visibility` at exactly 200 ms (so the
    /// controls stay tabbable through the fade); the dock and placard follow.
    #[test]
    fn ui_621_pull_hides_chrome_then_visibility_after_200ms() {
        let mut skin = home_skin();
        let mut view = mounted();
        poll(&mut skin, 0.0, &view);
        poll(&mut skin, 250.0, &view);

        view.content.pulling = true;
        view.content.pull_progress = Some(0.35);
        poll(&mut skin, 300.0, &view);
        assert_eq!(skin.top_chrome(true).opacity, 1.0);

        poll(&mut skin, 400.0, &view);
        assert!(approx(
            skin.top_chrome(true).opacity,
            1.0 - 0.802_402_424_043_193_5
        ));
        assert!(
            skin.top_chrome(true).visible,
            "interactive/tabbable through the 200 ms fade"
        );
        assert!(approx(
            skin.bottom_chrome().opacity,
            1.0 - 0.802_402_424_043_193_5
        ));

        poll(&mut skin, 500.0, &view);
        assert_eq!(skin.top_chrome(true).opacity, 0.0);
        assert!(!skin.top_chrome(true).visible);
        assert!(!skin.bottom_chrome().visible);
    }

    /// UI-700: a release mid-fade reverses from the current value; because it reverses back to the
    /// transition's start value the new duration is multiplied by the fraction already travelled
    /// (`ease(0.5) = 0.802402…` ⇒ 160.48 ms) and the easing restarts.
    #[test]
    fn ui_700_release_reverses_with_the_shortening_factor() {
        let mut skin = home_skin();
        let mut view = mounted();
        poll(&mut skin, 0.0, &view);
        poll(&mut skin, 250.0, &view);

        view.content.pulling = true;
        poll(&mut skin, 300.0, &view);
        poll(&mut skin, 400.0, &view);
        let at_release = f64::from(skin.top_chrome(true).opacity);
        assert!(approx(at_release as f32, 1.0 - 0.802_402_424_043_193_5));

        view.content.pulling = false;
        poll(&mut skin, 400.0, &view);
        assert!(
            skin.top_chrome(true).visible,
            "showing makes visibility immediate"
        );
        assert!(approx(skin.top_chrome(true).opacity, at_release));

        let factor = 0.802_402_424_043_193_5;
        let shortened = 200.0 * factor;
        poll(&mut skin, 400.0 + shortened / 2.0, &view);
        let want = lerp(at_release, 1.0, factor);
        assert!(approx(skin.top_chrome(true).opacity, want), "{want}");

        poll(&mut skin, 400.0 + shortened, &view);
        assert_eq!(skin.top_chrome(true).opacity, 1.0);
    }

    /// UI-623: once the dismiss commits the transition is removed, so a half-faded flick reaches 0 and
    /// hidden at once.
    #[test]
    fn ui_623_pull_dismissing_snaps_chrome_instantly() {
        let mut skin = home_skin();
        let mut view = mounted();
        poll(&mut skin, 0.0, &view);
        poll(&mut skin, 250.0, &view);

        view.content.pulling = true;
        poll(&mut skin, 300.0, &view);
        poll(&mut skin, 350.0, &view);
        assert!(skin.top_chrome(true).opacity > 0.0);

        view.content.pulling = false;
        view.content.pull_dismissing = true;
        poll(&mut skin, 350.0, &view);
        assert_eq!(skin.top_chrome(true).opacity, 0.0);
        assert!(!skin.top_chrome(true).visible);
        assert!(!skin.bottom_chrome().visible);
    }

    /// UI-622, AT-H12: zooming hides the placard, the dock and the layout toggle over 200 ms at every
    /// width, and the top row only below `md` (768 px).
    #[test]
    fn ui_622_zoomed_hides_bottom_chrome_and_the_mobile_top_row() {
        let mut skin = home_skin();
        let mut view = mounted();
        poll(&mut skin, 0.0, &view);
        poll(&mut skin, 250.0, &view);

        view.content.zoomed = true;
        poll(&mut skin, 300.0, &view);
        poll(&mut skin, 400.0, &view);
        assert!(approx(
            skin.bottom_chrome().opacity,
            1.0 - 0.802_402_424_043_193_5
        ));
        assert!(approx(
            skin.top_chrome(false).opacity,
            1.0 - 0.802_402_424_043_193_5
        ));
        assert_eq!(skin.top_chrome(true), ChromeVisibility::REST);

        poll(&mut skin, 500.0, &view);
        assert_eq!(skin.bottom_chrome().opacity, 0.0);
        assert!(!skin.bottom_chrome().visible);
        assert_eq!(skin.top_chrome(true), ChromeVisibility::REST);
        assert!(!skin.top_chrome(false).visible);
    }

    /// UI-624: the inactive neighbour's opacity is `1 − 0.85·pull`, snapped while pulling and eased back
    /// with the pull-snap vars; the filter (`1 − m`, `6·m px`) tracks pull and zoom live.
    #[test]
    fn ui_624_neighbour_dimming_tracks_pull_and_zoom() {
        let mut skin = home_skin();
        let mut view = mounted();
        poll(&mut skin, 0.0, &view);
        assert_eq!(skin.neighbour_dim(), ItemDim::REST);

        view.content.pulling = true;
        view.content.pull_progress = Some(0.6);
        poll(&mut skin, 300.0, &view);
        // No transition while pulling: the value is exact at the pull frame.
        let dim = skin.neighbour_dim();
        assert!(approx(dim.opacity, 0.49));
        assert!(approx(dim.filter_opacity, 0.4));
        assert!(approx(dim.blur, 3.6));
        assert_eq!(
            skin.item_dim(true),
            ItemDim::REST,
            "the active item opts out"
        );

        // Zoom progress is live in the filter and never transitioned (AT-H12: fully transparent, 6 px).
        view.content.zoom_progress = Some(1.0);
        poll(&mut skin, 300.0, &view);
        let dim = skin.neighbour_dim();
        assert!(
            approx(dim.opacity, 0.49),
            "the filter does not touch opacity"
        );
        assert_eq!(dim.filter_opacity, 0.0);
        assert_eq!(dim.blur, 6.0);

        // Release with the pull-snap vars: 300 ms, ease-out, from the snapped 0.49.
        view.content.pulling = false;
        view.content.zoom_progress = Some(0.0);
        view.content.pull_progress = Some(0.0);
        view.content.pull_snap = Some((300.0, Easing::Bezier(ramka::core::easing::EASE_OUT)));
        poll(&mut skin, 300.0, &view);
        poll(&mut skin, 450.0, &view);
        assert!(approx(
            skin.neighbour_dim().opacity,
            0.918_014_893_502_346_7
        ));
        poll(&mut skin, 600.0, &view);
        assert_eq!(skin.neighbour_dim().opacity, 1.0);
    }

    /// UI-624: without pull-snap vars the snap-back is `500ms cubic-bezier(0.16,1,0.3,1)`.
    #[test]
    fn ui_624_neighbour_snap_fallback_is_500ms_expo() {
        let mut skin = home_skin();
        let mut view = mounted();
        poll(&mut skin, 0.0, &view);
        view.content.pulling = true;
        view.content.pull_progress = Some(0.6);
        poll(&mut skin, 300.0, &view);
        view.content.pulling = false;
        view.content.pull_progress = Some(0.0);
        poll(&mut skin, 300.0, &view);

        poll(&mut skin, 550.0, &view);
        assert!(approx(
            skin.neighbour_dim().opacity,
            lerp(0.49, 1.0, 0.971_779_253_910_634_7)
        ));
        poll(&mut skin, 800.0, &view);
        assert_eq!(skin.neighbour_dim().opacity, 1.0);
    }

    /// UI-620: the strip fades in over 200 ms `ease-out` when `positioned` arrives, snaps to 0 when it is
    /// removed, and fades in from 0 when it was positioned in the mounting commit.
    #[test]
    fn ui_620_strip_fades_in_only_when_positioned_later() {
        let mut skin = home_skin();
        let mut view = mounted();
        poll(&mut skin, 0.0, &view);
        assert_eq!(skin.strip_opacity(), 0.0);

        view.strip.positioned = true;
        poll(&mut skin, 300.0, &view);
        poll(&mut skin, 400.0, &view);
        assert!(approx(skin.strip_opacity(), CSS_EASE_OUT.eval(0.5)));
        poll(&mut skin, 500.0, &view);
        assert_eq!(skin.strip_opacity(), 1.0);

        view.strip.positioned = false;
        poll(&mut skin, 600.0, &view);
        assert_eq!(skin.strip_opacity(), 0.0, "removal declares no transition");

        let mut fresh = home_skin();
        let mut positioned = mounted();
        positioned.strip.positioned = true;
        poll(&mut fresh, 0.0, &positioned);
        assert_eq!(
            fresh.strip_opacity(),
            0.0,
            "first client frame: the measured unpositioned style"
        );
        poll(&mut fresh, 100.0, &positioned);
        assert!(approx(fresh.strip_opacity(), CSS_EASE_OUT.eval(0.5)));
        poll(&mut fresh, 200.0, &positioned);
        assert_eq!(fresh.strip_opacity(), 1.0);
    }

    /// UI-616/710, AT-H11: the toggle flips and persists the layout and presents a 250 ms `ease` crossfade
    /// (`1 − e` / `e`, so the additive composite stays at 1); reduced motion swaps instantly.
    #[test]
    fn ui_616_toggle_flips_persists_and_crossfades() {
        let mut skin = Skin::default();
        let mut prefs = Prefs::default();
        let view = mounted();
        poll(&mut skin, 0.0, &view);
        assert_eq!(prefs.slides_layout, SlidesLayout::Snug, "default snug");

        skin.toggle_layout(&mut prefs, false, Vec::new(), 0.0, &mut Tx::default());
        assert_eq!(skin.slides_layout(), SlidesLayout::Bleed);
        assert_eq!(prefs.slides_layout.as_str(), "bleed");
        let start = skin.layout_crossfade().expect("crossfade starts");
        assert_eq!((start.old_opacity, start.new_opacity), (1.0, 0.0));

        poll(&mut skin, 125.0, &view);
        let mid = skin.layout_crossfade().expect("mid-flight");
        assert!(approx(mid.old_opacity, 1.0 - 0.802_402_424_043_193_5));
        assert!(approx(mid.new_opacity, 0.802_402_424_043_193_5));
        assert!(approx(mid.old_opacity + mid.new_opacity, 1.0));

        poll(&mut skin, 250.0, &view);
        assert_eq!(skin.layout_crossfade(), None, "250 ms");

        skin.toggle_layout(&mut prefs, false, Vec::new(), 0.0, &mut Tx::default());
        assert_eq!(skin.slides_layout(), SlidesLayout::Snug);
        assert_eq!(prefs.slides_layout.as_str(), "snug");

        let mut reduced = Skin::default();
        let mut reduced_prefs = Prefs::default();
        reduced.toggle_layout(
            &mut reduced_prefs,
            true,
            Vec::new(),
            0.0,
            &mut Tx::default(),
        );
        assert_eq!(
            reduced.layout_crossfade(),
            None,
            "no crossfade under reduced motion"
        );
        assert_eq!(reduced.slides_layout(), SlidesLayout::Bleed);
    }

    /// UI-616: the live layout is the stored preference when the gallery has a toggle, else its prop
    /// (bleed). The stored encoding is `snug|bleed` and anything else falls back to the default.
    #[test]
    fn ui_616_layout_source_and_encoding() {
        let home = crate::fixtures::fixture(FixtureKind::Home);
        let bleed = Prefs {
            slides_layout: SlidesLayout::Bleed,
        };
        assert_eq!(
            Skin::new(&home, &bleed).slides_layout(),
            SlidesLayout::Bleed
        );

        assert_eq!(SlidesLayout::parse("snug"), Some(SlidesLayout::Snug));
        assert_eq!(SlidesLayout::parse("bleed"), Some(SlidesLayout::Bleed));
        assert_eq!(SlidesLayout::parse("SNUG"), None);
        assert_eq!(SlidesLayout::parse(" sidewise "), None);
    }

    /// UI-616: persistence round-trips through the native prefs store under the reference key; a missing
    /// or unknown value is the default (snug).
    #[test]
    fn ui_616_prefs_round_trip() {
        let path = std::env::temp_dir().join(format!(
            "ramka-skin-prefs-{}-roundtrip.json",
            std::process::id()
        ));
        let mut store = rune::prefs::Prefs::at(&path);
        assert_eq!(read_layout_from(&store), None);

        write_layout_to(&mut store, SlidesLayout::Bleed);
        assert_eq!(read_layout_from(&store), Some(SlidesLayout::Bleed));
        // The key is the reference's spelling, the value its `snug|bleed`.
        assert_eq!(store.get::<String>(LAYOUT_KEY).as_deref(), Some("bleed"));
        // A fresh open reads the file back.
        assert_eq!(
            read_layout_from(&rune::prefs::Prefs::at(&path)),
            Some(SlidesLayout::Bleed)
        );

        write_layout_to(&mut store, SlidesLayout::Snug);
        assert_eq!(read_layout_from(&store), Some(SlidesLayout::Snug));

        let _ = store.set(LAYOUT_KEY, &"sideways");
        assert_eq!(read_layout_from(&store), None, "unknown value ⇒ default");
        let _ = std::fs::remove_file(&path);
    }

    /// PLAN §4.5/poll contract: `poll` reports true only when a visible value changed, and it stops asking
    /// for frames once every transition has completed.
    #[test]
    fn poll_reports_only_visible_changes() {
        let mut skin = home_skin();
        let mut view = mounted();
        assert!(poll(&mut skin, 0.0, &view), "insertion");
        assert!(poll(&mut skin, 50.0, &view), "the fade moved");

        let state = LightboxState::for_test(view.clone());
        let mut tx = Tx::default();
        assert!(
            !skin.poll(0.05, &state, &mut tx),
            "same instant, same value"
        );

        poll(&mut skin, 250.0, &view);
        assert!(!poll(&mut skin, 250.0, &view), "nothing changed");
        view.content.pulling = true;
        assert!(
            !poll(&mut skin, 250.0, &view),
            "a style change at this instant still samples the start value"
        );
        assert!(poll(&mut skin, 300.0, &view), "the hide moved");

        view.mounted = false;
        assert!(poll(&mut skin, 500.0, &view), "unmounted resets the skin");
        assert!(!poll(&mut skin, 500.0, &view), "already reset");
    }
}
