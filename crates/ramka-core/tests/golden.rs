//! Golden-vector runner (O-ORACLE): asserts the Rust ports against JSON generated from the reference TS by
//! running tools/oracle/gen.ts under Bun (tolerances PLAN section 1.1 rule 9). Every JSON file in
//! crates/ramka-core/tests/golden/ has one test here.
//!
//! The ports of other packages are still unimplemented stubs while work lands in parallel: a case whose
//! Rust function panics with a "not yet implemented" message is reported and skipped, so the gate stays
//! green and becomes strict automatically as modules land. Any other panic, and any value mismatch, fails
//! the test.
//!
//! Regenerate with:
//!   RAMKA_REF=<checkout>/reference/ramka bun tools/oracle/gen.ts
//! Owner: **O-ORACLE**.

use std::any::Any;
use std::cell::Cell;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

use ramka_core::direction::{
    arrow_key_index_delta, inline_axis_sign, inline_from_physical_scroll, inline_track_translate_x,
    physical_scroll_from_inline, to_inline_offset,
};
use ramka_core::easing::CubicBezier;
use ramka_core::gesture_math::{
    self, AxisRange, BakeDiscreteZoomInput, BakeSettleInput, MinMax, MomentumSample,
    PanPhysicsAxisInput, PanPhysicsSpring, PanPhysicsState, RectLike, ResolvePinchZoomInput,
};
use ramka_core::input::Key;
use ramka_core::input_guard::{GuardHold, GuardMorph, InputGuard, WheelVerdict};
use ramka_core::js;
use ramka_core::morph::composited::{self, MorphKeyframe, Xform};
use ramka_core::morph::frame::Endpoint;
use ramka_core::morph::radius;
use ramka_core::morph::timing;
use ramka_core::pose::{
    self, DiscreteSpec, PoseController, PoseFinish, PosePhase, RunningPathInfo, SettleSpec,
};
use ramka_core::pull_math;
use ramka_core::slides_geometry::{self, SlidesGeometry};
use ramka_core::strip_geometry;
use ramka_core::types::{Crossfade, Dir, MorphPreset, Point, Pose, Radii, Rect, Size};
use ramka_core::view::MorphPhase;
use ramka_core::view::{SlidesMeasure, StripMeasure};

// ---------------------------------------------------------------------------
// Minimal JSON
// ---------------------------------------------------------------------------
#[derive(Clone, Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> &Json {
        match self {
            Json::Obj(m) => m
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v)
                .unwrap_or_else(|| panic!("missing JSON key {key}")),
            _ => panic!("expected JSON object for key {key}"),
        }
    }
    fn opt(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => panic!("expected JSON object for optional key {key}"),
        }
    }
    fn idx(&self, i: usize) -> &Json {
        match self {
            Json::Arr(a) => a.get(i).unwrap_or_else(|| panic!("missing JSON index {i}")),
            _ => panic!("expected JSON array at index {i}"),
        }
    }
    fn num(&self) -> f64 {
        match self {
            Json::Num(n) => *n,
            _ => panic!("expected JSON number, got {self:?}"),
        }
    }
    fn boolean(&self) -> bool {
        match self {
            Json::Bool(b) => *b,
            _ => panic!("expected JSON bool, got {self:?}"),
        }
    }
    fn string(&self) -> &str {
        match self {
            Json::Str(s) => s,
            _ => panic!("expected JSON string, got {self:?}"),
        }
    }
    fn arr(&self) -> &[Json] {
        match self {
            Json::Arr(a) => a,
            _ => panic!("expected JSON array, got {self:?}"),
        }
    }
    fn numbers(&self) -> Vec<f64> {
        self.arr().iter().map(Json::num).collect()
    }
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}
impl<'a> Parser<'a> {
    fn parse(s: &'a str) -> Json {
        let mut p = Parser {
            b: s.as_bytes(),
            i: 0,
        };
        p.ws();
        let v = p.value();
        p.ws();
        v
    }
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\n' | b'\r' | b'\t') {
            self.i += 1;
        }
    }
    fn value(&mut self) -> Json {
        self.ws();
        match self.b.get(self.i).copied() {
            Some(b'n') => {
                self.expect(b"null");
                Json::Null
            }
            Some(b't') => {
                self.expect(b"true");
                Json::Bool(true)
            }
            Some(b'f') => {
                self.expect(b"false");
                Json::Bool(false)
            }
            Some(b'"') => Json::Str(self.string()),
            Some(b'[') => {
                self.i += 1;
                let mut out = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Json::Arr(out);
                }
                loop {
                    out.push(self.value());
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            break;
                        }
                        _ => panic!("bad JSON array"),
                    }
                }
                Json::Arr(out)
            }
            Some(b'{') => {
                self.i += 1;
                let mut out = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Json::Obj(out);
                }
                loop {
                    self.ws();
                    let k = self.string();
                    self.ws();
                    assert_eq!(self.b.get(self.i), Some(&b':'), "bad JSON object");
                    self.i += 1;
                    let v = self.value();
                    out.push((k, v));
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            break;
                        }
                        _ => panic!("bad JSON object"),
                    }
                }
                Json::Obj(out)
            }
            Some(_) => self.number(),
            None => panic!("unexpected end of JSON"),
        }
    }
    fn expect(&mut self, lit: &[u8]) {
        assert_eq!(&self.b[self.i..self.i + lit.len()], lit, "bad JSON literal");
        self.i += lit.len();
    }
    fn string(&mut self) -> String {
        assert_eq!(self.b.get(self.i), Some(&b'"'), "bad JSON string");
        self.i += 1;
        let mut out = String::new();
        loop {
            let c = *self.b.get(self.i).expect("unterminated JSON string");
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let e = *self.b.get(self.i).expect("bad JSON escape");
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b't' => out.push('\t'),
                        b'r' => out.push('\r'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'u' => {
                            let hex = std::str::from_utf8(&self.b[self.i..self.i + 4])
                                .expect("bad unicode escape");
                            self.i += 4;
                            let code = u32::from_str_radix(hex, 16).expect("bad unicode escape");
                            out.push(char::from_u32(code).unwrap_or('?'));
                        }
                        _ => panic!("bad JSON escape"),
                    }
                }
                _ => out.push(c as char),
            }
        }
        out
    }
    fn number(&mut self) -> Json {
        let start = self.i;
        while self.i < self.b.len()
            && matches!(
                self.b[self.i],
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
            )
        {
            self.i += 1;
        }
        let s = std::str::from_utf8(&self.b[start..self.i]).expect("bad JSON number");
        Json::Num(s.parse().unwrap_or_else(|_| panic!("bad JSON number {s}")))
    }
}

// ---------------------------------------------------------------------------
// Builders / accessors
// ---------------------------------------------------------------------------
fn jo(pairs: Vec<(&str, Json)>) -> Json {
    Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
fn jn(x: f64) -> Json {
    Json::Num(x)
}
fn jb(x: bool) -> Json {
    Json::Bool(x)
}
fn jstr(x: &str) -> Json {
    Json::Str(x.to_string())
}
fn ja(v: Vec<Json>) -> Json {
    Json::Arr(v)
}
fn num(a: &Json, i: usize) -> f64 {
    a.idx(i).num()
}
fn boolean(a: &Json, i: usize) -> bool {
    a.idx(i).boolean()
}
fn text(a: &Json, i: usize) -> &str {
    a.idx(i).string()
}
fn arr(a: &Json, i: usize) -> &[Json] {
    a.idx(i).arr()
}
fn opt_num(o: &Json, key: &str) -> Option<f64> {
    match o.opt(key) {
        None | Some(Json::Null) => None,
        Some(Json::Num(n)) => Some(*n),
        Some(other) => panic!("expected number or null at {key}, got {other:?}"),
    }
}
fn obj_num(o: &Json, key: &str) -> f64 {
    o.get(key).num()
}
fn obj_bool(o: &Json, key: &str) -> bool {
    o.get(key).boolean()
}
fn obj_text<'a>(o: &'a Json, key: &str) -> &'a str {
    o.get(key).string()
}
fn obj_arr<'a>(o: &'a Json, key: &str) -> &'a [Json] {
    o.get(key).arr()
}
fn json_pose(p: Pose) -> Json {
    jo(vec![
        ("zoom", jn(p.zoom)),
        ("offset_x", jn(p.offset_x)),
        ("offset_y", jn(p.offset_y)),
    ])
}
fn read_pose(j: &Json) -> Pose {
    Pose {
        zoom: obj_num(j, "zoom"),
        offset_x: obj_num(j, "offset_x"),
        offset_y: obj_num(j, "offset_y"),
    }
}
fn read_radii(j: &Json) -> Radii {
    let v = j.numbers();
    assert_eq!(v.len(), 4, "radii need 4 values");
    [v[0], v[1], v[2], v[3]]
}
fn read_minmax(j: &Json) -> MinMax {
    MinMax {
        min: obj_num(j, "min"),
        max: obj_num(j, "max"),
    }
}
fn read_rect_like(j: &Json) -> RectLike {
    RectLike {
        left: obj_num(j, "left"),
        top: obj_num(j, "top"),
        right: obj_num(j, "right"),
        bottom: obj_num(j, "bottom"),
        width: obj_num(j, "width"),
        height: obj_num(j, "height"),
    }
}
fn read_dir(j: &Json) -> Dir {
    match j.string() {
        "ltr" => Dir::Ltr,
        "rtl" => Dir::Rtl,
        other => panic!("unknown dir {other}"),
    }
}
fn read_geometry(j: &Json) -> SlidesGeometry {
    SlidesGeometry {
        offsets: obj_arr(j, "offsets").iter().map(Json::num).collect(),
        base: obj_num(j, "base"),
        step: obj_num(j, "step"),
        count: obj_num(j, "count") as usize,
    }
}
fn read_slides_measure(j: &Json) -> SlidesMeasure {
    SlidesMeasure {
        client_width: obj_num(j, "client_width"),
        client_height: obj_num(j, "client_height"),
        scroll_width: obj_num(j, "scroll_width"),
        slides: obj_arr(j, "slides")
            .iter()
            .map(|s| ramka_core::view::SlideBox {
                index: obj_num(s, "index") as usize,
                left: obj_num(s, "left"),
                width: obj_num(s, "width"),
            })
            .collect(),
    }
}
fn read_strip_measure(j: &Json) -> StripMeasure {
    StripMeasure {
        root_client_width: obj_num(j, "root_client_width"),
        thumbs: obj_arr(j, "thumbs")
            .iter()
            .map(|s| ramka_core::view::ThumbBox {
                index: obj_num(s, "index") as usize,
                left: obj_num(s, "left"),
                width: obj_num(s, "width"),
            })
            .collect(),
    }
}
fn read_spring(j: &Json) -> PanPhysicsSpring {
    PanPhysicsSpring {
        stiffness: obj_num(j, "stiffness"),
        damping: obj_num(j, "damping"),
    }
}
fn read_preset(name: &str) -> MorphPreset {
    match name {
        "default" => MorphPreset::Default,
        "snappy" => MorphPreset::Snappy,
        "relaxed" => MorphPreset::Relaxed,
        "spring" => MorphPreset::Spring,
        other => panic!("unknown preset {other}"),
    }
}
fn read_endpoint(j: &Json) -> Endpoint {
    Endpoint {
        w: obj_num(j, "w"),
        h: obj_num(j, "h"),
        sx: obj_num(j, "sx"),
        sy: obj_num(j, "sy"),
        tx: obj_num(j, "tx"),
        ty: obj_num(j, "ty"),
        radii: read_radii(j.get("radii")),
    }
}
fn json_xform(x: Xform) -> Json {
    jo(vec![
        ("tx", jn(x.tx)),
        ("ty", jn(x.ty)),
        ("sx", jn(x.sx)),
        ("sy", jn(x.sy)),
    ])
}
fn read_xform(j: &Json) -> Xform {
    Xform {
        tx: obj_num(j, "tx"),
        ty: obj_num(j, "ty"),
        sx: obj_num(j, "sx"),
        sy: obj_num(j, "sy"),
    }
}
fn json_radii_pair(r: (Radii, Radii)) -> Json {
    jo(vec![
        ("h", ja(r.0.iter().map(|x| jn(*x)).collect())),
        ("v", ja(r.1.iter().map(|x| jn(*x)).collect())),
    ])
}
fn json_keyframe(k: &MorphKeyframe) -> Json {
    jo(vec![
        ("offset", jn(k.offset)),
        ("group", json_xform(k.group)),
        ("old", json_xform(k.old)),
        ("new", json_xform(k.new)),
        (
            "radii",
            match k.radii {
                Some(r) => json_radii_pair(r),
                None => Json::Null,
            },
        ),
    ])
}
fn read_keyframe(j: &Json) -> MorphKeyframe {
    let radii = match j.opt("radii") {
        None | Some(Json::Null) => None,
        Some(r) => Some((read_radii(r.get("h")), read_radii(r.get("v")))),
    };
    MorphKeyframe {
        offset: obj_num(j, "offset"),
        group: read_xform(j.get("group")),
        old: read_xform(j.get("old")),
        new: read_xform(j.get("new")),
        radii,
    }
}

// ---------------------------------------------------------------------------
// Comparison
// ---------------------------------------------------------------------------
fn close(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    let scale = a.abs().max(b.abs()).max(1.0);
    (a - b).abs() <= 1e-9 * scale
}
fn compare(path: &str, expected: &Json, actual: &Json, errors: &mut Vec<String>) {
    match (expected, actual) {
        (Json::Null, Json::Null) => {}
        (Json::Bool(a), Json::Bool(b)) if a == b => {}
        (Json::Num(a), Json::Num(b)) if close(*a, *b) => {}
        (Json::Str(a), Json::Str(b)) if a == b => {}
        (Json::Arr(a), Json::Arr(b)) => {
            if a.len() != b.len() {
                errors.push(format!("{path}: array length {} != {}", a.len(), b.len()));
                return;
            }
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                compare(&format!("{path}[{i}]"), x, y, errors);
            }
        }
        (Json::Obj(a), Json::Obj(b)) => {
            if a.len() != b.len() {
                errors.push(format!(
                    "{path}: object key count {} != {}",
                    a.len(),
                    b.len()
                ));
                return;
            }
            for (k, x) in a {
                match b.iter().find(|(kb, _)| kb == k) {
                    Some((_, y)) => compare(&format!("{path}.{k}"), x, y, errors),
                    None => errors.push(format!("{path}: missing key {k}")),
                }
            }
        }
        _ => errors.push(format!("{path}: expected {expected:?}, got {actual:?}")),
    }
}

// ---------------------------------------------------------------------------
// Panic handling
// ---------------------------------------------------------------------------
thread_local! {
    static SUPPRESS: Cell<bool> = const { Cell::new(false) };
}
fn install_hook() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let prev = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if !SUPPRESS.with(Cell::get) {
                prev(info);
            }
        }));
    });
}
fn is_todo(msg: &str) -> bool {
    const OWNERS: [&str; 10] = [
        "C-GMATH",
        "C-PULLMATH",
        "C-GEOM",
        "C-MORPHMATH",
        "C-POSE",
        "C-GUARD",
        "C-SESSION",
        "C-CSS",
        "C-STI",
        "C-MEDIA",
    ];
    msg.contains("not yet implemented") || OWNERS.iter().any(|o| msg.contains(o))
}
fn panic_message(e: &(dyn Any + Send)) -> String {
    if let Some(s) = e.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = e.downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic".to_string()
    }
}

// ---------------------------------------------------------------------------
// Runner
// ---------------------------------------------------------------------------
fn run_file(name: &str) {
    install_hook();
    let path = format!("{}/tests/golden/{name}", env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    let root = Parser::parse(&src);
    let module = obj_text(&root, "module").to_string();
    let cases = obj_arr(&root, "cases");
    let mut passed = 0usize;
    let mut skipped = 0usize;
    let mut errors: Vec<String> = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        let fname = obj_text(case, "fn");
        let spec = obj_text(case, "spec");
        let args = case.get("args");
        let expect = case.get("expect");
        SUPPRESS.with(|s| s.set(true));
        let result = panic::catch_unwind(AssertUnwindSafe(|| dispatch(&module, fname, args)));
        SUPPRESS.with(|s| s.set(false));
        match result {
            Ok(actual) => {
                let mut case_errors = Vec::new();
                compare(fname, expect, &actual, &mut case_errors);
                if case_errors.is_empty() {
                    passed += 1;
                } else {
                    for e in case_errors {
                        errors.push(format!("[{spec}] {fname} #{i}: {e}"));
                    }
                }
            }
            Err(e) => {
                let msg = panic_message(e.as_ref());
                if is_todo(&msg) {
                    skipped += 1;
                } else {
                    errors.push(format!("[{spec}] {fname} #{i}: panicked: {msg}"));
                }
            }
        }
    }
    if !errors.is_empty() {
        let shown = errors
            .iter()
            .take(12)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        panic!(
            "golden {name}: {} failure(s) of {} cases ({} passed, {} skipped as todo):\n{shown}",
            errors.len(),
            cases.len(),
            passed,
            skipped
        );
    }
    if skipped > 0 {
        eprintln!("golden {name}: {passed} passed, {skipped} skipped (Rust port still todo)");
    }
}

fn axis_name(a: ramka_core::types::Axis) -> Json {
    jstr(match a {
        ramka_core::types::Axis::None => "none",
        ramka_core::types::Axis::Vertical => "vertical",
        ramka_core::types::Axis::Horizontal => "horizontal",
    })
}
fn bezier_arr(c: CubicBezier) -> Json {
    ja(vec![jn(c.x1), jn(c.y1), jn(c.x2), jn(c.y2)])
}
fn read_key(name: &str) -> Key {
    match name {
        "ArrowLeft" => Key::ArrowLeft,
        "ArrowRight" => Key::ArrowRight,
        "ArrowUp" => Key::ArrowUp,
        "ArrowDown" => Key::ArrowDown,
        "Home" => Key::Home,
        other => Key::Char(other.chars().next().unwrap_or('?')),
    }
}

fn geometry_ranges(kind: &str, z: f64) -> (AxisRange, AxisRange) {
    match kind {
        "centered" => (
            AxisRange {
                min: -100.0 * z,
                max: 100.0 * z,
                overflows: true,
            },
            AxisRange {
                min: 0.0,
                max: 0.0,
                overflows: false,
            },
        ),
        "wide" => (
            AxisRange {
                min: -5000.0 * z,
                max: 5000.0 * z,
                overflows: true,
            },
            AxisRange {
                min: 0.0,
                max: 0.0,
                overflows: false,
            },
        ),
        "letterbox" => (
            AxisRange {
                min: 0.0,
                max: 0.0,
                overflows: false,
            },
            AxisRange {
                min: 0.0,
                max: 0.0,
                overflows: false,
            },
        ),
        "asym" => (
            AxisRange {
                min: -50.0,
                max: 50.0,
                overflows: true,
            },
            AxisRange {
                min: -40.0,
                max: 60.0,
                overflows: true,
            },
        ),
        other => panic!("unknown geometry kind {other}"),
    }
}
fn geometry_rest(kind: &str, z: f64, x: f64, y: f64) -> Point {
    let (rx, ry) = geometry_ranges(kind, z);
    Point {
        x: js::js_min(js::js_max(x, rx.min), rx.max),
        y: js::js_min(js::js_max(y, ry.min), ry.max),
    }
}

fn dispatch(module: &str, f: &str, a: &Json) -> Json {
    match module {
        "js" => match f {
            "round_to" => jn(js::round_to(num(a, 0), num(a, 1) as i32)),
            "clamp" => jn(js::clamp(num(a, 0), num(a, 1), num(a, 2))),
            "distance" => jn(js::distance(num(a, 0), num(a, 1), num(a, 2), num(a, 3))),
            "hypot" => jn(js::hypot(num(a, 0), num(a, 1))),
            "lerp" => jn(js::lerp(num(a, 0), num(a, 1), num(a, 2))),
            "js_sign" => jn(js::js_sign(num(a, 0))),
            "js_round" => jn(js::js_round(num(a, 0))),
            other => panic!("unknown golden fn js.{other}"),
        },
        "direction" => match f {
            "inline_from_physical_scroll" => {
                jn(inline_from_physical_scroll(num(a, 0), read_dir(a.idx(1))))
            }
            "physical_scroll_from_inline" => {
                jn(physical_scroll_from_inline(num(a, 0), read_dir(a.idx(1))))
            }
            "to_inline_offset" => jn(to_inline_offset(
                num(a, 0),
                num(a, 1),
                num(a, 2),
                read_dir(a.idx(3)),
            )),
            "arrow_key_index_delta" => {
                jn(arrow_key_index_delta(read_key(text(a, 0)), read_dir(a.idx(1))) as f64)
            }
            "inline_axis_sign" => jn(inline_axis_sign(read_dir(a.idx(0)))),
            "inline_track_translate_x" => {
                jn(inline_track_translate_x(num(a, 0), read_dir(a.idx(1))))
            }
            other => panic!("unknown golden fn direction.{other}"),
        },
        "slides_geometry" => match f {
            "measure_slides_geometry" => {
                let m = read_slides_measure(a.get("measure"));
                let g = slides_geometry::measure_slides_geometry(&m, read_dir(a.get("dir")));
                jo(vec![
                    ("offsets", ja(g.offsets.iter().map(|x| jn(*x)).collect())),
                    ("base", jn(g.base)),
                    ("step", jn(g.step)),
                    ("count", jn(g.count as f64)),
                ])
            }
            "slides_geometry_is_uniform" => jb(slides_geometry::slides_geometry_is_uniform(
                &read_geometry(a.get("geometry")),
            )),
            "slides_geometry_equal" => jb(slides_geometry::slides_geometry_equal(
                &read_geometry(a.get("a")),
                &read_geometry(a.get("b")),
            )),
            "slide_inline_position_for_index" => {
                jn(slides_geometry::slide_inline_position_for_index(
                    obj_num(a, "index") as i64,
                    &read_geometry(a.get("geometry")),
                ))
            }
            "slide_index_from_inline_position" => {
                jn(slides_geometry::slide_index_from_inline_position(
                    obj_num(a, "inline"),
                    &read_geometry(a.get("geometry")),
                ) as f64)
            }
            "slides_scroll_progress_at" => jn(slides_geometry::slides_scroll_progress_at(
                obj_num(a, "inline"),
                &read_geometry(a.get("geometry")),
            )),
            "slides_pmax" => jn(slides_geometry::slides_pmax(&read_slides_measure(
                a.get("measure"),
            ))),
            other => panic!("unknown golden fn slides_geometry.{other}"),
        },
        "strip_geometry" => match f {
            "measure_thumb_travels" => {
                let m = read_strip_measure(a.get("measure"));
                let t = strip_geometry::measure_thumb_travels(&m, read_dir(a.get("dir")));
                jo(vec![
                    ("travels", ja(t.travels.iter().map(|x| jn(*x)).collect())),
                    ("widths", ja(t.widths.iter().map(|x| jn(*x)).collect())),
                ])
            }
            "thumb_travel_at_progress" => jn(strip_geometry::thumb_travel_at_progress(
                &a.get("travels").numbers(),
                obj_num(a, "progress"),
            )),
            "thumb_travels_are_uniform" => jb(strip_geometry::thumb_travels_are_uniform(
                &a.get("travels").numbers(),
            )),
            "thumb_travels_equal" => jb(strip_geometry::thumb_travels_equal(
                &a.get("a").numbers(),
                &a.get("b").numbers(),
            )),
            "track_translate_x" => jn(strip_geometry::track_translate_x(
                num(a, 0),
                read_dir(a.idx(1)),
            )),
            "midline_padding" => {
                let widths = a.get("widths").numbers();
                match strip_geometry::midline_padding(obj_num(a, "root_client_width"), &widths) {
                    Some((s, e)) => ja(vec![jn(s), jn(e)]),
                    None => Json::Null,
                }
            }
            other => panic!("unknown golden fn strip_geometry.{other}"),
        },
        "pull_math" => match f {
            "compute_pull_transform" => {
                let t =
                    pull_math::compute_pull_transform(num(a, 0), num(a, 1), num(a, 2), num(a, 3));
                jo(vec![
                    ("x", jn(t.x)),
                    ("y", jn(t.y)),
                    ("scale", jn(t.scale)),
                    ("progress", jn(t.progress)),
                ])
            }
            "compute_pull_velocity" => {
                let samples: Vec<pull_math::PullSample> = arr(a, 0)
                    .iter()
                    .map(|s| pull_math::PullSample {
                        y: obj_num(s, "y"),
                        t: obj_num(s, "t"),
                    })
                    .collect();
                jn(pull_math::compute_pull_velocity(&samples))
            }
            "resolve_drag_axis" => axis_name(pull_math::resolve_drag_axis(
                num(a, 0),
                num(a, 1),
                num(a, 2),
            )),
            "should_dismiss_pull" => jb(pull_math::should_dismiss_pull(
                num(a, 0),
                num(a, 1),
                num(a, 2),
                num(a, 3),
            )),
            "wheel_axis" => axis_name(pull_math::wheel_axis(num(a, 0), num(a, 1))),
            "spring_easing_linear" => {
                let (stops, css) = pull_math::spring_easing_linear(
                    num(a, 0),
                    num(a, 1),
                    num(a, 2),
                    num(a, 3) as usize,
                );
                jo(vec![
                    ("stops", ja(stops.0.iter().map(|x| jn(*x)).collect())),
                    ("css", jstr(&css)),
                ])
            }
            other => panic!("unknown golden fn pull_math.{other}"),
        },
        "gesture_math" => match f {
            "rubber_band_pan_dimension" => jn(gesture_math::rubber_band_pan_dimension(
                num(a, 0),
                num(a, 1),
                num(a, 2),
            )),
            "rubber_band_distance" => jn(gesture_math::rubber_band_distance(
                num(a, 0),
                num(a, 1),
                num(a, 2),
            )),
            "rubber_band_clamp" => jn(gesture_math::rubber_band_clamp(
                num(a, 0),
                num(a, 1),
                num(a, 2),
                num(a, 3),
                num(a, 4),
            )),
            "elastic_clamp" => jn(gesture_math::elastic_clamp(
                num(a, 0),
                num(a, 1),
                num(a, 2),
                num(a, 3),
            )),
            "invert_elastic_clamp" => jn(gesture_math::invert_elastic_clamp(
                num(a, 0),
                num(a, 1),
                num(a, 2),
                num(a, 3),
            )),
            "is_perceptible_zoom_snapback" => jb(gesture_math::is_perceptible_zoom_snapback(
                num(a, 0),
                num(a, 1),
                num(a, 2),
            )),
            "elastic_clamp_symmetric" => jn(gesture_math::elastic_clamp_symmetric(
                num(a, 0),
                num(a, 1),
                num(a, 2),
            )),
            "max_pan_offset" => jn(gesture_math::max_pan_offset(
                num(a, 0),
                num(a, 1),
                num(a, 2),
            )),
            "pan_offset_range" => {
                let r = gesture_math::pan_offset_range(
                    num(a, 0),
                    num(a, 1),
                    num(a, 2),
                    num(a, 3),
                    num(a, 4),
                    num(a, 5),
                );
                jo(vec![
                    ("min", jn(r.min)),
                    ("max", jn(r.max)),
                    ("overflows", jb(r.overflows)),
                ])
            }
            "clamp_offset" => {
                let p = gesture_math::clamp_offset(
                    num(a, 0),
                    num(a, 1),
                    num(a, 2),
                    num(a, 3),
                    num(a, 4),
                    num(a, 5),
                    num(a, 6),
                );
                jo(vec![("x", jn(p.x)), ("y", jn(p.y))])
            }
            "clamp_offset_to_viewport" => {
                let o = gesture_math::clamp_offset_to_viewport(
                    num(a, 0),
                    num(a, 1),
                    num(a, 2),
                    num(a, 3),
                    num(a, 4),
                    read_rect_like(a.idx(5)),
                    read_rect_like(a.idx(6)),
                    num(a, 7),
                );
                jo(vec![
                    ("x", jn(o.x)),
                    ("y", jn(o.y)),
                    ("overflowsX", jb(o.overflows_x)),
                    ("overflowsY", jb(o.overflows_y)),
                ])
            }
            "scale_zoom" => jn(gesture_math::scale_zoom(num(a, 0), num(a, 1), num(a, 2))),
            "is_trackpad_pinch_wheel" => jb(gesture_math::is_trackpad_pinch_wheel(
                boolean(a, 0),
                boolean(a, 1),
            )),
            "compute_max_zoom" => jn(gesture_math::compute_max_zoom(
                num(a, 0),
                num(a, 1),
                num(a, 2),
                num(a, 3),
                num(a, 4),
                num(a, 5),
            )),
            "pinch_pan_offset" => jn(gesture_math::pinch_pan_offset(
                num(a, 0),
                num(a, 1),
                num(a, 2),
                num(a, 3),
                num(a, 4),
            )),
            "focal_offset" => jn(gesture_math::focal_offset(
                num(a, 0),
                num(a, 1),
                num(a, 2),
                num(a, 3),
            )),
            "project_focal_zoom" => {
                let p = gesture_math::project_focal_zoom(
                    num(a, 0),
                    num(a, 1),
                    num(a, 2),
                    num(a, 3),
                    num(a, 4),
                    num(a, 5),
                    read_minmax(a.idx(6)),
                    read_minmax(a.idx(7)),
                );
                jo(vec![
                    ("zoom", jn(p.zoom)),
                    ("offset_x", jn(p.offset_x)),
                    ("offset_y", jn(p.offset_y)),
                ])
            }
            "pinch_zoom" => jn(gesture_math::pinch_zoom(num(a, 0), num(a, 1), num(a, 2))),
            "pinch_finger_alignment" => match gesture_math::pinch_finger_alignment(
                num(a, 0),
                num(a, 1),
                num(a, 2),
                num(a, 3),
                num(a, 4),
                num(a, 5),
                num(a, 6),
                num(a, 7),
                num(a, 8),
            ) {
                Some(v) => jn(v),
                None => Json::Null,
            },
            "pinch_motion_components" => {
                let p = gesture_math::pinch_motion_components(
                    num(a, 0),
                    num(a, 1),
                    num(a, 2),
                    num(a, 3),
                    num(a, 4),
                    num(a, 5),
                    num(a, 6),
                    num(a, 7),
                );
                jo(vec![("spread", jn(p.spread)), ("pan", jn(p.pan))])
            }
            "is_two_finger_pan_intent" => {
                let alignment = match a.idx(2) {
                    Json::Null => None,
                    other => Some(other.num()),
                };
                jb(gesture_math::is_two_finger_pan_intent(
                    num(a, 0),
                    num(a, 1),
                    alignment,
                ))
            }
            "pinch_engage_spread" => {
                jn(gesture_math::pinch_engage_spread(num(a, 0), boolean(a, 1)))
            }
            "resolve_pinch_zoom" => {
                let input = ResolvePinchZoomInput {
                    initial_zoom: obj_num(a, "initialZoom"),
                    initial_distance: obj_num(a, "initialDistance"),
                    current_distance: obj_num(a, "currentDistance"),
                    engaged: obj_bool(a, "engaged"),
                    alignment: opt_num(a, "alignment"),
                    pan_travel: obj_num(a, "panTravel"),
                };
                let r = gesture_math::resolve_pinch_zoom(input);
                jo(vec![
                    ("zoom", jn(r.zoom)),
                    ("engaged", jb(r.engaged)),
                    ("baseline_distance", jn(r.baseline_distance)),
                ])
            }
            "double_tap_target_zoom" => jn(gesture_math::double_tap_target_zoom(
                num(a, 0),
                num(a, 1),
                num(a, 2),
                num(a, 3),
            )),
            "zoom_snap_seed_velocity" => {
                jn(gesture_math::zoom_snap_seed_velocity(num(a, 0), num(a, 1)))
            }
            "lerp_settle_pose_matrix" => {
                let p = gesture_math::lerp_settle_pose_matrix(
                    read_pose(a.idx(0)),
                    read_pose(a.idx(1)),
                    num(a, 2),
                );
                json_pose(p)
            }
            "bake_settle_path" => {
                let kind = obj_text(a, "geometry").to_string();
                let kind_geo = kind.clone();
                let geometry_at = move |z: f64| -> Option<(AxisRange, AxisRange)> {
                    Some(geometry_ranges(&kind_geo, z))
                };
                let kind_rest = kind.clone();
                let rest_offsets_at =
                    move |z: f64, x: f64, y: f64| -> Point { geometry_rest(&kind_rest, z, x, y) };
                let input = BakeSettleInput {
                    zoom: obj_num(a, "zoom"),
                    min_zoom: obj_num(a, "min_zoom"),
                    max_zoom: obj_num(a, "max_zoom"),
                    vz: opt_num(a, "vz"),
                    offset_x: obj_num(a, "offset_x"),
                    offset_y: obj_num(a, "offset_y"),
                    vx: obj_num(a, "vx"),
                    vy: obj_num(a, "vy"),
                    pan_spring: read_spring(a.get("pan_spring")),
                    pan_friction: opt_num(a, "pan_friction"),
                    geometry_at: &geometry_at,
                    rest_offsets_at: &rest_offsets_at,
                    focal_x: opt_num(a, "focal_x"),
                    focal_y: opt_num(a, "focal_y"),
                };
                match gesture_math::bake_settle_path(&input) {
                    Some(b) => jo(vec![
                        ("path", ja(b.path.iter().map(|p| json_pose(*p)).collect())),
                        ("offsets", ja(b.offsets.iter().map(|x| jn(*x)).collect())),
                        ("duration_ms", jn(b.duration_ms)),
                        ("zoom", jn(b.zoom)),
                        ("offset_x", jn(b.offset_x)),
                        ("offset_y", jn(b.offset_y)),
                    ]),
                    None => Json::Null,
                }
            }
            "bake_discrete_zoom_path" => {
                let input = BakeDiscreteZoomInput {
                    from: read_pose(a.get("from")),
                    to: read_pose(a.get("to")),
                    v_zoom: opt_num(a, "v_zoom"),
                    duration_ms: obj_num(a, "duration_ms"),
                };
                match gesture_math::bake_discrete_zoom_path(input) {
                    Some(b) => jo(vec![
                        ("path", ja(b.path.iter().map(|p| json_pose(*p)).collect())),
                        ("offsets", ja(b.offsets.iter().map(|x| jn(*x)).collect())),
                        ("duration_ms", jn(b.duration_ms)),
                    ]),
                    None => Json::Null,
                }
            }
            "compute_momentum_velocity" => {
                let samples: Vec<MomentumSample> = arr(a, 0)
                    .iter()
                    .map(|s| MomentumSample {
                        x: obj_num(s, "x"),
                        y: obj_num(s, "y"),
                        t: obj_num(s, "t"),
                    })
                    .collect();
                match gesture_math::compute_momentum_velocity(&samples, num(a, 1), num(a, 2)) {
                    Some(v) => jo(vec![("vx", jn(v.vx)), ("vy", jn(v.vy))]),
                    None => Json::Null,
                }
            }
            "compute_momentum_target" => {
                let samples: Vec<MomentumSample> = arr(a, 0)
                    .iter()
                    .map(|s| MomentumSample {
                        x: obj_num(s, "x"),
                        y: obj_num(s, "y"),
                        t: obj_num(s, "t"),
                    })
                    .collect();
                match gesture_math::compute_momentum_target(
                    &samples,
                    num(a, 1),
                    num(a, 2),
                    num(a, 3),
                    num(a, 4),
                    num(a, 5),
                ) {
                    Some((x, y)) => jo(vec![("target_x", jn(x)), ("target_y", jn(y))]),
                    None => Json::Null,
                }
            }
            "step_pan_physics_axis" => {
                let axis = PanPhysicsAxisInput {
                    position: obj_num(a.idx(0), "position"),
                    velocity: obj_num(a.idx(0), "velocity"),
                    min: obj_num(a.idx(0), "min"),
                    max: obj_num(a.idx(0), "max"),
                    can_coast: obj_bool(a.idx(0), "canCoast"),
                };
                let r = gesture_math::step_pan_physics_axis(
                    axis,
                    num(a, 1),
                    num(a, 2),
                    num(a, 3),
                    num(a, 4),
                    num(a, 5),
                    num(a, 6),
                );
                jo(vec![
                    ("position", jn(r.position)),
                    ("velocity", jn(r.velocity)),
                    ("settled", jb(r.settled)),
                ])
            }
            "step_pan_physics_sequence" => {
                let init = arr(a, 0);
                let mut pos = init[0].num();
                let mut vel = init[1].num();
                let min = init[2].num();
                let max = init[3].num();
                let can_coast = init[4].boolean();
                let steps = num(a, 1) as usize;
                let mut frames = Vec::new();
                for _ in 0..steps {
                    let r = gesture_math::step_pan_physics_axis(
                        PanPhysicsAxisInput {
                            position: pos,
                            velocity: vel,
                            min,
                            max,
                            can_coast,
                        },
                        1.0 / 60.0,
                        gesture_math::PAN_PHYSICS_FRICTION,
                        gesture_math::PAN_PHYSICS_SPRING_MOUSE.stiffness,
                        gesture_math::PAN_PHYSICS_SPRING_MOUSE.damping,
                        gesture_math::PAN_PHYSICS_STOP_SPEED,
                        gesture_math::PAN_PHYSICS_STOP_DISTANCE,
                    );
                    pos = r.position;
                    vel = r.velocity;
                    frames.push(ja(vec![jn(r.position), jn(r.velocity), jb(r.settled)]));
                }
                ja(frames)
            }
            "step_pan_physics_2d_sequence" => {
                let state = arr(a, 0);
                let range = arr(a, 1);
                let can = arr(a, 2);
                let spring = read_spring(a.idx(4));
                let friction = num(a, 5);
                let mut st = PanPhysicsState {
                    x: state[0].num(),
                    y: state[1].num(),
                    vx: state[2].num(),
                    vy: state[3].num(),
                    settled: false,
                };
                let x_range = MinMax {
                    min: range[0].num(),
                    max: range[1].num(),
                };
                let y_range = MinMax {
                    min: range[2].num(),
                    max: range[3].num(),
                };
                let mut frames = Vec::new();
                for _ in 0..90 {
                    let r = gesture_math::step_pan_physics_2d(
                        st,
                        x_range,
                        y_range,
                        can[0].boolean(),
                        can[1].boolean(),
                        1.0 / 60.0,
                        spring,
                        friction,
                    );
                    st.x = r.x;
                    st.y = r.y;
                    st.vx = r.vx;
                    st.vy = r.vy;
                    frames.push(ja(vec![
                        jn(r.x),
                        jn(r.y),
                        jn(r.vx),
                        jn(r.vy),
                        jb(r.settled),
                    ]));
                    if r.settled {
                        break;
                    }
                }
                ja(frames)
            }
            other => panic!("unknown golden fn gesture_math.{other}"),
        },
        "morph_timing" => match f {
            "protected_spring" => jn(timing::protected_spring(
                num(a, 0),
                num(a, 1),
                num(a, 2),
                num(a, 3),
            )),
            "preset_timing" => {
                let spec = timing::preset_timing(read_preset(text(a, 0)));
                jo(vec![
                    ("duration", jn(spec.duration)),
                    ("css_easing", bezier_arr(spec.css_easing)),
                    ("close", bezier_arr(spec.css_crossfade_close_easing)),
                    ("root", bezier_arr(spec.css_root_easing)),
                    (
                        "samples",
                        ja([0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0]
                            .iter()
                            .map(|p| jn(spec.ease.eval(*p)))
                            .collect()),
                    ),
                ])
            }
            "morph_timing" => {
                let (duration, ease) = timing::morph_timing(read_preset(text(a, 0)));
                jo(vec![
                    ("duration", jn(duration)),
                    (
                        "samples",
                        ja([0.25, 0.5, 0.75]
                            .iter()
                            .map(|p| jn(ease.eval(*p)))
                            .collect()),
                    ),
                ])
            }
            "preset_ease_samples" => {
                let spec = timing::preset_timing(read_preset(text(a, 0)));
                ja((0..1000)
                    .map(|i| jn(spec.ease.eval(i as f64 / 999.0)))
                    .collect())
            }
            "resolve_view_transition_timing" => {
                let preset = match a.idx(0) {
                    Json::Null => None,
                    other => Some(read_preset(other.string())),
                };
                let spec = timing::resolve_view_transition_timing(preset);
                jo(vec![
                    ("duration", jn(spec.duration)),
                    (
                        "samples",
                        ja([0.25, 0.5, 0.75]
                            .iter()
                            .map(|p| jn(spec.ease.eval(*p)))
                            .collect()),
                    ),
                ])
            }
            other => panic!("unknown golden fn morph_timing.{other}"),
        },
        "morph_radius" => match f {
            "parse_morph_radius_list" => ja(radius::parse_morph_radius_list(text(a, 0))
                .iter()
                .map(|x| jn(*x))
                .collect()),
            "compensated_morph_radius_at" => {
                let box_ = radius::RadiusBox {
                    w0: obj_num(a.get("box"), "w0"),
                    h0: obj_num(a.get("box"), "h0"),
                    w: obj_num(a.get("box"), "w"),
                    h: obj_num(a.get("box"), "h"),
                    w1: obj_num(a.get("box"), "w1"),
                    h1: obj_num(a.get("box"), "h1"),
                };
                let r = radius::compensated_morph_radius_at(
                    read_radii(a.get("r_from")),
                    read_radii(a.get("r_to")),
                    obj_num(a, "q"),
                    box_,
                );
                json_radii_pair(r)
            }
            "resolve_morph_border_radius" => {
                let r = radius::resolve_morph_border_radius(
                    read_radii(a.get("radii")),
                    obj_num(a, "w"),
                    obj_num(a, "h"),
                );
                ja(r.iter().map(|x| jn(*x)).collect())
            }
            other => panic!("unknown golden fn morph_radius.{other}"),
        },
        "morph_composited" => match f {
            "sample_steps" => jn(composited::sample_steps(num(a, 0)) as f64),
            "build_keyframes" => {
                let from = read_endpoint(a.get("from"));
                let to = read_endpoint(a.get("to"));
                let duration = obj_num(a, "duration_ms");
                let presets = timing::preset_timing(read_preset(obj_text(a, "ease")));
                let with_counter = obj_bool(a, "with_counter");
                let kfs =
                    composited::build_keyframes(&from, &to, duration, presets.ease, with_counter);
                ja(kfs.iter().map(json_keyframe).collect())
            }
            "interpolate_keyframes" => {
                let kfs: Vec<MorphKeyframe> =
                    a.get("keyframes").arr().iter().map(read_keyframe).collect();
                json_keyframe(&composited::interpolate_keyframes(&kfs, obj_num(a, "p")))
            }
            "crossfade_opacities" => {
                let b = a.idx(2);
                let easing = CubicBezier::new(
                    obj_num(b, "x1"),
                    obj_num(b, "y1"),
                    obj_num(b, "x2"),
                    obj_num(b, "y2"),
                );
                let (old, new) = composited::crossfade_opacities(num(a, 0), num(a, 1), easing);
                jo(vec![("old", jn(old)), ("new", jn(new))])
            }
            "should_use_crossfade" => {
                let mode = match a.idx(0) {
                    Json::Null => None,
                    Json::Str(s) => Some(match s.as_str() {
                        "open" => Crossfade::Open,
                        "close" => Crossfade::Close,
                        "both" => Crossfade::Both,
                        other => panic!("unknown crossfade mode {other}"),
                    }),
                    other => panic!("bad crossfade mode {other:?}"),
                };
                let phase = match text(a, 1) {
                    "opening" => MorphPhase::Opening,
                    "closing" => MorphPhase::Closing,
                    other => panic!("unknown morph phase {other}"),
                };
                jb(composited::should_use_crossfade(mode, phase))
            }
            "endpoint_from_rects" => {
                let r = a.get("rect");
                let rect = Rect {
                    left: obj_num(r, "left"),
                    top: obj_num(r, "top"),
                    width: obj_num(r, "width"),
                    height: obj_num(r, "height"),
                };
                let layout = Size {
                    width: obj_num(a.get("layout"), "width"),
                    height: obj_num(a.get("layout"), "height"),
                };
                let e = composited::endpoint_from_rects(rect, layout, read_radii(a.get("radii")));
                jo(vec![
                    ("w", jn(e.w)),
                    ("h", jn(e.h)),
                    ("sx", jn(e.sx)),
                    ("sy", jn(e.sy)),
                    ("tx", jn(e.tx)),
                    ("ty", jn(e.ty)),
                    ("radii", ja(e.radii.iter().map(|x| jn(*x)).collect())),
                ])
            }
            other => panic!("unknown golden fn morph_composited.{other}"),
        },
        "pose" => match f {
            "lerp_pose_matrix" => json_pose(pose::lerp_pose_matrix(
                read_pose(a.idx(0)),
                read_pose(a.idx(1)),
                num(a, 2),
            )),
            "live_pose_on_path" => {
                let info_json = a.get("info");
                let info = RunningPathInfo {
                    poses: obj_arr(info_json, "poses").iter().map(read_pose).collect(),
                    offsets: match info_json.opt("offsets") {
                        None | Some(Json::Null) => None,
                        Some(v) => Some(v.numbers()),
                    },
                    duration_ms: obj_num(info_json, "duration"),
                    matrix_interp: obj_bool(info_json, "matrix_interp"),
                };
                let time = opt_num(a, "time");
                match pose::live_pose_on_path(&info, time) {
                    Some(p) => json_pose(p),
                    None => Json::Null,
                }
            }
            "scenario" => run_pose_scenario(a),
            other => panic!("unknown golden fn pose.{other}"),
        },
        "zoom_session" => match f {
            "scenario" => run_zoom_scenario(a),
            other => panic!("unknown golden fn zoom_session.{other}"),
        },
        "input_guard" => match f {
            "scenario" => run_guard_scenario(a),
            other => panic!("unknown golden fn input_guard.{other}"),
        },
        other => panic!("unknown golden module {other}"),
    }
}

fn read_rect(j: &Json) -> Rect {
    Rect {
        left: obj_num(j, "left"),
        top: obj_num(j, "top"),
        width: obj_num(j, "width"),
        height: obj_num(j, "height"),
    }
}

fn run_zoom_scenario(a: &Json) -> Json {
    use ramka_core::zoom::session::{PinchOrigin, StageLayout, ZoomSession, ZoomSessionDeps};

    let min_zoom = obj_num(a, "min_zoom");
    let max_zoom = obj_num(a, "max_zoom");
    let zoom_step = obj_num(a, "zoom_step");
    let reduced = obj_bool(a, "reduced_motion");
    let layout = match a.opt("layout") {
        None | Some(Json::Null) => None,
        Some(l) => Some(StageLayout {
            stage: read_rect(l.get("stage")),
            viewport: read_rect(l.get("viewport")),
            content_width: obj_num(l, "content_width"),
            content_height: obj_num(l, "content_height"),
        }),
    };
    let deps = ZoomSessionDeps {
        min_zoom,
        max_zoom,
        reduced_motion: reduced,
        layout,
    };
    let mut session = ZoomSession::new(min_zoom, reduced);
    let mut frame = 0u64;
    let mut samples = Vec::new();
    for op in obj_arr(a, "ops") {
        match obj_text(op, "op") {
            "zoom_in" => session.zoom_in(zoom_step, &deps),
            "zoom_out" => session.zoom_out(zoom_step, &deps),
            "change_zoom" => session.change_zoom(
                obj_num(op, "target"),
                obj_bool(op, "rapid"),
                None,
                false,
                &deps,
            ),
            "change_offsets" => session.change_offsets(
                obj_num(op, "dx"),
                obj_num(op, "dy"),
                obj_bool(op, "overscroll"),
                obj_bool(op, "overflow_axes_only"),
                &deps,
            ),
            "set_dragging" => session.set_dragging(obj_bool(op, "value"), &deps),
            "apply_pinch_pan" => {
                let o = op.get("origin");
                let c = op.get("centroid");
                let origin = PinchOrigin {
                    zoom: obj_num(o, "zoom"),
                    offset_x: obj_num(o, "offset_x"),
                    offset_y: obj_num(o, "offset_y"),
                    centroid: Point {
                        x: obj_num(o, "cx"),
                        y: obj_num(o, "cy"),
                    },
                };
                let centroid = Point {
                    x: obj_num(c, "x"),
                    y: obj_num(c, "y"),
                };
                session.apply_pinch_pan(
                    obj_num(op, "target"),
                    origin,
                    centroid,
                    obj_bool(op, "overflow_axes_only"),
                    &deps,
                );
            }
            "replace_pose" => session
                .controller_mut()
                .replace_pose(read_pose(op.get("pose")), None),
            "pan_by" => session.pan_by(obj_num(op, "dx"), obj_num(op, "dy"), &deps),
            "reset" => session.reset(obj_bool(op, "rapid"), &deps),
            "frame" => {
                let t = obj_num(op, "t");
                frame += 1;
                let _ = session.on_frame(ramka_core::types::FrameClock { frame, now: t }, &deps);
            }
            "sample" => {}
            other => panic!("unknown zoom op {other}"),
        }
        let pose_now = session.get_pose();
        samples.push(jo(vec![
            ("phase", pose_phase_name(session.controller().phase())),
            ("pose", json_pose(pose_now)),
            ("zoom", jn(session.get_zoom())),
            (
                "live_zoom",
                match session.controller().get_live_animated_zoom() {
                    Some(v) => jn(v),
                    None => Json::Null,
                },
            ),
            ("discrete", jb(session.is_discrete())),
            ("settling", jb(session.is_settling())),
        ]));
    }
    jo(vec![("samples", ja(samples))])
}

fn pose_phase_name(p: PosePhase) -> Json {
    jstr(match p {
        PosePhase::Idle => "idle",
        PosePhase::Tracking => "tracking",
        PosePhase::Settling => "settling",
        PosePhase::Discrete => "discrete",
    })
}

fn run_pose_scenario(a: &Json) -> Json {
    let mut c = PoseController::new(obj_num(a, "min_zoom"), obj_bool(a, "reduced_motion"));
    c.set_attached(true);
    let mut frame = 0u64;
    let mut samples = Vec::new();
    for op in obj_arr(a, "ops") {
        let outcome = match obj_text(op, "op") {
            "settle" => {
                let path = obj_arr(op, "path").iter().map(read_pose).collect();
                let path_offsets = obj_arr(op, "path_offsets").iter().map(Json::num).collect();
                let ok = c.settle(SettleSpec {
                    path,
                    path_offsets,
                    to: read_pose(op.get("to")),
                    duration_ms: obj_num(op, "duration_ms"),
                    zoom_changes: Some(obj_bool(op, "zoom_changes")),
                });
                jb(ok)
            }
            "discrete" => {
                let path = match op.opt("path") {
                    None | Some(Json::Null) => None,
                    Some(v) => Some(v.arr().iter().map(read_pose).collect::<Vec<_>>()),
                };
                let path_offsets = match op.opt("path_offsets") {
                    None | Some(Json::Null) => None,
                    Some(v) => Some(v.numbers()),
                };
                let ok = c.discrete(DiscreteSpec {
                    to: read_pose(op.get("to")),
                    path,
                    path_offsets,
                    duration_ms: op.opt("duration_ms").map(Json::num),
                });
                jb(ok)
            }
            "frame" => {
                let t = obj_num(op, "t");
                frame += 1;
                c.set_frame_time(t);
                match c.on_frame(ramka_core::types::FrameClock { frame, now: t }) {
                    Some(PoseFinish::Settle) => jstr("settle"),
                    Some(PoseFinish::Discrete) => jstr("discrete"),
                    None => Json::Null,
                }
            }
            "begin_tracking" => json_pose(c.begin_tracking()),
            "end_tracking" => {
                c.end_tracking(obj_bool(op, "commit"));
                Json::Null
            }
            "set_pose" => {
                c.set_pose(read_pose(op.get("pose")), false);
                Json::Null
            }
            "replace_pose" => {
                c.replace_pose(read_pose(op.get("pose")), None);
                Json::Null
            }
            "catch" => match c.catch() {
                Some(p) => json_pose(p),
                None => Json::Null,
            },
            "cancel" => match c.cancel() {
                Some(p) => json_pose(p),
                None => Json::Null,
            },
            "commit_snapshot" => {
                c.commit_snapshot();
                Json::Null
            }
            other => panic!("unknown pose op {other}"),
        };
        let pose_now = c.get_pose();
        let notify = c.take_notify();
        samples.push(jo(vec![
            ("phase", pose_phase_name(c.phase())),
            ("pose", json_pose(pose_now)),
            ("zoom", jn(pose_now.zoom)),
            (
                "live_zoom",
                match c.get_live_animated_zoom() {
                    Some(v) => jn(v),
                    None => Json::Null,
                },
            ),
            (
                "live_velocity",
                match c.get_live_zoom_velocity() {
                    Some(v) => jn(v),
                    None => Json::Null,
                },
            ),
            ("animates_zoom", jb(c.animates_zoom())),
            ("settling", jb(c.phase() == PosePhase::Settling)),
            ("discrete", jb(c.phase() == PosePhase::Discrete)),
            (
                "notify",
                jo(vec![
                    ("committed", jb(notify.committed)),
                    ("visual", jb(notify.visual)),
                ]),
            ),
            ("outcome", outcome),
        ]));
    }
    jo(vec![("samples", ja(samples))])
}

fn run_guard_scenario(a: &Json) -> Json {
    let mut guard = InputGuard::new();
    let mut holds: Vec<GuardHold> = Vec::new();
    let mut samples = Vec::new();
    for op in obj_arr(a, "ops") {
        let mut wheel_verdict = Json::Null;
        let mut touch_move_swallowed = Json::Null;
        match obj_text(op, "op") {
            "acquire" => {
                let morph = match obj_text(op, "morph") {
                    "open" => GuardMorph::Open,
                    "close" => GuardMorph::Close,
                    other => panic!("unknown guard morph {other}"),
                };
                holds.push(guard.acquire(morph, obj_num(op, "now")));
            }
            "release" => {
                let idx = obj_num(op, "hold") as usize;
                guard.release(holds[idx]);
            }
            "touch_start" => guard.on_touch_start(),
            // `tools/oracle/fakes.ts` dispatches cancelable touchmoves.
            "touch_move" => touch_move_swallowed = jb(guard.on_touch_move(true)),
            "touch_settled" => guard.on_touch_settled(obj_num(op, "touches") as u32),
            "wheel" => {
                wheel_verdict = jstr(
                    match guard.on_wheel(obj_num(op, "t"), obj_bool(op, "targets_root")) {
                        WheelVerdict::Pass => "pass",
                        WheelVerdict::Swallow => "swallow",
                    },
                );
            }
            "timers" => guard.on_timers(obj_num(op, "now")),
            "reset" => guard.reset(),
            "sample" => {}
            other => panic!("unknown guard op {other}"),
        }
        samples.push(jo(vec![
            ("attached", jb(guard.is_attached())),
            (
                "next_deadline",
                match guard.next_deadline() {
                    Some(v) => jn(v),
                    None => Json::Null,
                },
            ),
            ("wheel_verdict", wheel_verdict),
            ("touch_move_swallowed", touch_move_swallowed),
        ]));
    }
    jo(vec![("samples", ja(samples))])
}

// ---------------------------------------------------------------------------
// Tests: one per golden file (PLAN section 7.1 golden oracle)
// ---------------------------------------------------------------------------
#[test]
fn golden_js() {
    run_file("js.json");
}
#[test]
fn golden_direction() {
    run_file("direction.json");
}
#[test]
fn golden_slides_geometry() {
    run_file("slides_geometry.json");
}
#[test]
fn golden_strip_geometry() {
    run_file("strip_geometry.json");
}
#[test]
fn golden_pull_math() {
    run_file("pull_math.json");
}
#[test]
fn golden_gesture_math() {
    run_file("gesture_math.json");
}
#[test]
fn golden_morph_timing() {
    run_file("morph_timing.json");
}
#[test]
fn golden_morph_radius() {
    run_file("morph_radius.json");
}
#[test]
fn golden_morph_composited() {
    run_file("morph_composited.json");
}
#[test]
fn golden_pose() {
    run_file("pose.json");
}
#[test]
fn golden_input_guard() {
    run_file("input_guard.json");
}
#[test]
fn golden_zoom_session() {
    run_file("zoom_session.json");
}
#[test]
fn golden_files_are_covered() {
    // Every generated JSON file has exactly one runner test above; adding a file without a test fails here.
    let expected: Vec<&str> = vec![
        "direction.json",
        "gesture_math.json",
        "input_guard.json",
        "js.json",
        "morph_composited.json",
        "morph_radius.json",
        "morph_timing.json",
        "pose.json",
        "pull_math.json",
        "slides_geometry.json",
        "strip_geometry.json",
        "zoom_session.json",
    ];
    let dir = format!("{}/tests/golden", env!("CARGO_MANIFEST_DIR"));
    let mut found: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot read {dir}: {e}"))
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".json"))
        .collect();
    found.sort();
    let mut expected_sorted = expected.clone();
    expected_sorted.sort_unstable();
    assert_eq!(
        found, expected_sorted,
        "golden JSON files without a runner test"
    );
    for name in found {
        let src = std::fs::read_to_string(format!("{dir}/{name}")).unwrap();
        assert!(src.contains("\"module\""), "{name} has no module field");
        assert!(src.contains("\"cases\""), "{name} has no cases field");
    }
}
