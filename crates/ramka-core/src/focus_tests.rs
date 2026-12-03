//! Tests for `focus`. Ports the matching ramka tests (`L/lightbox.test.tsx` focus-containment and
//! "return focus visibility on close" blocks, :1115-1350) and the spec vectors UI-202…UI-208,
//! FOC-002/FOC-004.
#[allow(unused_imports)]
use super::*;

use crate::input::ControlId;

fn stop(target: FocusTarget) -> FocusStop {
    FocusStop {
        target,
        tabbable: true,
    }
}

fn skipped(target: FocusTarget) -> FocusStop {
    FocusStop {
        target,
        tabbable: false,
    }
}

/// Content's tabbable stops in tree order: Close, Previous, Next (top chrome precedes Slides).
fn stops() -> Vec<FocusStop> {
    vec![
        stop(FocusTarget::Control(ControlId::Close)),
        stop(FocusTarget::Control(ControlId::Previous)),
        stop(FocusTarget::Control(ControlId::Next)),
    ]
}

const CLOSE: FocusTarget = FocusTarget::Control(ControlId::Close);
const PREV: FocusTarget = FocusTarget::Control(ControlId::Previous);
const NEXT: FocusTarget = FocusTarget::Control(ControlId::Next);

// ---------------------------------------------------------------------------
// UI-202 — tab containment / the two focus guards
// ---------------------------------------------------------------------------

// UI-202, first bullet + "With Content itself focused (initial state): Tab → first tabbable": the
// after-sentinel forwards to the first tabbable (:322-327).
#[test]
fn ui_202_tab_from_content_goes_to_the_first_tabbable() {
    assert_eq!(tab_wrap(&stops(), FocusTarget::Content, false), CLOSE);
}

// UI-202: "Shift+Tab → **last** tabbable (it reaches the before-sentinel, which forwards to the last)",
// :329-331 + :441-443.
#[test]
fn ui_202_shift_tab_from_content_goes_to_the_last_tabbable() {
    assert_eq!(tab_wrap(&stops(), FocusTarget::Content, true), NEXT);
}

// UI-202: "Tab from the last tabbable inside Content → first tabbable; Shift+Tab from the first → last."
#[test]
fn ui_202_wraps_at_both_ends() {
    assert_eq!(tab_wrap(&stops(), NEXT, false), CLOSE);
    assert_eq!(tab_wrap(&stops(), CLOSE, true), NEXT);
}

// UI-204: sequential focus follows document (tree) order inside Content.
#[test]
fn ui_204_middle_stops_move_to_next_and_previous() {
    assert_eq!(tab_wrap(&stops(), CLOSE, false), PREV);
    assert_eq!(tab_wrap(&stops(), PREV, false), NEXT);
    assert_eq!(tab_wrap(&stops(), NEXT, true), PREV);
    assert_eq!(tab_wrap(&stops(), PREV, true), CLOSE);
}

// UI-202: "If Content has no tabbables: focus stays on / returns to Content" (`?? el`).
#[test]
fn ui_202_no_tabbables_returns_content() {
    let only_skipped = vec![
        skipped(FocusTarget::Control(ControlId::Close)),
        skipped(FocusTarget::Thumb(0)),
    ];
    assert_eq!(
        tab_wrap(&[], FocusTarget::Content, false),
        FocusTarget::Content
    );
    assert_eq!(
        tab_wrap(&[], FocusTarget::Content, true),
        FocusTarget::Content
    );
    assert_eq!(
        tab_wrap(&only_skipped, FocusTarget::Content, false),
        FocusTarget::Content
    );
    assert_eq!(
        tab_wrap(&only_skipped, FocusTarget::Content, true),
        FocusTarget::Content
    );
}

// `L/lightbox.test.tsx:1282-1325` — "focus guards skip tabindex=\"-1\", disabled, hidden, and inert
// controls": the tabbable list is evaluated at wrap time (UI-202/UI-203).
#[test]
fn ui_202_skips_non_tabbable_stops() {
    let list = vec![
        // <button tabIndex={-1}> Roving tab
        skipped(FocusTarget::Thumb(0)),
        // <button style={{display:'none'}}> Hidden
        skipped(FocusTarget::Control(ControlId::ZoomIn)),
        // <fieldset disabled><button> Disabled fieldset
        skipped(FocusTarget::Control(ControlId::ZoomOut)),
        // inert inactive item
        skipped(FocusTarget::Control(ControlId::LayoutToggle)),
        stop(FocusTarget::Control(ControlId::Close)),
        stop(FocusTarget::Control(ControlId::Next)),
        // <button style={{visibility:'hidden'}}> Invisible
        skipped(FocusTarget::Control(ControlId::Custom(1))),
        // trailing <button tabIndex={-1}>
        skipped(FocusTarget::Thumb(1)),
    ];

    // After-guard → first tabbable, before-guard → last tabbable.
    assert_eq!(tab_wrap(&list, FocusTarget::Content, false), CLOSE);
    assert_eq!(tab_wrap(&list, FocusTarget::Content, true), NEXT);

    // Wrapping skips the non-tabbable tail/head too.
    assert_eq!(tab_wrap(&list, NEXT, false), CLOSE);
    assert_eq!(tab_wrap(&list, CLOSE, true), NEXT);

    // A roving (non-tabbable) current at the head walks forward from its own position: Tab → the
    // first tabbable *after* it (Close here) — native sequential order, not an endpoint.
    assert_eq!(tab_wrap(&list, FocusTarget::Thumb(0), false), CLOSE);
    // …and backwards it leaves Content → before-guard → last tabbable.
    assert_eq!(tab_wrap(&list, FocusTarget::Thumb(0), true), NEXT);
    // The trailing roving thumb walks forward off the end → after-guard → first tabbable.
    assert_eq!(tab_wrap(&list, FocusTarget::Thumb(1), false), CLOSE);
    assert_eq!(tab_wrap(&list, FocusTarget::Thumb(1), true), NEXT);
}

// UI-202/UI-204: a stop that stopped being tabbable at wrap time is *inside* Content, so the
// browser's sequential navigation walks from its own position in tree order (the guards are
// Content's siblings, `:408-410`, `:441-443`, and only see a Tab that leaves Content). The
// reachable case is a roving thumbnail that lost `tabIndex={0}` when a swipe/select moved
// `activeIndex` away from it.
#[test]
fn ui_202_current_stop_no_longer_tabbable_walks_from_its_own_position() {
    // [Close(tabbable), Previous(not tabbable), Next(tabbable)].
    let list = vec![stop(CLOSE), skipped(PREV), stop(NEXT)];
    // Tab lands on the next tabbable after Previous; Shift+Tab on the previous one.
    assert_eq!(tab_wrap(&list, PREV, false), NEXT);
    assert_eq!(tab_wrap(&list, PREV, true), CLOSE);

    // Past the end / start the guard takes over (endpoints still wrap).
    let head = vec![skipped(FocusTarget::Thumb(0)), stop(CLOSE), stop(NEXT)];
    assert_eq!(tab_wrap(&head, FocusTarget::Thumb(0), false), CLOSE);
    assert_eq!(tab_wrap(&head, FocusTarget::Thumb(0), true), NEXT);

    let tail = vec![stop(CLOSE), stop(NEXT), skipped(FocusTarget::Thumb(1))];
    assert_eq!(tab_wrap(&tail, FocusTarget::Thumb(1), false), CLOSE);
    assert_eq!(tab_wrap(&tail, FocusTarget::Thumb(1), true), NEXT);

    // Consecutive non-tabbable stops are skipped in both directions.
    let middle = vec![
        stop(CLOSE),
        skipped(PREV),
        skipped(FocusTarget::Thumb(0)),
        stop(NEXT),
    ];
    assert_eq!(tab_wrap(&middle, PREV, false), NEXT);
    assert_eq!(tab_wrap(&middle, FocusTarget::Thumb(0), true), CLOSE);

    // A single tabbable stop still wraps to itself from a neighbour that is not tabbable.
    let one = vec![skipped(PREV), stop(CLOSE)];
    assert_eq!(tab_wrap(&one, PREV, false), CLOSE);
    assert_eq!(tab_wrap(&one, PREV, true), CLOSE);
}

// UI-202: a target that is not a stop at all (Content/the dialog container itself, `tabIndex={-1}`)
// takes the guard endpoints — Tab from the container starts at its first tabbable descendant,
// Shift+Tab leaves it backwards to the before-guard.
#[test]
fn ui_202_target_outside_the_stop_list_takes_the_endpoints() {
    let list = vec![stop(CLOSE), skipped(PREV), stop(NEXT)];
    for unknown in [
        FocusTarget::Content,
        FocusTarget::Other,
        FocusTarget::Trigger(crate::types::TriggerId(0)),
    ] {
        assert_eq!(tab_wrap(&list, unknown, false), CLOSE);
        assert_eq!(tab_wrap(&list, unknown, true), NEXT);
    }
}

// A single tabbable stop wraps to itself (guards both forward).
#[test]
fn ui_202_single_tabbable_wraps_to_itself() {
    let list = vec![stop(CLOSE)];
    assert_eq!(tab_wrap(&list, CLOSE, false), CLOSE);
    assert_eq!(tab_wrap(&list, CLOSE, true), CLOSE);
}

// ---------------------------------------------------------------------------
// UI-205 / FOC-002 — stranded focus
// ---------------------------------------------------------------------------

// UI-205 / FOC-002 (`L/lightbox-content.tsx:209-228`): focus lost to nothing while open is pulled back
// to Content after the current task; a real element outside Content (a portaled overlay) is left.
#[test]
fn ui_205_stranded_focus_is_reclaimed_only_for_nothing() {
    assert!(should_reclaim_stranded_focus(true, FocusTarget::None));
    assert!(!should_reclaim_stranded_focus(true, FocusTarget::Other));
    assert!(!should_reclaim_stranded_focus(
        true,
        FocusTarget::Trigger(crate::types::TriggerId(0))
    ));
    assert!(!should_reclaim_stranded_focus(
        true,
        FocusTarget::Control(ControlId::Close)
    ));
    assert!(!should_reclaim_stranded_focus(true, FocusTarget::Content));

    // Not active after `open` becomes false (UI-205, last sentence).
    assert!(!should_reclaim_stranded_focus(false, FocusTarget::None));
}

// ---------------------------------------------------------------------------
// UI-207 / FOC-004 — return-focus ring hints
// ---------------------------------------------------------------------------

// UI-207: Escape → on; Close by keyboard → on; pointer closes → off; programmatic → no hint.
#[test]
fn ui_207_return_focus_visible_hint_table() {
    assert_eq!(return_focus_visible_hint(CloseCause::Escape), Some(true));
    assert_eq!(
        return_focus_visible_hint(CloseCause::CloseButtonKeyboard),
        Some(true)
    );
    assert_eq!(
        return_focus_visible_hint(CloseCause::CloseButtonPointer),
        Some(false)
    );
    assert_eq!(return_focus_visible_hint(CloseCause::Backdrop), Some(false));
    assert_eq!(
        return_focus_visible_hint(CloseCause::ContentScrim),
        Some(false)
    );
    assert_eq!(return_focus_visible_hint(CloseCause::Pull), Some(false));
    assert_eq!(return_focus_visible_hint(CloseCause::Programmatic), None);
}

// ---------------------------------------------------------------------------
// UI-208 — `:focus-visible` modality
// ---------------------------------------------------------------------------

// UI-208: the explicit hint overrides the heuristic; programmatic focus inherits the last modality.
#[test]
fn ui_208_ring_visibility_follows_hint_then_modality() {
    // Hint wins both ways.
    assert!(focus_ring_visible(Modality::Pointer, Some(true)));
    assert!(!focus_ring_visible(Modality::Keyboard, Some(false)));

    // No hint → Chromium heuristic: keyboard interaction shows a ring, pointer does not.
    assert!(focus_ring_visible(Modality::Keyboard, None));
    assert!(!focus_ring_visible(Modality::Pointer, None));

    // Default modality is pointer.
    assert_eq!(Modality::default(), Modality::Pointer);
}
