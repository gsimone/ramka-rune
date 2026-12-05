//! AT-L lifecycle acceptance suite (owner **T-LIFE**).
//!
//! Source-derived tests for the Root lifecycle of SPEC-lifecycle-morph (GEN/LIF/OPN/CLS/INT/EXT/LCK/PLH),
//! driven through the real demo with the headless harness (H-01…H-09, SPEC-ui §12.1). Each test states
//! Setup → Input → Expected in its doc comment; tolerances are §12.1's (one frame on event times).
//!
//! The suite covers the PLAN §6.2 T-LIFE card: the INT-003 interruption table (every row reachable from
//! the demo), the OPN-028 / CLS-012 callback orders, the CLS-021 reveal wait frame budget, PLH-001/010/011,
//! EXT-001 controlled `open`, INT-001/INT-002 ownership, and the LCK-002 acquire/release points.
//! Callbacks are observed through `LightboxState::take_events` (I-BIND's `LightboxEvent` queue, in emit
//! order), filtered to the consumer callbacks (`ZoomChange` is engine bookkeeping).
//!
//! Frames are the harness's 1/120 s frames; the morph duration is time-based, so a 360 ms morph spans 44
//! harness frames (366.7 ms of virtual time). Duration assertions therefore accept `D` ± two frames.

use ramka::core::scroll_into_view::{ScrollBehavior, ScrollMoment, ScrollOption};
use ramka::core::{ItemId, LightboxEvent, MorphPhase, MorphTo, NavSource, TriggerId};
use ramka_acceptance::{Device, FRAME_MS, H};

// ── helpers ─────────────────────────────────────────────────────────────────────────────────────

/// A consumer callback, in the order ramka invokes them.
#[derive(Clone, Debug, PartialEq)]
enum Lc {
    Value {
        item: String,
        index: usize,
        source: NavSource,
    },
    Open(bool),
    Complete(bool),
    BeforeClose,
}

/// Drain the callbacks queued since the last call, dropping engine bookkeeping (`ZoomChange`).
fn take_lc(h: &mut H) -> Vec<Lc> {
    h.rt.state
        .lb
        .take_events()
        .into_iter()
        .filter_map(|event| match event {
            LightboxEvent::ValueChange {
                item,
                index,
                source,
            } => Some(Lc::Value {
                item: item.as_str().to_owned(),
                index,
                source,
            }),
            LightboxEvent::OpenChange(open) => Some(Lc::Open(open)),
            LightboxEvent::OpenChangeComplete(open) => Some(Lc::Complete(open)),
            LightboxEvent::BeforeClose => Some(Lc::BeforeClose),
            LightboxEvent::ZoomChange { .. } => None,
        })
        .collect()
}

fn value(item: &str, index: usize, source: NavSource) -> Lc {
    Lc::Value {
        item: item.to_owned(),
        index,
        source,
    }
}

/// Run `n` frames, appending every lifecycle callback they emit.
fn frames(h: &mut H, n: usize, out: &mut Vec<Lc>) {
    for _ in 0..n {
        h.frame();
        out.extend(take_lc(h));
    }
}

/// Run frames until `done(h)` holds (checked after each frame), at most `max`; returns the count.
fn run_until(h: &mut H, max: usize, mut done: impl FnMut(&H) -> bool, out: &mut Vec<Lc>) -> usize {
    for i in 1..=max {
        h.frame();
        out.extend(take_lc(h));
        if done(h) {
            return i;
        }
    }
    max
}

/// Run frames until `event` is emitted (checked after each frame), at most `max`; returns the count.
fn run_until_event(h: &mut H, max: usize, event: &Lc, out: &mut Vec<Lc>) -> Option<usize> {
    for i in 1..=max {
        h.frame();
        let tick = take_lc(h);
        let hit = tick.contains(event);
        out.extend(tick);
        if hit {
            return Some(i);
        }
    }
    None
}

fn trigger(index: usize) -> String {
    ramka::keys::trigger(TriggerId(index as u64))
}

fn content() -> String {
    ramka::keys::content().to_owned()
}

/// Edit the Root configuration through the public prop (`LightboxState::set_config`).
fn edit_root(h: &mut H, edit: impl FnOnce(&mut ramka::core::RootConfig)) {
    let mut cfg = h.rt.state.lb.config().clone();
    edit(&mut cfg.root);
    h.update(move |s| s.lb.set_config(cfg));
}

/// `handle.open(itemId)` (UI-802): queued as an action, applied at the next poll round.
fn handle_open(h: &mut H, item: &str) {
    h.update(|s| s.lb.handle().open(Some(ItemId::from(item))));
}

/// `handle.close()` (UI-802).
fn handle_close(h: &mut H) {
    h.update(|s| s.lb.handle().close());
}

/// F-HOME §8 plus `morphTo="origin"` and an `onClose` `reveal` option: closing an item without a trigger
/// must wait for a stable close-target rect (CLS-021), because `origin` resolves the close target to the
/// opening index (CLS-020) and items 12/13 have no trigger.
fn enable_reveal_wait(h: &mut H) {
    edit_root(h, |root| {
        root.morph_to = MorphTo::Origin;
        root.scroll_trigger_into_view.push(ScrollOption {
            moment: ScrollMoment::OnClose,
            behavior: Some(ScrollBehavior::Instant),
            block: None,
            inline: None,
            reveal: true,
        });
    });
    h.frame();
}

fn revealed(h: &H) -> bool {
    h.present() && h.open() && !h.view().preparing
}

fn countable(events: &[Lc], event: &Lc) -> usize {
    events.iter().filter(|e| *e == event).count()
}

/// A morph lasts `D = 360` ms (MOR-001); at 120 Hz that is 44 frames = 366.7 ms. Accept `D` ± two
/// frames to stay inside §12.1's one-frame tolerance with scheduling slack.
fn assert_morph_duration(actual: Option<f64>, id: &str) {
    let actual = actual.unwrap_or_else(|| panic!("{id}: the morph phase never ended"));
    assert!(
        (340.0..=384.0).contains(&actual),
        "{id}: morph phase ran {actual:.1} ms, expected 360 ms ± 2 frames"
    );
}

fn no_placeholders(h: &H) -> bool {
    h.view().items.iter().all(|item| !item.placeholder)
}

// ── OPN-028 callback order ──────────────────────────────────────────────────────────────────────

/// **AT-L01** — OPN-028, morph open. Setup: F-HOME desktop, closed. Input: activate tile 3 (the item
/// changes from the initial position 0). Expected: `onValueChange(curved-facade, 3, trigger)` at the
/// activation, then `onOpenChange(true)` at the reveal, then `onOpenChangeComplete(true)` when the 360 ms
/// opening phase ends; phase log `[Opening, None]`. (`onBeforeOpen` is not part of the port's config —
/// ICR C-ROOT-4 — so the observable chain has no entry for it.)
#[test]
fn at_l01_opn_028_morph_open_callback_order() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    let mut events = Vec::new();

    h.click(&trigger(3));
    events.extend(take_lc(&mut h));
    assert!(h.present() && !h.open(), "OPN-020.5: prepare mounts hidden");
    assert!(h.view().preparing, "OPN-020.5: preparing hides the overlay");
    assert_eq!(
        events,
        vec![value("curved-facade", 3, NavSource::Trigger)],
        "LIF-023.7: onValueChange fires before the open callbacks"
    );

    frames(&mut h, 6, &mut events);
    assert!(revealed(&h), "OPN-025.2: the reveal flips open");
    assert_eq!(h.active_index(), 3);

    let waited = run_until(&mut h, 120, |h| h.phase() == MorphPhase::None, &mut events);
    assert!(h.present() && h.open());

    assert_eq!(
        events,
        vec![
            value("curved-facade", 3, NavSource::Trigger),
            Lc::Open(true),
            Lc::Complete(true),
        ],
        "OPN-028: onValueChange → onOpenChange(true) → onOpenChangeComplete(true)"
    );
    assert_eq!(
        h.phase_log(),
        vec![MorphPhase::Opening, MorphPhase::None],
        "one opening phase"
    );
    // The morph animates for D from its first animated frame; the phase also spans the capture frame and
    // ramka.dev's main-thread stall before p = 0 (the binding's `set_open_start_frames`: 3 frames for a
    // click, DEVIATIONS "L-COMPARE latency (open morph)").
    assert_morph_duration(h.animation_duration(MorphPhase::Opening), "AT-L01");
    let lead = h.phase_duration(MorphPhase::Opening).unwrap()
        - h.animation_duration(MorphPhase::Opening).unwrap();
    assert!(
        (lead - 3.0 * ramka_acceptance::FRAME_MS).abs() < 1e-6,
        "AT-L01: p = 0 three frames after the capture ({lead:.1} ms)"
    );
    assert!(h.scroll_locked(), "LCK-002: the morph locks at the reveal");
    assert!(waited <= 100, "the open completed after {waited} frames");
}

/// **AT-L02** — OPN-028, plain open (reduced motion, OPN-001). Setup: F-HOME, reduced motion on.
/// Input: activate tile 3. Expected: `onValueChange` and `onOpenChange(true)` in the activation frame
/// (no preparing phase, no morph phase, the lock taken synchronously), then
/// `onOpenChangeComplete(true)` after the skin's 360 ms Content fade (OPN-011; the demo declares that
/// fade as a `SkinTransitions` entry).
#[test]
fn at_l02_opn_028_plain_open_callback_order() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    h.set_reduced_motion(true);

    h.click(&trigger(3));
    let mut events = take_lc(&mut h);
    assert_eq!(
        events,
        vec![
            value("curved-facade", 3, NavSource::Trigger),
            Lc::Open(true)
        ],
        "OPN-010/OPN-028: value change then the synchronous open"
    );
    assert!(h.open() && h.present());
    assert!(!h.view().preparing, "the plain path never prepares");
    assert_eq!(h.phase(), MorphPhase::None);
    assert!(
        h.scroll_locked(),
        "LCK-002: the plain open locks in the click"
    );

    // The Content fade starts with the frame that renders the commit: ramka.dev's late plain-open frame
    // holds the transitions two frames past the overlay's first frame (`SkinView::transitions_held`).
    let held = run_until(&mut h, 10, |h| !h.view().skin.transitions_held, &mut events);
    assert_eq!(
        held, 3,
        "the fades start two frames after the overlay's first frame"
    );
    let waited = run_until_event(&mut h, 70, &Lc::Complete(true), &mut events)
        .unwrap_or_else(|| panic!("OPN-011: the plain open never completed: {events:?}"));
    let took = waited as f64 * FRAME_MS;

    assert_eq!(
        events,
        vec![
            value("curved-facade", 3, NavSource::Trigger),
            Lc::Open(true),
            Lc::Complete(true),
        ],
        "OPN-028 plain: onValueChange → onOpenChange(true) → onOpenChangeComplete(true)"
    );
    assert!(
        (350.0..=384.0).contains(&took),
        "OPN-011: completion after the 360 ms Content fade (took {took:.1} ms)"
    );
    assert!(
        h.phase_log().is_empty(),
        "AT-E18: no morph on the plain path"
    );
}

/// **AT-L03** — CLS-012, morph close. Setup: F-HOME desktop, open 3 and settled. Input: Escape.
/// Expected: `onBeforeClose` → `onOpenChange(false)` at the morph start → focus returns to tile 3 (with
/// the keyboard ring) → `onOpenChangeComplete(false)` when the 360 ms closing phase ends. The scroll lock
/// is held for the whole close (CLS-011) and released at completion.
#[test]
fn at_l03_cls_012_morph_close_callback_order() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    h.open_at(3);
    let _ = take_lc(&mut h);

    h.key_str("Escape");
    let mut events = take_lc(&mut h);
    assert_eq!(
        events,
        vec![Lc::BeforeClose],
        "CLS-012: onBeforeClose in the key handler"
    );
    // `onOpenChange(false)` runs in `commitClose`, the View Transition's update callback, after Chrome's
    // capture frame (MOR-close-escape-0: the overlay is still on screen on the first frame after the key).
    h.frame();
    h.frame();
    events.extend(take_lc(&mut h));
    assert_eq!(
        events,
        vec![Lc::BeforeClose, Lc::Open(false)],
        "CLS-012: onBeforeClose then onOpenChange(false)"
    );
    assert_eq!(h.phase(), MorphPhase::Closing);
    assert!(h.scroll_locked(), "CLS-011: locked through the close morph");

    h.run_ms(200.0);
    events.extend(take_lc(&mut h));
    assert!(
        h.present() && h.phase() == MorphPhase::Closing,
        "still morphing at 200 ms"
    );
    assert!(h.scroll_locked(), "LCK-002: unlock only at completion");

    run_until(
        &mut h,
        60,
        |h| !h.present() && h.phase() == MorphPhase::None,
        &mut events,
    );
    assert_eq!(
        events,
        vec![Lc::BeforeClose, Lc::Open(false), Lc::Complete(false)],
        "CLS-012: onOpenChangeComplete(false) last"
    );
    assert!(!h.scroll_locked());
    assert_eq!(h.focus_key().as_deref(), Some(trigger(3).as_str()));
    assert!(h.focus_visible(), "Focus comes back with the keyboard ring");
    assert_eq!(
        h.phase_log(),
        vec![
            MorphPhase::Opening,
            MorphPhase::None,
            MorphPhase::Closing,
            MorphPhase::None
        ]
    );
    assert_morph_duration(h.phase_duration(MorphPhase::Closing), "AT-L03");
}

/// **AT-L04** — CLS-012 / CLS-002/003, plain close. Setup: F-HOME, reduced motion, open 0 and settled.
/// Input: Escape. Expected: `onBeforeClose` → `onOpenChange(false)` → `onOpenChangeComplete(false)` in the
/// close frame; the overlay unmounts before the next paint (no exit fade, CLS-003), the lock is released
/// and focus returns to tile 0 with the keyboard ring.
#[test]
fn at_l04_cls_012_plain_close_callback_order() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    h.set_reduced_motion(true);
    h.open_at(0);
    let _ = take_lc(&mut h);

    h.key_str("Escape");
    let events = take_lc(&mut h);
    assert_eq!(
        events,
        vec![Lc::BeforeClose, Lc::Open(false), Lc::Complete(false)],
        "CLS-002: the plain close reports completion in the close task"
    );
    assert!(
        !h.present(),
        "CLS-003: no exit fade without a running animation"
    );
    assert!(!h.scroll_locked());
    assert_eq!(h.focus_key().as_deref(), Some(trigger(0).as_str()));
    assert!(h.focus_visible());
    assert!(h.phase_log().is_empty(), "no phase on the plain path");
}

// ── INT-003 interruption table ──────────────────────────────────────────────────────────────────

/// **AT-L05** — INT-003 row 1: close during a morph open *before the reveal* (the prepared, hidden frame
/// of OPN-020.5; the decode/`onBeforeOpen` waits OPN-021/022 run in that same window — see AT-L16/L18).
/// Setup: F-HOME desktop. Input: activate tile 0, then `handle.close()` before the reveal frame.
/// Expected: the open bails without un-preparing; `onOpenChange(true)` and `onOpenChangeComplete(true)`
/// never fire; `onOpenChange(false)` and `onOpenChangeComplete(false)` do; the prepared overlay is
/// removed; the scroll lock was never taken (only the reveal locks, LCK-002); Content never took focus
/// (EXT-003 fires at the reveal only).
#[test]
fn at_l05_int003_close_during_morph_open_before_reveal() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    let mut events = Vec::new();

    h.click(&trigger(0));
    assert!(h.present() && h.view().preparing && !h.open());
    assert!(!h.scroll_locked(), "OPN-025: the morph locks at the reveal");
    events.extend(take_lc(&mut h));

    handle_close(&mut h);
    let waited = run_until(
        &mut h,
        70,
        |h| !h.present() && h.phase() == MorphPhase::None,
        &mut events,
    );

    assert_eq!(
        countable(&events, &Lc::Open(true)),
        0,
        "INT-003: onOpenChange(true) never fires: {events:?}"
    );
    assert_eq!(
        countable(&events, &Lc::Complete(true)),
        0,
        "INT-003: no completion for the bailed open"
    );
    assert_eq!(
        events,
        vec![Lc::BeforeClose, Lc::Open(false), Lc::Complete(false)],
        "the close runs: {events:?}"
    );
    assert!(!h.present(), "the prepared overlay is removed by the close");
    assert!(!h.scroll_locked());
    assert_ne!(
        h.focus_key().as_deref(),
        Some(content().as_str()),
        "no Content focus without a reveal"
    );
    assert_eq!(
        h.phase_log(),
        vec![MorphPhase::Closing, MorphPhase::None],
        "the open never published an opening phase"
    );
    assert!(waited < 70, "the close completed");
}

/// **AT-L06** — INT-003 row 2: Escape during a morph open *after the reveal*. Setup: F-HOME desktop,
/// activate tile 0 and let the opening phase run 6 frames. Input: Escape. Expected: the open morph jumps
/// to its end (no live `Opening → None` seam: the phase goes straight to `Closing`), the close morph
/// starts from the revealed live state, `onOpenChangeComplete(true)` never fires, and the close reports
/// its own completion.
#[test]
fn at_l06_int003_escape_during_morph_open_after_reveal() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    let mut events = Vec::new();

    h.click(&trigger(0));
    frames(&mut h, 6, &mut events);
    assert!(revealed(&h));
    assert_eq!(h.phase(), MorphPhase::Opening);
    events.clear();

    h.key_str("Escape");
    events.extend(take_lc(&mut h));
    assert_eq!(
        h.phase(),
        MorphPhase::Closing,
        "the running open ends instantly (INT-002)"
    );

    run_until(
        &mut h,
        70,
        |h| !h.present() && h.phase() == MorphPhase::None,
        &mut events,
    );
    assert_eq!(
        countable(&events, &Lc::Complete(true)),
        0,
        "INT-003: no onOpenChangeComplete(true) after an interrupted open"
    );
    assert_eq!(
        events,
        vec![Lc::BeforeClose, Lc::Open(false), Lc::Complete(false)]
    );
    assert_eq!(
        h.phase_log(),
        vec![MorphPhase::Opening, MorphPhase::Closing, MorphPhase::None],
        "the open phase is replaced by the close phase, with no live `None` in between"
    );
    assert!(!h.scroll_locked());
    assert_eq!(h.focus_key().as_deref(), Some(trigger(0).as_str()));
    assert!(h.focus_visible());
}

/// **AT-L07** — INT-003 row 3: close during a plain open (reduced motion). Setup: F-HOME, reduced motion.
/// Input: activate tile 0; Escape before the Content fade settles. Expected: no
/// `onOpenChangeComplete(true)`; the close runs normally and completes; no morph phase at all.
#[test]
fn at_l07_int003_close_during_plain_open() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    h.set_reduced_motion(true);
    let mut events = Vec::new();

    h.click(&trigger(0));
    events.extend(take_lc(&mut h));
    h.frame();
    h.key_str("Escape");
    events.extend(take_lc(&mut h));

    assert_eq!(
        countable(&events, &Lc::Complete(true)),
        0,
        "INT-003: the pending plain-open completion is stale: {events:?}"
    );
    assert_eq!(
        events,
        vec![
            Lc::Open(true),
            Lc::BeforeClose,
            Lc::Open(false),
            Lc::Complete(false)
        ]
    );
    assert!(!h.present());
    assert!(!h.scroll_locked());
    assert!(h.phase_log().is_empty());
    assert_eq!(h.focus_key().as_deref(), Some(trigger(0).as_str()));
}

/// **AT-L08** — INT-003 row 5: open during a morph close (only reachable imperatively, OPN-040 blocks
/// pointer input). Setup: F-HOME desktop, open 0 settled, Escape and one more frame of the closing phase.
/// Input: `handle.open(seashells)`. Expected: the close morph jumps to its end; its completion is stale —
/// no scroll unlock, no focus return, no `onOpenChangeComplete(false)` — the new open re-prepares and
/// completes (a second `Opening` phase after the interrupted `Closing`), and the lock stays held (LCK-001
/// is idempotent).
#[test]
fn at_l08_int003_open_during_morph_close() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    let _ = take_lc(&mut h);

    h.key_str("Escape");
    let _ = take_lc(&mut h);
    h.frame();
    let mut events = take_lc(&mut h);
    assert_eq!(h.phase(), MorphPhase::Closing);

    handle_open(&mut h, "seashells");
    run_until(
        &mut h,
        70,
        |h| h.phase() == MorphPhase::None && h.open(),
        &mut events,
    );

    assert_eq!(
        countable(&events, &Lc::Complete(false)),
        0,
        "INT-003: the interrupted close never completes: {events:?}"
    );
    assert_eq!(
        countable(&events, &Lc::Complete(true)),
        1,
        "the new open completed: {events:?}"
    );
    assert!(
        events.contains(&value("seashells", 1, NavSource::Imperative)),
        "the new open commits its index: {events:?}"
    );
    assert!(h.open() && h.present(), "open and mounted");
    assert_eq!(h.active_index(), 1);
    assert!(h.scroll_locked(), "INT-003: the lock is never released");
    assert_eq!(
        h.focus_key().as_deref(),
        Some(content().as_str()),
        "no focus return for the stale close"
    );
    assert_eq!(
        h.phase_log(),
        vec![
            MorphPhase::Opening,
            MorphPhase::None,
            MorphPhase::Closing,
            MorphPhase::Opening,
            MorphPhase::None
        ],
        "the close phase is replaced by the new opening phase"
    );
}

/// **AT-L09** — INT-003 row 8 / LIF-025: opening while already open runs a full new open. Setup: F-HOME
/// desktop, open 0 settled. Input: `handle.open(seashells)`. Expected: a fresh prepare and morph from
/// tile 1; `onValueChange(seashells, 1, imperative)` → `onOpenChange(true)` → completion; the phase log
/// shows a second complete opening.
#[test]
fn at_l09_int003_open_while_open_runs_a_full_new_open() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    let _ = take_lc(&mut h);

    handle_open(&mut h, "seashells");
    let mut events = Vec::new();
    frames(&mut h, 6, &mut events);
    run_until(&mut h, 70, |h| h.phase() == MorphPhase::None, &mut events);

    assert_eq!(
        events,
        vec![
            value("seashells", 1, NavSource::Imperative),
            Lc::Open(true),
            Lc::Complete(true),
        ],
        "LIF-025: a full new open from the trigger"
    );
    assert_eq!(h.active_index(), 1);
    assert_eq!(
        h.phase_log(),
        vec![
            MorphPhase::Opening,
            MorphPhase::None,
            MorphPhase::Opening,
            MorphPhase::None
        ],
        "a second opening phase"
    );
}

/// **AT-L10** — CLS-021 frame budget + LIF-024.1. Setup: F-HOME with `morphTo="origin"` and an `onClose`
/// `reveal` option; open item 13 (`pisa`, no trigger) imperatively, so the close target is absent.
/// Input: Escape, then a repeat `handle.close()`. Expected: the repeat close joins the pending reveal
/// wait (LIF-024.1) and the viewer stays open (CLS-022); with no close-target rect ever appearing the
/// wait gives up on its **8th frame** (CLS-021: `frames ≥ 8`), then exactly one `onBeforeClose` /
/// `onOpenChange(false)` and a completed close.
#[test]
fn at_l10_int003_repeated_close_while_reveal_pending() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    enable_reveal_wait(&mut h);
    handle_open(&mut h, "pisa");
    h.settle_open();
    let _ = take_lc(&mut h);
    assert_eq!(h.active_index(), 13);
    assert!(h.open());

    let mut events = Vec::new();
    // Close #1 (Escape) in this frame; close #2 joins it at the next poll.
    h.key_str("Escape");
    events.extend(take_lc(&mut h));
    handle_close(&mut h);
    assert!(events.is_empty(), "CLS-021: the wait is pending");
    assert!(h.open(), "CLS-022: the viewer stays open during the wait");

    // The close was dispatched in the Escape frame; the wait counts 8 frames from there.
    let mut fired_at = None;
    for i in 1..=12 {
        h.frame();
        let tick = take_lc(&mut h);
        let fired = tick.contains(&Lc::BeforeClose);
        let unexpected = tick
            .iter()
            .any(|e| *e != Lc::BeforeClose && *e != Lc::Open(false));
        events.extend(tick);
        assert!(
            !unexpected,
            "the repeat close must not add events: {events:?}"
        );
        if fired {
            fired_at = Some(i);
            break;
        }
    }
    // PLAN §3.2's input-before-rAF ordering makes the input frame the wait's first tick, so a budget of
    // 8 frames ends 7 frames after the Escape frame (CLS-021: `frames >= 8`).
    assert_eq!(
        fired_at,
        Some(7),
        "CLS-021: the wait gives up on its 8th frame (1 input frame + 7)"
    );
    // `onOpenChange(false)` follows in the update callback after the capture frame.
    h.frame();
    events.extend(take_lc(&mut h));
    assert_eq!(
        countable(&events, &Lc::BeforeClose),
        1,
        "one onBeforeClose for the joined closes: {events:?}"
    );
    assert_eq!(countable(&events, &Lc::Open(false)), 1);

    run_until(
        &mut h,
        70,
        |h| !h.present() && h.phase() == MorphPhase::None,
        &mut events,
    );
    assert_eq!(countable(&events, &Lc::Complete(false)), 1);
    assert!(!h.scroll_locked());
}

/// **AT-L11** — CLS-022 / LIF-024.2: a new open aborts a pending reveal wait. Setup: AT-L10's fixture
/// with the wait pending. Input: 3 frames into the wait, `handle.open(seashells)`. Expected: no
/// `onBeforeClose` ever, the open completes at index 1 and the viewer stays open.
#[test]
fn at_l11_cls_022_open_aborts_pending_reveal_wait() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    enable_reveal_wait(&mut h);
    handle_open(&mut h, "pisa");
    h.settle_open();
    let _ = take_lc(&mut h);

    let mut events = Vec::new();
    h.key_str("Escape");
    frames(&mut h, 3, &mut events);
    assert!(events.is_empty(), "the wait is pending");

    handle_open(&mut h, "seashells");
    run_until(
        &mut h,
        70,
        |h| h.phase() == MorphPhase::None && h.open(),
        &mut events,
    );

    assert_eq!(
        countable(&events, &Lc::BeforeClose),
        0,
        "CLS-022: the new open aborts the wait: {events:?}"
    );
    assert_eq!(
        countable(&events, &Lc::Complete(false)),
        0,
        "the aborted close never completes"
    );
    assert!(h.open() && h.present());
    assert_eq!(h.active_index(), 1);
    assert_eq!(countable(&events, &Lc::Complete(true)), 1);
}

// ── EXT-001 controlled open ────────────────────────────────────────────────────────────────────

/// **AT-L12** — EXT-001: a controlled `open` prop flip is a plain mount swap. Setup: F-HOME desktop,
/// closed, then `open: Some(true)`. Expected: mounted, open and scroll-locked immediately; `preparing`
/// never; no morph phase and **no** callbacks; Content takes focus (EXT-003). Then `open: Some(false)`:
/// `onBeforeClose` only — no `onOpenChange`, no `onOpenChangeComplete`, no focus return, no morph — and
/// the overlay stays mounted until the skin's 360 ms exit fade finishes, then unmounts and unlocks.
#[test]
fn at_l12_ext_001_controlled_open_and_close_have_no_transition_callbacks() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    let mut events = Vec::new();

    edit_root(&mut h, |root| root.open = Some(true));
    assert!(h.present() && h.open(), "EXT-001: mounted and open at once");
    assert!(!h.view().preparing, "no morph prepare on an external open");
    assert!(h.scroll_locked(), "EXT-001: the external open locks");
    assert_eq!(h.phase(), MorphPhase::None);

    // Let the enter fade finish so the exit fade below is a full 360 ms transition.
    h.settle();
    frames(&mut h, 2, &mut events);
    assert!(events.is_empty(), "EXT-001: no callbacks: {events:?}");
    assert_eq!(
        h.focus_key().as_deref(),
        Some(content().as_str()),
        "EXT-003: Content focuses when it becomes painted"
    );

    edit_root(&mut h, |root| root.open = Some(false));
    assert!(!h.open());
    assert!(
        h.present(),
        "EXT-001: the exit fade keeps the overlay mounted"
    );

    // 300 ms into the 360 ms exit fade the overlay is still present; by ~400 ms it is gone.
    frames(&mut h, 36, &mut events);
    assert!(h.present(), "still fading at 300 ms");
    run_until(&mut h, 20, |h| !h.present(), &mut events);

    assert_eq!(
        events,
        vec![Lc::BeforeClose],
        "EXT-001: only onBeforeClose, none of the open/complete callbacks"
    );
    assert!(!h.present());
    assert!(!h.scroll_locked(), "EXT-001: unlocked at the settle");
    assert_ne!(
        h.focus_key().as_deref(),
        Some(trigger(0).as_str()),
        "EXT-001: no focus return"
    );
    assert!(
        h.phase_log().is_empty(),
        "external flips never morph (OPN-002)"
    );
}

// ── LCK-002 scroll-lock points ─────────────────────────────────────────────────────────────────

/// **AT-L13** — LCK-002 acquire/release points. Expected: a closed Root is unlocked; a morph open locks
/// only at the reveal and unlocks at the closing morph's completion; a plain open locks synchronously and
/// unlocks at its settle; an external open locks immediately; an initially-open Root holds the lock from
/// creation.
#[test]
fn at_l13_lck_002_lock_acquire_and_release_points() {
    // Morph open/close (F-HOME, capable hardware).
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    assert!(!h.scroll_locked(), "closed: unlocked");
    h.click(&trigger(0));
    assert!(h.view().preparing);
    assert!(
        !h.scroll_locked(),
        "LCK-002: the morph lock is deferred to the reveal"
    );
    h.frame();
    assert!(
        !revealed(&h),
        "Chrome's capture frame still shows the old state"
    );
    // The reveal runs with the first animated frame, after ramka.dev's main-thread stall
    // (`set_open_start_frames`): the lock stays deferred until then.
    while !revealed(&h) && h.t_ms < 200.0 {
        assert!(
            !h.scroll_locked(),
            "LCK-002: still deferred before the reveal"
        );
        h.frame();
    }
    assert!(revealed(&h));
    assert!(h.scroll_locked(), "LCK-002: locked at the reveal");
    h.settle_open();
    h.key_str("Escape");
    h.run_ms(200.0);
    assert!(
        h.present() && h.scroll_locked(),
        "CLS-011: held through the close"
    );
    h.settle_close();
    assert!(
        !h.scroll_locked(),
        "LCK-002: released at the morph completion"
    );

    // Plain open/close (reduced motion).
    let mut p = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    p.set_reduced_motion(true);
    p.click(&trigger(0));
    assert!(
        p.scroll_locked(),
        "LCK-002: the plain open locks in the click"
    );
    p.settle_open();
    p.key_str("Escape");
    assert!(!p.present());
    assert!(!p.scroll_locked(), "LCK-002: released at the plain settle");

    // External (controlled) open.
    let mut e = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    edit_root(&mut e, |root| root.open = Some(true));
    assert!(
        e.scroll_locked(),
        "LCK-002: the external open locks immediately"
    );

    // Initially open (EXT-002): F-Mini opens at creation.
    let spec = ramka_demo::MiniSpec {
        items: 3,
        loop_: false,
        stage: false,
        text_field: false,
        ..ramka_demo::MiniSpec::default()
    };
    let mini = H::new(ramka_demo::FixtureKind::Mini(spec), Device::Desktop1280);
    assert!(mini.open() && mini.present());
    assert!(
        mini.scroll_locked(),
        "EXT-002: the initial open holds the lock"
    );
}

// ── placeholders (PLH) ────────────────────────────────────────────────────────────────────────

/// Register a decoded 2×2 raster for every photo, so the triggers and the items share an
/// already-decoded image (`rune::ImageCache::rgba` is synchronous headless).
fn inject_images(h: &mut H, count: usize) {
    h.update(move |s| {
        let cache = rune::ImageCache::new(std::sync::Arc::new(|| {}));
        let image = cache.rgba(2, 2, vec![200u8; 2 * 2 * 4]);
        assert_eq!(image.size(), Some([2, 2]), "the injected raster is ready");
        s.images.photos = (0..count).map(|_| image.clone()).collect();
    });
    h.frame();
    h.frame();
}

/// **AT-L14** — PLH-001 (+ PLH-011's "decoded before the check ⇒ no placeholder"). Setup: F-HOME with
/// every photo's pixels registered (trigger and destination both decoded). Input: open tile 0.
/// Expected: no item ever reports a placeholder — while preparing, during the morph and after the open
/// settles — because the destination image is already decoded.
#[test]
fn at_l14_plh_001_decoded_destination_paints_no_placeholder() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    inject_images(&mut h, 14);

    h.click(&trigger(0));
    assert!(h.view().preparing);
    assert!(
        no_placeholders(&h),
        "PLH-001: decoded ⇒ nothing while preparing"
    );
    h.settle_open();
    assert!(
        no_placeholders(&h),
        "PLH-011: decoded before the check ⇒ nothing"
    );
}

// ── INT-001/INT-002 ownership ────────────────────────────────────────────────────────────────

/// **AT-L15** — INT-001/INT-002: a morph open started while another open morph runs ends the running
/// one instantly (live state, no completion callback) and the newer transition owns the tree. Setup:
/// F-HOME desktop, tile 0 opening (4 frames in). Input: `handle.open(seashells)`. Expected: one
/// continuous `Opening` phase (the old morph is discarded without a published `None`), the new
/// `onValueChange` + `onOpenChange(true)`, and exactly one `onOpenChangeComplete(true)`, at least a full
/// morph duration after the supersede.
#[test]
fn at_l15_int002_open_superseded_mid_morph_keeps_the_newer_transition() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    let mut events = Vec::new();
    h.click(&trigger(0));
    frames(&mut h, 4, &mut events);
    assert_eq!(h.phase(), MorphPhase::Opening);
    assert_eq!(countable(&events, &Lc::Open(true)), 1);
    events.clear();

    handle_open(&mut h, "seashells");
    let superseded_at = h.t_ms;
    let mut completed_at = None;
    for _ in 0..70 {
        h.frame();
        let tick = take_lc(&mut h);
        if tick.contains(&Lc::Complete(true)) && completed_at.is_none() {
            completed_at = Some(h.t_ms);
        }
        events.extend(tick);
    }

    assert_eq!(
        countable(&events, &Lc::Complete(true)),
        1,
        "INT-001: only the newer open completes: {events:?}"
    );
    let completed_at = completed_at.expect("the new open completed");
    // From the newer morph's first animated frame (p = 0; before it, the capture frame and ramka.dev's
    // emulated main-thread stall, `set_open_start_frames`).
    let started_at = h
        .phases
        .flight_starts
        .iter()
        .copied()
        .rfind(|t| *t > superseded_at)
        .expect("the newer morph flew");
    assert!(
        started_at - superseded_at <= 4.0 * ramka_acceptance::FRAME_MS + 1e-6,
        "the newer morph started {:.1} ms after the open",
        started_at - superseded_at
    );
    let took = completed_at - started_at;
    assert!(
        (350.0..=384.0).contains(&took),
        "the newer morph really ran ({took:.1} ms)"
    );
    assert!(
        events.contains(&value("seashells", 1, NavSource::Imperative)),
        "{events:?}"
    );
    assert_eq!(h.phase(), MorphPhase::None);
    assert_eq!(
        h.phase_log(),
        vec![MorphPhase::Opening, MorphPhase::None],
        "no live state in between: the running open was replaced, not finished"
    );
}

// ── OPN-022 / INT-003 row 6 / PLH-010 (fixtures + entry points) ───────────────────────────────

/// **AT-L16** — PLH-010/011 removal frames. The 2-frame removal after `load` → `decode()` needs a
/// destination image that is *pending* while its trigger/`imageRef` source is present. Setup: F-HOME with
/// the trigger thumbnails injected and item 0's destination held pending (`DemoApp.images`). Input: open
/// tile 0. Expected: the placeholder shows while the destination loads, then is removed once the image
/// decodes, two frames later, and the open settles.
#[test]
fn at_l16_plh_010_placeholder_removal_two_frames_after_decode() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    // The trigger thumbnails are ready; item 0's full-size destination is still loading until +50 ms
    // (the reference's `<img src="/thumb.jpg">` bridge under a pending `<img src="/full.jpg">`).
    inject_images(&mut h, 14);
    let until = h.t_ms + 50.0;
    h.update(move |s| s.images.pending_destination = Some((0, until)));
    h.frame();
    h.click(&trigger(0));
    // The prepared overlay is measured at the next frame boundary (ICR C-ROOT-5, ≤ 1 frame).
    h.frame();
    // PLH-010: showing until `painted` (load + decode + 2 frames) and the open-settled gate.
    assert!(h.view().items.iter().any(|i| i.placeholder));
    h.settle_open();
    assert!(no_placeholders(&h));
}

/// **AT-L17** — INT-003 row 6: open during a *plain close settle*. A single task dispatches
/// `handle.close(); handle.open()` (the reference's two `act()` calls in one event, L/lightbox.test.tsx
/// :1958-1983). Expected: the close settle is stale — no unmount/unlock/focus/`OpenChangeComplete(false)`
/// — and the open re-commits `mounted`/`open` with the lock held.
#[test]
fn at_l17_int003_open_during_plain_close_settle() {
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    h.set_reduced_motion(true);
    h.open_at(0);
    let _ = take_lc(&mut h);
    // `handle.close(); handle.open()` in one task (the reference's two `act()` calls in the same
    // event): the close's settle microtask runs after the open bumped the generation, so it is stale.
    h.actions(&[
        ramka::core::Action::Handle(ramka::core::HandleCall::Close),
        ramka::core::Action::Handle(ramka::core::HandleCall::Open { item: None }),
    ]);
    h.settle();
    let events = take_lc(&mut h);
    assert!(h.present() && h.open(), "the open re-commits mounted/open");
    assert!(h.scroll_locked(), "the scroll lock stays held");
    assert!(
        !events.contains(&Lc::Complete(false)),
        "the stale close settle fires no OpenChangeComplete(false): {events:?}"
    );
    // R:1233-1250 (`runWithoutViewTransition`): the close commits and fires `onOpenChange(false)` at once;
    // the open's `commitOpen` fires `onOpenChange(true)` and, its generation current, completes after its
    // enter animations: `onOpenChangeComplete(true)`.
    let open_false = events.iter().position(|e| *e == Lc::Open(false));
    let open_true = events.iter().position(|e| *e == Lc::Open(true));
    assert!(
        matches!((open_false, open_true), (Some(a), Some(b)) if a < b),
        "onOpenChange(false) then onOpenChange(true): {events:?}"
    );
    assert!(
        events.contains(&Lc::Complete(true)),
        "the open completes: {events:?}"
    );
    // The stale settle also skips `focusReturnTarget(closeTrigger)`: focus stays in the lightbox.
    let focus = h.focus_key().unwrap_or_default();
    assert!(
        !focus.starts_with("ramka/trigger-"),
        "no focus return to the trigger: {focus}"
    );
}

/// **AT-L18** — INT-003 row 4 / OPN-022: `onBeforeOpen` throws while current, then resolves. Expected:
/// a throw un-prepares the overlay with no callbacks and releases the guard; a resolve continues the
/// same open to its morph reveal.
#[test]
fn at_l18_int003_on_before_open_throw_aborts_the_open() {
    // Throw: un-prepare; no callbacks; guard released (OPN-022).
    let mut h = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    edit_root(&mut h, |root| root.before_open = true);
    h.frame();
    h.click(&trigger(0));
    h.frame();
    assert!(!h.open(), "the aborted open never reveals");
    assert!(h.present(), "the prepared overlay is mounted hidden");
    assert!(
        h.view().before_open_pending,
        "the open waits for the consumer's onBeforeOpen"
    );
    assert!(
        !h.scroll_locked(),
        "the lock is taken at reveal, not prepare"
    );
    let _ = take_lc(&mut h);
    h.resolve_before_open(ramka::core::BeforeOpenResult::Threw);
    h.settle();
    assert!(!h.present(), "throw un-prepares the overlay");
    assert!(!h.open());
    assert!(
        !h.scroll_locked(),
        "the morph guard and the lock are released"
    );
    let events = take_lc(&mut h);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Lc::Open(_) | Lc::Complete(_) | Lc::BeforeClose)),
        "no callbacks on a thrown onBeforeOpen: {events:?}"
    );

    // Resolve: the same open continues to its morph reveal.
    let mut ok = H::new(ramka_demo::FixtureKind::Home, Device::Desktop1280);
    edit_root(&mut ok, |root| root.before_open = true);
    ok.frame();
    ok.click(&trigger(0));
    ok.frame();
    assert!(ok.view().before_open_pending);
    ok.resolve_before_open(ramka::core::BeforeOpenResult::Resolved);
    ok.settle_open();
    assert!(ok.present() && ok.open(), "resolve continues the open");
}
