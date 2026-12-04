//! Thumbnail parts (`L/lightbox-thumbnail-strip.tsx`, `-track.tsx`, `L/lightbox-thumbnail.tsx`,
//! `L/lightbox-thumbnail-group.tsx`): ThumbnailStrip root (clip), ThumbnailStripTrack (tablist,
//! `focus_group`, midline padding, one physical `translateX`), Thumbnail (tab, roving tab stop,
//! `aria-selected`, activation → `Action::SelectThumb`) and ThumbnailGroup (the same tablist outside a
//! strip).
//!
//! Spec: UI-305, UI-500…UI-506, UI-512, UI-515, STY-022, STY-032. Owner: **B-THUMBS**.
//!
//! ## What the library owns (and what it does not)
//!
//! The strip is transform-driven, not a scroller (SPEC-ui §7 preamble, RUNE-NOTES §9): the root clips
//! (`overflow: clip`, `L/lightbox-thumbnail-strip.tsx:709-725`), the track is a flex row whose *only*
//! motion is one `translateX`, and nothing inside scrolls. Sizes, gaps, thumb chrome and the midline
//! indicator are consumer styling: the demo passes `.gap(10)`, 72 × 72 thumbs and an absolutely
//! positioned 82 × 82 indicator (UI-620). Midline padding (UI-502), the track transform (UI-503/504)
//! and the travel value (STY-032) come from the published `StripView`; the track's padding is logical,
//! so `pl`/`pr` mirror under `Dir::Rtl` (UI-502, UI-512).
//!
//! ## Rune mapping notes
//!
//! - **No `on_press` on thumbnails (SPIKE S1, binding verdict).** A child with `on_press` takes the
//!   whole touch gesture, so a drag that starts on a thumb could never reach the strip or the slides
//!   (UI-619). Activation is therefore the DOM click rule — *pointer up on the same thumb* — detected by
//!   a per-thumb `on_drag` (`L/lightbox-thumbnail.tsx:63-69`), plus Enter/Space on the focused tab
//!   (UI-500) and the tablist's assistive-technology `Click` action (Rune `on_a11y_action` on the
//!   `tablist`, which advertises `Action::Click` on `tab` items that have no `on_press`).
//!   A per-thumb `on_drag` (rather than S1's single track handler) is what lets a drag that starts on
//!   the strip's padding or gaps fall through to the ancestor gesture surface; a drag that starts on a
//!   thumb is captured by Rune and cannot be forwarded to the slides machine from a part (see
//!   `docs/icr/B-THUMBS.md` B-THUMBS-2).
//! - **Motion is a plain visual offset**, `.offset(StripView.track_x, 0).pixel_snap(false)`, taken from
//!   the published view. Per-frame `Live` publishing lives in I-BIND (`crate::live::Lives`) and is not
//!   reachable from a part yet; the strip is inside `ramka/layer`'s `instant_changes()` (B-OVERLAY), so
//!   a rebuild-driven offset lands at once (no Rune spring) — see `docs/icr/B-THUMBS.md` B-THUMBS-1.
//! - **Roving tab stop** is `.tab_index(0 | -1)` + `.checked(active)` inside `.focus_group()` on the
//!   `tablist` (UI-305; Rune's group `Tab` visits one item). Arrow/Home/End navigation itself is
//!   C-KEYS' tablist logic driven by the layer's key handlers (UI-109) — a part holds no navigation
//!   logic.
//! - **Registration is unconditional**: a Thumbnail cannot see its container (children are built before
//!   the track/group that holds them), so every mounted thumb calls `Lb::register_thumb` and asks to be
//!   measured; `PassRegistry.has_strip` — set only by `ThumbnailStrip::build` — is what tells I-BIND a
//!   strip (and therefore `Measurements.strip` and the Slides coupling) is mounted (UI-304/UI-515).
//! - **Keyboard activation** is `El::on_key` on the tab (Enter, and `Key::Text(" ")` for Space). This
//!   Rune rev has no key-up handler (`on_key_up` is not public), so Space activates on key-down
//!   instead of the HTML button's key-up (UI-111); the observable outcome — the tab is selected — is
//!   the same, and Enter (whose HTML behaviour is key-down + auto-repeat, UI-111) matches exactly.
//! - **State for styling (STY-022)**: the strip's `scrubbing`/`positioned` are the `StripView` passed to
//!   `ThumbnailStrip::with_state`; a thumb's `active`/`index` are the `ThumbnailState` passed to
//!   `Thumbnail::with_state`. `focusWithin` has no Rune equivalent readable at build time (no CSS
//!   attribute pipeline); consumers read focus from the runtime (`tx.focused()` /
//!   `accessibility_json`), and the demo skin does not use it.

use ramka_core::{Action, Activation, Dir, FocusTarget, StripView};
use rune::accesskit::Action as A11yAction;
use rune::{Cx, Direction, Drag, El, Key, KeyEvent, Phase, Pixels, SurfaceFit, Tx, el, row};

use crate::ctx::Lb;
use crate::keys;

/// The `aria-label` of a ThumbnailGroup / StripTrack when the consumer passes none. UI-305 names this
/// value for the demo's tablist (`aria-label="Photo thumbnails"`); `.label(..)` overrides it.
const DEFAULT_TABLIST_LABEL: &str = "Photo thumbnails";

/// `ViewState.dir` → Rune's layout direction (RTL-001). The layer sets it on `ramka/layer`; the thumbnail
/// parts restate it so a standalone group (UI-515) and headless tests resolve the same direction.
fn dir_of(dir: Dir) -> Direction {
    match dir {
        Dir::Ltr => Direction::Ltr,
        Dir::Rtl => Direction::Rtl,
    }
}

/// Hand a core `Action` to the binding (applied at the handler's clock; queued without a core, ICR
/// B-CHROME-2).
fn queue<S: 'static>(lens: &crate::ctx::Lens<S>, s: &mut S, action: Action, tx: &mut Tx) {
    (lens)(s).dispatch(action, tx);
}

/// Emit `Action::SelectThumb` (UI-500): the core routes it through the mounted strip (UI-005) and drops
/// it while the carousel is locked (UI-003/UI-507); activating the active thumb is a no-op there.
fn select<S: 'static>(
    lens: &crate::ctx::Lens<S>,
    s: &mut S,
    index: usize,
    how: Activation,
    tx: &mut Tx,
) {
    queue(lens, s, Action::SelectThumb { index, how }, tx);
}

/// The tablist's assistive-technology `Click` action: the target thumb's key names the index. A synthetic
/// click behaves like a pointer activation (`MouseEvent.detail === 0`, UI-111), so the activation kind is
/// `Activation::Pointer`.
fn a11y_click<S: 'static>(
    lens: &crate::ctx::Lens<S>,
    s: &mut S,
    key: &str,
    action: A11yAction,
    tx: &mut Tx,
) -> bool {
    if action != A11yAction::Click {
        return false;
    }
    match keys::focus_target_of(Some(key)) {
        FocusTarget::Thumb(index) => {
            select(lens, s, index, Activation::Pointer, tx);
            true
        }
        _ => false,
    }
}

/// True when `(x, y)` is inside a `w × h` box (DOM hit semantics: half-open).
fn inside(x: f32, y: f32, w: f32, h: f32) -> bool {
    x >= 0.0 && y >= 0.0 && x < w && y < h
}

/// Thumbnail strip root (`L/lightbox-thumbnail-strip.tsx`): clips its padded track, hosts consumer chrome
/// (the demo's midline indicator) and marks the lightbox as having a strip mounted.
pub struct ThumbnailStrip<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) children: Vec<El>,
    pub(crate) style: Option<super::StyleFn<'a, StripView>>,
}

pub fn thumbnail_strip<'a, S: 'static>(lb: &'a Lb<'a, S>) -> ThumbnailStrip<'a, S> {
    ThumbnailStrip {
        lb,
        children: Vec::new(),
        style: None,
    }
}

impl<'a, S: 'static> ThumbnailStrip<'a, S> {
    /// Usually one `thumbnail_strip_track` plus consumer chrome (the midline indicator).
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }

    /// Restyle from the published strip state (UI-803: `scrubbing`, `positioned`; STY-022).
    pub fn with_state(mut self, f: impl Fn(El, &StripView) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }

    /// `L/lightbox-thumbnail-strip.tsx:709-725`: `position: relative; overflow: clip`. The root is
    /// full-width (consumers size their dock around it) and clips the overflowing track; it carries no
    /// handlers, so the dock itself stays non-interactive (UI-619).
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = cx;
        let view = self.lb.view();
        let strip = view.strip;
        // UI-304: while a ThumbnailStrip (or a plain group) is mounted, Items render as tabpanels.
        self.lb.set_has_strip();
        // UI-501/502: I-BIND reads this key's laid-out width as `StripMeasure.root_client_width`.
        self.lb.measure(keys::strip_root());

        let mut root = el()
            .key(keys::strip_root())
            .w_full()
            .clip_soft(0.0)
            .dir(dir_of(view.dir))
            .children(self.children);
        if let Some(f) = self.style {
            root = f(root, &strip);
        }
        root
    }
}

/// The strip's linked tablist track (`L/lightbox-thumbnail-strip-track.tsx`): a ThumbnailGroup that also
/// carries the midline padding and the coupled transform.
pub struct ThumbnailStripTrack<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) gap: f32,
    pub(crate) label: Option<String>,
    pub(crate) children: Vec<El>,
}

pub fn thumbnail_strip_track<'a, S: 'static>(lb: &'a Lb<'a, S>) -> ThumbnailStripTrack<'a, S> {
    ThumbnailStripTrack {
        lb,
        gap: 0.0,
        label: None,
        children: Vec::new(),
    }
}

impl<'a, S: 'static> ThumbnailStripTrack<'a, S> {
    /// Flex gap between thumbs (consumer styling; homepage 10 px, UI-620).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// The tablist's accessible name (UI-305; defaults to `"Photo thumbnails"`).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Thumbnails in index order.
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }

    /// `L/lightbox-thumbnail-strip.tsx:170-202, 232-303`: the track is the tablist the strip transforms.
    /// Padding is inline-start/inline-end (logical); the transform is one physical translateX of
    /// `StripView.track_x` with pixel snapping off (RUNE-NOTES §8/§9).
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let view = self.lb.view();
        let strip = view.strip;
        // UI-502: ramka's ResizeObserver rewrites the padding before the resized frame paints. Core only
        // sees the new sizes at the next poll, so while its strip measurement is stale the padding is
        // `midline_padding` of the strip root's and end thumbs' current layout (these reads re-run the
        // view in the commit that resized them); otherwise it is core's published value.
        let (pad_start, pad_end) = self
            .live_padding(cx)
            .unwrap_or((strip.pad_start, strip.pad_end));
        // Let I-BIND measure the track origin so `ThumbBox.left` can be made track-relative.
        self.lb.measure(keys::strip_track());
        let lens = self.lb.lens();
        let label = self
            .label
            .unwrap_or_else(|| DEFAULT_TABLIST_LABEL.to_owned());

        row()
            .key(keys::strip_track())
            .role("tablist")
            .label(label)
            .focus_group()
            .center_y()
            .gap(self.gap)
            // UI-502: midline padding, logical so RTL swaps its sides.
            .pl(pad_start as f32)
            .pr(pad_end as f32)
            // UI-503/504/512: one physical translateX; LTR negative, RTL positive.
            .live_offset(self.lb.lives().strip_track())
            .pixel_snap(false)
            .dir(dir_of(view.dir))
            .on_a11y_action(
                move |s: &mut S, key: &str, action: A11yAction, tx: &mut Tx| {
                    a11y_click(&lens, s, key, action, tx)
                },
            )
            .children(self.children)
    }
}

impl<S: 'static> ThumbnailStripTrack<'_, S> {
    /// `midline_padding` of the strip root's and the first/last thumbs' current layout widths.
    fn live_padding(&self, cx: &mut Cx<S>) -> Option<(f64, f64)> {
        let last = self.children.len().checked_sub(1)?;
        let root = cx.layout_size(keys::strip_root())?;
        let first = cx.layout_size(&keys::thumb(0))?;
        let last = cx.layout_size(&keys::thumb(last)).unwrap_or(first);
        let measured = self.lb.st.sent_measurements.as_ref()?.strip.as_ref()?;
        let measured_last = measured.thumbs.last().map(|t| t.width);
        let fresh = measured.root_client_width == f64::from(root[0])
            && measured.thumbs.first().map(|t| t.width) == Some(f64::from(first[0]))
            && measured_last == Some(f64::from(last[0]));
        if fresh {
            return None;
        }
        ramka_core::strip_geometry::midline_padding(
            f64::from(root[0]),
            &[f64::from(first[0]), f64::from(last[0])],
        )
    }
}

/// The state a consumer can style a thumb from (STY-022: `active`, `index`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThumbnailState {
    pub active: bool,
    pub index: usize,
}

/// Styling hook for one thumb (STY-022), the `StyleFn` of the other parts with a smaller state slice.
pub type ThumbnailStyleFn<'a> = Box<dyn Fn(El, &ThumbnailState) -> El + 'a>;

/// One thumbnail tab (`L/lightbox-thumbnail.tsx`).
pub struct Thumbnail<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) index: usize,
    pub(crate) image: Option<Pixels>,
    pub(crate) size: Option<(f32, f32)>,
    pub(crate) radius: f32,
    pub(crate) label: Option<String>,
    pub(crate) children: Vec<El>,
    pub(crate) style: Option<ThumbnailStyleFn<'a>>,
}

pub fn thumbnail<'a, S: 'static>(lb: &'a Lb<'a, S>, index: usize) -> Thumbnail<'a, S> {
    Thumbnail {
        lb,
        index,
        image: None,
        size: None,
        radius: 0.0,
        label: None,
        children: Vec::new(),
        style: None,
    }
}

impl<'a, S: 'static> Thumbnail<'a, S> {
    pub fn image(mut self, pixels: &Pixels) -> Self {
        self.image = Some(pixels.clone());
        self
    }

    /// The tab's box (consumer styling: the homepage uses 72 × 72, UI-620). Defaults to the image's
    /// natural pixel size, as an unstyled `<img>` would be.
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = Some((w, h));
        self
    }

    /// Corner radius (paints *and* clips: `.radius` + `.clip_rounded`, RUNE-NOTES §8).
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }

    /// Accessible name (UI-305: the item's `alt` on the homepage).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Element-override content. When present it replaces the default cover-fit image.
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }

    /// Restyle from this thumb's state (STY-022).
    pub fn with_state(mut self, f: impl Fn(El, &ThumbnailState) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }

    /// `L/lightbox-thumbnail.tsx:47-92`: `role=tab`, `aria-selected`, roving `tabIndex`, cover-fit image.
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = cx;
        let view = self.lb.view();
        let index = self.index;
        let active = view.active_index == index;
        // UI-501: I-BIND measures this thumb for `StripMeasure.thumbs`.
        self.lb.register_thumb(index);
        self.lb.measure(keys::thumb(index));

        let (w, h) = self.size.unwrap_or_else(|| {
            self.image.as_ref().map_or((0.0, 0.0), |px| {
                let (w, h) = px.size();
                (w as f32, h as f32)
            })
        });

        let pointer_lens = self.lb.lens();
        let key_lens = self.lb.lens();
        let mut thumb = el()
            .key(keys::thumb(index))
            .role("tab")
            // UI-305: the tab controls its item's tabpanel (`{baseId}-panel-{i}`; keys are ids here).
            .controls(keys::item(index))
            // UI-305: `aria-selected={active}` + roving tab stop (tabIndex 0 iff active).
            .checked(active)
            .tab_index(if active { 0 } else { -1 })
            .focusable(true)
            .size(w, h)
            .dir(dir_of(view.dir))
            // UI-500 + SPIKE S1: activation is "pointer up on the same thumb", never `on_press`
            // (a press handler would swallow touch drags and break UI-619 drag-through).
            .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| {
                // ICR B-THUMBS-2 (UI-619): the captured gesture goes on to the Content gesture surface, so
                // a drag that starts on a thumb scrolls the slides; the click rule then runs on release.
                pointer_lens(s).drag(d, tx);
                if d.phase != Phase::Up || d.cancelled() {
                    return;
                }
                if inside(d.x, d.y, d.w, d.h) {
                    select(&pointer_lens, s, index, Activation::Pointer, tx);
                }
            })
            // UI-500/UI-111: Enter and Space activate the focused tab.
            .on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| match &ev.key {
                Key::Enter => {
                    select(&key_lens, s, index, Activation::Keyboard, tx);
                    true
                }
                Key::Text(text) if text == " " => {
                    select(&key_lens, s, index, Activation::Keyboard, tx);
                    true
                }
                _ => false,
            });

        if let Some(label) = self.label {
            thumb = thumb.label(label);
        }
        if self.radius > 0.0 {
            // RUNE-NOTES §8: a radius paints but does not crop; the thumb needs both.
            thumb = thumb.radius(self.radius).clip_rounded(self.radius);
        }

        let has_children = !self.children.is_empty();
        let children = self.children;
        if has_children {
            thumb = thumb.children(children);
        } else if let Some(pixels) = &self.image {
            // UI-620: the image covers the tab, centre crop; it is not a hit target of its own.
            thumb = thumb.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fill));
        }

        if let Some(f) = self.style {
            thumb = f(thumb, &ThumbnailState { active, index });
        }
        thumb
    }
}

/// A tablist of thumbnails outside a strip (UI-515; `L/lightbox-thumbnail-group.tsx`). Clicks navigate
/// directly (no scrub, no coupling), which the core does for `SelectThumb` when no strip is mounted.
pub struct ThumbnailGroup<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) label: Option<String>,
    pub(crate) children: Vec<El>,
}

pub fn thumbnail_group<'a, S: 'static>(lb: &'a Lb<'a, S>) -> ThumbnailGroup<'a, S> {
    ThumbnailGroup {
        lb,
        label: None,
        children: Vec::new(),
    }
}

impl<'a, S: 'static> ThumbnailGroup<'a, S> {
    /// The tablist's accessible name (UI-305; defaults to `"Photo thumbnails"`).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }

    /// `L/lightbox-thumbnail-group.tsx:120-139`: `role=tablist` + a roving focus group.
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = cx;
        let view = self.lb.view();
        let lens = self.lb.lens();
        let label = self
            .label
            .unwrap_or_else(|| DEFAULT_TABLIST_LABEL.to_owned());

        el().role("tablist")
            .label(label)
            .focus_group()
            .dir(dir_of(view.dir))
            .on_a11y_action(
                move |s: &mut S, key: &str, action: A11yAction, tx: &mut Tx| {
                    a11y_click(&lens, s, key, action, tx)
                },
            )
            .children(self.children)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::LightboxState;
    use ramka_core::{StripView, ViewState};
    use rune::{Env, Key, KeyEvent, Runtime, col};

    const W: f32 = 320.0;
    const H: f32 = 120.0;
    const THUMB: f32 = 40.0;

    struct App {
        lb: LightboxState,
        count: usize,
        gap: f32,
        with_strip: bool,
        explicit_size: bool,
        image: Option<Pixels>,
    }

    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
        let mut thumb_els = Vec::new();
        for i in 0..s.count {
            let mut thumb = thumbnail(&lb, i)
                .radius(6.0)
                .label(format!("Photo {}", i + 1));
            if s.explicit_size {
                thumb = thumb.size(THUMB, THUMB);
            }
            if let Some(pixels) = &s.image {
                thumb = thumb.image(pixels);
            }
            thumb_els.push(thumb.build(cx));
        }
        let inner = if s.with_strip {
            let mut track = thumbnail_strip_track(&lb).gap(s.gap);
            for el in thumb_els {
                track = track.child(el);
            }
            thumbnail_strip(&lb).child(track.build(cx)).build(cx)
        } else {
            let mut group = thumbnail_group(&lb);
            for el in thumb_els {
                group = group.child(el);
            }
            group.build(cx)
        };
        let dir = dir_of(lb.view().dir);
        lb.finish(cx);
        col().size(W, H).dir(dir).child(inner)
    }

    fn strip_view(track_x: f64, pad_start: f64, pad_end: f64) -> StripView {
        StripView {
            track_x,
            pad_start,
            pad_end,
            travel_var: 0.0,
            scrubbing: false,
            positioned: true,
        }
    }

    fn make(
        dir: Dir,
        active: usize,
        count: usize,
        strip: StripView,
        gap: f32,
        with_strip: bool,
    ) -> Runtime<App> {
        let state = ViewState {
            mounted: true,
            open: true,
            dir,
            active_index: active,
            item_count: count,
            strip,
            ..ViewState::default()
        };
        let app = App {
            lb: LightboxState::for_test(state),
            count,
            gap,
            with_strip,
            explicit_size: true,
            image: None,
        };
        let mut rt = Runtime::new(app, view, (W, H), Env::new(false, 1.0));
        rt.check_live_only(false);
        rt.frame(0.0);
        rt
    }

    fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
        rt.presented(key)
            .unwrap_or_else(|| panic!("missing presented element {key}"))
            .0
    }

    fn assert_rect(got: [f32; 4], want: [f32; 4]) {
        for i in 0..4 {
            assert!(
                (got[i] - want[i]).abs() <= 0.5,
                "rect {got:?} != {want:?} (component {i})"
            );
        }
    }

    fn element(rt: &Runtime<App>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element {key}"))
    }

    /// The a11y JSON chunk of the node keyed `key` (role/name come before `key`, states/actions after).
    fn a11y_chunk(rt: &Runtime<App>, key: &str) -> String {
        let json = rt.accessibility_json().to_string();
        let needle = format!("\"key\":\"{key}\"");
        let start = json
            .find(&needle)
            .unwrap_or_else(|| panic!("no a11y node {key} in {json}"));
        let rest = &json[start + needle.len()..];
        let end = rest.find("\"key\":\"").unwrap_or(rest.len());
        rest[..end].to_owned()
    }

    fn actions(rt: &Runtime<App>) -> &[Action] {
        &rt.state.lb.pending_actions
    }

    fn no_thumb_presented(rt: &Runtime<App>) -> bool {
        rt.elements().iter().all(|e| {
            !e.key
                .as_deref()
                .is_some_and(|k| k.starts_with("ramka/thumb-"))
        })
    }

    #[test]
    fn ui_502_midline_padding_centres_the_track() {
        // UI-502 example: R = 320, thumbs 40/40/40, gap 0 → pad 140/140.
        let rt = make(Dir::Ltr, 0, 3, strip_view(0.0, 140.0, 140.0), 0.0, true);
        assert!(element(&rt, keys::strip_root()).clips, "root must clip");
        assert_rect(rect(&rt, keys::strip_root()), [0.0, 0.0, 320.0, 40.0]);
        assert_rect(rect(&rt, keys::strip_track()), [0.0, 0.0, 400.0, 40.0]);
        assert_rect(rect(&rt, &keys::thumb(0)), [140.0, 0.0, 40.0, 40.0]);
        assert_rect(rect(&rt, &keys::thumb(1)), [180.0, 0.0, 40.0, 40.0]);
        assert_rect(rect(&rt, &keys::thumb(2)), [220.0, 0.0, 40.0, 40.0]);
    }

    #[test]
    fn ui_502_padding_is_applied_per_side_and_respects_the_gap() {
        // Asymmetric midline padding (80/40/80 example uses 120/120; the sides are independent).
        let rt = make(Dir::Ltr, 0, 3, strip_view(0.0, 120.0, 160.0), 10.0, true);
        assert_rect(rect(&rt, &keys::thumb(0)), [120.0, 0.0, 40.0, 40.0]);
        assert_rect(rect(&rt, &keys::thumb(1)), [170.0, 0.0, 40.0, 40.0]);
        assert_rect(rect(&rt, &keys::thumb(2)), [220.0, 0.0, 40.0, 40.0]);
        assert_rect(rect(&rt, keys::strip_track()), [0.0, 0.0, 420.0, 40.0]);
    }

    #[test]
    fn ui_503_track_x_is_the_published_physical_translate() {
        // Index 1 at rest: travel 40 → LTR physical track_x = −40.
        let rt = make(Dir::Ltr, 1, 3, strip_view(-40.0, 140.0, 140.0), 0.0, true);
        assert_rect(rect(&rt, keys::strip_track()), [-40.0, 0.0, 400.0, 40.0]);
        assert_rect(rect(&rt, &keys::thumb(0)), [100.0, 0.0, 40.0, 40.0]);
        assert_rect(rect(&rt, &keys::thumb(1)), [140.0, 0.0, 40.0, 40.0]);
        assert_rect(rect(&rt, &keys::thumb(2)), [180.0, 0.0, 40.0, 40.0]);
    }

    #[test]
    fn ui_512_rtl_padding_is_logical_and_the_offset_flips_sign() {
        // RTL, index 0 at rest: the first thumb sits at the inline start (the right edge).
        let rt = make(Dir::Rtl, 0, 3, strip_view(0.0, 140.0, 140.0), 0.0, true);
        assert_rect(rect(&rt, &keys::thumb(0)), [140.0, 0.0, 40.0, 40.0]);
        assert_rect(rect(&rt, &keys::thumb(1)), [100.0, 0.0, 40.0, 40.0]);
        assert_rect(rect(&rt, &keys::thumb(2)), [60.0, 0.0, 40.0, 40.0]);

        // The 400 pt track overflows a 320 pt root to the *left* in RTL (its inline start is the
        // right edge), so its layout origin is 320 − 400 = −80 before any transform.
        assert_rect(rect(&rt, keys::strip_track()), [-80.0, 0.0, 400.0, 40.0]);

        // Index 1 at rest: track_x = +40 (UI-512), which puts thumb 1 on the root's midline.
        let rt = make(Dir::Rtl, 1, 3, strip_view(40.0, 140.0, 140.0), 0.0, true);
        assert_rect(rect(&rt, &keys::thumb(1)), [140.0, 0.0, 40.0, 40.0]);
        assert_rect(rect(&rt, keys::strip_track()), [-40.0, 0.0, 400.0, 40.0]);
    }

    #[test]
    fn ui_514_zero_thumbs_have_no_padding_and_no_track() {
        let rt = make(Dir::Ltr, 0, 0, strip_view(0.0, 0.0, 0.0), 0.0, true);
        assert!(no_thumb_presented(&rt));
        // The strip root is still mounted and registered (UI-514: no padding, track_x = 0).
        let pass = rt.state.lb.published_pass();
        assert!(pass.has_strip, "the strip registered itself (UI-304)");
        assert!(pass.thumbs.is_empty(), "{:?}", pass.thumbs);
        assert!(pass.measure_keys.iter().any(|k| k == keys::strip_root()));
    }

    #[test]
    fn ui_501_thumbs_and_strip_register_for_measurement() {
        let rt = make(Dir::Ltr, 0, 3, strip_view(0.0, 140.0, 140.0), 0.0, true);
        let pass = rt.state.lb.published_pass();
        assert!(pass.has_strip);
        assert_eq!(pass.thumbs, vec![0, 1, 2], "every thumb, in index order");
        let expected = [
            keys::strip_root().to_owned(),
            keys::strip_track().to_owned(),
            keys::thumb(0),
            keys::thumb(1),
            keys::thumb(2),
        ];
        for key in &expected {
            assert!(pass.measure_keys.iter().any(|k| k == key), "measure {key}");
        }
    }

    #[test]
    fn ui_514_one_thumb_is_centred_and_the_track_never_moves() {
        let rt = make(Dir::Ltr, 0, 1, strip_view(0.0, 140.0, 140.0), 0.0, true);
        assert_rect(rect(&rt, &keys::thumb(0)), [140.0, 0.0, 40.0, 40.0]);
        assert_rect(rect(&rt, keys::strip_track()), [0.0, 0.0, 320.0, 40.0]);
    }

    #[test]
    fn ui_305_strip_is_a_tablist_of_roving_tabs() {
        let mut rt = make(Dir::Ltr, 1, 3, strip_view(-40.0, 140.0, 140.0), 10.0, true);
        let track = element(&rt, keys::strip_track());
        assert_eq!(track.role, "tablist");
        assert_eq!(track.label.as_deref(), Some("Photo thumbnails"));

        let active = keys::thumb(1);
        let inactive = keys::thumb(0);
        let tab = element(&rt, &active);
        assert_eq!(tab.role, "tab");
        assert_eq!(tab.label.as_deref(), Some("Photo 2"));
        assert!(tab.focusable, "a tab is focusable");
        assert_eq!(
            element(&rt, &inactive).label.as_deref(),
            Some("Photo 1"),
            "every tab is named by its alt"
        );

        // aria-selected (UI-305) and the AT Click the tablist advertises for its tabs.
        let active_ax = a11y_chunk(&rt, &active);
        assert!(active_ax.contains("\"selected\""), "{active_ax}");
        assert!(a11y_chunk(&rt, &inactive).contains("\"unselected\""));
        assert!(
            a11y_chunk(&rt, &inactive).contains("click"),
            "AT must be able to activate a tab: {}",
            a11y_chunk(&rt, &inactive)
        );

        // Roving tab stop: Tab from nothing lands on the active thumb, not on thumb 0.
        rt.key(KeyEvent::from(Key::Tab));
        rt.frame(0.0);
        assert_eq!(rt.presented_focus_key(), Some(active.as_str()));
    }

    #[test]
    fn ui_515_group_without_a_strip_is_the_same_tablist() {
        let rt = make(Dir::Ltr, 0, 3, StripView::default(), 0.0, false);
        let group = rt
            .elements()
            .into_iter()
            .find(|e| e.role == "tablist")
            .expect("group is a tablist");
        assert_eq!(group.label.as_deref(), Some("Photo thumbnails"));
        assert_eq!(element(&rt, &keys::thumb(2)).role, "tab");
        // A plain group has no midline padding and is not coupled to the slides (UI-515).
        assert_rect(rect(&rt, &keys::thumb(0)), [0.0, 0.0, 40.0, 40.0]);
        assert_rect(rect(&rt, &keys::thumb(2)), [80.0, 0.0, 40.0, 40.0]);
    }

    #[test]
    fn ui_500_pointer_up_on_the_same_thumb_selects_it() {
        let mut rt = make(Dir::Ltr, 0, 3, strip_view(0.0, 140.0, 140.0), 0.0, true);
        let thumb_key = keys::thumb(2);
        let (x, y) = rt.find(&thumb_key).expect("thumb laid out");
        rt.pointer_down(x, y);
        rt.frame(0.0);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(
            actions(&rt),
            &[Action::SelectThumb {
                index: 2,
                how: Activation::Pointer
            }]
        );
        // Chromium's pointer-focus model (AT-F10): the clicked tab has focus, without a ring.
        assert_eq!(rt.presented_focus_key(), Some(thumb_key.as_str()));
    }

    #[test]
    fn ui_500_pointer_up_outside_the_thumb_does_not_select() {
        let mut rt = make(Dir::Ltr, 0, 3, strip_view(0.0, 140.0, 140.0), 0.0, true);
        let (x, y) = rt.find(&keys::thumb(1)).expect("thumb laid out");
        rt.pointer_down(x, y);
        rt.frame(0.0);
        // Leave the thumb before releasing: a DOM click would not fire either.
        rt.pointer_move(x + 100.0, y);
        rt.frame(0.0);
        rt.pointer_up(x + 100.0, y);
        rt.frame(0.0);
        assert!(actions(&rt).is_empty(), "{:?}", actions(&rt));
    }

    #[test]
    fn ui_500_cancelled_gesture_does_not_select() {
        let mut rt = make(Dir::Ltr, 0, 3, strip_view(0.0, 140.0, 140.0), 0.0, true);
        let (x, y) = rt.find(&keys::thumb(0)).expect("thumb laid out");
        rt.pointer_down(x, y);
        rt.frame(0.0);
        rt.cancel_pointer();
        rt.frame(0.0);
        assert!(
            actions(&rt).is_empty(),
            "Escape/window blur cancels the click"
        );
    }

    #[test]
    fn ui_500_enter_and_space_activate_the_focused_tab() {
        let mut rt = make(Dir::Ltr, 0, 3, strip_view(0.0, 140.0, 140.0), 0.0, true);
        let target = keys::thumb(2);
        rt.update(|_, tx| tx.focus(&target, true));
        rt.frame(0.0);
        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(0.0);
        assert_eq!(
            actions(&rt),
            &[Action::SelectThumb {
                index: 2,
                how: Activation::Keyboard
            }]
        );

        rt.state.lb.pending_actions.clear();
        rt.key(KeyEvent::from(Key::Text(" ".to_owned())));
        rt.frame(0.0);
        assert_eq!(
            actions(&rt),
            &[Action::SelectThumb {
                index: 2,
                how: Activation::Keyboard
            }]
        );
    }

    #[test]
    fn ui_620_thumb_defaults_to_the_image_natural_size() {
        let pixels = Pixels::new();
        pixels.set(24, 18, vec![0; 24 * 18 * 4]);
        let state = ViewState {
            mounted: true,
            open: true,
            item_count: 1,
            ..ViewState::default()
        };
        let mut rt = Runtime::new(
            App {
                lb: LightboxState::for_test(state),
                count: 1,
                gap: 0.0,
                with_strip: true,
                explicit_size: false,
                image: Some(pixels),
            },
            view,
            (W, H),
            Env::new(false, 1.0),
        );
        rt.check_live_only(false);
        rt.frame(0.0);
        let r = rect(&rt, &keys::thumb(0));
        assert!(
            (r[2] - 24.0).abs() <= 0.5 && (r[3] - 18.0).abs() <= 0.5,
            "{r:?}"
        );
    }

    thread_local! {
        /// What the styling hooks saw on the last build (a `fn` view cannot capture; per-test thread).
        static SEEN_THUMB: std::cell::Cell<Option<ThumbnailState>> = const { std::cell::Cell::new(None) };
        static SEEN_STRIP: std::cell::Cell<Option<(bool, bool)>> = const { std::cell::Cell::new(None) };
    }

    fn view_with_state_hooks(s: &App, cx: &mut Cx<App>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
        let thumb = thumbnail(&lb, 1)
            .size(THUMB, THUMB)
            .with_state(|el, state| {
                SEEN_THUMB.with(|seen| seen.set(Some(*state)));
                el
            })
            .build(cx);
        let el = thumbnail_strip(&lb)
            .with_state(|el, strip| {
                SEEN_STRIP.with(|seen| seen.set(Some((strip.positioned, strip.scrubbing))));
                el
            })
            .child(thumbnail_strip_track(&lb).gap(0.0).child(thumb).build(cx))
            .build(cx);
        lb.finish(cx);
        el
    }

    #[test]
    fn sty_022_with_state_sees_the_published_state() {
        let state = ViewState {
            mounted: true,
            open: true,
            active_index: 1,
            item_count: 2,
            strip: strip_view(-40.0, 140.0, 140.0),
            ..ViewState::default()
        };
        let app = App {
            lb: LightboxState::for_test(state),
            count: 2,
            gap: 0.0,
            with_strip: true,
            explicit_size: true,
            image: None,
        };
        let mut rt = Runtime::new(app, view_with_state_hooks, (W, H), Env::new(false, 1.0));
        rt.check_live_only(false);
        rt.frame(0.0);
        assert_eq!(
            SEEN_THUMB.with(|seen| seen.get()),
            Some(ThumbnailState {
                active: true,
                index: 1
            })
        );
        assert_eq!(SEEN_STRIP.with(|seen| seen.get()), Some((true, false)));
    }
}
