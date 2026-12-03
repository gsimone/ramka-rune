# SPIKES — wave-0 Rune risk spikes (PLAN §5.2)

Owner: W0-SPIKES. Each row has a verdict, the evidence (test names in `spikes/tests/`, or a manual run) and what
it changes in the binding design. Rune pin `cbe95190`. Headless gate: `cargo test -p ramka-spikes` (all green;
manual-only spikes are `#[ignore]`d tests with the procedure in their doc comment). Draft upstream issues are
in `docs/rune-issues/` (drafts, never filed). Interface consequences are in `docs/icr/W0-SPIKES.md`.

## Summary

| # | Question | Verdict | Evidence | Affects |
|---|---|---|---|---|
| S1 | Touch vs mouse, drag routing | **GO, with adapter rules.** Down at contact, exact `dx` below 8 pt with `touch_drags_at_once`. A tap is Down → **zero-travel Move** → Up (drop it). No type on `Drag`/`Tx`, but `tx.hovered()` is `None` exactly for touch: latch `kind` on Down from it. A touch drag that starts on an `on_press` child **never** reaches the parent's `on_drag` | `s01_touch.rs` (7 tests) | I-INPUT, B-THUMBS, D-VIEWER |
| S2 | Two-finger touch | **DEVIATION (R2).** The 2nd finger cancels the 1st finger's drag at once. Wheel{touch} then Magnify start only after \|span−span0\| > 16 pt, and the first delta has the slop taken out. Each finger move is its own (wheel, magnify) pair. The remaining finger is dead after the pinch. Declining magnify doesn't bring the drag back. With no gesture handler under the midpoint, the 2nd finger is ignored and the drag goes on | `s02_multitouch.rs` (4) | I-INPUT, DEVIATIONS, rune issue |
| S3 | Frame driver, clock, input_time | **GO.** `tx.clock()` is the same in poll, handlers and follow-up polls. `wake_after(ZERO)` gives one poll per frame. `wake_at` is within 1 ns. The input-before-rAF rule works with **`tx.input_waiting()`** (not `has_pending_input`) + `tx.request_poll()` + a once-per-frame guard. `input_time()` is `None` headless. Native/web mapping: manual | `s03_frame_clock.rs` (7 + 1 manual) | I-BIND, I-INPUT |
| S4 | Pose composition | **GO, confirmed:** `live_scale(z)` (centre) + `live_offset([z·ox, z·oy])` = ramka `scale(z) translate(o)`. Hit testing follows the drawn rect and the parent clip; `Drag.x/y` are divided by the scale | `s04_pose.rs` (3) | B-SLIDES, I-ARBITER |
| S5 | Owned flight | **GO for option B**, with `instant_changes()` **and** `transition(Transition::none())` on the flight. `live_rect` and a per-frame radius commit land exactly. Without `instant_changes` the radius springs; without `Transition::none()` the flight fades in over 0.3 s. Option A (`El::matched`) flies on a continuous curve (no keyframe sampling) | `s05_flight.rs` (4) | I-FLIGHT, B-OVERLAY |
| S6 | Measurement freshness | **GO, with rules.** `cx.layout` settles inside the commit that changes it, but ignores scroll and live offsets. `cx.window_layout`, `on_layout` and `on_drawn_layout` run **one frame late**. `tx.read_*` answer with pre-commit geometry. An overlay at opacity 0 + `a11y_hidden` is laid out in its mount commit | `s06_measure.rs` (5) | I-BIND (`ctx.rs Lb::begin`), C-ROOT prepare |
| S7 | Modal and focus | **GO, with own Tab handling.** autofocus → dialog, same commit. Rune's trap makes the dialog a **Tab stop** (c → dialog, Shift+Tab from first → dialog). `tab_index(-1)` fixes that but moves autofocus/fix-up to the first control. Fix: keep the dialog focusable and own Tab in `on_key_preview` with C-KEYS `tab_wrap`. Fix-up on disable/hide → dialog in the same commit. A click focuses a button with no ring. Escape: preview → on_key → dismiss, and Rune returns focus to the opener **at once** (override it). `instant_changes` leaves the dialog's own 0.3/0.24 s fade on: add `Transition::none()` | `s07_modal_focus.rs` (7) | B-OVERLAY, C-KEYS, C-ROOT (UI-207), I-BIND |
| S8 | Wheel / magnify data | **GO (headless), web/macOS parts manual.** One `on_wheel` call per event (headless/native). Phase, momentum and precise come through. `notch` is decided **per run**. Ctrl+wheel → `MagnifyEvent{wheel}` happens only in the host layer, so the harness injects it. Inverse: precise `deltaY = −200·δ`; notch `ticks = ln(1+δ)/ln 1.2`. Line = 40 pt (macOS/web default). Physical Control reaches **only `AppSpec::on_key`**, and only with `modifier_keys` | `s08_wheel_magnify.rs` (7 + 1 manual) | I-INPUT, C-ZGEST (GES-630), demo app |
| S9 | Web build, raw DOM | **GO.** `scripts/web.sh` output boots in Chrome 157 on WebGPU (CPU boot canvas hands over; no console errors). A passive `web-sys`-style listener on `canvas[data-rune-canvas]` receives trusted PointerEvents (`pointerType`, `pointerId`, `timeStamp`, `getCoalescedEvents`), wheel (`deltaMode` 0) and Control `keydown`, while Rune's own listeners still run. WebGL2 is behind the `webgl` feature (off by default). Touch and Safari gestures not tested (no devices) | `s09_web.rs` (1 + manual run below) | I-RAWINPUT (web) |
| S10 | macOS NSEvent monitor | **Feasible, not needed for v1 → deferred.** Rune itself installs local NSEvent monitors (`input/fn_key.rs:45`, `platform/macos/pointer.rs:299`), so they coexist with winit, but an app-side monitor needs `objc2`/`block2` + `unsafe` (workspace `unsafe_code = "forbid"`; ICR). Rune already gives phases, magnify phases and NSEvent timestamps. winit folds `momentumPhase` into the phase, and Rune infers `momentum` for a second phased run within 50 ms (checked). Raw trackpad touches: ramka never uses them | `s10_macos_monitor.rs` (1 + manual) | I-RAWINPUT (macOS) |
| S11 | Page scrolling | **GO.** Page = `col().scroll()`. `tx.scroll_to_instant` lands in the **next frame** and is clamped to max. `on_scroll_offset` reports `(offset, max)` in the frame that scrolls, before draw (mirror it into an `Rc<Cell>`). The view's layout difference lags a frame. The modal swallows page wheels (even if the layer declines `on_wheel`) but programmatic scroll still works (LCK-001) | `s11_page_scroll.rs` (4) | I-BIND (`Measurements.page_scroll*`), D-PAGE, C-STI |

---

## S1 — touch vs mouse, drag routing

Evidence (`s01_touch.rs`):
- `s1_at_once_tap_is_down_then_zero_move_then_up`. With `.touch_drags_at_once()`, Down arrives in the first frame after `TouchPhase::Started`. On lift Rune sends **Move (dx 0) then Up**. A DOM tap has no `pointermove`, so the adapter **must drop a Move whose window point equals the last delivered one**.
- `s1_at_once_delivers_exact_dx_below_8pt_slop`. Moves come with dx 1, 2, …, 7, one per frame, then the duplicate lift Move. ramka's own 6/10 px thresholds therefore see every pixel.
- `s1_without_at_once_moves_hide_behind_slop`. Without it, Down still arrives at contact, but no Move comes until 8 pt and Up carries the travel. Always use `touch_drags_at_once` on `ramka/content`.
- `s1_drag_tx_has_no_pointer_type_but_hover_snapshot_discriminates`. `tx.pressing()` and `tx.touch_tap()` are false for both kinds inside `on_drag`. `tx.input_time()` is `None` headless. **`tx.hovered()` is `None` for touch** (documented: "driven by touch", `runtime/pick.rs hover_snapshot` → `pointer.is_touch_input()`) and `Some(<key>)` for a mouse over the element.
- `s1_hover_discriminator_holds_for_a_tap_fully_inside_one_frame`. It still holds when Started and Ended both arrive before the frame.
- `s1_touch_controls_flips_before_handlers_but_view_sees_it_one_build_later`. `cx.touch_controls()`/`hover_none()` flip at the touch event, but the view only sees them after the Down handler. So the PLAN §3.4 fallback (sampled at build) is wrong for the first touch after mouse use.
- `s1_touch_drag_from_on_press_child_never_reaches_parent_drag`. A child with only `on_press` takes the whole touch, even after 20 pt of travel, and still fires its press with `touch_tap = true`. The parent `on_drag` hears nothing.

Consequences:
- **I-INPUT:** `PointerKind` = `if tx.hovered().is_none() { Touch } else { Mouse }` on Down, latched for the gesture (Rune treats pens as Hover → `Mouse`; ramka has no pen-specific path we need). Drop zero-travel Moves. The `kind` parameter of `InputAdapter::on_drag` stays as is.
- **B-THUMBS / D-VIEWER (UI-619 drag-through):** thumbnails must **not** use `on_press`. Put taps and drags on the strip track's single `on_drag` (own tap detection, ramka thresholds). Keep `focusable` + `role("tab")` + `a11y_action`/`on_key` for keyboard and AT activation. Draft issue: `rune-issues/press-yields-to-ancestor-drag.md`.
- Draft issue: `rune-issues/drag-pointer-info.md` (kind/id/timestamp on `Drag`).

## S2 — two-finger touch

Evidence (`s02_multitouch.rs`; script: finger 1 lands and drags 3 pt, finger 2 lands at span 37, both spread 3 pt/frame, pan, lift):
- The 2nd finger **cancels the 1st finger's drag immediately** (cancelled Up in the frame after it lands), long before any pinch is recognised.
- Nothing more until `|span − 37| > 16` (Chromium `ScaleGestureDetector` slop, `touch_machine.rs SPAN_SLOP`). Then, in this order: `WheelEvent{touch, Began}`, `MagnifyEvent{Began}`, and `Magnify{Moved, δ = span/(span0 ± 16) − 1}`. The slop is **subtracted**, so the cumulative scale is measured from the slop boundary, not from first contact.
- The centroid **is** available (element-local `x, y` on both events). Each finger's move is processed on its own, so one frame with two finger moves gives two (wheel, magnify) pairs, wheel first.
- Lifting finger 2 ends both channels. **The remaining finger is dead**: no new Down, nothing until it lifts.
- Returning `false` from `on_magnify` stops further magnify events and does **not** restore the drag. Declining `on_wheel` keeps magnify.
- **No `on_wheel`/`on_magnify` under the midpoint ⇒ the 2nd finger is ignored** and the 1st finger's drag continues without interruption (`s2_without_gesture_handlers_…`).

Consequences:
- ramka's per-pointer pinch logic (alignment, pan mode, dominance, pinch→pan hand-off when one finger lifts, GES-6xx) **cannot be reproduced exactly**. Record in `docs/DEVIATIONS.md` (R2). PLAN §3.4 virtual-pointer synthesis stays the fallback: pointers 2/3 symmetric about the magnify centroid, span `d = d0·∏(1+δ)` with `d0` estimated from the 1st finger's last point and the Began centroid (`d0 ≈ 2·|centroid − p1|`), pan from `WheelEvent{touch}` deltas.
- Useful trick: while a 1-finger swipe/pull is locked (ramka ignores a mid-swipe second finger at 1×), the binding can build `ramka/content` **without** `on_wheel`/`on_magnify`. Rune then ignores the 2nd finger and the drag goes on. This needs the view to rebuild between lock and second contact; it does, because the lock handler is non-live.
- Draft issue: `rune-issues/raw-touch-points.md`.

## S3 — frame driver, clock, input_time

Evidence (`s03_frame_clock.rs`):
- `s3_wake_after_zero_polls_once_per_frame_with_deadline_now`: one poll per `frame(dt)`, and `wake_deadline() == clock`.
- `s3_wake_at_lands_within_a_nanosecond_and_coarse_steps_stop_at_it`: deadline = due + ≤1 ns (Duration rounding: 500.0000003 ms). A coarse headless step polls at the deadline, then at its own end. Core timers with `due ≤ now` fire correctly.
- `s3_handlers_see_the_poll_clock_and_a_follow_up_poll_runs_after_non_live_handlers`: order is poll(waiting=true) → handler (same `tx.clock()`) → follow-up poll (same clock). A `live_only` handler gets **no** follow-up poll unless it calls `tx.request_poll()`.
- `s3_defer_core_frame_to_follow_up_poll_when_input_waiting`: the binding pattern works. In poll: `if tx.input_waiting() && deferred_at != Some(now) { deferred_at = Some(now); tx.request_poll(); return }`, else run core `frame(now)`. The order becomes Chromium's: input handlers, then rAF work, in one Rune frame.
- `s3_unguarded_deferral_spins_to_max_poll_rounds`: `input_waiting()` stays true in every follow-up round of an input frame. Without the guard, poll re-requests until `MAX_POLL_ROUNDS` (4) and Rune prints a debug warning.
- `s3_update_runs_at_the_last_polled_clock`.
- `input_time()` is `None` for headless input, so `InputClock` falls back to `now`. The mapping arithmetic on `rune::time::Instant` is checked (`s3_input_clock_mapping_arithmetic_on_rune_instant`).

Consequences: PLAN §3.2's `tx.has_pending_input()` is `tx.input_waiting()` (the Runtime method `has_pending_input` is only for tests). I-BIND implements the guarded deferral. The native/web `input_time` cadence is the manual procedure in `s3_native_and_web_input_time_mapping_manual` (not yet run).

## S4 — pose composition

Evidence (`s04_pose.rs`): a 100×100 box laid out at (150,150) inside a 200×200 `clip_soft(0)` host. `live_scale(2)` + `live_offset([20,0])` presents `[120,100,200,200]`, which is ramka's `scale(2) translate(10px,0)` about the centre. A fractional pose (z 1.75, o (−13.3, 7.9)) matches within 1e-3 pt (f32). Layout (`target`) is unchanged, and `visible` is clipped to the host. Hit testing: a point inside the drawn rect but outside the layout box hits the wrapper, with `Drag.x/y = (p − drawn_origin)/z`; a point drawn but clipped away by the host doesn't.

Consequence: B-SLIDES zoom wrapper = `live_scale(z)` + `live_offset([z·ox, z·oy])` + `pixel_snap(false)`, with the host clipping. I-ARBITER can rely on Rune hit testing following the zoom transform (GES-207's "transformed wrapper").

## S5 — owned flight

Evidence (`s05_flight.rs`; 28 slides, 60 frames at 120 Hz, mouse drag over frames 20–30):
- `s5_recipe_live_rect_and_per_frame_radius_land_exactly`: with `instant_changes()` + `transition(Transition::none())`, the `live_rect` box equals the sample every frame (≤1e-3). The `corners`/`clip_corners` radius committed from poll equals the sample every frame, including frames with input (prompted commits). Flight opacity is 1 from the first frame. Layer `live_opacity` shows up as the subtree's effective opacity. Cost: 48 view commits in 60 frames (one per frame while the radius changes), ~9 ms total wall time in a headless debug build. GPU cost of the offscreen layer can't be measured headless (follow-up for I-FLIGHT with `--trace` on device).
- `s5_instant_changes_alone_keeps_the_elements_own_entrance_fade`: opacity 0.014 on frame 1, as the doc says ("its own entrance and exit keep their transition").
- `s5_without_instant_changes_the_radius_springs`: the radius lags (11.6 vs 10.5 at frame 5) and is still 1.0 when it should be 0.
- `s5_matched_flies_on_a_continuous_curve_even_under_instant_changes`: `El::matched` with a linear 0.4 s tween is exactly mid-rect at 0.2 s, even under an `instant_changes` parent. It is continuous (no ramka keyframe sampling), has a circular radius and can be interrupted.

Consequences: I-FLIGHT = option B with that recipe. B-OVERLAY applies the same recipe to `ramka/portal`/`ramka/layer`. Draft issue: `rune-issues/live-corner-radius.md` (removes the per-frame commit).

## S6 — measurement freshness

Evidence (`s06_measure.rs`; trigger at y = 300 inside a page `scroll()`, with `live_offset`):
- `cx.layout` settles in the first commit (the view runs twice in the frame). It stays at the unscrolled, untransformed layout box `[0,300,100,100]` after a 120 pt scroll and a `[30,5]` live offset.
- After `scroll_to_instant`, `rt.presented` moves in that frame, but `cx.window_layout`/`on_layout_tx`/`on_drawn_layout_tx` report it **one frame later**. A live offset reaches `presented` at once and `on_drawn_layout` one frame later, with no view run.
- In a resize commit, the view's second run sees the new size (settle loop). `tx.read_layout` (window space) and `tx.read_presented` answer with **pre-commit** geometry.
- An overlay mounted at opacity 0 + `a11y_hidden` is laid out and readable (`cx.layout`, `presented` with opacity 0, `elements()`) in its mount commit.

Consequences (I-BIND, `ctx.rs Lb::begin`): `Measurements` = `cx.layout` boxes (fresh, unscrolled, untransformed) plus `page_scroll` from S11's `on_scroll_offset` mirror. Core applies its own transforms (track/zoom/pull) to get visual rects. Never use `window_layout`/`on_layout` for decisions taken in the same frame. ramka's "preparing" phase (mounted, hidden) is measurable in the commit that mounts it.

## S7 — modal and focus

Evidence (`s07_modal_focus.rs`; dialog `ramka/layer` with buttons a, b, c; `set_tab_visits_controls(true)`):
- `s7_rune_trap_autofocuses_the_dialog_but_makes_it_a_tab_stop`: autofocus puts focus on the dialog in the mount commit (UI-200 ✓). Tab goes a → b → c → **dialog** (✗ UI-202: c → a). Shift+Tab from the dialog → c ✓. Shift+Tab from a → **dialog** (✗: should be c).
- `s7_tab_index_minus_one_fixes_the_cycle_but_breaks_initial_focus_and_fixup`: with `tab_index(-1)` the cycle is right, but autofocus lands on **a** (✗ UI-200) and fix-up goes to a (✗ UI-205/206).
- `s7_on_key_preview_owning_tab_reproduces_every_ui_202_endpoint`: dialog stays focusable and `on_key_preview` handles Tab/Shift+Tab with ramka's wrap (tabbables read at wrap time) and `tx.focus(next, true)`. Every endpoint matches, and Rune's `on_key` never sees the Tab.
- `s7_focus_fixup_on_disable_or_hide_lands_on_the_dialog_in_the_same_commit`: same end state as ramka's fix-up + UI-205 reclaim, within the frame.
- `s7_tx_focus_ring_flag_and_pointer_focus_without_ring`: `tx.focus(k, ring)` controls `focus_visible`. A mouse click focuses a button with no ring (UI-208, Chromium).
- `s7_escape_routes_preview_then_on_key_then_dismiss_and_rune_returns_focus_at_once`: the order is `on_key_preview` → `on_key` → modal dismiss. On unmount Rune focuses the opener (tile) **immediately, without a ring**. `on_key_preview` returning true keeps the dialog open.
- `s7_instant_changes_does_not_stop_the_dialogs_own_presence_fade`: the dialog fades in (opacity < 0.1 on frame 1) and out (still presented while exiting) under `instant_changes` alone. Adding `.transition(Transition::none())` makes both instant.
- Headless Tab reached the tile even with `tab_visits_controls(false)` (headless keyboard access is on). Native macOS still needs `App::tab_visits_controls(true)`.

Consequences:
- **B-OVERLAY:** `ramka/layer` = `.role("dialog").focusable(true).no_focus_ring().autofocus().instant_changes().transition(Transition::none()).modal_tx(..)`. `on_key_preview` owns Tab/Shift+Tab via C-KEYS `focus::tab_wrap` and handles Escape the way ramka does (return true while ramka keeps the lightbox open).
- **UI-207:** Rune's automatic return focus fires as the modal unmounts. The binding must issue `Effect::Focus{trigger, visible}` (`tx.focus`) in the same frame to apply ramka's target and ring hint. During a close morph the layer stays mounted, so Rune's restore happens at unmount, matching ramka's "after the close motion".
- Draft issues: `rune-issues/dialog-focus-without-tab-stop.md`, `rune-issues/modal-return-focus-control.md`.

## S8 — wheel / magnify data

Evidence (`s08_wheel_magnify.rs`):
- `s8_every_wheel_event_reaches_on_wheel_no_headless_coalescing`: three events before one frame → three calls.
- `s8_phase_momentum_precise_reach_the_owner`: Began/Moved/Ended and a momentum Moved all reach the owning handler (GES-160).
- `s8_notch_flag_is_decided_per_run_by_rune`: the host's `notch` survives on a fresh run but is cleared inside a run that began precise. Key GES-161 off `precise` (deltaMode), not `notch`.
- `s8_ctrl_wheel_headless_is_a_plain_wheel_conversion_lives_in_the_host_layer`: `pinch_wheel` (Ctrl+wheel → `MagnifyEvent{wheel:true}`) is `pub(crate)` and only called from `input/host_events.rs`. Headless `wheel_event` with ctrl stays a wheel, so the acceptance harness injects `MagnifyEvent{wheel:true}` for Ctrl+wheel.
- `s8_ctrl_wheel_magnify_inverse_recovers_dom_delta`: precise `δ = dy/200` → DOM `deltaY = −200·δ` (exact to f32). Line/notch `δ = 1.2^ticks − 1` → `ticks = ln(1+δ)/ln 1.2` (≤1e-5), DOM `deltaY = −40·ticks`. Note: the **web host always passes `ticks: None`** (`platform/web/input.rs:612,729`), so web Ctrl+wheel is always the precise formula.
- `s8_line_points_default_is_platform_and_overridable`: `wheel_line()` defaults to the platform value (40 pt on macOS and web = GES-161). `Runtime::set_wheel_line` exists, but there is no `App` option (Linux would be 120; out of scope).
- `s8_physical_control_reaches_only_app_on_key_and_only_with_modifier_keys`: a bare Control press reaches **no** handler by default. With `modifier_keys` on, `Key::Modifier{ControlLeft, pressed}` reaches **`AppSpec::on_key` only**: not `on_key_capture`, not the element's `on_key`.
- Static: winit on macOS turns NSEvent phases into Began/Moved/Ended and pinch into `MagnifyEvent{wheel:false}` (phased). The web gives phase always `Moved` and momentum false (`platform/web/input.rs:725`), and handles moves and wheels on rAF (`input.rs:782`).

Consequences:
- **I-INPUT:** WebKit profile (native macOS) `Magnify` from `MagnifyEvent{wheel:false}`. GES-633's best-known scale is `1 + Σ magnification`, while PLAN §3.4 says `∏(1+δ)`. **Conflict for the integrator to settle** (Rune's δ = NSEvent `magnification`). Chromium profile: synthetic ctrl-wheel `deltaY = −100·ln(1+δ)`. `MagnifyEvent{wheel:true}` → `Wheel{ctrl}` with the inverses above.
- **GES-630 (physical Control):** on web a trackpad pinch and a real Ctrl+wheel both arrive as `MagnifyEvent{wheel:true}`, and `tx.mods().ctrl` is set for both (the bridge syncs mods from the wheel event). Only physical Control tracking tells them apart. The demo `App` must enable `.modifier_keys()` and forward `AppSpec::on_key` to the binding (ICR). Draft issue: `rune-issues/modifier-keys-routing.md`.
- Manual (`s8_native_and_web_wheel_logging_manual`, not yet run): web coalescing counts vs DOM `wheel` counts, macOS momentum runs.

## S9 — web build and raw DOM

Evidence: `s9_web_script_wraps_rune_web_build_and_copies_assets` (repo recipe, `webgl` feature present but off by default, `web-sys` features for the tap present on `crates/ramka`). Manual run on 2026-12-03, Chrome 157/macOS, `target/web` from `scripts/web.sh`, served on localhost:
- Boots: `navigator.gpu` present. One `canvas[data-rune-canvas]` (3024×1722 at DPR 2, `touch-action: none`). The CPU boot canvas (`data-rune-cpu`, `platform/web/cpu_canvas.rs`) was replaced once WebGPU took over. `#status` removed, no console errors. `maxTouchPoints 0`, no `GestureEvent` (Chrome desktop).
- Passive capture-free listeners added on the canvas received **trusted** events: `pointermove/down/up` with `pointerType "mouse"`, `pointerId 1`, `timeStamp` (ms, sub-ms precision), `getCoalescedEvents().length` 1 for moves; `wheel` with `deltaMode 0` and per-event `deltaY`; Control `keydown`/`keyup` with `key "Control"`. Rune's own listeners still ran: `pointerdown`, `wheel` and Control `keydown` had `defaultPrevented = true` set by Rune/winit, and the canvas kept focus. Rune's own `bridge.js` registers the same kind of passive listeners (`bridge.js:358`, `:376-395`), which is precedent that extra listeners don't disturb it.
- Not covered: touch PointerEvents, Safari `gesture*` (no devices/Safari available, DECISIONS.md). A WebGL2 build (`--features webgl`) was not built. Without it, a browser with no WebGPU stays on Rune's CPU canvas.

Consequence: I-RAWINPUT (web) is **go** for pointer/wheel/key taps: passive listeners via `web-sys` closures (no `unsafe`), timestamps from `event.timeStamp` mapped to the lightbox clock. Raw touch PointerEvents (the S2 gap) are where it pays off. It needs a touch-device recording before it's trusted.

## S10 — macOS NSEvent monitor

Evidence: `s10_rune_infers_momentum_from_a_second_phased_run_right_after_the_contact_ends`. winit folds `momentumPhase` into the contact `TouchPhase` (`vendor/winit/src/platform_impl/macos/view.rs:664`), so a flick arrives as two phased runs. Rune marks the second `momentum` when its Began comes ≤ 50 ms (`MOMENTUM_GAP`) after the first End. Unflagged unphased deltas after an End are not momentum, and a Began after a long gap is a new contact. Static: Rune installs `addLocalMonitorForEventsMatchingMask` itself (`input/fn_key.rs:45`, `platform/macos/pointer.rs:299`). The NSEvent timestamp already reaches `tx.input_time()` (`el/tx/keys.rs:50`).

Verdict: an app-side local monitor is technically sound but needs `objc2`/`block2` deps and `unsafe`. The workspace forbids that (`[workspace.lints.rust] unsafe_code = "forbid"`, which a crate can't override), so it needs an ICR for a separate crate with its own lints. What it would add over Rune: exact `momentumPhase` (vs the 50 ms heuristic) and NSTouch (ramka doesn't use trackpad touches). **Deferred**; v1 uses Rune events (ScrollPhase from `phase` + `momentum`). Manual procedure: `s10_nsevent_local_monitor_manual` (not run). Draft issue: `rune-issues/wheel-momentum-phase.md`.

## S11 — page scrolling

Evidence (`s11_page_scroll.rs`):
- `s11_page_is_a_scroll_viewport_and_on_scroll_offset_reports_offset_and_max`: `on_scroll_offset` reports `([0,0],[0,700])` once laid out. A precise wheel scrolls 1:1 in its frame and the callback reports it in that frame.
- `s11_scroll_to_instant_lands_in_the_next_frame_and_is_clamped`: it is not applied inside the handler, lands in the next frame, and is clamped to max (scrollTo semantics).
- `s11_view_layout_difference_gives_the_offset_one_frame_late`: `layout − window_layout` lags a frame (cf. S6).
- `s11_modal_swallows_page_wheel_but_allows_programmatic_scroll`: with the modal up, wheels don't move the page, even when the layer has an `on_wheel` that declines. `scroll_to_instant` still works. After close, wheels scroll again.

Consequences: `Effect::ScrollPageTo` → `tx.scroll_to_instant("page key", x, y)`. Core keeps its own requested offset (clamped with `page_scroll_max`) until the next `Measurements`, because the effect lands a frame later. I-BIND mirrors the page offset with `on_scroll_offset` → `Rc<Cell<(offset, max)>>` in `LightboxState` (binding-only; core stays `Rc`-free) → `Measurements.page_scroll{,_max}`. LCK-001's "no user scroll" comes from the modal for free. D-PAGE: the page root is the `scroll()` viewport whose key the binding is told. Rune's page-scroll physics (notch glide, touch fling) is Rune's, not Chrome's (owner decision: page scroll emulated in Rune).
