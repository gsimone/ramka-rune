// O-ORACLE: generate crates/ramka-core/tests/golden/*.json by executing the reference ramka TS under Bun.
//
// Reference checkout: $RAMKA_REF (default <repo>/reference/ramka). Every case records the called reference
// function, its arguments and the exact value the TS produced. The Rust runner
// (crates/ramka-core/tests/golden.rs) replays each case against the port.
//
// Cases are dense grids + deterministic seeded pseudo-random inputs (mulberry32, seed fixed per file), so a
// mismatch points at a porting slip, not at a hand-picked vector. Cases carry the spec id they exercise.
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const HERE = import.meta.dir;
const REPO = resolve(HERE, "../..");
const REF = process.env.RAMKA_REF ?? join(REPO, "reference/ramka");
const L = join(REF, "packages/ramka/src/lightbox");
const OUT = join(REPO, "crates/ramka-core/tests/golden");

if (!(await Bun.file(join(L, "gesture-math.ts")).exists())) {
  console.error("O-ORACLE: reference checkout not found at " + REF + " (set RAMKA_REF)");
  process.exit(1);
}

const gm: any = await import(join(L, "gesture-math.ts"));
const pm: any = await import(join(L, "pull-math.ts"));
const direction: any = await import(join(L, "lightbox-direction.ts"));
const slides: any = await import(join(L, "lightbox-slides-geometry.ts"));
const stripGeo: any = await import(join(L, "lightbox-thumbnail-strip-geometry.ts"));
const timing: any = await import(join(L, "vt-timing.ts"));
const radiusMod: any = await import(join(L, "vt-morph-radius.ts"));
const poseMod: any = await import(join(L, "pose-controller.ts"));
const guardMod: any = await import(join(L, "vt-input-guard.ts"));
const fakes: any = await import(join(HERE, "fakes.ts"));

type Json = null | boolean | number | string | Json[] | { [k: string]: Json };
type Case = { fn: string; args: Json; expect: Json; spec: string };

const files = new Map<string, { module: string; cases: Case[] }>();
function add(file: string, moduleName: string, fn: string, args: Json, expect: Json, spec: string) {
  let f = files.get(file);
  if (!f) {
    f = { module: moduleName, cases: [] };
    files.set(file, f);
  }
  // JSON cannot carry NaN/Infinity; refuse rather than silently serialising null.
  const check = (v: Json, path: string): void => {
    if (typeof v === "number" && !Number.isFinite(v)) {
      throw new Error("non-finite number at " + file + "/" + fn + path + ": " + v);
    }
    if (Array.isArray(v)) v.forEach((x, i) => check(x, path + "[" + i + "]"));
    else if (v && typeof v === "object") for (const [k, x] of Object.entries(v)) check(x, path + "." + k);
  };
  check(args, ".args");
  check(expect, ".expect");
  f.cases.push({ fn, args, expect, spec });
}

// mulberry32 - deterministic, dependency-free.
function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const r = rng(0x5eed);
const uni = (lo: number, hi: number) => lo + (hi - lo) * r();
const pick = <T>(xs: T[]): T => xs[Math.floor(r() * xs.length)]!;
const pose = (p: { zoom: number; offsetX: number; offsetY: number }) => ({
  zoom: p.zoom,
  offset_x: p.offsetX,
  offset_y: p.offsetY,
});
const round = (v: number, d: number) => gm.round(v, d);

// ---------------------------------------------------------------------------
// js primitives (GES-010...012)
// ---------------------------------------------------------------------------
{
  const rounds = [1.23456, 1.23556, 0.3, 2.7, 2.5, -2.5, -0.5, 1.005, 4.199999999, -1.2345, 0.05, 0.15, 1e-7];
  for (const v of rounds) for (const d of [0, 1, 2, 3, 5]) add("js.json", "js", "round_to", [v, d], round(v, d), "GES-012");
  for (let i = 0; i < 25; i++) {
    const v = uni(-1000, 1000), d = Math.floor(uni(0, 7));
    add("js.json", "js", "round_to", [v, d], round(v, d), "GES-012");
  }
  const clampRows: [number, number, number][] = [
    [5, 0, 10], [-3, 0, 10], [42, 0, 10], [5, 10, 0], [-0.0, 0, 1],
  ];
  for (const [v, lo, hi] of clampRows) add("js.json", "js", "clamp", [v, lo, hi], gm.clamp(v, lo, hi), "GES-011");
  for (let i = 0; i < 20; i++) {
    const v = uni(-100, 100), a = uni(-50, 0), b = uni(0, 50);
    add("js.json", "js", "clamp", [v, a, b], gm.clamp(v, a, b), "GES-011");
  }
  const dists: [number, number, number, number][] = [[0, 0, 3, 4], [1, 2, 4, 6], [-3, -4, 0, 0], [10, 10, 10, 10]];
  for (const [ax, ay, bx, by] of dists) add("js.json", "js", "distance", [ax, ay, bx, by], gm.distance(ax, ay, bx, by), "GES-010");
  for (let i = 0; i < 15; i++) {
    const ax = uni(-500, 500), ay = uni(-500, 500), bx = uni(-500, 500), by = uni(-500, 500);
    add("js.json", "js", "distance", [ax, ay, bx, by], gm.distance(ax, ay, bx, by), "GES-010");
  }
  for (const [x, y] of [[3, 4], [-3, -4], [0, 0], [1e6, 1e6]]) add("js.json", "js", "hypot", [x, y], Math.hypot(x, y), "GES-003");
  for (const [a, b, t] of [[0, 10, 0.25], [-5, 5, 0.5], [1, 2, 2]]) add("js.json", "js", "lerp", [a, b, t], a + (b - a) * t, "MOR-005");
  for (const x of [0, -0, 1, -1, 0.5, -0.5]) add("js.json", "js", "js_sign", [x], Math.sign(x), "GES-003");
  for (const x of [0, -0, 0.5, -0.5, 1.5, -1.5, 2.5]) add("js.json", "js", "js_round", [x], Math.round(x), "GES-003");
}

// ---------------------------------------------------------------------------
// direction (GES-103, RTL-002...005, UI-107)
// ---------------------------------------------------------------------------
{
  for (const dir of ["ltr", "rtl"]) {
    for (const p of [0, 1, -0, -1, 123.5, -123.5, 1e6]) {
      add("direction.json", "direction", "inline_from_physical_scroll", [p, dir], direction.readInlineScroll({ scrollLeft: p }, dir), "RTL-002");
      {
        // writeInlineScroll returns void; execute it against a minimal element and read back the
        // physical scrollLeft it assigns (L/lightbox-direction.ts:32-52).
        const viewport: any = { scrollLeft: 0 };
        direction.writeInlineScroll(viewport, dir, p);
        add("direction.json", "direction", "physical_scroll_from_inline", [p, dir], viewport.scrollLeft, "RTL-002");
      }
    }
    for (let i = 0; i < 12; i++) {
      const left = uni(-2000, 2000), width = uni(1, 600), ref = uni(0, 2000);
      add("direction.json", "direction", "to_inline_offset", [left, width, ref, dir], direction.toInlineOffset(left, width, ref, dir), "RTL-003");
    }
    for (const key of ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "a"]) {
      add("direction.json", "direction", "arrow_key_index_delta", [key, dir], direction.arrowKeyIndexDelta(key, dir), "RTL-004");
    }
    add("direction.json", "direction", "inline_axis_sign", [dir], direction.inlineAxisSign(dir), "RTL-005");
    for (const t of [0, 37.5, -37.5, 1000]) add("direction.json", "direction", "inline_track_translate_x", [t, dir], direction.inlineTrackTranslateX(t, dir), "UI-502");
  }
}

// ---------------------------------------------------------------------------
// slides geometry (GES-101...107, B.11)
// ---------------------------------------------------------------------------
function geom(o: { offsets: number[]; base: number; step: number; count: number }) {
  return { offsets: o.offsets, base: o.base, step: o.step, count: o.count };
}
function makeViewport(clientWidth: number, boxes: { left: number; width: number }[]) {
  const nodes: any[] = boxes.map((b) => ({
    offsetLeft: b.left,
    offsetWidth: b.width,
    getBoundingClientRect: () => ({ left: b.left, width: b.width, top: 0, height: 0, right: b.left + b.width, bottom: 0 }),
  }));
  const vp: any = {
    clientWidth,
    clientHeight: 700,
    scrollWidth: clientWidth,
    scrollLeft: 0,
    offsetLeft: 0,
    offsetParent: null,
    querySelectorAll: () => nodes,
    getBoundingClientRect: () => ({ left: 0, width: clientWidth, top: 0, height: 0, right: clientWidth, bottom: 0 }),
  };
  for (const n of nodes) n.offsetParent = vp;
  return vp;
}
{
  const layouts: { cw: number; boxes: { left: number; width: number }[] }[] = [
    { cw: 1000, boxes: [{ left: 0, width: 400 }, { left: 420, width: 600 }, { left: 1040, width: 300 }] },
    { cw: 1000, boxes: [{ left: 0, width: 1000 }, { left: 1000, width: 1000 }, { left: 2000, width: 1000 }] },
    { cw: 468, boxes: [{ left: 476, width: 468 }, { left: 944, width: 468 }, { left: 1412, width: 468 }] },
    { cw: 800, boxes: [] },
    { cw: 800, boxes: [{ left: 0, width: 0 }] },
    { cw: 640, boxes: [{ left: 0, width: 640 }, { left: 660, width: 480 }, { left: 1160, width: 640 }, { left: 1820, width: 320 }] },
  ];
  for (let i = 0; i < 10; i++) {
    const n = 1 + Math.floor(r() * 5);
    const cw = uni(300, 1400);
    const boxes: { left: number; width: number }[] = [];
    let x = uni(-100, 100);
    for (let k = 0; k < n; k++) {
      const w = uni(100, 900);
      boxes.push({ left: x, width: w });
      x += w + uni(0, 60);
    }
    layouts.push({ cw, boxes });
  }
  for (const layout of layouts) {
    for (const dir of ["ltr", "rtl"]) {
      const m = slides.measureSlidesGeometry(makeViewport(layout.cw, layout.boxes), dir);
      const args = {
        measure: { client_width: layout.cw, client_height: 700, scroll_width: layout.cw + 200, slides: layout.boxes.map((b, i) => ({ index: i, left: b.left, width: b.width })) },
        dir,
      };
      add("slides_geometry.json", "slides_geometry", "measure_slides_geometry", args, geom(m), "GES-101");
      add("slides_geometry.json", "slides_geometry", "slides_geometry_is_uniform", { geometry: geom(m) }, slides.slidesGeometryIsUniform(m), "GES-102");
      add("slides_geometry.json", "slides_geometry", "slides_geometry_equal", { a: geom(m), b: geom(m) }, slides.slidesGeometryEqual(m, m), "GES-102");
      const changed = { ...geom(m), base: m.base + 0.0001 };
      add("slides_geometry.json", "slides_geometry", "slides_geometry_equal", { a: geom(m), b: changed }, slides.slidesGeometryEqual(m, changed), "GES-102");
      for (const idx of [-1, 0, 1, m.count - 1, m.count, m.count + 2]) {
        add("slides_geometry.json", "slides_geometry", "slide_inline_position_for_index", { index: idx, geometry: geom(m) }, slides.slideInlinePositionForIndex(idx, m), "GES-105");
      }
      for (const p of [-600, -40.5, 0, 200, 468, m.base, m.base + m.step / 2, m.base + m.step, m.base + 2 * m.step, 1e6]) {
        add("slides_geometry.json", "slides_geometry", "slide_index_from_inline_position", { inline: p, geometry: geom(m) }, slides.slideIndexFromInlinePosition(p, m), "GES-106");
        add("slides_geometry.json", "slides_geometry", "slides_scroll_progress_at", { inline: p, geometry: geom(m) }, slides.slidesScrollProgressAt(p, m), "GES-107");
      }
    }
  }
  // B.11 fixed anchors: RTL physical offsetLeft is 0/-W/-2W; the inset case is track-local.
  const fixedRows = [
    { dir: "rtl", cw: 1000, boxes: [{ left: 0, width: 1000 }, { left: -1000, width: 1000 }, { left: -2000, width: 1000 }] },
    { dir: "rtl", cw: 1000, boxes: [{ left: 0, width: 400 }, { left: -420, width: 600 }, { left: -1040, width: 300 }] },
    { dir: "ltr", cw: 468, boxes: [{ left: 0, width: 468 }, { left: 468, width: 468 }, { left: 936, width: 468 }] },
  ];
  for (const row of fixedRows) {
    const m = slides.measureSlidesGeometry(makeViewport(row.cw, row.boxes), row.dir);
    const args = {
      measure: { client_width: row.cw, client_height: 700, scroll_width: row.cw + 400, slides: row.boxes.map((b, i) => ({ index: i, left: b.left, width: b.width })) },
      dir: row.dir,
    };
    add("slides_geometry.json", "slides_geometry", "measure_slides_geometry", args, geom(m), "GES-101");
    add("slides_geometry.json", "slides_geometry", "slides_geometry_is_uniform", { geometry: geom(m) }, slides.slidesGeometryIsUniform(m), "GES-102");
    for (const idx of [-1, 0, 1, 2, 5]) {
      add("slides_geometry.json", "slides_geometry", "slide_inline_position_for_index", { index: idx, geometry: geom(m) }, slides.slideInlinePositionForIndex(idx, m), "GES-105");
    }
    for (const ip of [-600, 0, 499, 500, 500.0001, 1400, 1500, 1600, 2600, -40, 455, 456]) {
      add("slides_geometry.json", "slides_geometry", "slide_index_from_inline_position", { inline: ip, geometry: geom(m) }, slides.slideIndexFromInlinePosition(ip, m), "GES-106");
      add("slides_geometry.json", "slides_geometry", "slides_scroll_progress_at", { inline: ip, geometry: geom(m) }, slides.slidesScrollProgressAt(ip, m), "GES-107");
    }
  }
  for (const p of [-50, 0, 50, 100, 250, 400, 500]) {
    const g = { offsets: [0, 100, 400], base: 0, step: 200, count: 3 };
    add("slides_geometry.json", "slides_geometry", "slides_scroll_progress_at", { inline: p, geometry: g }, slides.slidesScrollProgressAt(p, g), "GES-107");
    add("slides_geometry.json", "slides_geometry", "slide_index_from_inline_position", { inline: p, geometry: g }, slides.slideIndexFromInlinePosition(p, g), "GES-106");
  }
  const uniformRows: [number[], boolean][] = [[[0, 1000, 2000.9], true], [[0, 1000, 2001], false]];
  for (const [offsets, uniform] of uniformRows) {
    const g = { offsets: [...offsets], base: 0, step: 1000, count: offsets.length };
    add("slides_geometry.json", "slides_geometry", "slides_geometry_is_uniform", { geometry: g }, slides.slidesGeometryIsUniform(g), "GES-102");
    void uniform;
  }
  for (const cw of [0, 500, 1000, 2500]) {
    add("slides_geometry.json", "slides_geometry", "slides_pmax", { measure: { client_width: cw, client_height: 0, scroll_width: 1000, slides: [] } }, Math.max(0, 1000 - cw), "GES-104");
  }
}

// ---------------------------------------------------------------------------
// thumbnail strip geometry (UI-501...504, UI-512)
// ---------------------------------------------------------------------------
function makeThumbs(boxes: { left: number; width: number }[]) {
  return boxes.map((b) => ({
    offsetLeft: b.left,
    offsetWidth: b.width,
    getBoundingClientRect: () => ({ left: b.left, width: b.width, top: 0, height: 0, right: b.left + b.width, bottom: 0 }),
  }));
}
{
  const layouts: { left: number; width: number }[][] = [
    [{ left: 0, width: 72 }, { left: 82, width: 72 }, { left: 164, width: 72 }, { left: 246, width: 72 }],
    [{ left: 0, width: 72 }, { left: 82, width: 120 }, { left: 212, width: 72 }],
    [],
    [{ left: 0, width: 0 }],
  ];
  for (let i = 0; i < 8; i++) {
    const n = Math.floor(r() * 6);
    const boxes: { left: number; width: number }[] = [];
    let x = uni(0, 30);
    for (let k = 0; k < n; k++) {
      const w = uni(40, 150);
      boxes.push({ left: x, width: w });
      x += w + uni(5, 20);
    }
    layouts.push(boxes);
  }
  for (const boxes of layouts) {
    for (const dir of ["ltr", "rtl"]) {
      const m = stripGeo.measureThumbTravels(makeThumbs(boxes), dir);
      add("strip_geometry.json", "strip_geometry", "measure_thumb_travels",
        { measure: { root_client_width: 800, thumbs: boxes.map((b, i) => ({ index: i, left: b.left, width: b.width })) }, dir },
        { travels: m.travels, widths: m.widths }, "UI-501");
      add("strip_geometry.json", "strip_geometry", "thumb_travels_are_uniform", { travels: m.travels }, stripGeo.thumbTravelsAreUniform(m.travels), "UI-504");
      add("strip_geometry.json", "strip_geometry", "thumb_travels_equal", { a: m.travels, b: m.travels }, stripGeo.thumbTravelsEqual(m.travels, m.travels), "UI-504");
      for (const p of [0, 0.25, 0.5, 0.75, 1, -0.5, 1.5]) {
        add("strip_geometry.json", "strip_geometry", "thumb_travel_at_progress", { travels: m.travels, progress: p }, stripGeo.thumbTravelAtProgress(m.travels, p), "UI-502");
      }
      for (const t of [0, 50, -50, 1000]) add("strip_geometry.json", "strip_geometry", "track_translate_x", [t, dir], direction.inlineTrackTranslateX(t, dir), "UI-502");
    }
  }
  const variants: number[][] = [[0, 100, 200, 200.9], [0, 100, 200, 201], [0, -100, -200], [10], [], [0, 0.4]];
  for (const a of variants) {
    add("strip_geometry.json", "strip_geometry", "thumb_travels_are_uniform", { travels: a }, stripGeo.thumbTravelsAreUniform(a), "UI-504");
    for (const b of variants) add("strip_geometry.json", "strip_geometry", "thumb_travels_equal", { a, b }, stripGeo.thumbTravelsEqual(a, b), "UI-504");
  }
  const padRows: [number, number[]][] = [[800, [72, 72, 72]], [800, [60, 80]], [100, [200]], [800, []], [800, [0, 72]], [320, [40]], [320, [80, 40, 80]]];
  for (const [root, widths] of padRows) {
    const first = widths[0] ?? 0;
    const last = widths[widths.length - 1] ?? first;
    const exp = first > 0 ? [Math.max(0, (root - first) / 2), Math.max(0, (root - last) / 2)] : null;
    add("strip_geometry.json", "strip_geometry", "midline_padding", { root_client_width: root, widths }, exp, "UI-503");
  }
}

// ---------------------------------------------------------------------------
// pull math (GES-803...807, 809a, B.10)
// ---------------------------------------------------------------------------
{
  const rows: [number, number][] = [[0, 0], [0, 5], [0, 50], [0, 100], [0, 300], [0, 500], [0, 1e5], [0, -40], [30, 60], [1e5, 60], [-1e5, 60], [10, -40], [0, 6], [20, 0], [-15, -120]];
  for (const [dx, dy] of rows) {
    const t = pm.computePullTransform(dx, dy, 100, 0.85);
    add("pull_math.json", "pull_math", "compute_pull_transform", [dx, dy, 100, 0.85], { x: t.x, y: t.y, scale: t.scale, progress: t.progress }, "GES-803");
  }
  for (let i = 0; i < 25; i++) {
    const dx = uni(-500, 500), dy = uni(-200, 500), d = uni(20, 300), s = uni(0.1, 1);
    const t = pm.computePullTransform(dx, dy, d, s);
    add("pull_math.json", "pull_math", "compute_pull_transform", [dx, dy, d, s], { x: t.x, y: t.y, scale: t.scale, progress: t.progress }, "GES-803");
  }
  const sampleSets: { y: number; t: number }[][] = [
    [], [{ y: 10, t: 5 }], [{ y: 0, t: 100 }, { y: 50, t: 100 }],
    [{ y: 0, t: 0 }, { y: 20, t: 50 }, { y: 100, t: 200 }], [{ y: 100, t: 0 }, { y: 0, t: 100 }],
  ];
  for (let i = 0; i < 15; i++) {
    const n = Math.floor(uni(0, 6));
    const ss: { y: number; t: number }[] = [];
    let t = 0;
    for (let k = 0; k < n; k++) {
      t += uni(0, 40);
      ss.push({ y: uni(-200, 200), t });
    }
    sampleSets.push(ss);
  }
  for (const ss of sampleSets) add("pull_math.json", "pull_math", "compute_pull_velocity", [ss], pm.computePullVelocity(ss), "GES-805");
  const axisRows: [number, number, number][] = [[3, 3, 6], [2, 40, 6], [40, 2, 6], [30, 30, 6], [4.24, 4.24, 6], [4.25, 4.25, 6], [0, 6, 6], [-6, 0, 6], [5.99, 0, 6]];
  for (const [dx, dy, lock] of axisRows) add("pull_math.json", "pull_math", "resolve_drag_axis", [dx, dy, lock], pm.resolveDragAxis(dx, dy, lock), "GES-802");
  for (let i = 0; i < 20; i++) {
    const dx = uni(-100, 100), dy = uni(-100, 100), lock = uni(0, 40);
    add("pull_math.json", "pull_math", "resolve_drag_axis", [dx, dy, lock], pm.resolveDragAxis(dx, dy, lock), "GES-802");
  }
  const dismissRows: [number, number, number, number][] = [[120, 0, 100, 400], [-120, 0, 100, 400], [30, 100, 100, 400], [30, 600, 100, 400], [-30, -600, 100, 400], [30, -600, 100, 400], [100, 0, 100, 400], [99.9, 399.9, 100, 400], [10, 400, 100, 400], [0, 1000, 100, 400]];
  for (const [dy, v, dist, vel] of dismissRows) add("pull_math.json", "pull_math", "should_dismiss_pull", [dy, v, dist, vel], pm.shouldDismissPull(dy, v, dist, vel), "GES-807");
  for (let i = 0; i < 20; i++) {
    const dy = uni(-200, 200), v = uni(-1200, 1200), dist = uni(20, 200), vel = uni(50, 900);
    add("pull_math.json", "pull_math", "should_dismiss_pull", [dy, v, dist, vel], pm.shouldDismissPull(dy, v, dist, vel), "GES-807");
  }
  const wheelRows: [number, number][] = [[10, 3], [3, 10], [7, 7], [0, 0], [-5, 4], [0, -1], [-2, 2]];
  for (const [dx, dy] of wheelRows) add("pull_math.json", "pull_math", "wheel_axis", [dx, dy], pm.wheelAxis(dx, dy), "GES-851");
  const springRows: [number, number, number, number][] = [
    [0, 1, 7.5, 40], [1.2, 1, 7.5, 40], [2.5, 1, 7.5, 40], [-2.5, 1, 7.5, 40],
    [0, 1, 6, 40], [1.2, 1, 6, 40], [-1, 1, 6, 40], [0, 0.4, 6, 40], [0, 1, 6, 24],
    [0.5, 0.7, 8, 20], [3, 2, 4, 32], [-0.3, 0.05, 10, 12], [0, 4, 12, 40], [0, 0.05, 0.5, 40],
  ];
  for (const [v, damping, settle, samples] of springRows) {
    const css = pm.springEasingLinear(v, damping, settle, samples);
    const inner = css.slice("linear(".length, -1);
    const stops = inner.split(", ").map((s: string) => Number(s));
    add("pull_math.json", "pull_math", "spring_easing_linear", [v, damping, settle, samples], { stops, css }, "GES-809a");
  }
}

// ---------------------------------------------------------------------------
// gesture math (GES-300...306, 700...713, B.2...B.8)
// ---------------------------------------------------------------------------
const gmAdd = (fn: string, args: Json, expect: Json, spec: string) => add("gesture_math.json", "gesture_math", fn, args, expect, spec);
{
  const elastic: [number, number, number, number][] = [
    [3, 1, 4, 0.2], [1, 1, 4, 0.2], [4, 1, 4, 0.2], [5, 1, 4, 0.2], [0, 1, 4, 0.2],
    [5, 1, 4, 0.5], [8, 1, 4, 0.2], [0.5, 1, 4, 0.2],
  ];
  for (const [v, lo, hi, f] of elastic) gmAdd("elastic_clamp", [v, lo, hi, f], gm.elasticClamp(v, lo, hi, f), "GES-701");
  for (let i = 0; i < 20; i++) {
    const lo = uni(-10, 5), hi = lo + uni(1, 10), v = uni(-20, 20), f = uni(0, 1);
    gmAdd("elastic_clamp", [v, lo, hi, f], gm.elasticClamp(v, lo, hi, f), "GES-701");
  }
  const invertRows: [number, number, number, number][] = [[4.2, 1, 4, 0.2], [0.9, 1, 4, 0.2], [4.8, 1, 4, 0.2], [2, 1, 4, 0.2], [5, 1, 4, 0], [0.5, 1, 4, 0.2]];
  for (const [d, lo, hi, f] of invertRows) gmAdd("invert_elastic_clamp", [d, lo, hi, f], gm.invertElasticClamp(d, lo, hi, f), "GES-702");
  for (let i = 0; i < 20; i++) {
    const lo = uni(-5, 2), hi = lo + uni(1, 8), d = uni(-10, 15), f = uni(0, 1);
    gmAdd("invert_elastic_clamp", [d, lo, hi, f], gm.invertElasticClamp(d, lo, hi, f), "GES-702");
  }
  const perceptRows: [number, number, number][] = [[2, 1, 4], [1, 1, 4], [4, 1, 4], [4.00001, 1, 4], [4.0396, 1, 4], [0.999, 1, 4], [4.2, 1, 4], [0.9, 1, 4], [0.98, 1, 4], [4.02, 1, 4], [4.05, 1, 4]];
  for (const [z, lo, hi] of perceptRows) gmAdd("is_perceptible_zoom_snapback", [z, lo, hi], gm.isPerceptibleZoomSnapback(z, lo, hi), "GES-301");
  for (let i = 0; i < 20; i++) {
    const lo = uni(0.5, 2), hi = lo + uni(0.5, 6), z = uni(0.4, hi + 1);
    gmAdd("is_perceptible_zoom_snapback", [z, lo, hi], gm.isPerceptibleZoomSnapback(z, lo, hi), "GES-301");
  }
  // B.2 rubber band (GES-701): all appendix rows plus seeded random grids.
  const rbDistanceRows: [number, number][] = [
    [0, 400], [-10, 400], [50, 0], [100, 400], [1000000000, 400], [20, 400],
    [10, 64], [50, 64], [100, 32], [80 / 1.5, 64], [80 / 3, 64],
  ];
  for (const [overscroll, dimension] of rbDistanceRows) {
    gmAdd("rubber_band_distance", [overscroll, dimension, gm.RUBBER_BAND_CONSTANT], gm.rubberBandDistance(overscroll, dimension), "GES-701");
  }
  for (let i = 0; i < 25; i++) {
    const overscroll = uni(-500, 5000), dimension = uni(0, 800), constant = uni(0, 1);
    gmAdd("rubber_band_distance", [overscroll, dimension, constant], gm.rubberBandDistance(overscroll, dimension, constant), "GES-701");
  }
  const rbClampRows: [number, number, number, number][] = [
    [3, 1, 4, 400], [104, 1, 4, 400], [-99, 1, 4, 400], [230, -200, 200, 57.6], [-260, -200, 200, 32],
    [0, 0, 0, 100], [-10, -5, 5, 30], [10, -5, 5, 30],
  ];
  for (const [value, min, max, dimension] of rbClampRows) {
    gmAdd("rubber_band_clamp", [value, min, max, dimension, gm.RUBBER_BAND_CONSTANT], gm.rubberBandClamp(value, min, max, dimension), "GES-701");
  }
  for (let i = 0; i < 25; i++) {
    const min = uni(-200, 100), max = min + uni(0, 500), value = uni(min - 300, max + 300);
    const dimension = uni(0, 400), constant = uni(0, 1);
    gmAdd("rubber_band_clamp", [value, min, max, dimension, constant], gm.rubberBandClamp(value, min, max, dimension, constant), "GES-701");
  }
  const rbDimensionRows: [number, number, number][] = [
    [400, 2, gm.RUBBER_BAND_DIMENSION_FACTOR], [400, 2, gm.RUBBER_BAND_DIMENSION_FACTOR_MOUSE],
    [1000, 1.5, 0.16], [0, 2, gm.RUBBER_BAND_DIMENSION_FACTOR], [400, 0, gm.RUBBER_BAND_DIMENSION_FACTOR],
    [-10, 2, gm.RUBBER_BAND_DIMENSION_FACTOR], [400, -2, gm.RUBBER_BAND_DIMENSION_FACTOR],
  ];
  for (const [viewportPx, zoom, factor] of rbDimensionRows) {
    gmAdd("rubber_band_pan_dimension", [viewportPx, zoom, factor], gm.rubberBandPanDimension(viewportPx, zoom, factor), "GES-701");
  }
  for (let i = 0; i < 20; i++) {
    const viewportPx = uni(0, 2000), zoom = uni(0, 6), factor = uni(0, 0.3);
    gmAdd("rubber_band_pan_dimension", [viewportPx, zoom, factor], gm.rubberBandPanDimension(viewportPx, zoom, factor), "GES-701");
  }
  for (const [v, max, f] of [[10, 20, 0.2], [-20, 20, 0.2], [30, 20, 0.2], [-30, 20, 0.2]]) gmAdd("elastic_clamp_symmetric", [v, max, f], gm.elasticClampSymmetric(v, max, f), "GES-701");
  for (let i = 0; i < 12; i++) {
    const v = uni(-80, 80), max = uni(1, 60), f = uni(0, 1);
    gmAdd("elastic_clamp_symmetric", [v, max, f], gm.elasticClampSymmetric(v, max, f), "GES-701");
  }
  const maxPanRows: [number, number, number][] = [[100, 200, 1], [200, 200, 2], [300, 400, 2], [0, 100, 1], [-10, 100, 2]];
  for (const [c, cont, z] of maxPanRows) gmAdd("max_pan_offset", [c, cont, z], gm.maxPanOffset(c, cont, z), "GES-302");
  for (let i = 0; i < 12; i++) {
    const c = uni(0, 800), cont = uni(0, 800), z = uni(0.5, 5);
    gmAdd("max_pan_offset", [c, cont, z], gm.maxPanOffset(c, cont, z), "GES-302");
  }
  const panRows: [number, number, number, number, number, number][] = [
    [200, 2, 0, 200, 100, 1], [100, 1, 0, 200, 100, 1], [300, 2, 0, 400, 180, 1], [300, 2, 0, 400, 200, 1],
    [200, 1.5, 0, 400, 180, 1], [200, 2, 0, 400, 180, 1], [200, 2.0125, 0, 400, 180, 1], [0, 2, 0, 400, 200, 1],
    [200, 0, 0, 400, 200, 1], [200, 2.5, 0, 400, 180, 1], [800, 1, 0, 1000, 500, 1], [800, 1.25, 0, 1000, 480, 1],
  ];
  for (const [c, z, vs, ve, sc, mz] of panRows) gmAdd("pan_offset_range", [c, z, vs, ve, sc, mz], gm.panOffsetRange(c, z, vs, ve, sc, mz), "GES-302");
  for (let i = 0; i < 20; i++) {
    const c = uni(0, 800), z = uni(0.2, 5), vs = uni(-100, 100), ve = vs + uni(50, 900), sc = uni(vs, ve), mz = uni(0.5, 2);
    gmAdd("pan_offset_range", [c, z, vs, ve, sc, mz], gm.panOffsetRange(c, z, vs, ve, sc, mz), "GES-302");
  }
  const clampOffsetRows: [number, number, number, number, number, number, number][] = [[1000, -1000, 200, 200, 200, 200, 2], [10, -20, 200, 200, 200, 200, 2], [30, 30, 100, 100, 200, 200, 1]];
  for (const row of clampOffsetRows) gmAdd("clamp_offset", row, gm.clampOffset(...row), "GES-302");
  for (let i = 0; i < 12; i++) {
    const a: [number, number, number, number, number, number, number] = [uni(-500, 500), uni(-500, 500), uni(50, 400), uni(50, 400), uni(50, 400), uni(50, 400), uni(0.5, 4)];
    gmAdd("clamp_offset", a, gm.clampOffset(...a), "GES-302");
  }
  const rect = (l: number, t: number, w: number, h: number) => ({ left: l, top: t, right: l + w, bottom: t + h, width: w, height: h });
  const vpRows: [number, number, number, number, number, any, any, number][] = [
    [1000, -1000, 200, 200, 2, rect(0, 0, 200, 200), rect(0, 0, 200, 200), 1],
    [50, 30, 200, 200, 2.5, rect(0, 0, 400, 400), rect(0, 0, 400, 360), 1],
  ];
  for (const row of vpRows) gmAdd("clamp_offset_to_viewport", row, gm.clampOffsetToViewport(...row), "GES-302");
  for (let i = 0; i < 15; i++) {
    const ox = uni(-300, 300), oy = uni(-300, 300), cw = uni(50, 400), ch = uni(50, 400), z = uni(0.5, 4);
    const vp = rect(uni(-50, 50), uni(-50, 50), uni(100, 900), uni(100, 900));
    const st = rect(0, 0, uni(100, 900), uni(100, 900));
    const mz = uni(0.5, 1.5);
    gmAdd("clamp_offset_to_viewport", [ox, oy, cw, ch, z, vp, st, mz], gm.clampOffsetToViewport(ox, oy, cw, ch, z, vp, st, mz), "GES-302");
  }
  const scaleRows: [number, number, number][] = [[1, 100, 100], [2, -100, 100], [1, 100000, 100], [4, -100000, 100], [3, 0, 100], [1, 4, 100], [1, -4, 100], [2, 10, 100], [1, 3, 0]];
  for (const [v, d, f] of scaleRows) gmAdd("scale_zoom", [v, d, f], gm.scaleZoom(v, d, f), "GES-304");
  for (let i = 0; i < 15; i++) {
    const v = uni(0.2, 8), d = uni(-200, 200), f = pick([50, 100, 200]);
    gmAdd("scale_zoom", [v, d, f], gm.scaleZoom(v, d, f), "GES-304");
  }
  for (const [c, p] of [[true, false], [true, true], [false, false], [false, true]]) gmAdd("is_trackpad_pinch_wheel", [c, p], gm.isTrackpadPinchWheel(c, p), "GES-634");
  const maxZoomRows: [number, number, number, number, number, number][] = [[4000, 3000, 0, 0, 1, 4], [800, 400, 200, 200, 1, 4], [210, 210, 200, 200, 1, 4], [4000, 3000, 1000, 800, 1, 4], [100, 100, 100, 100, 1, 4], [0, 0, 200, 200, 1, 4]];
  for (const row of maxZoomRows) gmAdd("compute_max_zoom", row, gm.computeMaxZoom(...row), "GES-301");
  for (let i = 0; i < 15; i++) {
    const a: [number, number, number, number, number, number] = [uni(1, 4000), uni(1, 4000), uni(0, 1200), uni(0, 1200), uni(0.5, 2), uni(2, 8)];
    gmAdd("compute_max_zoom", a, gm.computeMaxZoom(...a), "GES-301");
  }
  const pinchPanRows: [number, number, number, number, number][] = [[10, 50, 2, 50, 3], [10, 40, 2, 40, 2], [0, 20, 2, 80, 2], [0, 0, 1, 40, 2], [7, 10, 0, 20, 2], [7, 10, 2, 20, 0]];
  for (const row of pinchPanRows) gmAdd("pinch_pan_offset", row, gm.pinchPanOffset(...row), "GES-303");
  for (let i = 0; i < 15; i++) {
    const a: [number, number, number, number, number] = [uni(-100, 100), uni(-100, 100), uni(0, 4), uni(-100, 100), uni(0, 4)];
    gmAdd("pinch_pan_offset", a, gm.pinchPanOffset(...a), "GES-303");
  }
  const focalRows: [number, number, number, number][] = [[10, 50, 2, 2], [0, 100, 1, 2], [0, 100, 2, 1], [0, 80, 4, 4.8]];
  for (const row of focalRows) gmAdd("focal_offset", row, gm.focalOffset(...row), "GES-303");
  for (let i = 0; i < 15; i++) {
    const a: [number, number, number, number] = [uni(-200, 200), uni(-200, 200), uni(0.2, 5), uni(0.2, 5)];
    gmAdd("focal_offset", a, gm.focalOffset(...a), "GES-303");
  }
  const projectRows: any[] = [
    [2, 0, 0, 1.5, 80, 0, { min: -100, max: 100 }, { min: -100, max: 100 }],
    [3, 40, 0, 1.2, 200, 0, { min: -20, max: 20 }, { min: 0, max: 0 }],
    [1, 0, 0, 2, 100, -50, { min: -250, max: 250 }, { min: 0, max: 0 }],
  ];
  for (let i = 0; i < 15; i++) {
    projectRows.push([
      uni(0.2, 5), uni(-200, 200), uni(-200, 200), uni(0.2, 6), uni(-300, 300), uni(-300, 300),
      { min: uni(-300, -10), max: uni(10, 300) }, { min: uni(-300, -10), max: uni(10, 300) },
    ]);
  }
  for (const row of projectRows) {
    const e = gm.projectFocalZoom(...row);
    gmAdd("project_focal_zoom", row, { zoom: e.zoom, offset_x: e.offsetX, offset_y: e.offsetY }, "GES-303");
  }
  const pinchZoomRows: [number, number, number][] = [[1, 100, 200], [2, 200, 100], [2, 80, 80], [1, 0.5, 50]];
  for (const row of pinchZoomRows) gmAdd("pinch_zoom", row, gm.pinchZoom(...row), "GES-303");
  for (let i = 0; i < 12; i++) {
    const a: [number, number, number] = [uni(0.2, 4), uni(1, 400), uni(1, 600)];
    gmAdd("pinch_zoom", a, gm.pinchZoom(...a), "GES-303");
  }
  const alignRows: [number, number, number, number, number, number, number, number, number][] = [
    [0, 0, 40, 0, 80, 0, 120, 0, 10], [40, 0, 0, 0, 80, 0, 120, 0, 10], [0, 0, 2, 0, 80, 0, 140, 0, 10],
    [0, 0, 10, 0, 80, 0, 80, 10, 10], [0, 0, 10, 0, 80, 0, 90, 0, 10], [0, 0, 30, 20, 100, 40, 150, 10, 5],
  ];
  for (let i = 0; i < 15; i++) {
    alignRows.push([uni(-100, 100), uni(-100, 100), uni(-100, 100), uni(-100, 100), uni(-100, 100), uni(-100, 100), uni(-100, 100), uni(-100, 100), uni(0, 20)]);
  }
  for (const row of alignRows) gmAdd("pinch_finger_alignment", row, gm.pinchFingerAlignment(...row), "GES-700");
  const motionRows: [number, number, number, number, number, number, number, number][] = [
    [0, 0, 50, 0, 80, 0, 130, 0], [0, 0, 0, 0, 80, 0, 160, 0], [0, 0, -20, 0, 80, 0, 100, 0], [0, 0, 0, 0, 0, 0, 0, 0],
  ];
  for (let i = 0; i < 15; i++) {
    motionRows.push([uni(-100, 100), uni(-100, 100), uni(-100, 100), uni(-100, 100), uni(-100, 100), uni(-100, 100), uni(-100, 100), uni(-100, 100)]);
  }
  for (const row of motionRows) {
    const e = gm.pinchMotionComponents(...row);
    gmAdd("pinch_motion_components", row, { spread: e.spread, pan: e.pan }, "GES-700");
  }
  const intentRows: [number, number, number | null][] = [[8, 40, 0.95], [40, 10, -0.9], [10, 14, null], [10, 13.9, null], [10.38, 14, null], [10.37, 14, null], [30, 10, null]];
  for (let i = 0; i < 15; i++) intentRows.push([uni(0, 60), uni(0, 60), r() < 0.3 ? null : uni(-1, 1)]);
  for (const [s, p, al] of intentRows) gmAdd("is_two_finger_pan_intent", [s, p, al], gm.isTwoFingerPanIntent(s, p, al), "GES-700");
  for (const [id, pi] of [[80, true], [80, false], [300, true], [30, false]]) gmAdd("pinch_engage_spread", [id, pi], gm.pinchEngageSpread(id, pi), "GES-700");
  for (let i = 0; i < 12; i++) {
    const id = uni(0, 400), pi = r() < 0.5;
    gmAdd("pinch_engage_spread", [id, pi], gm.pinchEngageSpread(id, pi), "GES-700");
  }
  const pinchRows: any[] = [
    { initialZoom: 2, initialDistance: 80, currentDistance: 92, engaged: false, alignment: 0.95, panTravel: 50 },
    { initialZoom: 2, initialDistance: 80, currentDistance: 160, engaged: false, alignment: -1, panTravel: 0 },
    { initialZoom: 2, initialDistance: 80, currentDistance: 109, engaged: false, alignment: 0.95, panTravel: 40 },
    { initialZoom: 1, initialDistance: 200, currentDistance: 211, engaged: false, alignment: -1, panTravel: 5 },
    { initialZoom: 1, initialDistance: 200, currentDistance: 210, engaged: false, alignment: -1, panTravel: 5 },
    { initialZoom: 1, initialDistance: 200, currentDistance: 160, engaged: false, alignment: 0.9, panTravel: 60 },
    { initialZoom: 1, initialDistance: 300, currentDistance: 350, engaged: false, alignment: 0.7, panTravel: 60 },
    { initialZoom: 1, initialDistance: 300, currentDistance: 350, engaged: true, alignment: 0.7, panTravel: 60 },
    { initialZoom: 1, initialDistance: 0, currentDistance: 50, engaged: false, alignment: null, panTravel: 0 },
  ];
  for (let i = 0; i < 25; i++) {
    pinchRows.push({
      initialZoom: uni(0.5, 3), initialDistance: uni(0, 400), currentDistance: uni(0, 500),
      engaged: r() < 0.4, alignment: r() < 0.25 ? null : uni(-1, 1), panTravel: uni(0, 80),
    });
  }
  for (const p of pinchRows) {
    const e = gm.resolvePinchZoom(p);
    gmAdd("resolve_pinch_zoom", p, { zoom: e.zoom, engaged: e.engaged, baseline_distance: e.baselineDistance }, "GES-700");
  }
  for (const [z, lo, hi, step] of [[2.5, 1, 4, 2], [1, 1, 4, 2], [1, 1, 1.5, 2], [1.0000001, 1, 6, 2], [6, 1, 6, 2]]) gmAdd("double_tap_target_zoom", [z, lo, hi, step], gm.doubleTapTargetZoom(z, lo, hi, step), "GES-621");
  for (let i = 0; i < 12; i++) {
    const a: [number, number, number, number] = [uni(0.5, 5), uni(0.5, 2), uni(1, 8), uni(1, 4)];
    gmAdd("double_tap_target_zoom", a, gm.doubleTapTargetZoom(...a), "GES-621");
  }
  for (const [f, t] of [[6, 4], [1, 1], [0.8, 1], [4, 1.5]]) gmAdd("zoom_snap_seed_velocity", [f, t], gm.zoomSnapSeedVelocity(f, t), "GES-711");
  const lerpRows: any[] = [
    [{ zoom: 1, offsetX: 0, offsetY: 0 }, { zoom: 2, offsetX: -50, offsetY: 0 }, 0.5],
    [{ zoom: 1, offsetX: 0, offsetY: 0 }, { zoom: -1, offsetX: 5, offsetY: 0 }, 1],
    [{ zoom: 2, offsetX: 10, offsetY: -5 }, { zoom: 4, offsetX: 20, offsetY: 5 }, 0.25],
  ];
  for (let i = 0; i < 20; i++) {
    lerpRows.push([
      { zoom: uni(0.2, 4), offsetX: uni(-100, 100), offsetY: uni(-100, 100) },
      { zoom: uni(0.2, 4), offsetX: uni(-100, 100), offsetY: uni(-100, 100) },
      uni(-0.2, 1.2),
    ]);
  }
  // The TS keeps this private in gesture-math.ts:934-940; pose-controller.ts:80-86 exports the identical
  // lerpPoseMatrix, so the oracle calls that.
  for (const [a, b, t] of lerpRows) gmAdd("lerp_settle_pose_matrix", [pose(a), pose(b), t], pose(poseMod.lerpPoseMatrix(a, b, t)), "GES-402");
  const momentum: any[] = [
    { samples: [{ x: 0, y: 0, t: 0 }, { x: 100, y: 0, t: 100 }], zoom: 2, threshold: 50 },
    { samples: [{ x: 0, y: 0, t: 0 }, { x: 5, y: 0, t: 100 }], zoom: 1, threshold: 50 },
    { samples: [{ x: 0, y: 0, t: 0 }, { x: 3, y: 4, t: 100 }], zoom: 1, threshold: 50 },
    { samples: [{ x: 0, y: 0, t: 0 }, { x: 3, y: 4.01, t: 100 }], zoom: 1, threshold: 50 },
    { samples: [{ x: 0, y: 0, t: 0 }, { x: 20, y: 0, t: 16 }, { x: 60, y: 10, t: 48 }], zoom: 3, threshold: 50 },
    { samples: [{ x: 0, y: 0, t: 10 }], zoom: 1, threshold: 50 },
    { samples: [{ x: 0, y: 0, t: 10 }, { x: 10, y: 0, t: 10 }], zoom: 1, threshold: 50 },
  ];
  for (let i = 0; i < 15; i++) {
    const n = Math.floor(uni(0, 5));
    const samples = Array.from({ length: n }, () => ({ x: uni(-100, 100), y: uni(-100, 100), t: uni(0, 200) })).sort((a: any, b: any) => a.t - b.t);
    momentum.push({ samples, zoom: uni(0.2, 4), threshold: uni(0, 100) });
  }
  for (const m of momentum) {
    const e = gm.computeMomentumVelocity(m.samples, m.zoom, m.threshold);
    gmAdd("compute_momentum_velocity", [m.samples, m.zoom, m.threshold], e ? { vx: e.vx, vy: e.vy } : null, "GES-705");
    const t = gm.computeMomentumTarget(m.samples, 0, 0, m.zoom, 300, m.threshold);
    gmAdd("compute_momentum_target", [m.samples, 0, 0, m.zoom, 300, m.threshold], t ? { target_x: t.targetX, target_y: t.targetY } : null, "GES-705");
  }
  for (const [cx, cy, z, mult, th] of [[0, 0, 2, 300, 50], [10, 20, 1, 300, 50]]) {
    const samples = [{ x: 0, y: 0, t: 0 }, { x: 100, y: 0, t: 100 }];
    const t = gm.computeMomentumTarget(samples, cx, cy, z, mult, th);
    gmAdd("compute_momentum_target", [samples, cx, cy, z, mult, th], t ? { target_x: t.targetX, target_y: t.targetY } : null, "GES-705");
  }
  {
    // B.5 second (deprecated) vector: the y-axis sample set.
    const samples = [{ x: 0, y: 0, t: 0 }, { x: 0, y: 100, t: 100 }];
    const t = gm.computeMomentumTarget(samples, 10, 20, 1, 300, 50);
    gmAdd("compute_momentum_target", [samples, 10, 20, 1, 300, 50], t ? { target_x: t.targetX, target_y: t.targetY } : null, "GES-705");
  }
  const axisRows: any[] = [
    { axis: { position: 0, velocity: 400, min: -100, max: 100, canCoast: true }, dt: 1 / 60 },
    { axis: { position: 0, velocity: 300, min: -100, max: 100, canCoast: true }, dt: 1 / 60 },
    { axis: { position: 0, velocity: 500, min: 0, max: 0, canCoast: false }, dt: 1 / 60 },
    { axis: { position: 130, velocity: 0, min: -100, max: 100, canCoast: true }, dt: 1 / 60 },
    { axis: { position: -130, velocity: 0, min: -100, max: 100, canCoast: true }, dt: 1 / 60 },
    { axis: { position: 0, velocity: 11.9, min: -100, max: 100, canCoast: true }, dt: 1 / 60 },
    { axis: { position: 99, velocity: 600, min: -100, max: 100, canCoast: true }, dt: 1 / 60 },
    { axis: { position: 6, velocity: 0, min: 4, max: 4, canCoast: false }, dt: 1 / 60, friction: 3.2, stiffness: 600, damping: 49, stopSpeed: 0.08, stopDistance: 0.001 },
    { axis: { position: 0, velocity: 0, min: -1, max: 1, canCoast: true }, dt: 1 / 60 },
    { axis: { position: 5, velocity: 3, min: 0, max: 1, canCoast: true }, dt: 0 },
  ];
  for (let i = 0; i < 15; i++) {
    const lo = uni(-200, 0), hi = lo + uni(0, 300);
    axisRows.push({
      axis: { position: uni(lo - 50, hi + 50), velocity: uni(-1000, 1000), min: lo, max: hi, canCoast: r() < 0.7 }, dt: uni(0, 0.04),
      friction: uni(1, 8), stiffness: uni(100, 800), damping: uni(10, 80), stopSpeed: uni(0, 20), stopDistance: uni(0, 1),
    });
  }
  for (const row of axisRows) {
    const a = row.axis;
    const args = [a, row.dt, row.friction ?? gm.PAN_PHYSICS_FRICTION, row.stiffness ?? gm.PAN_PHYSICS_SPRING_MOUSE.stiffness, row.damping ?? gm.PAN_PHYSICS_SPRING_MOUSE.damping, row.stopSpeed ?? gm.PAN_PHYSICS_STOP_SPEED, row.stopDistance ?? gm.PAN_PHYSICS_STOP_DISTANCE];
    const e = gm.stepPanPhysicsAxis(a, args[1], args[2], args[3], args[4], args[5], args[6]);
    gmAdd("step_pan_physics_axis", args, { position: e.position, velocity: e.velocity, settled: e.settled }, "GES-710");
  }
  {
    let s = { position: 100, velocity: 600 };
    const frames: any[] = [];
    for (let i = 0; i < 12; i++) {
      const e = gm.stepPanPhysicsAxis({ ...s, min: -100, max: 100, canCoast: true }, 1 / 60);
      s = { position: e.position, velocity: e.velocity };
      frames.push([e.position, e.velocity, e.settled]);
    }
    gmAdd("step_pan_physics_sequence", [[100, 600, -100, 100, true], 12], frames, "GES-710");
  }
  const seqRows: any[] = [
    { state: [130, 0, 0, 0], range: [-100, 100, -100, 100], can: [true, true], spring: { stiffness: 480, damping: 44 } },
    { state: [130, 0, 0, 0], range: [-100, 100, -100, 100], can: [true, true], spring: { stiffness: 210, damping: 30 } },
    { state: [0, 0, 800, 0], range: [-1000, 1000, -1000, 1000], can: [true, true], spring: { stiffness: 480, damping: 44 } },
    { state: [0, 0, -262, 0], range: [-1000, 1000, -1000, 1000], can: [true, true], spring: { stiffness: 480, damping: 44 }, friction: 5 },
    { state: [0, 0, 4.898979485566356, 0], range: [0.8, 1, 0, 0], can: [false, false], spring: { stiffness: 600, damping: 49 } },
  ];
  for (const row of seqRows) {
    let st = { x: row.state[0], y: row.state[1], vx: row.state[2], vy: row.state[3] };
    const frames: any[] = [];
    for (let i = 0; i < 90; i++) {
      const e = gm.stepPanPhysics2D(st, { min: row.range[0], max: row.range[1] }, { min: row.range[2], max: row.range[3] }, row.can[0], row.can[1], 1 / 60, row.spring, row.friction ?? gm.PAN_PHYSICS_FRICTION);
      st = { x: e.x, y: e.y, vx: e.vx, vy: e.vy };
      frames.push([e.x, e.y, e.vx, e.vy, e.settled]);
      if (e.settled) break;
    }
    gmAdd("step_pan_physics_2d_sequence", [row.state, row.range, row.can, 1 / 60, row.spring, row.friction ?? gm.PAN_PHYSICS_FRICTION], frames, "GES-710");
  }
  // bake settle
  const geoFns = (kind: string) => {
    const geometryAt = (z: number) => {
      if (kind === "centered") return { x: { min: -100 * z, max: 100 * z, overflows: true }, y: { min: 0, max: 0, overflows: false } };
      if (kind === "wide") return { x: { min: -5000 * z, max: 5000 * z, overflows: true }, y: { min: 0, max: 0, overflows: false } };
      if (kind === "letterbox") return { x: { min: 0, max: 0, overflows: false }, y: { min: 0, max: 0, overflows: false } };
      return { x: { min: -50, max: 50, overflows: true }, y: { min: -40, max: 60, overflows: true } };
    };
    const restOffsetsAt = (z: number, x: number, y: number) => {
      const g = geometryAt(z);
      return { x: Math.min(Math.max(x, g.x.min), g.x.max), y: Math.min(Math.max(y, g.y.min), g.y.max) };
    };
    return { geometryAt, restOffsetsAt };
  };
  const settleRows: any[] = [
    { zoom: 2, offsetX: 50, geometry: "centered" },
    { zoom: 6, geometry: "centered" },
    { zoom: 6, vz: -1, geometry: "centered" },
    { zoom: 2, offsetX: 280, geometry: "centered" },
    { zoom: 2, vx: 800, geometry: "centered" },
    { zoom: 2, vx: 800, panSpring: { stiffness: 210, damping: 30 }, geometry: "centered" },
    { zoom: 2, vx: 3000, panSpring: { stiffness: 210, damping: 30 }, geometry: "centered" },
    { zoom: 2, vx: 3000, geometry: "centered" },
    { zoom: 4.8, offsetX: -3.3333333333333335, focalX: 80, focalY: 0, geometry: "centered" },
    { zoom: 6, offsetX: 600, geometry: "centered" },
    { zoom: 2, vy: 900, geometry: "centered" },
    { zoom: 0.8, focalX: 80, focalY: 60, geometry: "letterbox" },
    { zoom: 2, vx: 4000, geometry: "wide" },
    { zoom: 2, vx: -262, panFriction: 5, geometry: "centered" },
    { zoom: 3, offsetX: 30, vy: -400, geometry: "asym" },
  ];
  for (let i = 0; i < 20; i++) {
    settleRows.push({
      zoom: uni(0.5, 6), minZoom: pick([1, 1, 0.5]), maxZoom: pick([4, 4, 8]), vz: r() < 0.3 ? uni(-5, 5) : undefined,
      offsetX: uni(-800, 800), offsetY: uni(-300, 300), vx: uni(-3000, 3000), vy: uni(-3000, 3000),
      panSpring: pick([{ stiffness: 480, damping: 44 }, { stiffness: 210, damping: 30 }]),
      panFriction: r() < 0.3 ? uni(1, 8) : undefined,
      geometry: pick(["centered", "letterbox", "wide", "asym"]), focalX: r() < 0.5 ? uni(-300, 300) : undefined, focalY: r() < 0.5 ? uni(-300, 300) : undefined,
    });
  }
  for (const row of settleRows) {
    const minZoom = row.minZoom ?? 1, maxZoom = row.maxZoom ?? 4;
    const { geometryAt, restOffsetsAt } = geoFns(row.geometry);
    const input: any = {
      zoom: row.zoom, minZoom, maxZoom,
      offsetX: row.offsetX ?? 0, offsetY: row.offsetY ?? 0, vx: row.vx ?? 0, vy: row.vy ?? 0,
      panSpring: row.panSpring ?? { stiffness: 480, damping: 44 },
      geometryAt, restOffsetsAt,
    };
    if (row.vz !== undefined) input.vz = row.vz;
    if (row.panFriction !== undefined) input.panFriction = row.panFriction;
    if (row.focalX !== undefined) input.focalX = row.focalX;
    if (row.focalY !== undefined) input.focalY = row.focalY;
    const e = gm.bakeSettlePath(input);
    const args = {
      zoom: row.zoom, min_zoom: minZoom, max_zoom: maxZoom, vz: row.vz ?? null,
      offset_x: row.offsetX ?? 0, offset_y: row.offsetY ?? 0, vx: row.vx ?? 0, vy: row.vy ?? 0,
      pan_spring: row.panSpring ?? { stiffness: 480, damping: 44 }, pan_friction: row.panFriction ?? null,
      geometry: row.geometry, focal_x: row.focalX ?? null, focal_y: row.focalY ?? null,
    };
    const expect = e === null ? null : {
      path: e.path.map(pose), offsets: e.offsets, duration_ms: e.durationMs,
      zoom: e.zoom, offset_x: e.offsetX, offset_y: e.offsetY,
    };
    gmAdd("bake_settle_path", args, expect, "GES-712");
  }
  const discRows: any[] = [
    { from: { zoom: 1, offsetX: 0, offsetY: 0 }, to: { zoom: 2, offsetX: 0, offsetY: 0 }, durationMs: 300 },
    { from: { zoom: 1, offsetX: 0, offsetY: 0 }, to: { zoom: 2, offsetX: -50, offsetY: 0 }, durationMs: 300 },
    { from: { zoom: 1.8, offsetX: 0, offsetY: 0 }, to: { zoom: 2, offsetX: 0, offsetY: 0 }, vZoom: 8, durationMs: 300 },
    { from: { zoom: 1, offsetX: 0, offsetY: 0 }, to: { zoom: 4, offsetX: 0, offsetY: 0 }, vZoom: 3, durationMs: 300 },
    { from: { zoom: 1.4, offsetX: 0, offsetY: 0 }, to: { zoom: 4, offsetX: 0, offsetY: 0 }, vZoom: 0.1, durationMs: 300 },
    { from: { zoom: 2, offsetX: 0, offsetY: 0 }, to: { zoom: 2, offsetX: 0, offsetY: 0 }, durationMs: 300 },
    { from: { zoom: 2, offsetX: 0, offsetY: 0 }, to: { zoom: 2, offsetX: 10, offsetY: 0 }, vZoom: 1, durationMs: 300 },
    { from: { zoom: 2, offsetX: 0, offsetY: 0 }, to: { zoom: 4, offsetX: 0, offsetY: 0 }, durationMs: 0 },
  ];
  for (let i = 0; i < 15; i++) {
    discRows.push({
      from: { zoom: uni(0.5, 4), offsetX: uni(-100, 100), offsetY: uni(-100, 100) },
      to: { zoom: uni(0.5, 8), offsetX: uni(-100, 100), offsetY: uni(-100, 100) },
      vZoom: r() < 0.5 ? uni(-10, 10) : undefined, durationMs: pick([100, 300, 600]),
    });
  }
  for (const row of discRows) {
    const input: any = { from: row.from, to: row.to, durationMs: row.durationMs };
    if (row.vZoom !== undefined) input.vZoom = row.vZoom;
    const e = gm.bakeDiscreteZoomPath(input);
    const args = { from: pose(row.from), to: pose(row.to), v_zoom: row.vZoom ?? null, duration_ms: row.durationMs };
    const expect = e === null ? null : { path: e.path.map(pose), offsets: e.offsets, duration_ms: e.durationMs };
    gmAdd("bake_discrete_zoom_path", args, expect, "GES-713");
  }
}

// ---------------------------------------------------------------------------
// morph timing (MOR-001...003, STY-030)
// ---------------------------------------------------------------------------
{
  for (const zeta of [0.2, 0.5, 1, 1.5, 4]) for (const a of [0.1, 0.22, 0.5]) for (const q of [0, 0.08, 0.4]) {
    for (const p of [0, 0.01, 0.25, 0.5, 0.75, 0.99, 1]) {
      add("morph_timing.json", "morph_timing", "protected_spring", [zeta, a, q, p], protectedSpringRef(zeta, a, q)(p), "MOR-003");
    }
  }
  const presets = ["default", "snappy", "relaxed", "spring"];
  for (const name of presets) {
    const spec = timing.VIEW_TRANSITION_PRESETS[name];
    add("morph_timing.json", "morph_timing", "preset_timing", [name], {
      duration: spec.duration,
      css_easing: parseBezier(spec.cssEasing),
      close: parseBezier(spec.cssCrossfadeCloseEasing),
      root: parseBezier(spec.cssRootEasing),
      samples: [0, 0.1, 0.25, 0.5, 0.75, 0.9, 1].map((p: number) => spec.ease(p)),
    }, "MOR-001");
    add("morph_timing.json", "morph_timing", "morph_timing", [name], { duration: spec.duration, samples: [0.25, 0.5, 0.75].map((p: number) => spec.ease(p)) }, "MOR-002");
    add("morph_timing.json", "morph_timing", "resolve_view_transition_timing", [name], { duration: spec.duration, samples: [0.25, 0.5, 0.75].map((p: number) => spec.ease(p)) }, "MOR-001");
    // PLAN O-ORACLE: 1000 samples per preset (dense check of the numeric curve, not just anchors).
    add("morph_timing.json", "morph_timing", "preset_ease_samples", [name],
      Array.from({ length: 1000 }, (_, i) => spec.ease(i / 999)), "MOR-001");
  }
  const def = timing.VIEW_TRANSITION_PRESETS.default;
  add("morph_timing.json", "morph_timing", "resolve_view_transition_timing", [null], { duration: def.duration, samples: [0.25, 0.5, 0.75].map((p: number) => def.ease(p)) }, "MOR-001");
}

// Reconstructed from L/vt-timing.ts:66-101 (protectedSpring is not exported).
function protectedSpringRef(zeta: number, a: number, q: number): (p: number) => number {
  const z = Math.min(Math.max(zeta, 0.2), 1);
  const vSeg = ((2 * q) / a) * (1 - a);
  const v = vSeg / (1 - q);
  let seg: (u: number) => number;
  if (z >= 1) {
    const A = 9.2;
    const C = A - v;
    const f = (u: number) => Math.exp(-A * u) * (1 + C * u);
    const end = 1 - f(1);
    seg = (u) => (1 - f(u)) / end;
  } else {
    const alpha = 6.9;
    const omega = alpha / z;
    const wd = omega * Math.sqrt(1 - z * z);
    const B = (alpha - v) / wd;
    const f = (u: number) => Math.exp(-alpha * u) * (Math.cos(wd * u) + B * Math.sin(wd * u));
    const end = 1 - f(1);
    seg = (u) => (1 - f(u)) / end;
  }
  return (p) => {
    if (p <= 0) return 0;
    if (p >= 1) return 1;
    if (p < a) return q * Math.pow(p / a, 2);
    return q + (1 - q) * seg((p - a) / (1 - a));
  };
}
function parseBezier(css: string): number[] {
  const m = /cubic-bezier\(([^)]+)\)/.exec(css);
  if (!m) throw new Error("not a bezier: " + css);
  return m[1]!.split(",").map((s) => Number(s.trim()));
}

// ---------------------------------------------------------------------------
// morph radius (MOR-040, MOR-041)
// ---------------------------------------------------------------------------
{
  const lists = ["", "8px", "12px 4px", "1px 2px 3px 4px", "28px 28px 28px 28px", "0.5rem 10px", "16px 16px 160px 160px", "-4px 8px", "calc(infinity * 1px)", "4px 8px 12px 16px 20px"];
  for (const s of lists) add("morph_radius.json", "morph_radius", "parse_morph_radius_list", [s], radiusMod.parseMorphRadiusList(s), "MOR-041");
  const rFroms = [[28, 28, 28, 28], [12, 4, 8, 16], [0, 0, 0, 0], [40, 40, 40, 40], [100, 20, 30, 40]];
  const rTos = [[8, 8, 8, 8], [4, 4, 4, 4], [0, 0, 0, 0], [18, 18, 18, 18], [2, 4, 6, 8]];
  const splitCss = (css: string) => {
    const parts = css.split(" / ");
    const nums = (part: string) => part.split(" ").map((x: string) => Number.parseFloat(x));
    return { h: nums(parts[0]!), v: nums(parts[1]!) };
  };
  for (const rf of rFroms) for (const rt of rTos) for (const q of [0, 0.25, 0.5, 0.75, 1]) {
    const box = { w0: 224, h0: 398, w: 224 + (120 - 224) * q, h: 398 + (160 - 398) * q, w1: 120, h1: 160 };
    const css = radiusMod.compensatedMorphRadiusAt(rf, rt, q, box);
    add("morph_radius.json", "morph_radius", "compensated_morph_radius_at", { r_from: rf, r_to: rt, q, box }, splitCss(css), "MOR-041");
  }
  for (let i = 0; i < 25; i++) {
    const rf = Array.from({ length: 4 }, () => uni(0, 60));
    const rt = Array.from({ length: 4 }, () => uni(0, 60));
    const w0 = uni(20, 400), h0 = uni(20, 400), w1 = uni(20, 400), h1 = uni(20, 400), q = uni(0, 1);
    const box = { w0, h0, w: w0 + (w1 - w0) * q, h: h0 + (h1 - h0) * q, w1, h1 };
    const css = radiusMod.compensatedMorphRadiusAt(rf, rt, q, box);
    add("morph_radius.json", "morph_radius", "compensated_morph_radius_at", { r_from: rf, r_to: rt, q, box }, splitCss(css), "MOR-041");
  }
  // L/use-view-transition-morph.ts:370-412 after CSS token resolution (the module itself is not
  // importable without React; this is the exact numeric part with resolved px inputs).
  const resolveRef = (radii: number[], w: number, h: number) => {
    if (!(w > 0 && h > 0)) return [0, 0, 0, 0];
    const [tl, tr, br, bl] = radii.map((r) => Math.max(0, r));
    const f = Math.min(1, w / (tl + tr), w / (bl + br), h / (tr + br), h / (tl + bl));
    const roundPx = (v: number) => Math.round(v * 100) / 100;
    return [tl, tr, br, bl].map((r) => roundPx(r * f));
  };
  for (const radii of [[8, 8, 8, 8], [16, 16, 160, 160], [40, 20, 0, 99.999], [0, 0, 0, 0], [1000, 2, 3, 4]]) {
    for (const [w, h] of [[224, 398], [120, 160], [0, 100], [100, 0], [50, 50]]) {
      add("morph_radius.json", "morph_radius", "resolve_morph_border_radius", { radii, w, h }, resolveRef(radii, w, h), "MOR-040");
    }
  }
}

// ---------------------------------------------------------------------------
// morph composited keyframes (MOR-005, 006, 020, 021, 033, 034)
// ---------------------------------------------------------------------------
{
  const fmt = (n: number) => Number(n.toFixed(4));
  const lerp = (a: number, b: number, q: number) => a + (b - a) * q;
  const stepsOf = (duration: number) => Math.min(120, Math.max(24, Math.round(duration / 8)));
  // Reference sampler replicated from L/vt-composited-morph.ts:751-804 (the module does not export it).
  const sampleAt = (from: any, to: any, q: number, withCounter: boolean) => {
    const { w: w0, h: h0 } = from;
    const { w: w1, h: h1 } = to;
    const w = lerp(w0, w1, q);
    const h = lerp(h0, h1, q);
    const sxm = lerp(from.sx, to.sx, q);
    const sym = lerp(from.sy, to.sy, q);
    const tx = lerp(from.tx, to.tx, q);
    const ty = lerp(from.ty, to.ty, q);
    const renderedW = w * sxm;
    const renderedH = h * sym;
    const left = tx + 0.5 * w * (1 - sxm);
    const top = ty + 0.5 * h * (1 - sym);
    const hasRadius = [...from.radii, ...to.radii].some((x: number) => x > 0);
    const radius = hasRadius ? radiusMod.compensatedMorphRadiusAt(from.radii, to.radii, q, { w0, h0, w, h, w1, h1 }) : null;
    const counter = (wi: number, hi: number) => {
      const k = Math.max(w / wi, h / hi);
      const dx = (((w - k * wi) / 2) * w1) / w;
      const dy = (((h - k * hi) / 2) * h1) / h;
      return { tx: fmt(dx), ty: fmt(dy), sx: fmt((k * w1) / w), sy: fmt((k * h1) / h) };
    };
    let radii: any = null;
    if (radius) {
      const parts = radius.split(" / ");
      radii = {
        h: parts[0]!.split(" ").map((x: string) => Number.parseFloat(x)),
        v: parts[1]!.split(" ").map((x: string) => Number.parseFloat(x)),
      };
    }
    return {
      offset: q,
      group: { tx: fmt(left), ty: fmt(top), sx: fmt(renderedW / w1), sy: fmt(renderedH / h1) },
      old: withCounter ? counter(w0, h0) : { tx: 0, ty: 0, sx: 1, sy: 1 },
      new: withCounter ? counter(w1, h1) : { tx: 0, ty: 0, sx: 1, sy: 1 },
      radii,
    };
  };
  const durations = [360, 450, 340, 400, 160, 192, 1200, 0];
  for (const d of durations) add("morph_composited.json", "morph_composited", "sample_steps", [d], stepsOf(d), "MOR-005");
  for (let i = 0; i < 10; i++) {
    const d = uni(0, 1000);
    add("morph_composited.json", "morph_composited", "sample_steps", [d], Math.min(120, Math.max(24, Math.round(d / 8))), "MOR-005");
  }
  const endpoints = [
    { w: 224, h: 398, sx: 0.5, sy: 0.5, tx: 100, ty: 80, radii: [28, 28, 28, 28] },    { w: 120, h: 160, sx: 1, sy: 1, tx: 300, ty: 200, radii: [8, 8, 8, 8] },
    { w: 400, h: 300, sx: 1.2, sy: 0.9, tx: -20, ty: 15, radii: [0, 0, 0, 0] },
    { w: 60, h: 60, sx: 2, sy: 2, tx: 0, ty: 0, radii: [30, 30, 30, 30] },
    { w: 1000, h: 700, sx: 1, sy: 1, tx: 0, ty: 0, radii: [16, 16, 160, 160] },
  ];
  const keyCases = [
    { from: endpoints[0], to: endpoints[1], duration: 360, ease: "default", counter: true },
    { from: endpoints[1], to: endpoints[0], duration: 360, ease: "default", counter: true },
    { from: endpoints[2], to: endpoints[4], duration: 450, ease: "spring", counter: true },
    { from: endpoints[0], to: endpoints[1], duration: 360, ease: "default", counter: false },
    { from: endpoints[3], to: endpoints[4], duration: 340, ease: "snappy", counter: true },
  ];
  const built: any[] = [];
  for (const kc of keyCases) {
    const ease = timing.VIEW_TRANSITION_PRESETS[kc.ease].ease;
    const steps = stepsOf(kc.duration);
    const frames = Array.from({ length: steps + 1 }, (_, i) => ({
      ...sampleAt(kc.from, kc.to, ease(i / steps), kc.counter),
      offset: i / steps,
    }));
    built.push(frames);
    const argFrom = { ...kc.from };
    const argTo = { ...kc.to };
    add("morph_composited.json", "morph_composited", "build_keyframes", { from: argFrom, to: argTo, duration_ms: kc.duration, ease: kc.ease, with_counter: kc.counter }, frames, "MOR-005");
  }
  // MOR-022 anchor: FROM 200x150 at (100,200) TO 800x600 at (0,0), identity scales.
  {
    const from = { w: 200, h: 150, sx: 1, sy: 1, tx: 100, ty: 200, radii: [0, 0, 0, 0] };
    const to = { w: 800, h: 600, sx: 1, sy: 1, tx: 0, ty: 0, radii: [0, 0, 0, 0] };
    const frames = Array.from({ length: stepsOf(360) + 1 }, (_, i) => ({
      ...sampleAt(from, to, timing.VIEW_TRANSITION_PRESETS.default.ease(i / stepsOf(360)), true),
      offset: i / stepsOf(360),
    }));
    add("morph_composited.json", "morph_composited", "build_keyframes", { from, to, duration_ms: 360, ease: "default", with_counter: true }, frames, "MOR-022");
  }
  const interpRef = (kfs: any[], p: number) => {
    const clamped = Math.min(1, Math.max(0, p));
    if (kfs.length === 1) return kfs[0];
    let hi = 1;
    while (hi < kfs.length - 1 && kfs[hi]!.offset < clamped) hi++;
    const a = kfs[hi - 1]!, b = kfs[hi]!;
    const span = b.offset - a.offset;
    const t = span > 0 ? Math.min(1, Math.max(0, (clamped - a.offset) / span)) : 1;
    const mix = (x: number, y: number) => x + (y - x) * t;
    const xf = (u: any, v: any) => ({ tx: mix(u.tx, v.tx), ty: mix(u.ty, v.ty), sx: mix(u.sx, v.sx), sy: mix(u.sy, v.sy) });
    let radii = null;
    if (a.radii && b.radii) radii = { h: a.radii.h.map((x: number, i: number) => mix(x, b.radii.h[i])), v: a.radii.v.map((x: number, i: number) => mix(x, b.radii.v[i])) };
    return { offset: clamped, group: xf(a.group, b.group), old: xf(a.old, b.old), new: xf(a.new, b.new), radii };
  };
  const kfs0 = built[0]!;
  for (const p of [-0.2, 0, 0.01, 0.123, 0.25, 0.5, 0.777, 0.999, 1, 1.2]) {
    add("morph_composited.json", "morph_composited", "interpolate_keyframes", { keyframes: kfs0, p }, interpRef(kfs0, p), "MOR-006");
  }
  const bez = (b: any, t: number) => {
    const sample = (s: number, p1: number, p2: number) => (1 - 3 * p2 + 3 * p1) * s * s * s + (3 * p2 - 6 * p1) * s * s + 3 * p1 * s;
    if (t <= 0) return 0;
    if (t >= 1) return 1;
    let lo = 0, hi = 1, x = t;
    for (let i = 0; i < 32; i++) {
      const cx = sample(x, b.x1, b.x2);
      if (Math.abs(cx - t) < 1e-6) break;
      if (cx < t) lo = x; else hi = x;
      x = (lo + hi) / 2;
    }
    return sample(x, b.y1, b.y2);
  };
  for (const b of [{ x1: 0, y1: 0, x2: 0.2, y2: 1 }, { x1: 0.22, y1: 0, x2: 0.35, y2: 1 }]) {
    for (const D of [360, 450]) for (const t of [0, 30, 60, 100, 172.8, 250, 360, 450]) {
      const e = bez(b, Math.min(1, t / (0.48 * D)));
      add("morph_composited.json", "morph_composited", "crossfade_opacities", [t, D, b], { old: 1 - e, new: e }, "MOR-034");
    }
  }
  const crossModes: [string | null, string][] = [[null, "opening"], [null, "closing"], ["open", "opening"], ["open", "closing"], ["close", "opening"], ["close", "closing"], ["both", "opening"], ["both", "closing"]];
  for (const [mode, phase] of crossModes) {
    add("morph_composited.json", "morph_composited", "should_use_crossfade", [mode, phase], shouldUseCrossfadeRef(mode, phase), "TRG-030");
  }
  const endpointRows: any[] = [
    [100, 80, 224, 398, 224, 398, [28, 28, 28, 28]],
    [10, 20, 120, 160, 120, 160, [8, 8, 8, 8]],
    [-20, 15, 480, 270, 400, 300, [0, 0, 0, 0]],
    [0, 0, 60, 60, 30, 30, [30, 30, 30, 30]],
  ];
  for (const [L_, T_, W, H, w, h, radii] of endpointRows) {
    add("morph_composited.json", "morph_composited", "endpoint_from_rects", { rect: { left: L_, top: T_, width: W, height: H }, layout: { width: w, height: h }, radii }, {
      w, h,
      sx: W / w, sy: H / h,
      tx: L_ - 0.5 * w * (1 - W / w), ty: T_ - 0.5 * h * (1 - H / h),
      radii,
    }, "MOR-010");
  }
}

// ---------------------------------------------------------------------------
// pose controller pure functions + scenarios (GES-402...409, B.9)
// ---------------------------------------------------------------------------
{
  const pc = poseMod;
  const lerpRows: any[] = [
    [{ zoom: 1, offsetX: 0, offsetY: 0 }, { zoom: 2, offsetX: -50, offsetY: 0 }, 0.5],
    [{ zoom: 1, offsetX: 0, offsetY: 0 }, { zoom: -1, offsetX: 5, offsetY: 0 }, 1],
    [{ zoom: 2, offsetX: 10, offsetY: -5 }, { zoom: 4, offsetX: 20, offsetY: 5 }, 0.25],
  ];
  for (let i = 0; i < 20; i++) {
    lerpRows.push([
      { zoom: uni(0.2, 4), offsetX: uni(-100, 100), offsetY: uni(-100, 100) },
      { zoom: uni(0.2, 4), offsetX: uni(-100, 100), offsetY: uni(-100, 100) },
      uni(-0.2, 1.2),
    ]);
  }
  for (const [a, b, t] of lerpRows) add("pose.json", "pose", "lerp_pose_matrix", [pose(a), pose(b), t], pose(pc.lerpPoseMatrix(a, b, t)), "GES-402");
  const pathCases: any[] = [
    { poses: [{ zoom: 1, offsetX: 0, offsetY: 0 }, { zoom: 1, offsetX: 100, offsetY: 0 }, { zoom: 2, offsetX: 100, offsetY: 0 }], offsets: [0, 0.25, 1], duration: 100, matrixInterp: false, time: 25 },
    { poses: [{ zoom: 1, offsetX: 0, offsetY: 0 }, { zoom: 1, offsetX: 100, offsetY: 0 }, { zoom: 2, offsetX: 100, offsetY: 0 }], offsets: [0, 0.25, 1], duration: 100, matrixInterp: false, time: 62.5 },
    { poses: [{ zoom: 1, offsetX: 0, offsetY: 0 }, { zoom: 1.5, offsetX: 0, offsetY: 0 }], offsets: [0, 0.5], duration: 100, matrixInterp: false, time: 25 },
    { poses: [{ zoom: 1, offsetX: 0, offsetY: 0 }, { zoom: 2, offsetX: -50, offsetY: 0 }], offsets: [0, 1], duration: 300, matrixInterp: true, time: 150 },
    { poses: [{ zoom: 1, offsetX: 0, offsetY: 0 }, { zoom: 2, offsetX: 0, offsetY: 0 }], offsets: [0, 1], duration: 0, matrixInterp: false, time: 100 },
    { poses: [{ zoom: 1, offsetX: 0, offsetY: 0 }, { zoom: 2, offsetX: 0, offsetY: 0 }], offsets: null, duration: 100, matrixInterp: false, time: null },
    { poses: [{ zoom: 1, offsetX: 0, offsetY: 0 }, { zoom: 2, offsetX: 0, offsetY: 0 }, { zoom: 3, offsetX: 10, offsetY: -10 }], offsets: null, duration: 100, matrixInterp: false, time: 25 },
    { poses: [], offsets: null, duration: 100, matrixInterp: false, time: 25 },
  ];
  for (let i = 0; i < 25; i++) {
    const n = 1 + Math.floor(r() * 5);
    const poses = Array.from({ length: n }, () => ({ zoom: uni(0.2, 4), offsetX: uni(-100, 100), offsetY: uni(-100, 100) }));
    let offsets: number[] | null = null;
    if (r() < 0.6) offsets = [0, ...Array.from({ length: Math.max(0, n - 2) }, () => uni(0, 1)).sort((a, b) => a - b), 1];
    pathCases.push({ poses, offsets, duration: pick([0, 50, 300]), matrixInterp: r() < 0.5, time: r() < 0.2 ? null : uni(-20, 350) });
  }
  for (const c of pathCases) {
    const info: any = { poses: c.poses, duration: c.duration, matrixInterp: c.matrixInterp };
    if (c.offsets) info.offsets = c.offsets;
    const e = pc.livePoseOnPath(info, c.time);
    add("pose.json", "pose", "live_pose_on_path", { info: { poses: c.poses.map(pose), offsets: c.offsets, duration: c.duration, matrix_interp: c.matrixInterp }, time: c.time }, e ? pose(e) : null, "GES-403");
  }
  for (const sc of buildPoseScenarios()) {
    const out = fakes.runPoseScenario(sc, pc);
    add("pose.json", "pose", "scenario", sc, { samples: out.samples }, "GES-406");
  }
}

function buildPoseScenarios(): any[] {
  const P = (zoom: number, x = 0, y = 0) => ({ zoom, offset_x: x, offset_y: y });
  return [
    { name: "settle-short", min_zoom: 1, reduced_motion: false, ops: [
      { op: "settle", path: [P(1.5, 10, 0), P(1.8, 20, 0)], path_offsets: [0.5, 0.8], to: P(2, 0, 0), duration_ms: 100, zoom_changes: true },
      { op: "frame", t: 0 }, { op: "frame", t: 40 }, { op: "frame", t: 99 }, { op: "frame", t: 100 }, { op: "frame", t: 120 },
    ] },
    { name: "settle-idle-return", min_zoom: 1, reduced_motion: false, ops: [
      { op: "begin_tracking" }, { op: "set_pose", pose: P(1.4, 30, -10) }, { op: "end_tracking", commit: false },
      { op: "settle", path: [], path_offsets: [], to: P(1, 0, 0), duration_ms: 200, zoom_changes: false },
      { op: "frame", t: 0 }, { op: "frame", t: 100 }, { op: "frame", t: 200 },
    ] },
    { name: "discrete-eased", min_zoom: 1, reduced_motion: false, ops: [
      { op: "discrete", to: P(2, -50, 0), duration_ms: 300 },
      { op: "frame", t: 0 }, { op: "frame", t: 75 }, { op: "frame", t: 150 }, { op: "frame", t: 299 }, { op: "frame", t: 300 },
    ] },
    { name: "discrete-path", min_zoom: 1, reduced_motion: false, ops: [
      { op: "discrete", to: P(2, 0, 0), path: [P(1.2, -5, 0), P(1.7, -2, 0)], path_offsets: [0.25, 0.7], duration_ms: 200 },
      { op: "frame", t: 0 }, { op: "frame", t: 50 }, { op: "frame", t: 140 }, { op: "frame", t: 200 },
    ] },
    { name: "catch-settle", min_zoom: 1, reduced_motion: false, ops: [
      { op: "settle", path: [P(1.5, 10, 0)], path_offsets: [0.5], to: P(2, 0, 0), duration_ms: 100, zoom_changes: true },
      { op: "frame", t: 0 }, { op: "frame", t: 50 }, { op: "catch" }, { op: "set_pose", pose: P(2.2, -4, 0) }, { op: "frame", t: 60 },
    ] },
    { name: "discrete-interrupt", min_zoom: 1, reduced_motion: false, ops: [
      { op: "discrete", to: P(2, 0, 0), duration_ms: 300 },
      { op: "frame", t: 0 }, { op: "frame", t: 75 }, { op: "discrete", to: P(4, 0, 0), duration_ms: 300 },
      { op: "frame", t: 100 }, { op: "frame", t: 200 }, { op: "frame", t: 375 }, { op: "frame", t: 500 },
    ] },
    { name: "reduced-motion", min_zoom: 1, reduced_motion: true, ops: [
      { op: "settle", path: [P(1.5, 0, 0)], path_offsets: [0.5], to: P(2, 0, 0), duration_ms: 100, zoom_changes: true },
      { op: "discrete", to: P(4, 0, 0), duration_ms: 300 }, { op: "frame", t: 0 },
    ] },
    { name: "no-op-and-replace", min_zoom: 1, reduced_motion: false, ops: [
      { op: "settle", path: [], path_offsets: [], to: P(1, 0, 0), duration_ms: 100, zoom_changes: false },
      { op: "discrete", to: P(1, 0, 0), duration_ms: 300 },
      { op: "replace_pose", pose: P(3, 20, 5) }, { op: "begin_tracking" }, { op: "cancel" },
      { op: "end_tracking", commit: true }, { op: "commit_snapshot" },
    ] },
  ];
}

// ---------------------------------------------------------------------------
// input guard (OPN-040/041, EMU-018)
// ---------------------------------------------------------------------------
{
  for (const sc of buildGuardScenarios()) {
    add("input_guard.json", "input_guard", "scenario", sc, fakes.runGuardScenario(sc, guardMod), "OPN-040");
  }
}
function buildGuardScenarios(): any[] {
  return [
    { name: "hold-and-release", ops: [
      { op: "acquire", morph: "open", now: 0 }, { op: "sample" },
      { op: "wheel", t: 10, targets_root: true }, { op: "sample" },
      { op: "release", hold: 0 }, { op: "sample" },
      { op: "wheel", t: 20, targets_root: false }, { op: "sample" },
      { op: "timers", now: 1030 }, { op: "sample" },
    ] },
    { name: "touch-tail", ops: [
      { op: "acquire", morph: "open", now: 0 }, { op: "touch_start" }, { op: "touch_move" }, { op: "sample" },
      { op: "release", hold: 0 }, { op: "sample" },
      { op: "touch_settled", touches: 1 }, { op: "sample" }, { op: "touch_settled", touches: 0 }, { op: "sample" },
    ] },
    { name: "wheel-quiet-defer", ops: [
      { op: "acquire", morph: "open", now: 0 }, { op: "wheel", t: 10, targets_root: false }, { op: "sample" },
      { op: "release", hold: 0 }, { op: "sample" },
      { op: "timers", now: 1009 }, { op: "sample" }, { op: "timers", now: 1010 }, { op: "sample" },
    ] },
    { name: "close-tail", ops: [
      { op: "acquire", morph: "open", now: 0 }, { op: "wheel", t: 0, targets_root: false },
      { op: "acquire", morph: "close", now: 20 }, { op: "timers", now: 30 }, { op: "sample" },
      { op: "release", hold: 0 }, { op: "release", hold: 1 }, { op: "sample" },
      { op: "wheel", t: 40, targets_root: false }, { op: "sample" },
      { op: "wheel", t: 120, targets_root: false }, { op: "sample" },
      { op: "timers", now: 2000 }, { op: "sample" },
    ] },
    { name: "nested-holds", ops: [
      { op: "acquire", morph: "open", now: 0 }, { op: "release", hold: 0 }, { op: "sample" },
      { op: "acquire", morph: "close", now: 5 }, { op: "acquire", morph: "open", now: 6 }, { op: "sample" },
      { op: "release", hold: 2 }, { op: "sample" }, { op: "release", hold: 1 }, { op: "release", hold: 1 }, { op: "sample" },
    ] },
    { name: "stale-release", ops: [
      { op: "acquire", morph: "open", now: 0 }, { op: "reset" }, { op: "release", hold: 0 }, { op: "sample" },
      { op: "acquire", morph: "open", now: 1 }, { op: "sample" }, { op: "release", hold: 1 }, { op: "sample" },
    ] },
  ];
}

// ---------------------------------------------------------------------------
// zoom session scenarios (GES-500...512, B.12)
// ---------------------------------------------------------------------------
{
  const zoomMod: any = await import(join(L, "zoom-session.ts"));
  const box = (w: number, h: number) => ({ left: 0, top: 0, width: w, height: h, right: w, bottom: h });
  const overflowing = { stage: box(400, 400), viewport: box(400, 400), content_width: 400, content_height: 400 };
  const asymmetric = { stage: box(400, 360), viewport: box(400, 400), content_width: 200, content_height: 200 };
  const P = (zoom: number, x = 0, y = 0) => ({ zoom, offset_x: x, offset_y: y });
  const pinch = (target: number, origin: any, x: number, y: number, overflow = true) => ({
    op: "apply_pinch_pan", target,
    origin: { zoom: origin[0], offset_x: origin[1], offset_y: origin[2], cx: origin[3], cy: origin[4] },
    centroid: { x, y }, overflow_axes_only: overflow,
  });
  const scenarios = [
    { name: "discrete-in-out", min_zoom: 1, max_zoom: 8, zoom_step: 2, reduced_motion: false, layout: null, ops: [
      { op: "zoom_in" }, { op: "frame", t: 0 }, { op: "frame", t: 75 }, { op: "zoom_in" },
      { op: "frame", t: 100 }, { op: "frame", t: 200 }, { op: "frame", t: 375 }, { op: "frame", t: 500 },
    ] },
    { name: "discrete-out", min_zoom: 1, max_zoom: 8, zoom_step: 2, reduced_motion: false, layout: null, ops: [
      { op: "zoom_in" }, { op: "frame", t: 150 }, { op: "zoom_out" },
      { op: "frame", t: 160 }, { op: "frame", t: 300 }, { op: "frame", t: 450 },
    ] },
    { name: "reduced-motion", min_zoom: 1, max_zoom: 8, zoom_step: 2, reduced_motion: true, layout: null, ops: [
      { op: "zoom_in" }, { op: "zoom_out" }, { op: "frame", t: 0 },
    ] },
    { name: "pinch-pan-overflow", min_zoom: 1, max_zoom: 8, zoom_step: 2, reduced_motion: true, layout: overflowing, ops: [
      { op: "change_zoom", target: 2, rapid: true },
      pinch(2, [2, 0, 0, 0, 0], 60, 0),
      pinch(4, [2, 0, 0, 0, 0], 40, 0),
      { op: "change_zoom", target: 1, rapid: true },
      pinch(1, [1, 0, 0, 0, 0], 80, 40),
    ] },
    { name: "pinch-asym-centered", min_zoom: 1, max_zoom: 8, zoom_step: 2, reduced_motion: true, layout: asymmetric, ops: [
      { op: "change_zoom", target: 1, rapid: true },
      pinch(1.5, [1, 0, 0, 0, 0], 0, 0),
      pinch(2, [1, 0, 0, 0, 0], 0, 0),
      pinch(2.5, [1, 0, 0, 0, 0], 0, 0),
    ] },
    { name: "pinch-asym-offcenter", min_zoom: 1, max_zoom: 8, zoom_step: 2, reduced_motion: true, layout: asymmetric, ops: [
      pinch(2, [1, 0, 0, 0, 40], 0, 40),
      pinch(2.5, [1, 0, 0, 0, 40], 0, 40),
    ] },
    { name: "pinch-asym-rebase-reset", min_zoom: 1, max_zoom: 8, zoom_step: 2, reduced_motion: true, layout: asymmetric, ops: [
      pinch(2, [1, 0, 0, 0, 0], 0, 0),
      { op: "set_dragging", value: true },
      { op: "replace_pose", pose: P(2.5, 0, 0) },
      pinch(2.5, [2.5, 0, 0, 0, 0], 0, 0),
    ] },
    { name: "change-offsets-overflow", min_zoom: 1, max_zoom: 8, zoom_step: 2, reduced_motion: true, layout: overflowing, ops: [
      { op: "change_zoom", target: 2, rapid: true },
      { op: "set_dragging", value: true },
      { op: "change_offsets", dx: 30, dy: -20, overscroll: false, overflow_axes_only: false },
      { op: "change_offsets", dx: 500, dy: 500, overscroll: false, overflow_axes_only: false },
    ] },
    { name: "pan-by", min_zoom: 1, max_zoom: 8, zoom_step: 2, reduced_motion: true, layout: overflowing, ops: [
      { op: "change_zoom", target: 2, rapid: true },
      { op: "set_dragging", value: true },
      { op: "pan_by", dx: 20, dy: 0 },
      { op: "frame", t: 16 },
    ] },
  ];
  for (const sc of scenarios) {
    add("zoom_session.json", "zoom_session", "scenario", sc, fakes.runZoomScenario(sc, poseMod, zoomMod, gm), "GES-500");
  }
}

// ---------------------------------------------------------------------------
// write
// ---------------------------------------------------------------------------
mkdirSync(OUT, { recursive: true });
let total = 0;
for (const [file, f] of [...files.entries()].sort(([a], [b]) => a.localeCompare(b))) {
  const payload = { module: f.module, source: "reference/ramka", cases: f.cases };
  writeFileSync(join(OUT, file), JSON.stringify(payload, null, 1) + "\n");
  total += f.cases.length;
  console.log(file + ": " + f.cases.length + " cases");
}
console.log("O-ORACLE: wrote " + total + " cases to " + OUT);

// L/use-view-transition-morph.ts:269-273 (its module is not importable without React/ReactDOM).
function shouldUseCrossfadeRef(mode: string | null, phase: string): boolean {
  if (mode === "both") return true;
  if (phase === "opening") return mode === "open";
  return mode === "close";
}
