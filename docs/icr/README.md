# Interface change requests (ICRs)

Files owned by W0-SKEL (types, input/view enums, `mod.rs`/`lib.rs`, `Cargo.toml`s, `Cargo.lock`, keys, ctx) are
**frozen**. If your package needs a change to a frozen interface — or to a signature in a file owned by
another package — do not edit it. Instead:

1. Create `docs/icr/<your-package-id>.md` (one file per package; append if it exists) using the template below.
2. Continue with a local workaround inside your own files (private helper, adapter, `#[allow]`), clearly
   marked `// ICR: <package-id>`.
3. The integrator batches ICRs, applies accepted ones, and re-opens affected packages if needed.

## Template

```markdown
# ICR <package-id>-<n>: <one-line title>

- Package: <package-id>
- File/symbol: crates/ramka-core/src/<file>.rs :: <symbol>
- Kind: add | change | remove
- Why: <what you could not express; spec ids>
- Proposed signature:
  ```rust
  pub fn ...;
  ```
- Workaround in place: <what you did meanwhile>
- Affected packages: <ids or "none">
```

## Batch 1 outcomes (integrator, after waves 1–4)

Applied changes to frozen/shared files are listed in `docs/PLAN.md` §9.7. "→ X" = accepted, implemented by
package X when it lands (binding/demo work outside the core); the requesting package's workaround stays until then.

| ICR | Decision | Outcome |
|---|---|---|
| B-CHROME-1 | accept | `ViewState::captions_registered` added (filled by I-CORE from the registry); `parts/caption.rs` reads it instead of the previous pass' registry |
| B-CHROME-2 | accept → I-BIND | one action channel for all parts (`LightboxState::dispatch`/`action`, same decision as B-TRIGGER-1); `pending_actions` is drained at the start of every `poll` until then |
| B-CHROME-3 | reject | hover/press/focus-visible are painted with Rune's own `hover`/`press`/`focus_ring` tracks (CSS semantics, no view run); `ButtonState.disabled` stays the only state-driven field |
| B-CHROME notes | noted | Space-at-key-down recorded in DEVIATIONS.md; per-Zoom buttons not needed for the homepage |
| B-OVERLAY-1 | accept → I-BIND | `Lives` + `Lb::lives()` with layer/content/backdrop opacity channels |
| B-OVERLAY-2 | accept → I-BIND | `PassRegistry.dialog_label` + `Lb::set_dialog_label`; demo names both meanwhile |
| B-OVERLAY-3 | accept → I-BIND | inherent `LightboxState::{drag, wheel, magnify, key_preview, key}`; delete `OverlayInput` |
| B-OVERLAY-4 | accept → I-BIND | binding swallows page wheels while `mounted && !open` |
| B-SLIDES-1 | accept → I-BIND | persistent track/zoom/pull channels in `Lives` |
| B-SLIDES-2 | accept → I-BIND | `ItemVisual.radii` (+ `Measurements.items[].morph_radii` from it) |
| B-SLIDES-3 | accept (notes) | `keys::zoom_host` doc corrected (host is unclipped; `ramka/slides` clips); other notes recorded |
| B-THUMBS-1 | accept → I-BIND | `Lives::strip_track` |
| B-THUMBS-2 | accept → I-BIND/I-INPUT | `LightboxState::push_input`; until then UI-619 strip drag-through is a deviation (DEVIATIONS.md) |
| B-TRIGGER-1 | accept → I-BIND | same as B-CHROME-2 |
| B-TRIGGER-2 | accept → I-BIND | `TriggerGeometry { radii, scroll_margin }` registration |
| B-TRIGGER-3 | accept → I-BIND | per-trigger hide-opacity `Live` |
| B-TRIGGER-4 | reject | keys stay `ramka/…`; web DOM mirror lacks `aria-controls` (DEVIATIONS.md) |
| C-GUARD-1 | accept | `TouchInput::cancelable`; `InputGuard::on_touch_move(cancelable)` |
| C-GUARD-2 | accept | `on_wheel(t, targets_root)` kept; the 50 ms stream latch is I-ARBITER's (`Arbiter`) |
| C-KEYS-1 | accept | private `arrow_delta` removed; `keyboard.rs` calls `direction::arrow_key_index_delta` |
| C-KEYS notes | noted → I-BIND | native Tab order inside Content, `tab_wrap` only at the guards; `preventScroll = strip mounted` |
| C-MEDIA-1 | accept | `dims_from_img_attrs`, `js_number_string` (additive, owner file) |
| C-MEDIA-2 | reject (signature) | contract: read `Placeholder::showing` after every event and frame (I-CORE does) |
| C-MEDIA-3 | accept | `item_distance`, `item_visible` (used by I-CORE for `ItemView.visible`) |
| C-MEDIA-4 | accept | `placeholder_box_size`, `canvas_raster_size`, `js_parse_float` |
| C-MORPHMATH-1 | partial | `NON_FINITE_RADIUS_PX` exported; CSS token/shorthand parsing rejected — parts hand resolved px (Rune has no computed CSS), per MOR-040's port note |
| C-MORPHMATH-2 | accept | `FlightImage::content_scale` doc updated |
| C-MORPHMATH-3 | accept (contract) | Root/I-CORE drop the flight on the first `done` sample |
| C-MORPHMATH-4 | accept | `Xform::IDENTITY` |
| C-POSE-1 | accept | `get_default_discrete_duration`/`set_default_discrete_duration`; C-SESSION's 300 ms constant removed |
| C-POSE-2 | accept (`is_attached` variant) | bool returns kept; C-SESSION flushes waiters only when attached |
| C-POSE-3 | accept | `pose_transform`, `pose_matrix` public; `PoseSnapshot` + `get_snapshot()` |
| C-POSE-4 | accept | `resolve_trigger_index(.., opening_index: usize, ..)`; `NO_TRIGGER_INDEX` removed; registry passes `unwrap_or(0)` |
| C-POSE-5 | accept | oracle `matrixInterp` fix (applied by C-ZENGINE; goldens regenerated) |
| C-PULL-1 | accept (modified) | `Pull::reset()` = the effect cleanup; pointer refs survive (ramka quirk); Content unmount = `Pull::new()` |
| C-REGISTRY-1 | accept | additive `set_item_ids`, `set_opening`, `opening_trigger`, `adopt_opening_trigger` (Root drives them) |
| C-REGISTRY-2/3 | accept (informational) | event granularity and registration order as implemented |
| C-ROOT-1 | accept | Root owns the `InputGuard` (`input_guard[_mut]`) |
| C-ROOT-2 | accept | `Root::set_items/set_triggers` are the registration path (I-CORE) |
| C-ROOT-3 | accept | `set_clock`, `on_timers`, `flush_microtasks` (I-CORE calls them around every dispatch) |
| C-ROOT-4 | defer | `onBeforeOpen`/payload/close destination not in v1 (DEVIATIONS.md) |
| C-ROOT-5 | accept (contract) | prepared overlay read at the next frame; ≤ 1 frame deviation recorded |
| C-ROOT-6 | accept (contract) | I-CORE reports `content_animating` from the skin transitions; replaced transitions count as settled |
| C-ROOT-7 | accept | additive views (`trigger_views`, `skip_fade`, `resolving_open`, `opening_trigger_index`, `close_target`) |
| C-ROOT-8 | reject | no selectable text in the port's pages (SKP-015); LCK-003 never arms (DEVIATIONS.md) |
| C-SCROLLER-1 | accept | see L-LIVE-1 |
| C-SCROLLER-2 | partial | `WheelInput::precise` + `Scroller::wheel(.., precise, t)`; `ScrollPhase` end markers rejected for v1 (frame-gap end detection, DEVIATIONS.md) |
| C-SESSION-1 | accept (option B) | `LightboxCore::input` calls `set_frame_time(now)` on every pose player before dispatch |
| C-SESSION-2 | resolved | by C-POSE-4 and C-POSE-5 |
| C-SLIDES-1 | accept (contract) | I-CORE calls `SlidesController::measure` before index commits and before scroll events each frame |
| C-SLIDES-2 | reject (signature) | stored position is exact under GES-158 |
| C-SLIDES-3 | accept (notes) | `SCROLLEND_RELIABLE = true` (Chrome); no extra watchdog |
| C-STI-1 | reject | superseded by C-POSE-4 (origin always has an index) |
| C-STI-2 | accept | `has_trigger: &dyn Fn(i64) -> bool`, the predicate sees `-1`/`itemCount` like the TS |
| C-STRIP-1 | accept | `Strip::set_scrub_on_select` |
| C-STRIP-2 | accept (contract) | I-CORE passes the event time and applies `Commit` synchronously |
| C-STRIP-3 | accept | `Strip::unmount` |
| C-ZENGINE-1 | accept | via C-POSE-3; the commit mirror is gone, `committed_pose = get_snapshot().pose` |
| C-ZENGINE-2 | accept | recogniser created eagerly in `ZoomEngine::new` |
| D-CHROME-1 | reject (Rune read-only) | no backdrop saturate; DEVIATIONS.md |
| D-CHROME-2 | reject (Rune read-only) | triangle arrow, no enter slide; DEVIATIONS.md |
| D-CHROME-3/4 | accept → D-SKIN, D-CHROME | skin exposes chrome visibility and `toggle_layout`; D-CHROME re-opened after D-SKIN |
| D-PAGE-1 | accept | `keys::page()` (`const fn`); `page::PAGE_KEY` aliases it |
| D-PAGE-2/3/4 | noted | data contracts; F-RTL-HANDLE button waits for I-BIND's handle |
| D-VIEWER-1 | accept → D-SKIN | skin accessors (in progress in `.wt/D-SKIN`) |
| D-VIEWER-2 | noted | dock placement kept; RTL undocked-strip wheel rule is demo/arbiter work for I-BIND |
| D-VIEWER-3 | accept → D-FIXTURES | `Fixture::items: Vec<ItemMeta>` + seeded `RootConfig.item_ids` |
| L-LIVE-1 | accept | `Projection::ChromiumNativeThenSnap`, `StopRule::FirstBeyondLookAhead`, `ReleaseCurve::EaseInOutInverseDelta`, `WheelSnap`, `ProfileParams::wheel_snap`; scroller's private `Measured` removed. `touchmove_suppression_px` not added (web I-INPUT concern) |
| L-LIVE-2 | accept | `SMOOTH_EASE = (0.4, 0, 0, 1)`, `SMOOTH_MAX_FRAMES = 90` |
| O-ORACLE | noted | contract recorded |
| W0-SPIKES-1 | accept | PLAN §3.2 now names `tx.input_waiting()` + the `deferred_at` guard |
| W0-SPIKES-2/3 | accept → I-BIND | `on_app_key`, page-scroll watch |
| W0-SPIKES-4 | defer | macOS raw input not scheduled for v1 |
| W0-SPIKES-5 | accept | card annotations in PLAN §9.7 |
| (gate) | applied | `ScrollProfile::default()` = Chromium and `LightboxConfig::default().scroll_profile = Chromium` (docs/DECISIONS.md) |
