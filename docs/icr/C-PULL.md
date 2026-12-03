# ICR C-PULL-1: pull has no mount/unmount (effect) reset hook

- Package: C-PULL
- File/symbol: crates/ramka-core/src/pull.rs :: `Pull`
- Kind: add (one method)
- Why: the TS machine lives in a `useEffect` (L/use-pull-to-dismiss.ts:424-848). The effect has a
  **cleanup** (L/use-pull-to-dismiss.ts:828-846) that runs whenever `disabled`/`pullToClose` changes or
  Content unmounts/remounts: it cancels the snap-back animation, `clearTransform()`s, `resetWheel()`s,
  unlocks the Slides scroller and drops the pointer/direction/velocity state, and the effect body resets
  dismiss state on every fresh mount (L/use-pull-to-dismiss.ts:428-430). The frozen interface has no way to
  tell the machine about that boundary, and no private workaround can detect it.
- Failure without it (live prop toggle, not in the homepage flow): `pullToClose` turned off mid-drag
  leaves `pointer_id` set; every later `pointer_down` is then refused by the GES-801 "no pull pointer
  active" guard, so pull-to-dismiss stays dead until the `Pull` is recreated. Turning it off during a
  snap-back leaves `snapping`/`transform` published (the TS cleanup clears them) until the animation
  would have ended.
- Proposed signature:
  ```rust
  /// The effect boundary: run the TS cleanup (cancel the snap-back, clear the transform/attributes/vars,
  /// reset the wheel slot, unlock the carousel, drop the pointer + velocity state). Called by I-BIND/I-CORE
  /// when pull is disabled, Content unmounts, or the parts tree is rebuilt.
  pub fn reset(&mut self);
  ```
  (`on_open_edge` stays the GES-810 open-edge reset; it deliberately does not touch pointer state, matching
  `resetDismissState`.)
- Workaround in place: none is possible inside the file. I-CORE can approximate the disable edge with
  `on_open_edge()` (it clears the published dismiss state and releases the carousel lock), but a stale
  `pointer_id` still needs the `Pull` to be recreated. The homepage flow never toggles `pullToClose` while
  open, so nothing observable in the acceptance suite depends on it today.
- Affected packages: I-CORE, I-BIND (call `reset` on the disable/unmount edge once added).

## Note (no change requested): the drag target is an index; the Stage frame is the binding's call

`PullCtx::drag_target: Option<usize>` carries the index the machine resolved at gesture start
(L/use-pull-to-dismiss.ts:208-210 `resolveDragTarget() = destinationMorphElementRef ?? activeItemRef`).
When a Stage is mounted the TS transforms the Stage's shared morph element instead of the item; the port
keeps one index and exposes it as `PullView::target` / `PullView::transform`. I-CORE/B-SLIDES must apply
the transform to the Stage frame while `PullCtx.has_stage` is true and only to the item otherwise (that is
also why `ItemView::pull` must stay `None` in the Stage case).

GES-808 handoff matters here: on a committed dismiss ramka clears `dragTargetRef` but deliberately leaves the
item/frame's inline transform and the progress var in place for the close morph (`PullView::target` becomes
`None` while `PullView::transform` / `progress` stay `Some`). The binding must therefore keep applying the
last `transform` to the target it resolved for that gesture until the next open edge (GES-810) or unmount
clears it — switching to "target is None ⇒ clear the transform" would snap the content back before the close.

## Note (no change requested): wheel timers are fired on input time

Per PLAN §3.2 (timers with `due <= t` run before the input at `t`), `Pull` fires its shared wheel slot at
the start of every `pointer_*`/`wheel` call and at the start of `on_frame`, so I-CORE does not need a
separate "advance timers to t" call; `next_deadline()` only has to keep the frame loop awake. The animation
(snap-back) is rAF work: `wants_frame()` is true while it runs.

## Note (no change requested): 0 ms reduced-motion snap-back completes in the release task

`prefers-reduced-motion: reduce` ⇒ duration 0 (GES-809/UI-715). A 0 ms WAAPI animation's `finished` promise
settles before the next paint, so the port clears `data-pull-snapping` and the three vars in the same
event/timer call that released the pull instead of one microtask later. The observable state at the next
frame is identical (all cleared).
