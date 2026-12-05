//! Debug trace hook (L-COMPARE): one JSONL record per polled frame in the shared trace schema (PLAN §7.4,
//! field names = `tools/live/sampler.js`), so `tools/live/compare.mjs` can diff the port against ramka.dev.
//! Owner: **L-COMPARE**.
//!
//! - Native: [`enable`] then [`drain`] (the headless replay, `demo/examples/replay.rs`).
//! - Wasm: `ramka_trace_start()` / `ramka_trace()` (drains JSONL) / `ramka_probe()` (hit geometry for the
//!   web runner, `tools/live/run-rune-web.mjs`).
//!
//! Every record carries `now` (lightbox clock, ms) and on wasm `perf` (`performance.now()` at the poll), which
//! the runners map onto the recordings' `t` (ms since the first input event).

use std::cell::RefCell;
use std::fmt::Write as _;

use ramka::core::{ControlId, FlightFrame, FlightImage, MorphPhase, Rect};
use ramka::keys;
use rune::Tx;

use crate::app::DemoApp;

/// The `md` breakpoint (`chrome.rs`/`viewer.rs`).
const MD: f64 = 768.0;

#[derive(Default)]
struct Buf {
    on: bool,
    lines: Vec<String>,
    probe: String,
    /// The host waker: starting a web trace wakes the host so polling (one record per frame) starts before the
    /// first input instead of at the first event that wakes Rune.
    waker: Option<rune::Waker>,
    /// A page scroll the web runner asked for (`ramka_scroll_page`), applied at the next poll.
    scroll_page: Option<f32>,
}

thread_local! {
    static BUF: RefCell<Buf> = RefCell::new(Buf::default());
}

/// Start collecting (clears what was collected).
pub fn enable() {
    BUF.with(|b| {
        let mut b = b.borrow_mut();
        b.on = true;
        b.lines.clear();
    });
}

/// Remember the host waker (`app::setup`).
pub fn set_waker(waker: rune::Waker) {
    BUF.with(|b| b.borrow_mut().waker = Some(waker));
}

/// Wake the host (the next poll records a frame and keeps polling while tracing).
pub fn wake() {
    if let Some(w) = BUF.with(|b| b.borrow().waker.clone()) {
        w();
    }
}

/// Scroll the page instantly to `y` at the next poll (the web runner's `scroll_page` setup and Playwright's
/// scroll-into-view before a click).
pub fn request_page_scroll(y: f32) {
    BUF.with(|b| b.borrow_mut().scroll_page = Some(y));
    wake();
}

/// Take the collected JSONL records.
pub fn drain() -> Vec<String> {
    BUF.with(|b| std::mem::take(&mut b.borrow_mut().lines))
}

/// The latest hit-geometry probe (JSON).
pub fn probe() -> String {
    BUF.with(|b| b.borrow().probe.clone())
}

/// Called by `app::poll` after the lightbox and the skin polled: append this frame's record when enabled and
/// refresh the probe.
pub fn on_poll(s: &DemoApp, _now_s: f64, tx: &mut Tx) {
    if let Some(y) = BUF.with(|b| b.borrow_mut().scroll_page.take()) {
        tx.scroll_to_instant(ramka::keys::page(), 0.0, y);
        tx.wake_after(std::time::Duration::ZERO);
    }
    let on = BUF.with(|b| {
        let mut b = b.borrow_mut();
        if b.on {
            let rec = trace_record(s, s.lb.now_ms(), tx);
            b.lines.push(rec);
        }
        b.probe = probe_json(s, tx);
        b.on
    });
    // Web: keep polling every frame while tracing (no visual change claimed), so the trace also sees changes
    // Rune would not poll for (a focus return after the close ghost). Headless runs poll every `frame(dt)`
    // already; an extra wake there would add polls inside a frame and change the frame-stepped physics.
    #[cfg(target_arch = "wasm32")]
    if on {
        tx.wake_after(std::time::Duration::ZERO);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (on, &tx);
}

#[cfg(target_arch = "wasm32")]
fn perf_now() -> Option<f64> {
    web_sys::window()
        .and_then(|w| w.performance())
        .map(|p| p.now())
}

#[cfg(not(target_arch = "wasm32"))]
fn perf_now() -> Option<f64> {
    None
}

struct Obj(String);

impl Obj {
    fn new() -> Self {
        Obj(String::from("{"))
    }
    fn key(&mut self, k: &str) {
        if self.0.len() > 1 {
            self.0.push(',');
        }
        let _ = write!(self.0, "\"{k}\":");
    }
    fn num(&mut self, k: &str, v: f64) {
        self.key(k);
        push_num(&mut self.0, v);
    }
    fn opt(&mut self, k: &str, v: Option<f64>) {
        match v {
            Some(v) => self.num(k, v),
            None => self.raw(k, "null"),
        }
    }
    fn bool(&mut self, k: &str, v: bool) {
        self.raw(k, if v { "true" } else { "false" });
    }
    fn str(&mut self, k: &str, v: Option<&str>) {
        match v {
            Some(v) => {
                self.key(k);
                let _ = write!(self.0, "{v:?}");
            }
            None => self.raw(k, "null"),
        }
    }
    fn arr(&mut self, k: &str, v: &[f64]) {
        self.key(k);
        push_arr(&mut self.0, v);
    }
    fn raw(&mut self, k: &str, v: &str) {
        self.key(k);
        self.0.push_str(v);
    }
    fn done(mut self) -> String {
        self.0.push('}');
        self.0
    }
}

fn push_num(out: &mut String, v: f64) {
    if v.is_finite() {
        let r = (v * 1e4).round() / 1e4;
        let _ = write!(out, "{}", if r == 0.0 { 0.0 } else { r });
    } else {
        out.push_str("null");
    }
}

fn push_arr(out: &mut String, v: &[f64]) {
    out.push('[');
    for (i, x) in v.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_num(out, *x);
    }
    out.push(']');
}

fn layout(s: &DemoApp, key: &str) -> Option<Rect> {
    let pass = s.lb.published_pass();
    pass.layouts
        .iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, r)| *r)
        .map(Rect::from_xywh)
}

/// The active media's on-screen rect: layout box → zoom (`scale(z) translate(ox, oy)` about the zoom wrapper's
/// centre) → pull (`translate(x, y) scale(s)` about the item's centre) → track translate. Same composition as
/// the parts (`parts/zoom.rs`, `parts/item.rs`, `parts/slides.rs`); `demo/examples/replay.rs` checks it
/// against Rune's presented rect.
pub fn active_media_rect(s: &DemoApp) -> Option<Rect> {
    let v = s.lb.view();
    let i = v.active_index;
    let m = layout(s, &keys::media(i))?;
    let item = v.items.iter().find(|it| it.index == i);
    let mut r = m;
    if let (Some(host), Some(z)) = (
        layout(s, &keys::zoom_host(i)),
        item.and_then(|it| it.zoom.map(|z| z.visual)),
    ) {
        let (cx, cy) = (host.left + host.width / 2.0, host.top + host.height / 2.0);
        r = Rect::new(
            cx + z.zoom * (r.left - cx) + z.zoom * z.offset_x,
            cy + z.zoom * (r.top - cy) + z.zoom * z.offset_y,
            r.width * z.zoom,
            r.height * z.zoom,
        );
    }
    if let (Some(it), Some(p)) = (layout(s, &keys::item(i)), item.and_then(|it| it.pull)) {
        let (cx, cy) = (it.left + it.width / 2.0, it.top + it.height / 2.0);
        r = Rect::new(
            cx + p.scale * (r.left - cx) + p.x,
            cy + p.scale * (r.top - cy) + p.y,
            r.width * p.scale,
            r.height * p.scale,
        );
    }
    r.left += v.slides.track_translate_x;
    Some(r)
}

fn rect_arr(r: Rect) -> [f64; 4] {
    [r.left, r.top, r.width, r.height]
}

fn flight_image(o: &mut Obj, k: &str, img: Option<&FlightImage>) {
    match img {
        Some(i) => o.num(k, i.opacity),
        None => o.raw(k, "null"),
    }
}

fn flight_json(f: &FlightFrame, out: &mut Obj) {
    let mut o = Obj::new();
    o.arr("clip", &rect_arr(f.clip));
    o.arr("radii_h", &f.radii_h);
    o.arr("radii_v", &f.radii_v);
    flight_image(&mut o, "old", f.old.as_ref());
    flight_image(&mut o, "new", f.new.as_ref());
    if let Some(n) = &f.new {
        o.arr("new_rect", &rect_arr(n.rect));
    }
    if let Some(n) = &f.old {
        o.arr("old_rect", &rect_arr(n.rect));
    }
    out.raw("flight", &o.done());
}

/// The sampler's name for a focused key (`body` when nothing is focused).
pub fn focus_name(key: Option<&str>) -> String {
    let Some(k) = key else {
        return "body".into();
    };
    let k = k.strip_prefix("ramka/").unwrap_or(k);
    if let Some(n) = k.strip_prefix("trigger-") {
        return format!("trigger-{n}");
    }
    match k {
        "control-close" | "close" => "close".into(),
        "control-zoom-in" | "zoom-in" => "zoom-in".into(),
        "control-zoom-out" | "zoom-out" => "zoom-out".into(),
        "control-previous" | "previous" => "previous".into(),
        "control-next" | "next" => "next".into(),
        other => other.into(),
    }
}

/// One JSONL trace record for the current frame. `now_ms` = lightbox clock.
pub fn trace_record(s: &DemoApp, now_ms: f64, tx: &Tx) -> String {
    let v = s.lb.view();
    let ghost = s.lb.is_closing_ghost();
    let mut o = Obj::new();
    o.num("now", now_ms);
    o.opt("perf", perf_now());
    // Web: the frame time this record shows (performance clock) and whether the poll ran inside a frame (a
    // poll in a discrete input task between frames is not presented; its result shows in the next frame).
    let (raf, in_frame) = s.lb.frame_stamp();
    if let Some(raf) = raf {
        o.num("raf", raf);
        o.bool("in_frame", in_frame);
    }
    if let Some((kind, t, at)) = s.lb.input_probe {
        o.raw("input", &format!("[\"{kind}\",{t:.2},{at:.2}]"));
    }
    // The close ghost (MOR-051) is the port's stand-in for the frozen old root: the core has unmounted the
    // overlay, as ramka.dev removes Content at the close commit.
    o.bool("present", v.mounted && !ghost);
    o.bool("ghost", ghost);
    o.bool("open", v.mounted && v.open && !ghost);
    let i = v.active_index;
    o.opt("active_index", (v.mounted && !ghost).then_some(i as f64));
    o.opt("scroll_left", v.mounted.then_some(v.slides.inline_position));
    o.opt("track_x", v.mounted.then_some(v.slides.track_translate_x));
    let item = v.items.iter().find(|it| it.index == i);
    let pose = item.and_then(|it| it.zoom.map(|z| z.visual));
    match (v.mounted, pose) {
        (true, Some(p)) => o.arr(
            "zoom",
            &[
                p.zoom,
                0.0,
                0.0,
                p.zoom,
                p.zoom * p.offset_x,
                p.zoom * p.offset_y,
            ],
        ),
        (true, None) => o.arr("zoom", &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
        _ => o.raw("zoom", "null"),
    }
    match item.and_then(|it| it.pull) {
        Some(p) => o.arr("pull", &[p.x, p.y, p.scale]),
        None => o.raw("pull", "null"),
    }
    o.bool("zoomed", v.content.zoomed);
    o.bool("zooming", v.content.zooming);
    o.bool("pulling", v.content.pulling);
    o.bool("pull_snapping", v.content.pull_snapping);
    o.bool("pull_dismissing", v.content.pull_dismissing);
    o.opt("zoom_progress", v.content.zoom_progress);
    o.opt("pull_progress", v.content.pull_progress);
    let mounted = v.mounted || s.lb.is_closing_ghost();
    o.opt("content_opacity", mounted.then_some(v.skin.content_opacity));
    o.opt(
        "backdrop_opacity",
        mounted.then_some(v.skin.backdrop_opacity),
    );
    o.num("layer_opacity", v.morph.layer_opacity);
    // UI-710: the layout toggle's root crossfade (new frame opacity; 1 outside the 250 ms window).
    o.num(
        "layout_xfade",
        s.skin
            .layout_crossfade()
            .map_or(1.0, |cf| f64::from(cf.new_opacity)),
    );
    let md = s.lb.measurements().is_some_and(|m| m.viewport.width >= MD);
    o.opt(
        "chrome_opacity",
        mounted.then(|| f64::from(s.skin.top_chrome(md).opacity)),
    );
    o.opt(
        "placard_opacity",
        mounted.then(|| f64::from(s.skin.bottom_chrome().opacity)),
    );
    // The docked strip sits in the bottom dock (`viewer.rs` `dock`): its effective opacity is the strip's own
    // times the dock's, as the sampler's chain opacity reads it.
    o.opt(
        "strip_opacity",
        mounted.then(|| {
            f64::from(
                s.skin.strip_opacity() * s.skin.bottom_chrome().opacity * s.skin.dock_opacity(),
            )
        }),
    );
    o.opt("strip_track_x", v.mounted.then_some(v.strip.track_x));
    o.opt(
        "zoom_in_disabled",
        v.mounted.then_some(if v.controls.zoom_in_disabled {
            1.0
        } else {
            0.0
        }),
    );
    o.opt(
        "zoom_out_disabled",
        v.mounted.then_some(if v.controls.zoom_out_disabled {
            1.0
        } else {
            0.0
        }),
    );
    o.str("caption", v.caption.as_deref());
    match active_media_rect(s).filter(|_| v.mounted) {
        Some(r) => o.arr("item_rect", &rect_arr(r)),
        None => o.raw("item_rect", "null"),
    }
    o.str(
        "morph_phase",
        Some(match v.morph.phase {
            MorphPhase::None => "none",
            MorphPhase::Opening => "opening",
            MorphPhase::Closing => "closing",
        }),
    );
    match &v.morph.flight {
        Some(f) => flight_json(f, &mut o),
        None => o.raw("flight", "null"),
    }
    let hidden = v.triggers.iter().position(|t| t.opacity < 1.0);
    o.opt("trigger_hidden", hidden.map(|h| h as f64));
    o.opt("trigger_opacity", hidden.map(|h| v.triggers[h].opacity));
    // While the ghost shows, Rune's focus still sits on the ghost's Content; the core has unmounted the
    // overlay, so keys reach nothing: the equivalent of ramka.dev's `body` focus between commit and return.
    // After the ghost, Rune's focus may still name the removed overlay for a frame before the return lands: a
    // DOM focus on a removed element is `body` too.
    // Web: the poll reads Rune's focus before this frame's commit moves it; the frame presents the focus this
    // poll's effects asked for (the headless replay reads the presented focus after the frame).
    let focused = match s.lb.focus_asked() {
        Some(asked) if cfg!(target_arch = "wasm32") => asked,
        _ => tx.focused(),
    };
    let focus = focus_name(focused);
    // A focus returned by a rAF callback of this frame runs after ramka.dev's sampler (registered a frame
    // earlier), which still reads `body` (the headless replay applies the same rule to the presented focus).
    let raf_return = cfg!(target_arch = "wasm32") && s.lb.focus_returned_in_raf();
    let focus =
        if ghost || raf_return || (!v.mounted && !focus.starts_with("trigger-") && focus != "body")
        {
            "body".to_string()
        } else {
            focus
        };
    o.bool("focus_visible", focus != "body" && tx.focus_visible());
    o.str("focus", Some(&focus));
    if let Some(m) = s.lb.measurements() {
        o.num("page_scroll_y", m.page_scroll.y);
    }
    o.done()
}

/// Hit geometry for the web runner: viewport, page scroll, trigger rects (viewport coords), control rects; and the
/// state the pixel gates assert before a capture (zoom, pull, focus, hovered key).
pub fn probe_json(s: &DemoApp, tx: &Tx) -> String {
    let mut o = Obj::new();
    let v = s.lb.view();
    o.bool("mounted", v.mounted);
    o.bool("open", v.open);
    o.num("active_index", v.active_index as f64);
    o.bool("animating", v.morph.flight.is_some());
    let item = v.items.iter().find(|it| it.index == v.active_index);
    o.num(
        "zoom",
        item.and_then(|it| it.zoom.map(|z| z.visual.zoom))
            .unwrap_or(1.0),
    );
    match item.and_then(|it| it.pull) {
        Some(p) => o.arr("pull", &[p.x, p.y, p.scale]),
        None => o.raw("pull", "null"),
    }
    o.bool("pulling", v.content.pulling);
    o.opt("pull_progress", v.content.pull_progress);
    o.str("focus", Some(&focus_name(tx.focused())));
    o.bool("focus_visible", tx.focus_visible());
    o.str("hovered", tx.hovered());
    o.bool("reduced_motion", s.lb.published_pass().env.reduced_motion);
    o.bool("low_end", ramka::env::is_low_end_device());
    if let Some(m) = s.lb.measurements() {
        o.arr("viewport", &[m.viewport.width, m.viewport.height]);
        o.arr("page_scroll", &[m.page_scroll.y, m.page_scroll_max.y]);
        let mut t = String::from("[");
        for (n, tr) in m.triggers.iter().enumerate() {
            if n > 0 {
                t.push(',');
            }
            match tr.morph_rect {
                Some(r) => push_arr(&mut t, &rect_arr(r)),
                None => t.push_str("null"),
            }
        }
        t.push(']');
        o.raw("triggers", &t);
        let mut c = Obj::new();
        for (id, r) in &m.controls {
            let name = match id {
                ControlId::Close => "close".to_string(),
                ControlId::Previous => "previous".into(),
                ControlId::Next => "next".into(),
                ControlId::ZoomIn => "zoom-in".into(),
                ControlId::ZoomOut => "zoom-out".into(),
                ControlId::LayoutToggle => "layout-toggle".into(),
                ControlId::Custom(n) => format!("control-{n}"),
            };
            c.arr(&name, &rect_arr(*r));
        }
        o.raw("controls", &c.done());
    }
    if let Some(r) = active_media_rect(s) {
        o.arr("item_rect", &rect_arr(r));
    }
    o.done()
}

#[cfg(target_arch = "wasm32")]
mod web {
    use wasm_bindgen::prelude::wasm_bindgen;

    /// Start collecting trace records (clears the buffer).
    #[wasm_bindgen]
    pub fn ramka_trace_start() {
        super::enable();
        super::wake();
    }

    /// Drain the collected JSONL records.
    #[wasm_bindgen]
    pub fn ramka_trace() -> String {
        super::drain().join("\n")
    }

    /// Scroll the page instantly to `y` (applied at the next poll).
    #[wasm_bindgen]
    pub fn ramka_scroll_page(y: f32) {
        super::request_page_scroll(y);
    }

    /// The latest hit-geometry probe (JSON).
    #[wasm_bindgen]
    pub fn ramka_probe() -> String {
        super::probe()
    }
}
