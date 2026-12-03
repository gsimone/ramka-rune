# DEVIATIONS

Owner: F-SIGNOFF. Every accepted deviation from ramka: spec id, cause (Rune limitation, measurement gap, …),
magnitude, decision.

| Spec id | Deviation | Cause | Magnitude | Decision |
|---|---|---|---|---|
| STI-002 | `scrollTriggerIntoView.reveal` callbacks are not called (option carried, no callout) | no async consumer callbacks in core v1 (W0 decision) | virtualized-list consumers only; homepage unaffected | provisional |
