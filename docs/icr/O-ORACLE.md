# O-ORACLE — notes (no interface change required)

Frozen interfaces were sufficient: `tools/oracle/gen.ts` and
`crates/ramka-core/tests/golden.rs` compile against the W0 signatures as written. This file records the
oracle's contract so owners of the ported modules can act on failures.

## Regenerating

```
RAMKA_REF=/Users/gsimone/Projects/ramka-rune/reference/ramka bun tools/oracle/gen.ts
CARGO_TARGET_DIR=<worktree>/target cargo test -p ramka-core --test golden
```

`gen.ts` imports the reference TypeScript directly under Bun (no npm install, no DOM). The RNG is
mulberry32 with one fixed seed, so output is byte-reproducible (verified by regenerating and diffing
checksums). Each file is `{ module, source, cases: [{ fn, args, expect, spec }] }`.

`crates/ramka-core/tests/golden.rs` replays every case through the Rust ports. While a port is still
`todo` with the owner id, the case's panic is caught and counted as **skipped** (printed with
`cargo test -- --nocapture`). Any other panic or value mismatch fails with
`[SPEC] fn #case: ...` lines, so the same JSON becomes strict as packages land.

## Reference functions that are not exported (mirrored exactly, with source citations)

The oracle executes the reference TypeScript for every exported pure function. Some reference helpers are
private at the pinned checkout; `gen.ts` reproduces their bodies line-for-line (not a reinterpretation),
and the cases are marked with the cited source lines:

| Reference helper | Why not imported | Reproduction |
|---|---|---|
| `protectedSpring` | private in `vt-timing.ts` | `gen.ts` `protectedSpringRef`, L/vt-timing.ts:66-101; cross-checked by the `spring` preset's own `ease` samples |
| `resolveMorphBorderRadius` | lives in `use-view-transition-morph.ts`, which imports React/ReactDOM | `gen.ts` `resolveRef`, L/use-view-transition-morph.ts:370-412, with already-resolved px inputs (MOR-040) |
| `shouldUseCrossfade` | same React import chain | `gen.ts` `shouldUseCrossfadeRef`, L/use-view-transition-morph.ts:269-273 |
| `lerpSettlePoseMatrix` | private in `gesture-math.ts` | calls the exported identical `pose-controller.ts` `lerpPoseMatrix` (GES-402) |
| composited keyframe sampler | inlined in `vt-composited-morph.ts` `upgrade`, not exported | `gen.ts` `sampleAt`, L/vt-composited-morph.ts:751-804; MOR-022 anchor included |
| `cubicBezierEasing` | private in `vt-timing.ts` | `gen.ts` `bez`, L/vt-timing.ts:18-36 for the MOR-034 crossfade opacities; preset curves themselves are read from the exported preset table and sampled 1000× per preset (PLAN O-ORACLE) |
| `midlinePadding` | inlined in the `measureThumbs` callback of `lightbox-thumbnail-strip.tsx` | `gen.ts` `padRows` expectation, L/lightbox-thumbnail-strip.tsx:180-193 (UI-503) |

Port-side helpers with no reference export are checked from their spec formula, not a TS function:
`slides_pmax` (GES-104), `endpoint_from_rects` (MOR-010) and `track_translate_x` (the numeric part of
`trackTransform`, L/lightbox-thumbnail-strip-geometry.ts:95-102).

## Files / modules covered

`js`, `direction`, `slides_geometry`, `strip_geometry`, `pull_math`, `gesture_math`,
`morph_timing`, `morph_radius`, `morph_composited` (build/interpolate/crossfade/endpoint),
`pose` (pure path math + `PoseController` scenarios through a fake WAAPI element),
`input_guard` (event sequences through a fake document/timers), `zoom_session` (`L/zoom-session.test.ts`
scenarios through the same fake element; B.12).

State machines whose reference vector is a `*.test.ts` scenario are driven by a fake and sampled after
**every** operation; `args.ops` is the script and `expect.samples` is one sample per op. This keeps the
Rust scenario runner a mechanical translation of the reference test.
