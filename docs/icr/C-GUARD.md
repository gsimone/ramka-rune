# ICR C-GUARD-1: `on_touch_move` has no `cancelable` argument

- Package: C-GUARD
- File/symbol: crates/ramka-core/src/input_guard.rs :: `InputGuard::on_touch_move`
- Kind: add (optional argument)
- Why: L/vt-input-guard.ts:125-132 preventDefaults a `touchmove` **only when `event.cancelable`**; a
  non-cancelable move belongs to a scroll the browser already committed to (a gesture predating the guard)
  and preventDefault would only warn. The frozen signature `fn on_touch_move(&mut self) -> bool` cannot
  express that check (OPN-040).
- Proposed signature:
  ```rust
  /// `cancelable` = `TouchEvent::cancelable`; false ⇒ never preventDefault.
  pub fn on_touch_move(&mut self, cancelable: bool) -> bool;
  ```
- Workaround in place: the guard returns "swallow while attached" and the **caller must AND it with the
  event's `cancelable` flag** (documented in the module doc of `input_guard.rs` and in the test
  `non_cancelable_touchmove_is_the_callers_gate`). No behaviour is lost as long as the arbiter/binding
  supplies the flag.
- Affected packages: I-ARBITER, I-INPUT (which forward `TouchInput`; `TouchInput` has no cancelable field —
  see C-GUARD-2).

# ICR C-GUARD-2: the wheel stream's latched target must come from the caller

- Package: C-GUARD
- File/symbol: crates/ramka-core/src/input_guard.rs :: `InputGuard::on_wheel`
- Kind: add
- Why: the TS reads `event.target === document.documentElement`, and the browser **latches a wheel gesture's
  target for its whole run, momentum included** (IG:17-61, OPN-041). `WheelInput` (frozen, `input.rs`)
  carries no "target is the root" and no gesture/stream id, so the guard cannot derive it.
- Proposed signature: keep `on_wheel(t, targets_root)` (the port's workaround) and add the latch to the
  arbiter/adapter:
  ```rust
  // I-ARBITER / I-INPUT: latch the target at the first wheel event of a stream
  // (a stream = consecutive events with no >= 50 ms gap, WHEEL_STREAM_GAP_MS) while the morph is
  // mounted; every later event of that stream passes the latched value.
  pub fn on_wheel(&mut self, t: Ms, targets_root: bool) -> WheelVerdict;
  ```
- Workaround in place: `targets_root` is an explicit argument, documented on the method; the guard's own
  close-tail/quiet rules only consume it (they do not latch it).
- Affected packages: I-ARBITER, I-INPUT, I-CORE, C-ROOT.
