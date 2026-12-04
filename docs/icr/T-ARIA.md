# ICR — T-ARIA (ARIA, buttons and dismissal, counter and caption)

Owner: **T-ARIA**. File: `tests/acceptance/tests/at/aria_buttons.rs` (AT-A01…A05, AT-B01…B06, AT-C01…C04).
Status: 10 passing, 1 PORT-BUG, 4 BLOCKED, plus one fixture-hermeticity note. Each request below is written so
the test is ready to run once the missing piece lands.

---

## 1. PORT-BUG (AT-A03): the sr-only counter is pruned from the accessibility tree

- File/symbol: `demo/src/gallery/viewer.rs` (counter style: `.size(1.0, 1.0).clip_soft(0.0).opacity(0.0)`).
- Why: UI-618 keeps the counter as a *visually* hidden live region (`sr-only`: 1 px, clipped, **not**
  `opacity: 0`). The demo adds `.opacity(0.0)`, and Rune's accessibility walk drops nodes with
  `vis.opacity <= 0.01` (`rune a11y/tree.rs:646`), so the counter's `role=status` node never reaches the AX
  tree. AT-A03 expects polite announcements "Seashells on the shore" and "2 of 14"; observed: the caption is
  a `live-polite` `status`, the counter is absent.
- Fix: drop `.opacity(0.0)` (the 1 px size + `clip_soft(0.0)` already hide it visually), as the reference's
  `sr-only` class does. Affected: D-VIEWER, T-ARIA (AT-A03).

---

## 2. BLOCKED (AT-B01): no fixture mounts `ramka/previous` / `ramka/next`

`demo/src/gallery/chrome.rs` builds Close, ZoomIn, ZoomOut and the layout toggle only (the docs chrome has no
prev/next, matching the reference page). `ViewState.controls` publishes the disabled flags, so the enablement
half is readable, but the spec's "Next → 1 (source `button`)", the loop wrap and the 0-item no-op all need the
parts mounted. Also: `LightboxEvent::ValueChange.source` is `pub(crate)` (`crates/ramka/src/state.rs`; see
`docs/icr/T-HARNESS.md` §1), so `NavSource::Button` is not observable even with the buttons.
Needed: a library-level fixture (`Mini`) that mounts `parts::previous`/`parts::next` (and the harness's
event drain, for the source).

## 3. BLOCKED (AT-B05): the Mini fixture's Content has no empty area

With `Mini`, `ramka/slides` is the whole window (`0, 0, 1280, 720`), so `ramka_core::arbiter::hit_target`
(`arbiter.rs:88-151`) reports `hit.slides` for every point inside Content and never `content_self`: a press on
the "empty" letterbox reaches the carousel, not the scrim. The `ramka/backdrop` is a full-window sibling
painted under Content, so it is unreachable too. (The homepage's AT-B06 "no tap-to-close" depends on the same
geometry and passes.)
Needed: a fixture whose Slides box is inset inside Content (a bare library lightbox, as in the reference's
`TestLightbox`), so the scrim and the Backdrop can be pressed.

## 4. BLOCKED (AT-C01): the library Counter's default format is never mounted

`demo/src/gallery/viewer.rs:478` always passes `.format(|c, t| format!("{c} of {t}"))`, and the demo skips the
Counter entirely when `item_count <= 1` (reference parity, `D/_components/lightbox-chrome.tsx:609-615`). The
spec's "Default formatter: '1 / 12'" and "0 items → '1 / 0'" are library-level Counter cases (observed on
`Mini(12)`: "1 of 12"). Needed: a `MiniSpec` option (or a second library fixture) that mounts the Counter with
no formatter and with 0/1 items.

## 5. BLOCKED (AT-C03): no caption fallback and no uncaptioned fixture

Every fixture registers a caption (`item_meta` always fills one: "July n, 2024" / the homepage copy) and the
demo's `parts::caption` never receives `.fallback(..)`. Neither "registry empty → fallback 'X'" nor
"registered but the active item has none → nothing (`has_caption` false)" can be produced.
Needed: `MiniSpec` options for uncaptioned items and a consumer caption fallback.

---

## Note: fixture boot is not hermetic — the demo reads the developer's real prefs

`FixtureKind` fixtures boot through `ramka_demo::init`, whose `Prefs::load()` reads
`<config>/ramka-docs/prefs.json` (`demo/src/gallery/skin.rs`, argument "theater layout"). `#[cfg(test)]`'s
in-memory store does not apply here: `ramka-demo` is a normal dependency of this test crate, so a developer
who ever used the theater layout makes every fixture boot *bleed*, and all snug geometry/ARN assertions
(AT-A04 here; AT-H01/H04/H11 elsewhere) fall over.
AT-A04 pins the setup itself (`force_snug`: `Prefs::default()` + `Skin::new`, no write) and restores the
persisted value after the toggle's own `prefs.save()`. Proposed fix (harness side): an `H` knob that installs
an in-memory `Prefs`/`Skin` before boot (e.g. `H::new_with_prefs`), so every suite is deterministic.
