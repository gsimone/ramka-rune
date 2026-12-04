# ICR D-CHROME — viewer top chrome

Package: **D-CHROME** (`demo/src/gallery/chrome.rs`). Four requests for the integrator, each with a working
local implementation, plus notes on what is exact today. Nothing blocks the package gate.

---

## D-CHROME-1: no `backdrop-filter` saturation for the glass token (UI-613, UI-706, AT-H08/AT-H15)

- Package: D-CHROME
- File/symbol: `crates/rune/src/el/backdrop.rs` :: `El::backdrop_blur` (Rune, read-only); demo token
  `theme::Tokens::glass_fill`
- Kind: add
- Why: UI-706 requires `backdrop-filter: blur(40px) saturate(1.5)`: a Gaussian blur of standard deviation
  40 px **followed by the Filter Effects saturate matrix** (`s = 1.5`), clipped to the rounded shape, with the
  fill/border/shadows over it. Rune has `El::backdrop_blur(sigma)` and nothing for saturation;
  `MaterialParams::saturation` only reaches Windows 11 Acrylic. Without the saturation pass, the frosted
  chrome over a saturated photo is less vivid than ramka's, which the sign-off pixel gate for frosted chrome
  (DECISIONS.md) will measure (ΔE > 3 is likely over the photos).
- Proposed signature (either is enough):
  ```rust
  impl El {
      /// Applies CSS `saturate(s)` to the backdrop image after `backdrop_blur`, in the same pass and clip.
      pub fn backdrop_saturate(self, s: f32) -> Self;
  }
  // or a single filter record:
  pub struct BackdropFilter { pub blur: f32, pub saturate: f32, pub brightness: f32 }
  impl El { pub fn backdrop_filter(self, f: BackdropFilter) -> Self; }
  ```
- Workaround in place: exactly `backdrop_blur(40.0)` plus the UI-613 light/dark fill, border and shadow
  stack. This is pixel-exact for the blur, fill, border and shadows; only the saturation of the sampled
  backdrop is missing. No colour-matrix approximation is possible without reading the backdrop.
- Affected packages: D-CHROME, F-SIGNOFF (pixel gate), L-COMPARE (web screenshots), possibly D-VIEWER if the
  media hairline wants the same treatment.

---

## D-CHROME-2: tooltip arrow shape and enter slide are not expressible in `HelpLook` (UI-617, AT-H10)

- Package: D-CHROME
- File/symbol: `crates/rune/src/runtime/input/help_look.rs` :: `HelpLook::arrow`, `HelpLook::fade` (Rune,
  read-only)
- Kind: add
- Why: Base UI's `TooltipContent` arrow is a **10 × 10 square rotated 45° with a 2 px radius** (a diamond
  whose sides are `10/√2 ≈ 7.07` long), positioned at the popup edge with `translateY(-50% - 2px)`. Rune's
  `HelpLook::arrow(size)` draws a **triangle** of height `size` and base `2·size`, and offsets the popup box
  by `size` so the **tip** keeps the gap. Rune's `fade(enter, exit, scale)` fades and scales about the facing
  edge, but Base UI's enter is also `translateY(-8px) → 0` (exit has no slide, Appendix A8).
- Proposed signatures:
  ```rust
  pub enum TooltipArrow { None, Triangle { height: f32 }, Diamond { size: f32, radius: f32 } }
  impl HelpLook {
      pub fn arrow_shape(self, arrow: TooltipArrow) -> Self;
      /// Enter/exit fade+scale plus an optional enter-only offset along the placement axis.
      pub fn fade_slide(self, enter: f64, exit: f64, scale: f32, enter_dy: f32) -> Self;
  }
  ```
- Workaround in place: `arrow(5.0)` (the closest built-in shape: 10 px base, 5 px protrusion) with
  `gap(-1.0)`, so the popup **box** sits the source's `sideOffset: 4` below the control (exactly AT-H10's
  "4 px gap") and the triangle's tip lands 1 px above the control edge, where the rotated square's tip lands
  (−5.07 px from the box edge + 4 px offset). The enter is fade + scale 0.95 → 1 over 150 ms; the 8 px slide
  is missing. Everything else is exact: 600 ms delay, 400 ms warm window, 150 ms in/out, below + centred,
  `#0a0a0a`/`#fafafa` popup with inverted ink, 12/16 text, 6 × 12 padding, 8 px radius, 320 px max width,
  disabled controls excluded.
- Affected packages: D-CHROME, F-SIGNOFF (pixel gate for tooltips), T-HOME/AT-H10 if it snaps the tooltip
  box.

---

## D-CHROME-3: chrome visibility is skin state but `top_chrome` owns the elements (UI-621…623, AT-H12/H13)

- Package: D-CHROME
- File/symbol: `demo/src/gallery/chrome.rs` :: `top_chrome`; `demo/src/gallery/skin.rs` :: `Skin`
- Kind: change (add a handoff)
- Why: the chrome-hide recipe (opacity 200 ms `ease`, `visibility` hidden after 200 ms, shown immediately,
  none while dismissing) is **D-SKIN**'s state machine (its card owns UI-621…624), but the elements are built
  in `top_chrome`, and `El` styling cannot be applied after the tree is built. The homepage also hides the
  layout toggle while zoomed/pulling (UI-622/623) and, below md, the whole row, while the capsule and Close
  stay at ≥ md. `top_chrome` currently paints the resting state (opacity 1, visible) because `Skin` exposes
  no chrome state yet.
- Proposed handoff (one option):
  ```rust
  // skin.rs
  pub struct ChromeVisibility {
      pub top_opacity: f32,      // 0…1, the 200 ms recipe (D-SKIN drives it)
      pub top_visible: bool,     // `visibility` step (tabbing/hit testing)
      pub toggle_opacity: f32,
      pub toggle_visible: bool,
  }
  impl Skin { pub fn chrome(&self, width_ge_md: bool, view: &ViewState) -> ChromeVisibility; }

  // chrome.rs
  pub fn top_chrome_visible(s, lb, cx, &ChromeVisibility) -> El;
  ```
  D-VIEWER calls the visibility variant with `s.skin.chrome(md, lb.view())`; `top_chrome` keeps its frozen
  signature as `top_chrome_visible(..., &ChromeVisibility::rest())`. Applying opacity to the row has a cost:
  a row with children at opacity < 1 is one offscreen layer per frame during the fade (RUNE-NOTES §8); ramka
  fades the row as one element too, so that is the faithful recipe.
- Workaround in place: the row, toggle, capsule and Close are always at rest opacity/visibility; D-CHROME is
  the owner package to re-open when D-SKIN lands.
- Affected packages: D-SKIN, D-VIEWER, T-HOME (AT-H12/H13), F-SIGNOFF.

---

## D-CHROME-4: layout-toggle activation needs the skin/viewer (UI-616, AT-H11)

- Package: D-CHROME
- File/symbol: `demo/src/gallery/chrome.rs` :: `activate_layout`; `demo/src/gallery/skin.rs` ::
  `Skin`/`Prefs`; `demo/src/gallery/viewer.rs` :: `viewer`
- Kind: change (add a seam)
- Why: the toggle's own observable state is D-CHROME's (icon of the current layout, name/tooltip of the
  target, `aria-pressed`), but activation has three demo-skin consequences: persist
  `ramka-docs-slides-layout`, rebuild the slide track at the active index with the zoom dropped, and present
  the swap as a 250 ms full-viewport crossfade (none under reduced motion). D-CHROME currently flips
  `DemoApp.prefs.slides_layout` and calls `Prefs::save()` (a W0 stub until D-SKIN), and commits instantly so
  the Track swap has no geometry spring. `Skin` was constructed from the prefs at mount and may hold its own
  layout copy, so once D-SKIN implements it the toggle must update that too.
- Proposed seam (one option):
  ```rust
  // skin.rs
  impl Skin {
      /// Flips snug ⇄ bleed, persists under `ramka-docs-slides-layout` and starts the 250 ms crossfade
      /// (instant under reduced motion); the viewer rebuilds the track at the active index with zoom 1.
      pub fn toggle_layout(&mut self, prefs: &mut Prefs, reduced_motion: bool, tx: &mut Tx);
  }
  ```
  `chrome.rs` calls `s.skin.toggle_layout(&mut s.prefs, reduced, tx)` instead of `activate_layout`.
- Workaround in place: `activate_layout` flips `Prefs` and calls `Prefs::save`; D-VIEWER/D-SKIN
  can read `s.prefs.slides_layout` every build. The current layout source for the icon/name is also
  `s.prefs.slides_layout` (the only skin state visible through the frozen `DemoApp` API).
- Affected packages: D-SKIN, D-VIEWER, T-HOME (AT-H11), F-SIGNOFF.

---

## Notes (no change requested)

1. **Tooltip focus display.** `tooltip_look` sets `on_focus(true)`, matching Base UI's `Trigger`, which opens
   on focus as well as hover. UI-617 marks focus-triggered display `[VERIFY-LIVE]`; if the live site turns out
   not to show tooltips on focus, set `on_focus(false)` — a one-line change here.
2. **Press timing.** Hover/press tints and the 0.96 scale are instant (`Anim::INSTANT`), per Appendix A7
   (Tailwind v4's `scale` property is outside the transition list). The 150 ms transition in UI-613 therefore
   only ever affects colours/shadows/opacity that this chrome does not change on hover; the ring, opacity and
   colour tracks are static. If AT-H08 measures an animated scale, switch `press_motion` to
   `Curve::tween(0.15, Easing::EASE_OUT)`.
3. **Not on a transition track.** Two UI-613/614 properties change without the source's 150 ms `ease-out`:
   a button that becomes disabled changes opacity statically on the rebuild (Rune's own opacity track, not
   the CSS 150 ms curve), and the keyboard focus ring appears at once (CSS transitions `box-shadow`). Both are
   rest-vs-active state changes, so a still-frame pixel gate sees the right end state; only the transition
   shape differs. D-SKIN's `rune_core::css` transitions could own them if the acceptance suite measures them.
   Rune also turns `press_scale` off under Reduce Motion, while the source's `active:scale-[0.96]` still
   applies (UI-710 only exempts the layout crossfade and the morph).
4. **Hover tint replacement.** Rune's `hover()`/`press()` overlays stack (5 % + 9 % = 13.55 %). The source's
   `active:[background-image]` rule replaces the hover rule, so D-CHROME uses `hover_fill`/`press_fill` with
   the tint composited over the fill in premultiplied sRGB (Rune's default blend space), and the capsule
   segments replace their transparent fill with the tint itself. This makes AT-H08's press exactly 9 % (12 %
   dark) and hover exactly 5 % (8 % dark).
5. **Layout toggle is a demo control.** `ControlId::LayoutToggle` is registered with `Lb::register_control` +
   `Lb::measure` so the press stays out of the pull/swipe arbiter (GES-801) and I-ARBITER can hit-test it.
   There is no `Action` for it in the library (ramka's layout toggle is consumer code), so its activation is
   handled inside `chrome.rs`.