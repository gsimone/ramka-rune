# DEVIATIONS

Owner: F-SIGNOFF. Every accepted deviation from ramka: spec id, cause (Rune limitation, measurement gap, …),
magnitude, decision.

| Spec id | Deviation | Cause | Magnitude | Decision |
|---|---|---|---|---|
| STI-002 | `scrollTriggerIntoView.reveal` callbacks are not called (option carried, no callout) | no async consumer callbacks in core v1 (W0 decision) | virtualized-list consumers only; homepage unaffected | provisional |
| OPN-022, LIF-023.4, CLS-012 | `onBeforeOpen`, open `payload`/`payloadChanged` and `onBeforeClose({destination})` are not supported (ICR C-ROOT-4 deferred) | no async consumer callbacks in core v1 | library consumers only; homepage unaffected | provisional |
| OPN-020…026, STY-040 | the prepared overlay is measured and the morph decided at the next frame boundary, not inside the click (`MorphView.phase` published one frame later; an open superseded before its decide frame bails) | core cannot lay out synchronously (ICR C-ROOT-5) | ≤ 1 frame | provisional |
| LCK-003 | selection guard never arms (`maxTouchPoints > 0` fact not modelled) | port pages have no selectable text (SKP-015; ICR C-ROOT-8 rejected) | none on the homepage | accepted |
| GES-154, GES-156 | trackpad wheel gestures end on the first frame without a wheel event, not at the fingers-lift phase | `ScrollPhase` has no end markers (ICR C-SCROLLER-2 partial) | a resting trackpad may snap ≤ 1 frame early; next contact event interrupts | provisional |
| UI-110 | Space activates chrome buttons at key-down (Rune) instead of key-up (HTML button) | Rune press semantics | 0–1 frame earlier; release-after-focus-move still activates | provisional |
| UI-302, TRG-001 | web DOM mirror drops `aria-controls` (slashed `ramka/…` keys are not anchor-safe in Rune's web a11y mirror) | Rune web a11y (ICR B-TRIGGER-4 rejected) | web screen readers only; native tree correct | provisional |
| UI-613, UI-706 | glass chrome lacks `backdrop-filter: saturate(1.5)` | Rune has `backdrop_blur` only (ICR D-CHROME-1) | pixel ΔE over saturated photos | provisional |
| UI-617 | tooltip arrow is Rune's triangle (not a 2 px-rounded diamond); enter lacks the 8 px slide | Rune `HelpLook` (ICR D-CHROME-2) | a few px of arrow shape; enter motion | provisional |
| UI-619 | touch drag starting on a thumbnail does not scroll the slides | parts cannot forward captured gestures until I-BIND's `push_input` (ICR B-THUMBS-2) | strip drag-through only | until I-BIND |
