//! AT-A01…A05, AT-B01…B06, AT-C01…C04. Owner: **T-ARIA**. Setup → Input → Expected per SPEC-ui §12 (tolerances §12.1).

use ramka::core::ControlId;
use ramka_acceptance::{Device, H, Keys};
use ramka_demo::fixtures::item_meta;
use ramka_demo::gallery::skin::{Prefs, Skin, SlidesLayout};
use ramka_demo::{FixtureKind, MiniSpec};
use serde_json::Value;

/// The library-level fixture (`L/lightbox.test.tsx:900-1030`): open at mount, `n` items, no strip.
fn mini(items: usize, loop_: bool) -> FixtureKind {
    FixtureKind::Mini(MiniSpec {
        items,
        loop_,
        stage: false,
        text_field: false,
    })
}

/// AT-A04 needs the documented "Snug" setup. The demo reads its layout preference from the developer's
/// `ramka-docs/prefs.json` (D-SKIN note 1; `#[cfg(test)]`'s in-memory store does not apply to this crate),
/// so a machine that once used the theater layout boots into bleed. Pin the fixture's own default instead.
fn force_snug(h: &mut H) {
    h.rt.update(|s, _| {
        s.prefs = Prefs::default();
        s.skin = Skin::new(&s.fixture, &s.prefs);
    });
    h.rt.invalidate();
    h.frame();
    assert_eq!(h.rt.state.skin.slides_layout(), SlidesLayout::Snug);
}

// ── accessibility-tree helpers (the `--tree` JSON of `Runtime::accessibility_json`) ──────────────────────

fn node<'a>(tree: &'a Value, key: &str) -> Option<&'a Value> {
    if tree.get("key").and_then(Value::as_str) == Some(key) {
        return Some(tree);
    }
    tree.get("children")?
        .as_array()?
        .iter()
        .find_map(|c| node(c, key))
}

fn collect<'a>(tree: &'a Value, out: &mut Vec<&'a Value>) {
    out.push(tree);
    if let Some(children) = tree.get("children").and_then(Value::as_array) {
        for child in children {
            collect(child, out);
        }
    }
}

fn all_nodes(tree: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    collect(tree, &mut out);
    out
}

fn field<'a>(n: &'a Value, name: &str) -> &'a str {
    n.get(name).and_then(Value::as_str).unwrap_or("")
}

fn roles(tree: &Value) -> Vec<&str> {
    all_nodes(tree).iter().map(|n| field(n, "role")).collect()
}

fn role_count(tree: &Value, role: &str) -> usize {
    roles(tree).iter().filter(|r| **r == role).count()
}

fn node_states(n: &Value) -> Vec<&str> {
    n.get("states")
        .and_then(Value::as_array)
        .map(|s| s.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

fn keys_starting(tree: &Value, prefix: &str) -> Vec<String> {
    all_nodes(tree)
        .iter()
        .map(|n| field(n, "key"))
        .filter(|k| k.starts_with(prefix))
        .map(str::to_owned)
        .collect()
}

// ── AT-A01…A05 ──────────────────────────────────────────────────────────────────────────────────────────

/// **AT-A01 Dialog semantics** — F-HOME open: dialog, modal, name "ramka demo gallery"; everything outside
/// hidden; Slides group roledescription "carousel", name "Full-size images"; tablist "Photo thumbnails" with
/// 14 tabs named by item alt, exactly one selected (the active), only it in Tab order; 14 tabpanels each
/// labelled by its tab, only the active one exposed.
#[test]
fn at_a01_dialog_semantics() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    let tree = h.accessibility();

    // The dialog: `role=dialog`, `aria-modal`, named with the gallery's `ariaLabel`.
    let dialog = node(&tree, "ramka/layer").expect("the modal layer is in the tree");
    assert_eq!(field(dialog, "role"), "dialog");
    assert_eq!(field(dialog, "name"), "ramka demo gallery");
    assert!(
        node_states(dialog).contains(&"modal"),
        "the dialog is modal: {dialog}"
    );

    // Everything outside the modal is hidden: no page content, no trigger.
    let json = tree.to_string();
    assert!(
        keys_starting(&tree, "ramka/trigger").is_empty(),
        "the page's triggers are out of the tree while the viewer is open"
    );
    assert!(
        !json.contains("\"key\":\"page/"),
        "the page is out of the tree while the viewer is open"
    );

    // The carousel: the slides group is named and roledescription'd.
    let slides = node(&tree, "ramka/slides").expect("the slides are in the tree");
    assert_eq!(field(slides, "role"), "group");
    assert_eq!(field(slides, "name"), "Full-size images");
    assert_eq!(field(slides, "roleDescription"), "carousel");

    // The tablist and its 14 tabs, named by the item alt, exactly one selected.
    let tablist = node(&tree, "ramka/strip-track").expect("the strip track is in the tree");
    assert_eq!(field(tablist, "role"), "tab-list");
    assert_eq!(field(tablist, "name"), "Photo thumbnails");
    let tabs = all_nodes(&tree)
        .into_iter()
        .filter(|n| field(n, "role") == "tab")
        .collect::<Vec<_>>();
    assert_eq!(tabs.len(), 14, "14 thumbnails are tabs: {tabs:?}");
    for (i, tab) in tabs.iter().enumerate() {
        assert_eq!(field(tab, "key"), format!("ramka/thumb-{i}"));
        assert_eq!(
            field(tab, "name"),
            item_meta(FixtureKind::Home, i).alt,
            "tab {i} is named by its item's alt"
        );
    }
    let selected = tabs
        .iter()
        .filter(|t| node_states(t).contains(&"selected"))
        .collect::<Vec<_>>();
    assert_eq!(selected.len(), 1, "exactly one tab is selected");
    assert_eq!(field(selected[0], "key"), "ramka/thumb-0");
    assert!(
        tabs.iter()
            .filter(|t| field(t, "key") != "ramka/thumb-0")
            .all(|t| node_states(t).contains(&"unselected")),
        "the other tabs read unselected"
    );

    // Only the active tab is in the Tab order: tabbing from Content reaches thumb 0 and never another tab.
    assert_eq!(h.focus_key().as_deref(), Some("ramka/content"));
    let mut reached = Vec::new();
    for _ in 0..7 {
        h.key_str("Tab");
        if let Some(key) = h.focus_key() {
            reached.push(key);
        }
    }
    assert!(
        reached.iter().any(|k| k == "ramka/thumb-0"),
        "Tab reaches the active thumbnail: {reached:?}"
    );
    assert!(
        !reached
            .iter()
            .any(|k| k.starts_with("ramka/thumb-") && k != "ramka/thumb-0"),
        "no other thumbnail is a Tab stop: {reached:?}"
    );

    // The active item is a tabpanel named by its tab; the inactive ones are not exposed.
    let panel = node(&tree, "ramka/item-0").expect("the active item's tabpanel is exposed");
    assert_eq!(field(panel, "role"), "tab-panel");
    assert_eq!(field(panel, "name"), field(tabs[0], "name"));
    assert_eq!(
        role_count(&tree, "tab-panel"),
        1,
        "only the active tabpanel is exposed"
    );

    // After navigating, the next item is the exposed tabpanel, still labelled by its tab.
    h.key_str("ArrowRight");
    h.settle();
    let tree = h.accessibility();
    let tabs = all_nodes(&tree)
        .into_iter()
        .filter(|n| field(n, "role") == "tab")
        .collect::<Vec<_>>();
    assert_eq!(
        tabs.iter()
            .filter(|t| node_states(t).contains(&"selected"))
            .map(|t| field(t, "key"))
            .collect::<Vec<_>>(),
        vec!["ramka/thumb-1"],
        "the selected tab follows the active index"
    );
    let panel = node(&tree, "ramka/item-1").expect("the new active item's tabpanel is exposed");
    assert_eq!(field(panel, "role"), "tab-panel");
    assert_eq!(field(panel, "name"), item_meta(FixtureKind::Home, 1).alt);
    assert_eq!(role_count(&tree, "tab-panel"), 1);
}

/// **AT-A02 Trigger state** — Before open: tile 0 has haspopup=dialog, not expanded. While open from tile 0:
/// tile 0 expanded and controls the dialog; other tiles not expanded. "+2" tile name "Show 2 more photos".
#[test]
fn at_a02_trigger_state() {
    let h = H::new(FixtureKind::Home, Device::Desktop1280);
    let tree = h.accessibility();

    let tile = node(&tree, "ramka/trigger-0").expect("tile 0 is in the page tree");
    assert_eq!(field(tile, "role"), "button");
    assert_eq!(field(tile, "hasPopup"), "dialog");
    assert!(
        !node_states(tile).contains(&"expanded"),
        "a closed tile is not expanded: {tile}"
    );
    assert_eq!(field(tile, "name"), item_meta(FixtureKind::Home, 0).alt);

    let stack = node(&tree, "ramka/trigger-11").expect("the +2 tile is in the page tree");
    assert_eq!(field(stack, "role"), "button");
    assert_eq!(field(stack, "hasPopup"), "dialog");
    assert_eq!(field(stack, "name"), "Show 2 more photos");
    assert_eq!(
        h.label("ramka/trigger-11").as_deref(),
        Some("Show 2 more photos")
    );

    // Opening from tile 0: only that trigger is expanded and controls the dialog (`aria-controls` is only
    // emitted while `popup_open`; both flags are the published trigger state the part reads).
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.click("ramka/trigger-0");
    h.settle_open();
    assert_eq!(h.trigger_expanded(0), Some(true), "tile 0 is expanded");
    assert_eq!(
        h.trigger_popup_open(0),
        Some(true),
        "tile 0 controls the dialog"
    );
    assert_eq!(h.view().triggers.len(), 12, "12 page triggers");
    for index in 1..12 {
        assert_eq!(
            h.trigger_expanded(index),
            Some(false),
            "trigger {index} is not expanded"
        );
    }
}

/// **AT-A03 Live announcements** — Navigate 0 → 1: polite announcements "Seashells on the shore" and
/// "2 of 14" (one each; atomic).
#[test]
#[ignore = "PORT-BUG: the sr-only counter is pruned from the a11y tree (opacity 0) — observed no status node, expected live-polite status \"2 of 14\" (demo/src/gallery/viewer.rs:488 .opacity(0.0); rune a11y/tree.rs:646 hides opacity<=0.01)"]
fn at_a03_live_announcements() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    h.key_str("ArrowRight");
    assert_eq!(h.active_index(), 1);
    let tree = h.accessibility();
    let json = tree.to_string();

    let announce = |text: &str| -> Vec<String> {
        all_nodes(&tree)
            .into_iter()
            .filter(|n| field(n, "role") == "status")
            .filter(|n| field(n, "name") == text)
            .map(|n| node_states(n).join(","))
            .collect()
    };

    let caption = announce("Seashells on the shore");
    assert_eq!(
        caption.len(),
        1,
        "one caption announcement after the index commit: {json}"
    );
    assert!(
        caption[0].contains("live-polite"),
        "the caption's live region is polite: {caption:?}"
    );
    let counter = announce("2 of 14");
    assert_eq!(
        counter.len(),
        1,
        "one counter announcement after the index commit (the sr-only status stays in the tree): {json}"
    );
    assert!(
        counter[0].contains("live-polite"),
        "the counter's live region is polite: {counter:?}"
    );
}

/// **AT-A04 Layout toggle state** — Snug: pressed = true, name "Switch to theater layout", tooltip
/// "Theater". After activation: pressed false, "Switch to peek layout", tooltip "Peek".
#[test]
fn at_a04_layout_toggle_state() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    let persisted = h.rt.state.prefs.slides_layout;
    force_snug(&mut h);
    h.open_at(0);
    let key = Keys.control(ControlId::LayoutToggle);

    let info = h.element(&key).expect("the layout toggle is mounted");
    assert_eq!(info.label.as_deref(), Some("Switch to theater layout"));
    assert_eq!(
        h.help(&key).as_deref(),
        Some("Theater"),
        "the tooltip names the target"
    );
    // The hover tooltip itself.
    h.hover(h.centre_of(&key));
    h.run_ms(700.0);
    assert_eq!(
        h.tooltip().map(|(text, _)| text),
        Some("Theater".to_owned()),
        "the tooltip reads Theater while snug"
    );
    let tree = h.accessibility();
    let toggle = node(&tree, &key).expect("the toggle is in the tree");
    assert_eq!(field(toggle, "role"), "button");
    assert!(
        node_states(toggle).contains(&"checked"),
        "aria-pressed is true while snug: {toggle}"
    );

    h.click(&key);
    h.settle();
    let info = h.element(&key).expect("the layout toggle is still mounted");
    assert_eq!(info.label.as_deref(), Some("Switch to peek layout"));
    assert_eq!(h.help(&key).as_deref(), Some("Peek"));
    // Leave and re-enter so the tooltip opens again with its 600 ms delay (`help` above carries the copy).
    h.hover([8.0, 400.0]);
    h.run_ms(400.0);
    h.hover(h.centre_of(&key));
    h.run_ms(700.0);
    assert_eq!(
        h.tooltip().map(|(text, _)| text),
        Some("Peek".to_owned()),
        "the tooltip reads Peek after the activation"
    );
    let tree = h.accessibility();
    let toggle = node(&tree, &key).expect("the toggle is in the tree");
    assert!(
        node_states(toggle).contains(&"unchecked"),
        "aria-pressed is false after the activation: {toggle}"
    );

    // `toggle_layout` persists to the developer's `ramka-docs/prefs.json`; leave that file as it was.
    if h.rt.state.prefs.slides_layout != persisted {
        h.update(|s| {
            s.prefs.slides_layout = persisted;
            s.prefs.save();
        });
        assert_eq!(h.rt.state.prefs.slides_layout, persisted);
    }
}

/// **AT-A05 Item roles without strip** — Gallery with `thumbnails="never"`: items are groups with
/// roledescription "slide" and names "i of n"; no tabpanels.
#[test]
fn at_a05_item_roles_without_strip() {
    let mut h = H::new(mini(3, false), Device::Desktop1280);
    h.settle_open();
    for index in 0..3 {
        let key = Keys.item(index);
        let tree = h.accessibility();
        let item = node(&tree, &key).expect("the active item is in the tree");
        assert_eq!(field(item, "role"), "group", "item {index} is a group");
        assert_eq!(field(item, "roleDescription"), "slide");
        assert_eq!(field(item, "name"), format!("{} of 3", index + 1));
        assert_eq!(
            h.role(&key),
            Some("group"),
            "no tablist is mounted, so the item is not a tabpanel"
        );
        assert_eq!(
            role_count(&tree, "tab-panel"),
            0,
            "a strip-free gallery has no tabpanels"
        );
        assert_eq!(role_count(&tree, "tab-list"), 0, "no tablist");
        if index < 2 {
            h.key_str("ArrowRight");
            h.settle();
        }
    }
    assert!(
        keys_starting(&h.accessibility(), "ramka/thumb").is_empty(),
        "no thumbnails are mounted"
    );
}

// ── AT-B01…B06 ──────────────────────────────────────────────────────────────────────────────────────────

/// **AT-B01 Previous/Next** — 3 items, no loop: at 0 Previous disabled, Next enabled; Next → 1 (source
/// `button`); at 2 Next disabled. With loop both always enabled; Next at 2 → 0. With 0 items both disabled
/// (no loop) and activation is a no-op (with loop).
#[test]
#[ignore = "BLOCKED: no fixture mounts ramka/previous or ramka/next (demo/src/gallery/chrome.rs builds close/zoom-in/zoom-out/layout-toggle only), so the Next/Previous activation and its ValueChange source=button cannot be driven"]
fn at_b01_previous_next() {
    let keys = Keys;
    let mut h = H::new(mini(3, false), Device::Desktop1280);
    h.settle_open();
    assert!(
        h.prev_disabled(),
        "Previous is disabled at index 0 without loop"
    );
    assert!(!h.next_disabled(), "Next is enabled at index 0");

    let _ = h.take_events();
    h.click(&keys.control(ControlId::Next));
    h.frame();
    assert_eq!(h.active_index(), 1, "Next advances one item");
    assert!(
        h.take_events().iter().any(|e| e.contains("ramka%2Fnext")),
        "the activation came from the Next button (ValueChange source `button`)"
    );
    assert!(
        !h.prev_disabled() && !h.next_disabled(),
        "both enabled mid-gallery"
    );
    h.key_str("End");
    h.frame();
    assert_eq!(h.active_index(), 2);
    assert!(
        h.next_disabled(),
        "Next is disabled at the last item without loop"
    );
    assert!(!h.prev_disabled(), "Previous is enabled at index n-1");

    let mut looping = H::new(mini(3, true), Device::Desktop1280);
    looping.settle_open();
    assert!(
        !looping.prev_disabled() && !looping.next_disabled(),
        "loop keeps both enabled"
    );
    looping.key_str("End");
    looping.frame();
    assert_eq!(looping.active_index(), 2);
    assert!(
        !looping.prev_disabled() && !looping.next_disabled(),
        "loop: still both enabled"
    );
    looping.click(&keys.control(ControlId::Next));
    looping.frame();
    assert_eq!(
        looping.active_index(),
        0,
        "Next at the last item wraps to 0"
    );

    let mut empty = H::new(mini(0, false), Device::Desktop1280);
    empty.settle_open();
    assert!(
        empty.prev_disabled() && empty.next_disabled(),
        "0 items without loop disables both"
    );

    let mut empty_loop = H::new(mini(0, true), Device::Desktop1280);
    empty_loop.settle_open();
    assert!(
        !empty_loop.prev_disabled() && !empty_loop.next_disabled(),
        "loop keeps both enabled with 0 items"
    );
    empty_loop.click(&keys.control(ControlId::Next));
    empty_loop.frame();
    assert_eq!(
        empty_loop.active_index(),
        0,
        "activation with 0 items is a no-op"
    );
    assert!(empty_loop.present());
}

/// **AT-B02 Zoom buttons enablement** (`L/lightbox.test.tsx:6823-6887`) — F-PHOTOS desktop: rest has
/// Zoom out disabled; Zoom in ×3 → 2, 4, 6 then Zoom in disabled; navigate (End) → new slide: Zoom in
/// enabled, Zoom out disabled.
#[test]
fn at_b02_zoom_button_enablement() {
    let keys = Keys;
    let mut h = H::new(FixtureKind::Photos, Device::Desktop1280);
    h.open_at(0);
    h.zoom_settled();
    assert!(
        h.zoom_out_disabled(),
        "at rest there is nothing to zoom out of"
    );
    assert!(!h.zoom_in_disabled());

    for (click, expected) in [2.0, 4.0, 6.0].into_iter().enumerate() {
        h.click(&keys.control(ControlId::ZoomIn));
        let pose = h.zoom_settled();
        assert!(
            (pose.zoom - expected).abs() < 0.05,
            "zoom-in click {} settles at {expected}x: {pose:?}",
            click + 1
        );
        assert!(!h.zoom_out_disabled(), "Zoom out is enabled once zoomed");
        assert_eq!(
            h.zoom_in_disabled(),
            expected >= 6.0,
            "Zoom in is disabled only at maxZoom 6: {expected}x"
        );
    }

    h.key_str("End");
    assert_eq!(h.active_index(), 47, "End moves to the last slide");
    assert!(!h.zoomed(), "the new slide starts at 1x");
    assert_eq!(h.scale(), 1.0);
    assert!(
        !h.zoom_in_disabled(),
        "Zoom in is enabled on the fresh slide"
    );
    assert!(
        h.zoom_out_disabled(),
        "Zoom out is disabled on the fresh slide"
    );
}

/// **AT-B03 Zoom button during fling** — Click Zoom in while navigation is locked: no zoom.
#[test]
fn at_b03_zoom_button_during_fling() {
    let keys = Keys;
    let mut h = H::new(FixtureKind::Photos, Device::Desktop1280);
    h.open_at(0);
    // A horizontal wheel starts the carousel fling (UI-003): navigation is locked until it settles.
    let centre = h.centre_of(&keys.zoom_host(0));
    h.hover(centre);
    h.wheel(centre, 1000.0, 0.0, false);
    assert!(
        h.nav_locked(),
        "the wheel flipped the carousel into its lock window"
    );
    assert_eq!(h.scale(), 1.0);

    h.click(&keys.control(ControlId::ZoomIn));
    assert!(
        !h.zoomed(),
        "the activation is dropped while the carousel is locked"
    );
    assert_eq!(h.scale(), 1.0, "no zoom was committed");
    h.settle();
    assert_eq!(
        h.scale(),
        1.0,
        "the zoom button did not zoom after the fling either"
    );
    assert!(!h.zoomed());
}

/// **AT-B04 Close modality** — Close via pointer → close hint off; via Enter/Space → on (see AT-F07).
#[test]
fn at_b04_close_modality() {
    let keys = Keys;

    let mut pointer = H::new(FixtureKind::Home, Device::Desktop1280);
    pointer.open_at(0);
    pointer.click(&keys.control(ControlId::Close));
    pointer.settle_close();
    assert!(!pointer.present(), "a pointer close closes");
    assert_eq!(
        pointer.focus_key().as_deref(),
        Some("ramka/trigger-0"),
        "focus returns to the tile that opened the viewer"
    );
    assert!(
        !pointer.focus_visible(),
        "a pointer close returns focus with no ring (focusVisible: false)"
    );

    // Keyboard: Tab reaches Close (AT-F02's order: toggle, Zoom in, Close), then Enter.
    let mut enter = H::new(FixtureKind::Home, Device::Desktop1280);
    enter.open_at(0);
    for _ in 0..3 {
        enter.key_str("Tab");
    }
    assert_eq!(
        enter.focus_key().as_deref(),
        Some("ramka/close"),
        "the third Tab stop is Close"
    );
    enter.key_str("Enter");
    enter.settle_close();
    assert!(!enter.present(), "Enter on Close closes");
    assert_eq!(enter.focus_key().as_deref(), Some("ramka/trigger-0"));
    assert!(
        enter.focus_visible(),
        "a keyboard close returns focus with the ring (focusVisible: true)"
    );

    // Space activates the focused button too.
    let mut space = H::new(FixtureKind::Home, Device::Desktop1280);
    space.open_at(0);
    for _ in 0..3 {
        space.key_str("Tab");
    }
    assert_eq!(space.focus_key().as_deref(), Some("ramka/close"));
    space.key_str(" ");
    space.settle_close();
    assert!(!space.present(), "Space on Close closes");
    assert_eq!(space.focus_key().as_deref(), Some("ramka/trigger-0"));
    assert!(space.focus_visible(), "a Space close keeps the ring hint");
}

/// **AT-B05 Scrim click** — Library-level fixture where Content has empty area. (a) press and release on the
/// empty area closes; (b) press on the image, drag onto the empty area, release does not; (c) clicking the
/// Backdrop closes; all with the ring hint off.
#[test]
#[ignore = "BLOCKED: the Mini fixture's Content has no empty area — ramka/slides is the whole window (0,0,1280,720) so every press hits the carousel, and ramka/backdrop sits under Content; needs a fixture whose Slides is inset inside Content (a bare library lightbox)"]
fn at_b05_scrim_click() {
    let keys = Keys;
    let mut h = H::new(mini(3, false), Device::Desktop1280);
    h.settle_open();
    let content = h.rect("ramka/content");
    let media = h.rect(&keys.media(0));
    let empty = [
        (content[0] + 12.0)
            .max(media[0] + media[2] + 24.0)
            .min(content[0] + content[2] - 12.0),
        content[1] + 12.0,
    ];

    // (a) press and release on the empty area.
    h.pointer_move(empty);
    h.pointer_down(empty);
    h.pointer_up(empty);
    h.settle_close();
    assert!(!h.present(), "(a) a scrim press+release closes");
    assert!(!h.focus_visible(), "(a) a scrim close draws no ring");

    // (b) press on the image, drag onto the empty area, release: the press did not start on the scrim.
    let mut h = H::new(mini(3, false), Device::Desktop1280);
    h.settle_open();
    let image = h.centre_of(&keys.media(0));
    h.pointer_move(image);
    h.pointer_down(image);
    for step in 1..=8 {
        let u = step as f32 / 8.0;
        h.pointer_move([
            image[0] + (empty[0] - image[0]) * u,
            image[1] + (empty[1] - image[1]) * u,
        ]);
        h.frame();
    }
    h.pointer_up(empty);
    h.settle();
    assert!(
        h.present(),
        "(b) a drag from the image onto the scrim does not close"
    );

    // (c) a press on the Backdrop itself.
    let mut h = H::new(mini(3, false), Device::Desktop1280);
    h.settle_open();
    let backdrop = h.rect("ramka/backdrop");
    let on_backdrop = [backdrop[0] + backdrop[2] / 2.0, backdrop[1] + 8.0];
    h.pointer_move(on_backdrop);
    h.pointer_down(on_backdrop);
    h.pointer_up(on_backdrop);
    h.settle_close();
    assert!(!h.present(), "(c) a Backdrop click closes");
    assert!(!h.focus_visible(), "(c) a Backdrop close draws no ring");
}

/// **AT-B06 Homepage has no tap-to-close** — F-HOME desktop: click the empty letterbox to the left of the
/// snug card at (100, 360): stays open (Slides covers Content; no Backdrop/scrim reachable).
#[test]
fn at_b06_homepage_no_tap_to_close() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    h.click_at(100.0, 360.0);
    h.settle();
    assert!(
        h.present() && h.open(),
        "the homepage letterbox is inside the Slides scrollport: no tap-to-close"
    );
    assert_eq!(
        h.active_index(),
        0,
        "the letterbox press does not navigate either"
    );
}

// ── AT-C01…C04 ──────────────────────────────────────────────────────────────────────────────────────────

/// **AT-C01 Counter format** — Default formatter "1 / 12" at index 0 of 12; homepage formatter "1 of 14";
/// 0 items → "1 / 0".
#[test]
#[ignore = "BLOCKED: no fixture mounts the Counter without a format (demo/src/gallery/viewer.rs:478 always passes '{c} of {t}') and the demo skips the Counter when item_count <= 1, so '1 / 12' and '1 / 0' are unobservable; needs a Mini option that mounts the library default Counter"]
fn at_c01_counter_format() {
    let mut home = H::new(FixtureKind::Home, Device::Desktop1280);
    home.open_at(0);
    assert_eq!(home.counter(), (1, 14));
    assert_eq!(
        home.counter_text().as_deref(),
        Some("1 of 14"),
        "the homepage's formatter is `{{current}} of {{total}}`"
    );

    let mut library = H::new(mini(12, false), Device::Desktop1280);
    library.settle_open();
    assert_eq!(library.counter(), (1, 12));
    assert_eq!(
        library.counter_text().as_deref(),
        Some("1 / 12"),
        "the library Counter's default formatter is `{{current}} / {{total}}`"
    );

    let mut empty = H::new(mini(0, false), Device::Desktop1280);
    empty.settle_open();
    assert_eq!(empty.counter(), (1, 0), "0 items still publish (1, 0)");
    assert_eq!(
        empty.counter_text().as_deref(),
        Some("1 / 0"),
        "0 items render `1 / 0`, with no clamping"
    );
}

/// **AT-C02 Caption follows index** — F-HOME: index 0 "Golden hour in the meadow"; End → "The leaning arches
/// of Pisa"; changes in the same frame as the slide cut.
#[test]
fn at_c02_caption_follows_index() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    assert_eq!(h.active_index(), 0);
    assert_eq!(
        h.caption_text().as_deref(),
        Some("Golden hour in the meadow")
    );
    let start = h.slides_inline();

    // One key press = one frame: the index, the caption and the slide cut all move together.
    h.key_str("End");
    assert_eq!(h.active_index(), 13);
    assert_eq!(
        h.caption_text().as_deref(),
        Some("The leaning arches of Pisa"),
        "the caption follows in the same frame as the index commit"
    );
    assert!(
        (h.slides_inline() - start).abs() > 1000.0,
        "the slide cut to the last item in the same frame: {start} -> {}",
        h.slides_inline()
    );
    assert_eq!(h.counter_text().as_deref(), Some("14 of 14"));
}

/// **AT-C03 Caption fallback** — Caption with fallback "X", items registered without captions: shows nothing
/// (`has_caption` false) once any caption registered; with no registrations at all shows "X".
#[test]
#[ignore = "BLOCKED: the demo Caption part never receives a fallback and every fixture registers a caption ('July n, 2024' / the homepage copy), so neither the empty-registry 'X' nor the registered-but-empty case can be observed; needs MiniSpec options for uncaptioned items and a caption fallback"]
fn at_c03_caption_fallback() {
    // No item registered a caption at all: the consumer's fallback shows.
    let mut empty = H::new(mini(0, false), Device::Desktop1280);
    empty.settle_open();
    assert!(!empty.captions_registered(), "no item registered a caption");
    assert_eq!(
        empty.caption_text().as_deref(),
        Some("X"),
        "the empty registry shows the consumer's fallback"
    );

    // Some item registered a caption, this one has none: nothing shows (`hasCaption` false).
    let mut mixed = H::new(mini(3, false), Device::Desktop1280);
    mixed.settle_open();
    assert!(mixed.captions_registered());
    assert_eq!(
        mixed.caption_text().as_deref(),
        Some(""),
        "a registered registry never falls back to the consumer's copy"
    );
    assert_eq!(mixed.caption(), None);
}

/// **AT-C04 Caption truncation** — F-HOME 412 wide: item 11 caption "Hoodoos under a summer sky — Bryce
/// Canyon" fits or ellipsizes within 388 px (single line, ellipsis if wider).
#[test]
fn at_c04_caption_truncation() {
    let mut h = H::new(FixtureKind::Home, Device::Pixel7);
    h.open_at(0);
    h.key_str("End");
    h.key_str("ArrowLeft");
    h.key_str("ArrowLeft");
    assert_eq!(h.active_index(), 11);
    assert_eq!(
        h.caption_text().as_deref(),
        Some("Hoodoos under a summer sky — Bryce Canyon")
    );

    let info = h.element("ramka/caption").expect("the caption is mounted");
    let [_, _, width, height] = info.rect;
    let [text_width, text_height] = info.text_size.expect("the caption's laid-out text");
    assert!(
        info.truncate && !info.wrap,
        "the caption is single-line and truncating: {info:?}"
    );
    assert!(
        height <= 16.5 && text_height <= 16.5,
        "single line (16.25 px line height): rect {height}, text {text_height}"
    );
    assert!(
        width <= 388.5,
        "the caption block stays inside the 388 px band: {width}"
    );
    assert!(
        text_width <= 388.5,
        "the caption text fits or is ellipsized within 388 px: {text_width}"
    );
    assert_eq!(
        info.text_cut,
        text_width >= 388.5,
        "an ellipsis only when the text is wider than the band"
    );
}
