# ICR C-MORPHMATH-1: token→px resolution of `border-radius` has no owner

- Package: C-MORPHMATH
- File/symbol: `crates/ramka-core/src/morph/radius.rs` :: `resolve_morph_border_radius` (+ the unowned
  functions `splitCssList`, `borderRadiusTokenToPx`, `roundRadiusPx`, the shorthand re-serialisation)
- Kind: add
- Why: MOR-040 ports `resolveMorphBorderRadius(el)` (L/use-view-transition-morph.ts:298-412). The frozen port
  signature is `resolve_morph_border_radius(radii_px, w, h)` — "input = resolved px radii and the element's
  layout box" — so it covers only the numeric core (≥0 clamp, CSS corner-overlap factor, `round(r·f, 0.01)`,
  non-positive box → zeros). The *other* half of the source function has no home in any package's file list:
  - `splitCssList(value)` — top-level whitespace split that keeps `calc(...)` intact (VM:305-322);
  - `borderRadiusTokenToPx(token, el, percentBasis)` — `\s*infinity\s*` → `NON_FINITE_RADIUS_PX = 1e9`
    (VM:331), `%` → `max(0, w·pct/100)` (with non-finite pct → 1e9), `rem` → `n · root font size`
    (`|| 16`), `em` → `n · element font size` (`|| 16`), otherwise `max(0, n)`; unparsable → 1e9
    (VM:337-369);
  - the 1–4 token expansion `[a, b = a, c = a, d = b]` and the minimal-shorthand re-serialisation
    (VM:405-431, VM:390-396);
  - the early outs: empty computed value → zeros, `!/w > 0 && h > 0/` → zeros, drop the `/`-elliptical half.
  Behaviour is not fully expressible without them (rounded-full `calc(infinity * 1px)`, `50%`, `0.5rem`,
  `2em`, and the 2-/3-token shorthands all resolve differently), and the radius track depends on the exact
  values (MOR-041).
- Proposed signature (add to `morph::radius`, called by whoever measures the morph endpoints, i.e. the
  binding's measurement layer / B-TRIGGER, before `resolve_morph_border_radius`):
  ```rust
  /// `NON_FINITE_RADIUS_PX` (VM:328).
  pub const NON_FINITE_RADIUS_PX: f64 = 1e9;

  /// `splitCssList` (VM:305-322).
  pub fn split_css_list(value: &str) -> Vec<String>;

  /// `borderRadiusTokenToPx` (VM:337-369); `root_font_px` / `el_font_px` are the resolved font sizes
  /// (`None` ⇒ the TS `|| 16` default).
  pub fn border_radius_token_to_px(
      token: &str,
      percent_basis: f64,
      root_font_px: Option<f64>,
      el_font_px: Option<f64>,
  ) -> f64;

  /// The whole `resolveMorphBorderRadius` given the computed `border-radius` string and box:
  pub fn resolve_morph_border_radius_css(
      computed: &str,
      w: f64,
      h: f64,
      root_font_px: Option<f64>,
      el_font_px: Option<f64>,
  ) -> Radii;
  ```
- Workaround in place: only the numeric core is ported (`resolve_morph_border_radius`); the unit/shorthand
  resolution is left to the measuring side, which is exactly what MOR-040's last sentence specifies
  ("In the port 'computed border-radius' is the element's resolved corner radii in px; apply the same overlap
  rule"). If the integrator assigns the token step elsewhere, the constants it must copy are: 1e9 for
  non-finite/unparsable, 16 for the font-size fallbacks, and the `[a, b = a, c = a, d = b]` expansion before
  the overlap factor. The ported tests for MOR-040 feed the already-resolved px values from
  `L/morph-border-radius.test.ts` (`32px`, `[32, 8, 20, 4]`, `[1e9; 4]`, …).
- Affected packages: I-BIND, B-TRIGGER, C-ROOT (whichever measures the endpoint radii per OPN-020.4/OPN-024/
  CLS-010.4).

# ICR C-MORPHMATH-2: `FlightImage.content_scale` semantics (informational, no signature change)

- Package: C-MORPHMATH
- File/symbol: `crates/ramka-core/src/view.rs` :: `FlightImage::content_scale` (frozen field, set by
  `morph::frame::MorphRun::sample`)
- Kind: change (documentation only)
- Why: the field doc says "Uniform content scale `k` (for re-rendered decor)" (view.rs:334). `sample` defines
  it as the **horizontal natural→drawn factor of that endpoint's content**:
  - hard cut: `group.sx · c.sx` — the `object-fit: cover` counter's screen scale (`= k · sxm`, MOR-021);
  - crossfade: `clip.width / endpoint.w` — the snapshots are `object-fit: fill` (MOR-034), so the vertical
    factor `clip.height / endpoint.h` differs; re-rendering decor for a crossfade should use the two axis
    factors, not one uniform scale.
  For the untransformed homepage endpoints (`sx = sy = 1`) the hard-cut value equals the cover `k`.
- Proposed signature: none; suggest updating the doc comment to "horizontal natural→drawn scale of the
  endpoint content (`rect.width / endpoint.w`; vertical may differ under `object-fit: fill`)".
- Workaround in place: documented on the closure in `morph/frame.rs`; I-FLIGHT can ignore the field for
  images (the rect already carries the size) and use it only for decor.
- Affected packages: I-FLIGHT.

# ICR C-MORPHMATH-3: `MorphRun::sample` keeps a frame at `t ≥ D` (informational)

- Package: C-MORPHMATH
- File/symbol: `crates/ramka-core/src/morph/frame.rs` :: `MorphRun::sample`
- Kind: change (documentation only)
- Why: MOR-007 ("the frame with `t ≥ D` shows the live state") needs the caller to drop the morph layer, but
  the frozen return type `(Option<FlightFrame>, f64, bool)` cannot say "no frame" and "done" at once without
  losing the final sampled state. `sample` therefore always returns the frame at `p = clamp(t/D, 0, 1)`
  (i.e. the `p = 1` state when `done`) and flags `done = t ≥ D`; C-ROOT must publish `MorphView.flight =
  None` (and `layer_opacity = 1`) on the first frame with `done`, exactly as it does when the run is
  dropped.
- Proposed signature: none.
- Workaround in place: as described; `sample(before start)` clamps `p` to 0 and `r` to 0 (no negative
  progress).
- Affected packages: C-ROOT, I-CORE.

# ICR C-MORPHMATH-4: `Xform::IDENTITY` (additive)

- Package: C-MORPHMATH
- File/symbol: `crates/ramka-core/src/morph/composited.rs` :: `Xform::IDENTITY`
- Kind: add (public associated const in an owned file)
- Why: `Xform` derives `Default` (= all zeros) which is not the identity transform; crossfade keyframes
  (MOR-034, no counter tracks) need an explicit identity so `build_keyframes(.., with_counter = false)`
  yields `translate(0,0) scale(1,1)`.
- Proposed signature: `pub const IDENTITY: Xform;` (already implemented).
- Workaround in place: n/a.
- Affected packages: none (I-FLIGHT reads `MorphKeyframe` fields only).
