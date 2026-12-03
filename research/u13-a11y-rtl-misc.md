# Rune: accessibility, direction, reduced motion, platform info

All paths below are relative to the checkout root `/Users/gsimone/Projects/00.Anomaly/rune` (branch `dev`, rev `cbe9519`). The README cited is `crates/rune/README.md`.

---

## 1. Platform / environment accessors on `Cx` (view) and `Tx` (handlers)

Everything below lives on `Cx` unless noted, is safe to read in the view, and *re-runs the view (and memos that read it)* when the value changes. Sources: `crates/rune/src/runtime/cx.rs`.

| Need | API | Returns / notes | Cite |
|---|---|---|---|
| Dark mode | `cx.system_dark()` | `bool`; follows the OS/window live | cx.rs:293 |
| Accent colour | `cx.accent()` | `Color`; user's system accent, re-runs on change | cx.rs:693 |
| Focus ring colour | `cx.focus_color()` | `Color`; ring every focused element draws by default | cx.rs:698 |
| Forced-contrast palette | `cx.system_contrast()` | `Option<SystemContrast>` (Windows contrast themes) | cx.rs:736 |
| Increased contrast asked | `cx.system_increased_contrast()` | `bool` | cx.rs:743 |
| Reduce transparency | `cx.system_reduced_transparency()` | `bool` | cx.rs:750 |
| Reduce motion (host) | `cx.system_reduced_motion()` | `bool`, host preference only | cx.rs:753 |
| Reduce motion (this commit) | `cx.is_reduced_motion()` | `bool`, host or override — **use this** | cx.rs:878 |
| Override reduce motion | `cx.reduced_motion(bool)` | applies to this commit only; call every run | cx.rs:881 |
| Text size | `cx.system_text_scale()` | `f32`, 1.0 default (Windows text scale, iOS Dynamic Type, GNOME, web root font) | cx.rs:763 |
| Pointer can't hover | `cx.hover_none()` | `bool`; true on touch-first | cx.rs:722 |
| Coarse touch | `cx.touch_controls()` | `bool`; use for touch-sized controls, not viewport width | cx.rs:731 |
| Safe area | `cx.safe_area()` | `[f32; 4]` = `[top, right, bottom, left]` points | cx.rs:704 |
| Software keyboard | `cx.keyboard_inset()` | `f32`, bottom overlap in points (kept out of `safe_area`) | cx.rs:713 |
| Locale | `cx.locale()` | `Option<&str>` BCP 47 primary tag | cx.rs:863 |
| Languages | `cx.system_languages()` | `&[String]`, most preferred first | cx.rs:838 |
| Display scale | `cx.env().scale` | `f32` device pixels per view point | cx.rs:5-12 |
| Scale in a handler | `tx.scale()` | `f32`, **includes `Cx::zoom`** | `crates/rune/src/el/tx.rs:342` |
| Window scale (app-level) | `WindowHandle::scale()` | `Option<f64>` | `crates/rune/src/window/handle.rs:187` |
| Chrome insets | `cx.chrome_insets()`, `cx.titlebar_inset()` | macOS traffic lights / Windows caption buttons | cx.rs:303, 313 |
| Tiled / decorated | `cx.tiled_edges()`, `cx.decoration_mode()` | CSD/SSD state | cx.rs:357, 387 |

`Env` is `struct Env { pub system_dark: bool, pub scale: f32 }` (cx.rs:5-16); apps build literals, so no new fields.

**No `Cx::window_size()` / viewport getter and no resize callback exists.** The root element is laid out at the window's content size (README:4629 "sized as a window sizes its root"). Read it from a keyed root:

```rust
fn view(s: &State, cx: &mut Cx<State>) -> El {
    // None on the very first run; the next commit has the real value, and every resize re-runs.
    let [w, h] = cx.layout_size("root").unwrap_or([0.0, 0.0]);
    let compact = w < 700.0;
    col().key("root").w_full().h_full() /* ... */
}
```

`layout_size` re-runs only when `w`/`h` change (`crates/rune/src/runtime/layout_read.rs:346-353`). For a breakpoint that re-runs only when crossed, use `cx.layout_with("root", |r| r[2] >= 700.0)` (layout_read.rs:342; real use: `crates/rune/src/runtime/web/export/tests.rs:5-7`). For an exact per-frame rect incl. scroll use `on_layout` / `on_drawn_layout` (README:788-789); they re-fire on display-scale change (README:818-820).

Safe-area pattern (copied from `examples/fetch/src/lib.rs:95,111`):

```rust
let [top, right, bottom, left] = cx.safe_area();
col().w_full().h_full().pt(16.0 + top).pr(16.0 + right).pb(16.0 + bottom).pl(16.0 + left)
```

Hosts/tests set it with `Runtime::set_safe_area([top, right, bottom, left])` (`crates/rune/src/runtime/input/api.rs:521`) and `Runtime::set_keyboard_inset(points)` (:539). Desktop reports `[0.0; 4]`.

---

## 2. Theme / dark-light

- `cx.system_dark()` is authoritative and updates live: the host calls `rt.set_system_dark(...)` on `WindowEvent::ThemeChanged` (`crates/rune/src/window/host/events/window/mod.rs:132`; initial value at `window/host/create/mod.rs:267`). Memos hash `env.system_dark` (`crates/rune/src/memo.rs:269`), so a theme switch re-runs only memos that read it.
- Force an appearance per app: `AppSpec`/`App::color_scheme(ColorScheme::{System,Light,Dark})` (`crates/rune/src/app/options.rs:354`, `crates/rune/src/window/color_scheme.rs:26`).
- Data themes: `Theme::from_json(src, dark) -> Result<Theme, String>` (`crates/rune-core/src/theme.rs:109`), `Theme::color(name)` (:169), `Theme::alpha` (:181). `tok::theme(dark) -> Theme` is the built-in neutral palette (`crates/rune-core/src/tok.rs:171`), fields `bg, card, text, text_secondary, separator, control_off, hover, press, shadow…` (tok.rs:151-169).
- Blending: `rune::theme::blends_srgb() -> bool` (theme.rs:45), `rune::theme::for_blend(color, bg) -> Color` (:75). Only relevant when `App::srgb_blend(false)`.

For a lightbox the simplest correct choice is `let t = rune::tok::theme(cx.system_dark());` then `t.bg` at ~0.92 alpha for the scrim (or `t.bg` opaque plus `.group_opacity`), `t.text` for the counter/caption.

---

## 3. rune-kit tokens and theme use

`rune-kit` components read only semantic tokens from `Kit` (`crates/rune-kit/src/tokens/kit.rs:359-396`):

```rust
pub struct Kit {
    pub dark: bool,
    pub c: Palette,          // bg_base, layer_01..04, text_base/muted/faint, icon_*, border_*, hover, pressed, danger, …
    pub elevation: Elevation,
    pub glyph: Glyphs,       // check, chevron_down/up, caret_right, close, clear, search, circle_x, dash, …
    pub ty: Type,            // ui, ui_medium, small, body, mono, caption()
    pub radius: Radius,      // xs sm md lg xl
    pub motion: Motion,      // control, overlay, disclosure, hover, press (all Spring)
    pub blend_over: Option<Color>,
    pub ring: Option<fn(&Palette) -> Color>,
    pub invalid_text: bool, pub segments_fit_labels: bool, pub popover_escape: bool,
    pub forced: Option<Color>,   // set from cx.system_contrast()
    pub metrics: crate::Metrics,
}
```

Constructors: `Kit::neutral(dark)` (`crates/rune-kit/src/tokens/neutral.rs:17`), `Kit::from_palette(PaletteSeed { bg, fg, accent })` (README:50-55), or a brand crate: `rune_theme_opencode::kit(cx.system_dark())` (`crates/rune-kit/README.md:26`). Mix translucent tokens onto a custom backdrop with `k.on(colour, backdrop)` (kit.rs:531). Palette fields: `bg_base`, `text_base`, `text_muted`, `text_faint`, `icon_base`, `border_base`, `border_focus`, `hover`, `pressed`, `bg_contrast`, `text_contrast` (kit.rs:23-113). Lightbox chrome: `k.c.bg_contrast` + `k.c.icon_contrast` for buttons over the photo, `k.ty.caption()` for the caption, `k.radius.md`, `k.motion.overlay` for open/close springs. `forced` should be set from `cx.system_contrast()` (README:387-392).

---

## 4. RTL / direction

`Direction` is `Ltr | Rtl | Auto` (`crates/rune-text/src/direction.rs:6-19`) with `Direction::of(text) -> Option<Direction>` (:24) and `is_rtl()` (:29). Builders on `El` (`crates/rune/src/el/direction.rs`):

```rust
pub fn dir(self, dir: Direction) -> El          // :30
pub fn unmirrored(self) -> El                   // :40  stay physical inside an RTL parent
pub fn mirror_in_rtl(self) -> El                // :50  flip a directional icon (chevron, arrow)
```

Semantics (documented at direction.rs:1-16, 24-29): RTL mirrors where children sit in a row, swaps `Start`/`End` alignment, mirrors left/right padding, border sides, corner radii, soft clip edges, angled linear gradients, anchored-overlay sides, **horizontal scrolling**, and gives text an RTL paragraph base direction. `El::dir(Ltr)` inside RTL is an island (paths, code). `Direction::Auto` takes the first strong character of the element's text (or its children's), as `dir="auto"`. `El::anchored` overlays mirror `Left`/`Right` and `Start`/`End` (mirror_anchor, direction.rs:207-216); `Cx::anchor_placement` reports the resolved physical side (README:793).

**Direction is per tree, starting LTR at each root**: set `.dir(..)` on the root of every window *and every overlay* — an overlay's view does not inherit the window view's direction (direction.rs:14-16, 29). Whole-window pattern from `examples/web-hello/src/rtl_proof.rs:34,123-138`:

```rust
let root_dir = if s.rtl { Direction::Rtl } else { Direction::Ltr };
col().dir(root_dir).w_full().h_full().padding(16.0)
```

`rune::labels::set_direction(Direction)` is separate: it only flips Rune's *native* menus (Windows popups/tray, macOS item alignment) (`crates/rune/src/labels.rs:189-196`). Language for the accessibility tree's `lang` is global: `rune::text::set_language(Some("ar-EG"))` (used at rtl_proof.rs:27; README:4116).

Consequences for the lightbox:
- Put `.dir(dir)` on the **overlay root**; the filmstrip (`row` inside `.scroll_x()`) then orders slide 0 at the right and swipe/scroll offsets run from the right (README:40, direction.rs:24-26). `ScrollPos.direction` tells you which (`README:484`), and kit scroll bars already handle it (`crates/rune-kit/src/scroll_bar/bar.rs:204`).
- Prev/next arrows: `.mirror_in_rtl()` on the icon element, or bind icons by direction.
- AccessKit `ScrollLeft`/`ScrollRight` step in *visual* direction (test: `crates/rune/src/a11y/tests.rs:567-586`).
- Web mirror emits `dir="rtl"|"ltr"` on `[data-rune-a11y]` and on descendants whose resolved direction flips, plus `lang` (README:4116; `WEB.md:190-194`).
- **Missing**: no automatic RTL from locale — you must derive it (`Direction::of` on a title/locale tag) and pass `.dir(..)`. And `row-reverse`/`wrap-reverse` are unsupported (README:47), so don't try to reverse a strip manually; use `.dir`.

---

## 5. Accessibility (AccessKit + web DOM mirror)

Enabled by default (`accessibility` feature, `crates/rune/src/a11y/`); nothing is built until a client asks (README:4065-4076).

### Roles, names, automation ids
`El::role(&'static str)` (ARIA names, `crates/rune/src/el/a11y.rs:845`), `El::label(impl Into<String>)` (:861), `El::label_static(&'static str)` (:869), `El::description` / `description_static` (:304, :311), `role_description` (:330). The element's **`key` becomes the automation id** (UIA `AutomationId`, `AXIdentifier`) (README:4079); an unlabeld **icon-only button needs `.label("Close")`** (README:4095).

Roles the lightbox needs all exist (`crates/rune/src/a11y/roles.rs:126-196`): `dialog` → `Role::Dialog` (:136), `alertdialog` (:190), `figure` → `Role::Figure` (:174), `img`/`image` → `Role::Image` (:170, :130), `status` → `Role::Status` with default polite live (:149), `alert` → assertive (:142), `group`, `toolbar`, `list`/`listitem`, `heading` (+`El::level`), `button`, `switch`, `slider`, `progressbar`, `tablist`/`tab`, `none`/`presentation` (omitted, :169, :210). `icon()` auto-gets `Role::Image` when labelled or keyed (:258) — but for icon buttons always set `role("button")` + `label`.

State builders (`crates/rune/src/el/a11y.rs`): `checked(bool)` :476, `checked_mixed()` :481, `disabled(bool)` :488 (also removes focusability), `aria_disabled(bool)` :516 (announces disabled, keeps Tab/focus), `expanded(bool)` :888, `a11y_value` :428, `range_value(value,min,max)` :435, `range_step` :459, `live_range_value` :451, `position_in_set(pos,size)` :683, `current(Current::…)` :608, `has_popup(HasPopup::…)` :562, `orientation` :573, `controls(key)` :626, `owns(key)` :646, `labelled_by`/`described_by` :371/:377, `busy(bool)` :383, `invalid(bool)` :388, `read_only` :410, `shortcut_hint("…")` :746, `a11y_hidden()` :659, `level(u32)` :881.

### Live regions
`LiveRegion { Off, Polite, Assertive }` (`el/a11y.rs:11-19`), `El::live_region(LiveRegion::Polite)` (:675). `role("status")` is polite and `role("alert")` assertive by default (roles.rs:142,149, `default_live` :287). Counter/caption change announcements:

```rust
text(format!("{} / {}", s.index + 1, s.count))
    .key("counter").role("status")          // polite live region for free
    .font(k.ty.caption()).color(k.c.text_contrast)
```

Only politeness is exposed; there is no `aria-atomic` / `aria-relevant` control. `busy(true)` is available for thumbnails still decoding.

### Modal dialog / focus trap (the key primitive)
`El::modal(click_outside, dismiss)` (`crates/rune/src/el/focus.rs:669`), `modal_tx` (:676), `modal_trap()` (:683), `modal_wheel_outside(bool)` (:721), `modal_secondary_repost(bool)` (:748), `default_button()` (:461), `autofocus()` (:565), `on_escape(f)` (:694).

`modal` traps Tab, handles Escape, makes the background inert and restores the opener. Accessibility follows WAI-ARIA 1.2/Chromium: **only `dialog`/`alertdialog` modals (and a plain `group`, which resolves to `Dialog` when modal) report the `modal` state and hide everything outside them from assistive tech**; popup-role anchored modals keep their trigger readable (focus.rs:659-668; roles.rs:269-274). So: `role("dialog")` + `.modal(...)`, not `role("region")`. Modal focuses its `autofocus` control, else its first field, else itself (`crates/rune/src/runtime/input/modal_focus.rs:57,239-251`).

Canonical lightbox root:

```rust
use rune::{Cx, Direction, El, col, el, icon, text};

fn lightbox(s: &State, cx: &mut Cx<State>) -> El {
    let k = rune_kit::Kit::neutral(cx.system_dark());
    let dir = if s.rtl { Direction::Rtl } else { Direction::Ltr };
    col()
        .key("lightbox")
        .role("dialog")
        .label("Image viewer")            // announced on open
        .dir(dir)
        .w_full().h_full()
        .modal(false, |s: &mut State| s.open = false)   // false = backdrop click doesn't dismiss
        .child(
            el().key("close").role("button").label("Close")
                .focusable(true).autofocus()             // initial focus
                .on_press(|s: &mut State| s.open = false)
                .child(icon(&rune_theme_opencode::icons::CLOSE, 16.0).color(k.c.icon_contrast)),
        )
        .child(/* slides */)
        .child(text(format!("{} / {}", s.index + 1, s.count)).key("counter").role("status"))
}
```

### Assistive actions
`El::on_a11y_action(|s, key, action, tx| -> bool)` on a composite container (`el/a11y.rs:778`) makes descendant item roles advertise `Action::Click` and bubbles unhandled actions innermost-first with the target key. `El::a11y_action(id, label, f)` (:813) adds named custom actions (VoiceOver rotor, AT-SPI `Action`, hidden buttons in the web mirror) — ideal for "Next image"/"Zoom in" without extra Tab stops:

```rust
.a11y_action("next", "Next image", |s: &mut State, _| s.next())
.a11y_action("zoom", "Zoom in",    |s: &mut State, _| s.zoom = 2.0)
```

Tools: `--tree`, `Runtime::accessibility_json/-tree/-action`, `RUNE_A11Y_LOG=1` (README:4117-4122).

---

## 6. Reduced motion

Host preference is read at runtime creation and refreshed on window focus (`README:2067-2077`); macOS = accessibility preference, Windows = client-area animation, Linux = XDG portal, web = `prefers-reduced-motion`. Headless defaults to false; tests use `rt.set_system_reduced_motion(bool)` / `rt.system_reduced_motion()`.

**Built-in motion is already reduced** — you usually do nothing. In `rune-motion` (`crates/rune-motion/src/props.rs:64-88`): travel, scale, rotation, shape and blur become `Curve::Instant`; opacity/colour/presence become `REDUCED_FADE`, a 0.18 s ease-in-out (`pub const REDUCED_FADE`, props.rs:46); user gestures keep their curve; short tweens are never lengthened. The shared-element morph (“match geometry”) **does not match under reduced motion**: the old element exits and the new one enters in place, crossfading (README:1920-1923; `crates/rune-motion/README.md:66`). Loops hold their still pose (README:1838).

Only hand-authored curves need the check:

```rust
let reduced = cx.is_reduced_motion();
let open = if reduced { Anim::INSTANT } else { tok::motion::DEFAULT };
el().motion(open)…
```

Per-commit override/force: `cx.reduced_motion(true)` (cx.rs:881); one subtree instant: `El::instant_changes()` (README:67); one change instant: `tx.instant()` (tx.rs:425), land everything: `tx.settle()` (:469); `Tx::color_motion(spring)` (:474). `cx.time_scale(k)` slows the whole window's clock (cx.rs:886) — the Settings speed slider.

**Gaps**: `Tx` has no reduced-motion query (only `Cx` in the view), so handlers that decide motion must be handed a bool from the view. There is no `prefers-reduced-transparency`-style override for motion other than the per-commit `cx.reduced_motion`. Also note the README says 0.15 s while the constant is 0.18 s — use `rune_motion::REDUCED_FADE`, don't hardcode.

---

## 7. Haptics, cursor

Haptics: `tx.haptic(Haptic)` (`crates/rune/src/haptics.rs:308`), types `Haptic::Selection | Impact(ImpactStrength::{Light,Medium,Heavy,Soft,Rigid}) | Notify(HapticOutcome::{Success,Warning,Error})` (:66-101). Fire-and-forget, no availability query; identical variants within 30 ms are coalesced, 32-entry inline ring, no allocation (README:2848-2849). Plays on macOS windows/overlays via `NSHapticFeedbackManager`, iOS/Android via the embedding host's drain loop (`host.take_haptics()`), and is a **no-op on Windows, Linux and web** (README:2852-2864). Use `Haptic::Impact(Light)` when a swipe snaps to a slide and `Haptic::Impact(Medium)` when pull-down passes the dismiss threshold.

```rust
el().key("stage").on_drag_tx(|s: &mut State, d, tx| {
    if d.phase == Phase::Up && s.offset_y > 120.0 { s.open = false; tx.haptic(Haptic::Impact(ImpactStrength::Medium)); }
})
```

Cursor hiding during a zoom/pan gesture: `Cursor::Hidden` (CSS `none`) — `crates/rune/src/input/cursor.rs:189-192`, set with `.cursor(Cursor::Hidden)`; it restores automatically when the pointer leaves the element/window, the element unmounts, or the window loses focus. `Cursor::ZoomIn`/`ZoomOut` (:168, :171), `Grab`/`Grabbing` (:35, :38), `Move` (:40) exist. Inheritance and `Cx::press_cursor` are documented at README:224-232.

---

## 8. Icons and vector shapes (close / arrows / zoom)

Two primitives, both compile-time data, rasterised into the glyph atlas:

1. **`Icon` + `icon()`** — SVG *body* strings (path/rect/circle/ellipse/line/polyline/polygon, fill/stroke, caps/joins, evenodd, opacity, groups, `transform`, `clipPath`; `crates/rune-text/src/icon.rs:1-4`). `pub struct Icon { pub name: &'static str, pub view: f32, pub body: &'static str }` (:32), `Icon::svg(name, body)` for a full `<svg viewBox=…>` (:41). Element: `pub fn icon(i: &'static Icon, size: f32) -> El` (`crates/rune/src/el.rs:490`), square, tinted by `.color(..)`; the body's `currentColor` follows it.
2. **`Shape` / `Path`** for arbitrary vector art: `Path::from_svg(d) -> Path` (`crates/rune-core/src/shape.rs:517`), `Shape::fill_svg(d, color)` (:296), `fill_svg_with(d, FillRule, color)` (:311), `stroke_svg(d, width, LineCap, color)` (:326), plus `Shape::fill(points, color)` (:154) / `stroke(points, width, color)` (:122). Wrap in `canvas(shape) -> El` (`crates/rune/src/el.rs:~495`). See `examples/shapes/src/main.rs:1-10` for the full surface (SVG path data, compound fills, cutouts, tinted pixels).

Ready-made catalog for exactly these glyphs (`themes/opencode/src/icons.rs`): `CLOSE` (:20), `ARROW_LEFT` (:6), `ARROW_RIGHT` (:7), `CHEVRON_LEFT` (:15), `CHEVRON_RIGHT` (:16), `EXPAND` (:28). Kit's semantic set is `k.glyph.close` / `chevron_down` / `chevron_up` / `caret_right` (`crates/rune-kit/src/tokens/kit.rs:148-166`). **No zoom-in/zoom-out glyph ships in either catalog** — author one as `Icon { name: "zoom-in", view: 16.0, body: r#"…"# }` or `Shape::stroke_svg("M…", 1.5, LineCap::Round, color)`; a magnifier is a circle + handle.

`Icon`/`Shape` render in SVG's `0 0 view view` grid; non-square viewBoxes need `Icon::svg` with a root `<svg viewBox="min-x min-y w h">` or Rune fits/centres it (`preserveAspectRatio="xMidYMid meet"`, icon.rs:27-40). There is no SF Symbols/system icon lookup: icons are your own data (or `Pixels` loaded from a file/SVG through `rune-image`).

---

## 9. What Rune can't do here, and the workaround

1. **No viewport size getter, no resize event.** Use `cx.layout_size("root")` / `layout_with("root", …)` on a `.w_full().h_full()` keyed root (re-runs on resize), or `El::on_layout` on the root for the exact rect. First run returns `None`.
2. **No `devicePixelRatio` on `Cx`.** `cx.env().scale` in the view, `tx.scale()` in handlers (includes zoom), `WindowHandle::scale() -> Option<f64>` at app level.
3. **Direction is per tree and never inferred.** Every window root *and overlay root* must set `.dir(..)`; derive it from `cx.locale()`/`Direction::of(title)` yourself. No `row-reverse`; rely on mirroring.
4. **Modal semantics require `role("dialog")`/`"alertdialog"`** (or an unlabelled modal group). `.modal(..)` on a `region` still traps input, but the background stays in the accessibility tree and no modal state is reported.
5. **Live regions expose only politeness** (no atomic/relevant). Announce counters by keeping one persistent `role("status")` text node whose content changes — don't remount it.
6. **No screen-reader-connected query**; `RUNE_A11Y_LOG=1` is the only signal. Don't branch UI on it.
7. **Reduced motion is a view-time bool only**; plumb `cx.is_reduced_motion()` into handler state if a gesture needs an instant variant. Built-in springs, presence and the matched-geometry morph already reduce; don't re-implement.
8. **Haptics are macOS/iOS/Android only** (no-op on Windows/Linux/web); request them unconditionally, never gate on availability.
9. **No system icon set** and no zoom glyph; ship `Icon` constants or `Shape` paths.
10. `El::disabled(true)` strips focusability — for a "dimmed but still Tab-reachable" lightbox control use `aria_disabled(true)` instead (el/a11y.rs:485-505).