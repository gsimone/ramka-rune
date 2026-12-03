//! Spike S9 web build and raw DOM listeners (PLAN §5.2). Owner: **W0-SPIKES**. Verdict → docs/SPIKES.md.
//!
//! Questions: does `scripts/web.sh` build and serve; WebGPU + WebGL2 fallback; can `web-sys` listeners on
//! the canvas read raw PointerEvents (pointerType, pointerId, timeStamp, coalesced events, gesture
//! events) without breaking Rune input? The browser part was run by hand (results in docs/SPIKES.md);
//! the headless test checks the repo-side recipe.

use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

#[test]
fn s9_web_script_wraps_rune_web_build_and_copies_assets() {
    let script = std::fs::read_to_string(repo().join("scripts/web.sh")).expect("scripts/web.sh");
    assert!(
        script.contains("web-build.sh\" ramka-demo --out target/web"),
        "builds the demo cdylib into target/web"
    );
    assert!(
        script.contains("cp -R demo/assets/. target/web/assets/"),
        "copies the photos (web-build.sh does not)"
    );
    let demo = std::fs::read_to_string(repo().join("demo/Cargo.toml")).expect("demo/Cargo.toml");
    // WebGL2 is a cargo feature, off by default: a default build is WebGPU-only.
    assert!(demo.contains("webgl = [\"rune/webgl\"]"));
    assert!(demo.contains("crate-type = [\"cdylib\", \"rlib\"]"));
    let ramka = std::fs::read_to_string(repo().join("crates/ramka/Cargo.toml"))
        .expect("crates/ramka/Cargo.toml");
    // The raw-input tap needs these web-sys features; all present on the frozen manifest.
    for f in [
        "\"PointerEvent\"",
        "\"WheelEvent\"",
        "\"TouchEvent\"",
        "\"AddEventListenerOptions\"",
        "\"HtmlCanvasElement\"",
        "\"Performance\"",
    ] {
        assert!(ramka.contains(f), "crates/ramka web-sys feature {f}");
    }
}

/// Manual procedure (done on 2026-12-03, Chrome 157 / macOS, results in docs/SPIKES.md S9):
/// 1. `scripts/web.sh`; `python3 -m http.server 8765 -d target/web`; open http://127.0.0.1:8765/.
/// 2. In the console: `navigator.gpu`, the canvas (`canvas[data-rune-canvas]`) and `#status` (removed on
///    boot).
/// 3. Add passive listeners on the canvas for pointer*/touch*/wheel/gesture*/key*; record
///    `pointerType, pointerId, timeStamp, isTrusted, defaultPrevented, getCoalescedEvents().length`.
/// 4. Click, wheel-scroll, press Control, Ctrl+click; check our listener sees trusted events with all
///    fields, and that Rune's own listeners still ran (`defaultPrevented` set by Rune on pointerdown,
///    wheel, keydown).
/// 5. Touch / Safari gesture events need a touch device / Safari: not available (DECISIONS.md).
#[test]
#[ignore = "manual: needs a browser (docs/SPIKES.md S9 procedure)"]
fn s9_browser_raw_listener_manual() {
    assert!(repo().join("scripts/web.sh").exists());
}
