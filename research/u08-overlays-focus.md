# Overlays, dialogs, focus (Rune `dev`)

**Checkout used:** `/Users/gsimone/Projects/00.Anomaly/rune` (branch `dev`, `cbe9519`). The stated `/Users/gsimone/Projects/ramka-rune/reference/rune` does not exist; `/Users/gsimone/Projects/ramka-rune/reference/ramka` is the React source. `examples/overlay` and `examples/overlay-lab` document **native OS windows/panels** (`WindowOptions::overlay`, `OverlaySpec`, layer-shell/NSPanel), not in-app layers. Real in-app modal examples are `examples/settings`, `examples/launcher`, and `examples/kit-gallery`.

## 1. Painting above everything: there is no portal

Rune has **no portal/teleport API**. The supported pattern is: build overlay `El`s into a `Vec<El>` and append them after the page with `rune_kit::root`:

```rust
pub fn root(base: El, overlays: impl IntoIterator<Item = El>) -> El
// /Users/gsimone/Projects/00.Anomaly/rune/crates/rune-kit/src/lib.rs:303
```

It is a full-window wrapper: `base` first, then overlays in paint/hit order (`lib.rs:303-307`). Real use: `examples/kit-gallery/src/lib.rs:275-301`, `examples/settings/src/main.rs:319`.

Other primitives, in order of usefulness:

| API | What it does | Limits |
|---|---|---|
| root overlay `Vec<El>` | Escapes clipping ancestors; paints and hits above the page | No logical “portal”; focus/Tab order stays at the end of the tree |
| `El::raise()` (`el/motion.rs:132-141`) | Paints subtree above the whole window and gives it pointer input first; layout/focus/AX order unchanged | Still clipped by ancestors’ clips, offsets, and group opacity; ancestors that composite as a group stop grouping it. Must be mounted in-tree |
| `El::paint_order(i16)` (`el/motion.rs:142-153`) | CSS `z-index` among siblings; higher paints/hits first | Stays inside its parent’s layers; siblings only |
| `El::absolute`/`pin` full-window layer | Full-window backdrop/surface | Positioned against the parent’s padding box, not the window; only above if mounted last |

`El::above(key, gutter)` is **not** a z-order API: it is `anchored(key, Side::Top, Align::Start, gutter)` (`el/anchor.rs:28-33`). Use `El::anchored`/`anchored_fit` to position a root-mounted overlay relative to a keyed trigger across the tree (`anchor.rs:34-65`).

**Gotcha:** `.modal()` does not call `.raise()`; it only installs modal handlers (`el/focus.rs:659-679`). Paint order remains tree order. Mount the modal last (as `Dialog` does: scrim then panel, `rune-kit/src/overlays/dialog.rs:125-127`; launcher appends its scrim last, `examples/launcher/src/main.rs:278-282`) or call `.raise()`.

## 2. Full-window backdrop

A backdrop is an ordinary full-window element. `Dialog` does:

```rust
layer.push(el().key(scrim_key(&key))
    .absolute(0.0, 0.0).w_full().h_full()
    .fill(k.c.scrim)                 // black at 30% by default
    .token_motion(k.motion.overlay)
    .a11y_hidden());
layer.push(col().key(format!("{key}-layer"))
    .absolute(0.0, 0.0).w_full().h_full()
    .padding(16.0).center().child(panel));
```
(`rune-kit/src/overlays/dialog.rs:125-127`; `k.c.scrim` is `Color::BLACK.alpha(0.30)` in the neutral palette, `tokens/neutral.rs:65`.)

For a blur:

```rust
el().absolute(0.0, 0.0).w_full().h_full()
    .backdrop_blur(12.0)             // Gaussian sigma in points
    .fill(Color::BLACK.alpha(0.80))
```
`El::backdrop_blur(sigma)` blurs only Rune content already drawn **behind this element, inside its rounded corners/clip**, then paints the element’s fill over it (`el/backdrop.rs:128-155`). It is not `system_material` (OS behind-window blur). A small backdrop only blurs behind itself; use a full-window layer for a full-window blur.

**Critical gotcha:** a backdrop **sibling outside** an active modal is inert, so its `on_press` will not fire. All background input—presses, hover, pointer move, secondary press, drops, tooltips—is blocked outside the modal (`runtime/input/modal_focus_tests.rs:139-210`). Dialogs therefore implement backdrop dismissal through `.modal(true, close)`, not a handler on the scrim. If you need a press target on the backdrop, put it **inside** the modal:

```rust
el().key("backdrop").w_full().h_full()
    .on_background_press(|s: &mut Lightbox| s.open = false)
    .child(/* image + chrome painted above */)
```

`on_background_press` runs like `on_press` but does not promote the element to a button, does not take focus, and is not a Tab stop (`el/handlers.rs:50-62`). Presses do not bubble to parents, so content above the backdrop intercepts its own presses.

## 3. Blocking input and modal semantics

Signatures (`el/focus.rs`):

```rust
pub fn modal<S: 'static>(self, click_outside: bool, dismiss: impl Fn(&mut S) + 'static) -> Self
pub fn modal_tx<S: 'static>(self, click_outside: bool, dismiss: impl Fn(&mut S, &mut Tx) + 'static) -> Self
pub fn modal_trap(self) -> Self
pub fn on_escape<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self
pub fn modal_click_outside(self, enabled: bool) -> Self
pub fn modal_wheel_outside(self, enabled: bool) -> Self
pub fn modal_secondary_repost(self, repost: bool) -> Self
```

- `.modal(click_outside, dismiss)`: traps Tab/Shift-Tab inside, makes everything outside the modal inert to pointer, hover, focus, drops and accessibility, handles **unmodified Escape**, and restores the opener. `click_outside` controls whether a press outside the modal element dismisses; `dismiss` is also Escape’s callback.
- `.modal_tx(...)`: same, callback gets `&mut Tx` (close instantly, focus, scroll in the same commit).
- `.modal_trap()`: traps and makes the background inert, but **no Escape and no outside-click dismissal**. A `Dialog` with no `on_close`, or with `close_disabled(true)`, uses this (`dialog.rs:121-124`).
- `.modal_wheel_outside(true)`: a non-momentum wheel outside the modal closes it and forwards that wheel beneath **after it closes**; it does not scroll the background while open. Off by default; outside wheels are swallowed (`el/focus.rs:702-723`).
- `.modal_secondary_repost(...)`: whether an outside right-click is re-posted after dismissal; platform-dependent default (`focus.rs:725-753`).

Details verified:

- Background siblings mounted **before and after** the modal are inert; a popover anchored inside the modal stays live, one anchored to a background element is inert (`modal_focus_tests.rs:139-210`).
- Opening a modal cancels active drags/presses and clears hover (`runtime/input/modal_focus.rs:214-220`).
- `.modal_trap()` ignores Escape **without leaking it** to the root `on_key`; Tab stays trapped and closing via its own button restores focus (`modal_focus_tests.rs:325-370`).
- Nested modals: only the top layer traps; closing returns focus in stack order. Replacing one modal with another carries the original opener’s restore target forward (`modal_focus.rs:84-113`).

### Escape

- Topmost **modal** consumes Escape (step 8 of key routing, `crates/rune/README.md:360`).
- `El::on_escape` is for **non-modal** surfaces (popovers): topmost open surface, once per press, unmodified Escape only, not while an input method is composing; a surface behind a modal does not hear it (`el/focus.rs:687-696`).
- `App::on_key_capture` sees Escape before the modal and can intercept it (`app/options.rs:258-284`).
- To make Escape exit zoom before closing the lightbox, handle `on_key_preview` **inside** the modal and return `true` when zoomed; otherwise return `false` and let the modal dismiss. Previews run before modal Escape and can consume it.

## 4. Initial focus, focus restore, tab order

### Initial focus

The modal focus machine chooses, in order (`runtime/input/modal_focus.rs:239-252`):

1. the first `El::autofocus()` control inside the modal that can focus;
2. with `Cx::web_focus()`, the first text field;
3. otherwise the first Tab stop (`tab_order().first()`);
4. otherwise the **modal element itself**.

`El::autofocus()` signature: `pub fn autofocus(self) -> Self` (`el/focus.rs:562-568`). It is the HTML `autofocus` analogue, but only for a modal’s initial focus; it does not add a Tab stop by itself.

**macOS default:** Tab visits only text fields and lists unless `App::tab_visits_controls(true)` or `Cx::web_focus()` is set (`app/options.rs:244-254`; `runtime/cx.rs:610-618`). So a `Dialog` with only buttons may initially focus the panel itself, while under `web_focus` it focuses the header close button (first Tab stop). For a lightbox where the image viewport should receive arrows immediately, build a custom modal and put `.focusable(true).autofocus()` on the viewport.

### Restore

The opener’s focus path is recorded at open. When the top modal unmounts, focus returns to it, with a ring for keyboard-opened dialogs; pointer-opened menus return without a ring. The restore target is validated: if the opener is gone, disabled, or made inert, focus falls back to prior owned focus or nothing (`modal_focus.rs:102-108`, `228-233`; tests `modal_focus_tests.rs:18-70`). Nested modals restore in stack order. If the opener is in a virtualized list and unmounted, restore cannot find it—call `Tx::focus_when_shown(stable_key, true)` on a stable element instead.

### Tab order

```rust
pub fn focusable(self, enabled: bool) -> Self                  // el/focus.rs:202
pub fn keyword_only...                                          // (not a real name)
pub fn keyboard_focus_only(self) -> Self                       // 229
pub fn tab_index(self, order: i32) -> Self                     // 234
pub fn focus_group(self) -> Self                               // 245
pub fn focus_return(self, trigger: impl Into<String>) -> Self  // 531
```

- `tab_index`: positive overrides precede document order (0); negative values are pointer-only, skipped by Tab (`README.md:312-317`).
- `keyboard_focus_only`: reachable by Tab/modal initial focus/AT, but pointer clicks run `on_press` without focusing—good for close/next buttons.
- `focus_group`: arrow-key roving, Tab visits only the current/selected item. **Role matters:** `menu`, `listbox`, `list`, `tree` rove on Up/Down only; other groups also use Left/Right (`README.md:312-317`). A horizontal thumbnail strip with `role("list")` will not rove with Left/Right; use `role("tablist")` or custom `on_key`, or avoid `focus_group`.
- A focused `focus_group` consumes arrows, so a global slide-navigation handler will not see them while thumbnails are focused. Handle slides in `App::on_key_capture` or use distinct keys.
- `El::focus_return(trigger)` is the non-modal counterpart to modal restore: when the element unmounts, focus returns to the trigger (or its first focusable child) (`focus.rs:527-534`). `Popover` uses this; `Dialog` relies on the modal stack instead.

### Focus rings

```rust
pub fn focus_ring(self, width: f32, offset: f32, color: Color) -> Self       // focus.rs:571
pub fn focus_ring_radius(self, radius: f32) -> Self                          // 599
pub fn no_focus_ring(self) -> Self                                           // 653
pub fn focus_within_ring(self, width: f32, offset: f32, color: Color) -> Self // 607
pub fn focus_visible_within_ring(self, width: f32, offset: f32, color: Color) -> Self // 619
pub fn focus_fill(self, color: Color) -> Self                                // 351
pub fn focus_border(self, color: Color) -> Self                              // 373
```

Default ring: 3 pt, just outside the border box, following corner radii, **keyboard-only** (`:focus-visible`), in `Cx::focus_color`; text fields, focused links and menu/list rows draw none unless set. Set a view-wide ring with `Cx::focus_ring(width, offset, color)` (`runtime/cx.rs:568-574`). For a dark lightbox, set a bright per-element ring, e.g. `.focus_ring(2.0, 2.0, Color::WHITE)`; pointer clicks do not show it unless you use `focus_within_ring`/`focus_visible_within_ring`.

## 5. Keyboard events: who receives what

`KeyEvent` and modifiers (`crates/rune-edit/src/keys.rs:295-299`, `101-110`):

```rust
pub struct KeyEvent { pub key: Key, pub mods: Mods }
pub struct Mods { pub shift: bool, pub cmd: bool, pub alt: bool, pub ctrl: bool, pub logo: bool }
```

`cmd` is the primary shortcut modifier (⌘ on macOS, Ctrl elsewhere); `ctrl` is physical Control; `logo` is Super/Command. `Key::Command(char)` is Cmd/Ctrl + character, lowercased (`keys.rs:156-223`). `ev.is_command('f')` matches either form. Also useful: `Key::Escape`, `Left`, `Right`, `Up`, `Down`, `PageUp`, `PageDown`, `Home`, `End`, `Text(String)`, `Enter`, `Tab`; `Key` is `#[non_exhaustive]`.

Element-level:

```rust
pub fn on_key<S: 'static>(self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self
pub fn on_key_any(self, f: impl Fn(&KeyEvent, &mut Tx) -> bool + 'static) -> Self
pub fn on_key_preview<S: 'static>(self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self
```
(`el/focus.rs:143-199`)

- `on_key`: while this element **or a descendant has focus**; runs innermost first; skipped entirely while a text field has focus. Return `true` to consume.
- `on_key_preview`: capture phase, outermost first, runs even while a text field has focus; stops at an active modal or inert boundary; never on key-up.
- `on_key`/`on_key_preview` do **not** make an element focusable or a Tab stop.

Routing order (`README.md:342-379`): IME composition → `App::on_key_capture` → preview outward→inward → focused `on_key` inward→outward → default button → nothing focused (`AppSpec.on_key`) → field input/Escape surfaces → focus navigation (Escape modal, Tab, arrows) → text editor → window `on_key` again → selection copy keys → Page/Home/End scrolling. A modal is a boundary: background previews and handlers do not run.

Global handlers:

```rust
pub struct AppSpec<S> {
    pub on_key: Option<fn(&mut S, &KeyEvent, &mut Tx) -> bool>, // tooling.rs:45-48
    ...
}
pub fn on_key_capture(self, f: fn(&mut S, &KeyEvent, &mut Tx) -> bool) -> Self // app/options.rs:282
```

`AppSpec.on_key` receives keys the focused control passed on, or every key when nothing focused; `tx.focused()` tells which, `tx.focus_within(prefix)` scopes. `App::on_key_capture` hears every key first, including a modal’s Escape, unless IME is composing; guard typing with `tx.text_focused()`. For a lightbox, use `on_key_capture` for global Left/Right/Escape if focus may be anywhere, or `El::on_key` on the modal root if focus is guaranteed inside.

Also: `tx.key_repeat()`, `tx.by_keys()`, `tx.focus_visible()`, `tx.focused() -> Option<&str>`, `tx.text_focused() -> bool`, `tx.focus_within(key) -> bool` (`el/tx/keys.rs:65-103`).

## 6. Scroll lock

There is **no scroll-lock API** (no `scroll_lock`, no body `overflow: hidden` equivalent). Scroll is per `.scroll()` viewport (`README.md:543`). The modal is the lock:

- Everything outside the modal is inert, so wheel, drag, press and keyboard scrolling cannot reach background scroll views.
- Outside wheel is swallowed by default; `modal_wheel_outside(true)` closes the modal then scrolls beneath (`el/focus.rs:702-723`; `runtime/input/modal_wheel_tests.rs:19,233,270`).
- The background is still laid out and painted; programmatic `Tx::scroll_*` calls are not blocked. There is no scrollbar-hiding visual lock.

For a non-modal overlay, mark the page subtree `.inert()` yourself (`el/text/selection.rs:308-318`; `README.md:221-224`). Do not inert the backdrop you want to receive presses.

## 7. `Dialog`, `Popover`: what they actually give you

### `Dialog` (`rune-kit/src/overlays/dialog.rs`)

```rust
pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self
pub fn open(self, open: bool) -> Self
pub fn on_close<S: 'static>(self, f: impl Fn(&mut S) + Clone + 'static) -> Self
pub fn width(self, width: f32) -> Self       // default 480
pub fn fit(self) -> Self                     // content height instead of 368
pub fn click_outside(self, close: bool) -> Self
pub fn close_disabled(self, disabled: bool) -> Self
pub fn close_button(self, shown: bool) -> Self
pub fn build(self, k: &Kit, layer: &mut Vec<El>) // returns ()
```

Real snippet (`examples/kit-gallery/src/stories.rs:438-443`):

```rust
Dialog::new("dialog", "Dialog")
    .description("Description")
    .open(s.open)
    .on_close(|s: &mut App| s.open = false)
    .child(body_text(k, "Dialog body content."))
    .build(k, &mut layer);
```

- Modal by default: `.on_close` installs `.modal(true, f)`; without it the panel uses `.modal_trap()` and has no close button (`dialog.rs:80-86,121-124`).
- Scrim is `k.c.scrim`, full-window, `a11y_hidden`; panel is centered with 16 pt margin, max window height minus 16 (`dialog.rs:125-127`).
- Header/close button, title/description, role `dialog`, label and description are handled.
- `close_disabled(true)` keeps a disabled close button and turns dismissal off (**Escape and outside clicks ignored**).
- `click_outside(false)` still leaves Escape active when `on_close` is set.

Limits for a lightbox: fixed 480 width unless `.width`, 368 height unless `.fit`, standard header/padding/fill, no `on_close_tx`, no autofocus hook, no backdrop blur/custom backdrop, no `modal_wheel_outside`, no custom role, and it does not return a trigger. Build the lightbox shell from primitives.

### `Popover` (`rune-kit/src/overlays/overlay.rs`)

- **Not modal.** It sets `role("dialog")`, `.focus_return(anchor)`, an outside-press scrim and optional `on_escape`, but never `.modal` (`overlay.rs:388-390,423-438`). It blocks pointer below with the scrim, but Tab/focus can still reach the background.
- Escape is **off by default**: `Kit::popover_escape` defaults to `false` (`tokens/neutral.rs:143`; docs `tokens/kit.rs:383-386`), so `on_close` does not add `.on_escape` unless the kit enables it (`overlay.rs:423-425`).
- Opening autofocus is not automatic; set `Cx::focus_into_popovers()` so a keyboard-focused trigger moves focus into the popover (`runtime/cx.rs:657-662`).

For a lightbox, use `.modal` directly, not `Popover` as the shell.

## 8. Minimal correct lightbox shell

This is the shape that satisfies paint order, backdrop, input blocking, Escape, focus trap, initial focus and scroll lock:

```rust
fn view(s: &Lightbox, k: &Kit) -> El {
    let mut layer = Vec::new();
    if s.open {
        let backdrop = el().key("lb-backdrop")
            .absolute(0.0, 0.0).w_full().h_full()
            .backdrop_blur(12.0)
            .fill(Color::BLACK.alpha(0.86))
            // inside the modal, so it is live; press anywhere not covered closes
            .on_background_press(|s: &mut Lightbox| s.open = false);

        let content = col().key("lb")
            .absolute(0.0, 0.0).w_full().h_full()
            .role("dialog").label("Image viewer")
            .modal(false, |s: &mut Lightbox| s.open = false) // Escape closes; no "outside" since full-window
            .on_key_preview(|s: &mut Lightbox, ev, _| {
                if ev.key == Key::Escape && s.zoom > 1.0 { s.zoom = 1.0; return true; }
                false
            })
            .on_key(|s: &mut Lightbox, ev, tx| match ev.key {
                Key::Left  => { s.prev(tx); true }
                Key::Right => { s.next(tx); true }
                _ => false,
            })
            .child(backdrop)
            .child(image_area(s, k).focusable(true).autofocus()
                .focus_ring(2.0, 2.0, Color::WHITE))
            .child(chrome(s, k));
        layer.push(content.raise()); // or mount last; raise makes paint unambiguous
    }
    rune_kit::root(page(s, k), layer)
}
```

Why this works:

- `rune_kit::root` paints `layer` after the page; `.raise()` also guarantees it above later siblings.
- Full-window backdrop dims/blurs; `on_background_press` is inside the modal and live; image/chrome above it intercept presses.
- `.modal(false, close)` traps Tab, makes the page inert (scroll lock), and closes on Escape; outside press does nothing because the modal covers the window.
- `image_area(...).focusable(true).autofocus()` receives initial focus, so Left/Right can navigate immediately.
- `on_key_preview` gives “Escape exits zoom first”; otherwise the modal consumes Escape and closes.
- `on_key` on the modal root runs for focus on itself or any descendant (unless a text field has focus).
- If the lightbox is non-modal instead, set `.focus_return(trigger_key)` on its root, call `Tx::focus(trigger_key, true)` on close, and `.inert()` the page manually.

## 9. Limitations / best workarounds

| Missing or awkward | Workaround |
|---|---|
| No portal/teleport | Mount overlay `El`s in a root `Vec`; use `rune_kit::root`; use `.anchored(key,..)` to position relative to triggers |
| `.modal()` does not raise | Mount modal last or `.raise()`; don't put it inside clipping/opacity-group ancestors |
| Backdrop sibling outside modal is inert | Use `.modal(true, ..)` or put the backdrop/dismiss surface **inside** the modal |
| No scroll-lock API | Modal inert; for non-modal overlays `.inert()` the page and add a live scrim |
| No full-screen dialog; `Dialog` fixed 368/480 | Build a full-window `.modal` panel; use `Dialog` only for standard sheets |
| `Dialog` no `on_close_tx`, no autofocus, no backdrop blur, no custom role | Use `El::modal_tx`, `.autofocus()`, full-window backdrop with `backdrop_blur`, `role("dialog").label(...)` |
| `Dialog` initial focus can be the panel or close button | Custom modal with `.autofocus()` on the image viewport; ensure it is `.focusable(true)` |
| macOS default Tab skips buttons | `App::tab_visits_controls(true)` or `cx.web_focus()`; add `.focusable(true)`/`.keyboard_focus_only()` |
| `Popover` is not a focus trap and Escape is off by default | Use `.modal`; or enable `Kit::popover_escape` and `Cx::focus_into_popovers()` |
| `focus_group` horizontal strip only does Up/Down with role `list` | Use role `tablist` or custom `on_key`; beware arrows consumed before slide navigation |
| Arrow/Page keys conflict with focus groups/scroll | Handle in `on_key_capture` or `on_key_preview`; consume Page/Home/End if not scrolling |
| `on_key` skipped while a text field has focus | Use `on_key_preview` inside the modal or `on_key_capture` globally |
| Root `on_key_preview` does not run behind a modal | Register handlers inside the modal, or use `App::on_key_capture` |
| No RTL inversion of arrows/swipe/Tab order | `El::dir(Direction::Rtl)` mirrors layout, padding, horizontal scrolling and anchored `Left`/`Right`/`Start`/`End` (`el/direction.rs:1-16,207-214`; `Cx::anchor_placement` reports resolved side, `runtime/layout_read.rs:426-434`). Focus order stays tree order; invert slide/swipe direction yourself |
| Focus restore fails if opener unmounted | `Tx::focus_when_shown(stable_key, true)` after close; keep opener mounted |
| Toasts/portals mounted outside an open modal are inert | Mount them inside the modal or accept that they cannot be interacted with until it closes |

**Key source anchors:** modal/keys/focus APIs `crates/rune/src/el/focus.rs:143-199,527-753`; focus machine `runtime/input/modal_focus.rs`; tests `runtime/input/modal_focus_tests.rs:139-210,325-370`; key routing `crates/rune/README.md:312-379`; `Dialog` `crates/rune-kit/src/overlays/dialog.rs`; `Popover` `crates/rune-kit/src/overlays/overlay.rs:111-172,226-440`; root `crates/rune-kit/src/lib.rs:303`; real modals `examples/settings/src/main.rs:462-490`, `examples/launcher/src/main.rs:262-282`.