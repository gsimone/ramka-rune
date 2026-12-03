# DRAFT — A modal dialog that is focusable but not a Tab stop (HTML `tabindex=-1`)

> Draft for anomalyco/rune, written by ramka-rune W0-SPIKES (docs/SPIKES.md). **Not filed.** Rune rev `cbe95190`.

## What's missing
A `focusable(true)` + `autofocus()` modal container is a Tab stop in Rune's trap (Tab from the last control lands on the dialog; Shift+Tab from the first lands on the dialog). `tab_index(-1)` removes it from Tab, but then autofocus goes to the first control and focus fix-up (focused control disabled/hidden) goes to the first control instead of the dialog.

## Why
ARIA dialogs commonly focus the dialog element itself (`tabindex=-1`) on open, wrap Tab between the first and last controls with sentinels, and send stranded focus back to the dialog.

## Minimal repro
`spikes/tests/s07_modal_focus.rs`: `s7_rune_trap_autofocuses_the_dialog_but_makes_it_a_tab_stop`, `s7_tab_index_minus_one_fixes_the_cycle_but_breaks_initial_focus_and_fixup`.

## Proposed API
Make `tab_index(-1)` on the element that carries `autofocus()` keep it as the modal's initial-focus and fix-up target while skipping it in Tab order. Or add `El::modal_focus_self()`. Workaround in use: own Tab in `on_key_preview`.
