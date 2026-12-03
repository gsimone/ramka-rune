# Animation: matched/shared-element transitions, motion, and custom tweens

**Mental model.** All motion in Rune is *renderer-owned*. Your view function states targets (`El::size`, `.offset`, `.scale`, `.radius`, `.transition`, `.matched`); the runtime turns them into analytic tracks sampled once per display frame (`crates/rune-motion/src/lib.rs:1-28`). Nothing re-runs your view and nothing re-lays out per frame. `.motion(Spring)` and friends pick the *curve* for a property; changing the property's value is what starts motion. `Scene`/`AnimationStore`/`Keyframes` live inside the runtime (`crates/rune/src/runtime.rs:422`) and are **not** reachable from app code — only from headless `Runtime` tests. App-side you have `El`, `Tx`, `Cx`, `Live`, and (optionally) `rune_motion::Animated`.

## 1. The thumbnail → fullscreen morph

Yes. `El::matched` is SwiftUI's `matchedGeometryEffect` / Motion's `layoutId`, and `El::matched_motion` takes **any `Anim`**, including a fixed-duration cubic-bézier tween. Both are verified: `examples/matched` is exactly this shape (2×2 grid → one tile filling the stage), with timed curves.

```rust
// crates/rune/src/el/motion.rs
pub fn matched(self, id: impl Into<String>) -> El                       // :311
pub fn matched_motion(self, anim: impl Into<Anim>) -> El               // :332
pub fn matched_in_place(self) -> El                                    // :364
pub fn matched_crop(self) -> El                                        // :341

// crates/rune-motion/src/curve.rs / easing.rs
pub const fn Curve::tween(duration: f32, easing: Easing) -> Curve      // :23
pub const fn Easing::cubic(x1: f32, y1: f32, x2: f32, y2: f32) -> Easing // :41  (x1,x2 clamped to 0..1, :74-77)
pub fn Easing::eval(&self, x: f32) -> f32                              // :47
```

Working snippet (adapted from `examples/matched/src/main.rs:141-171` and `404-411`):

```rust
use rune::{Color, Curve, Easing, El, SurfaceFit, Transition, el};

// Not just springs: a CSS cubic-bezier timing function, 340 ms.
const MORPH: Curve = Curve::tween(0.34, Easing::cubic(0.20, 0.95, 0.24, 1.0));

fn photo(s: &State, i: usize, full: bool) -> El {
    // `key` is per place; `matched` id is per photo. The two never coexist for one photo.
    let mut e = el()
        .key(if full { format!("viewer-{i}") } else { format!("thumb-{i}") })
        .matched(format!("photo-{i}"))
        .matched_motion(MORPH)                      // rect + radius + fill + opacity
        .radius(if full { 0.0 } else { 18.0 })
        .clip_rounded(if full { 0.0 } else { 18.0 })
        .child(el().w_full().h_full().pixels_fit(&s.pixels[i], SurfaceFit::Fill));
    e = if full { e.w_full().h_full() } else { e.grow(1.0) };
    e
}

// in view(): same commit must mount the viewer and unmount the thumbnail
let mut stage = el().key("stage").w_full().h_full();
if s.open {
    stage = stage
        .child(el().key("scrim").absolute(0.0, 0.0).w_full().h_full()
            .fill(Color::BLACK.alpha(0.72))
            .transition(Transition::opacity())
            .transition_motion(Curve::tween(0.34, EASE), Curve::tween(0.26, EASE)))
        .child(photo(s, s.current, true));
} else {
    stage = stage.child(grid(s));   // re-mounts thumb-<current> in this same commit
}
```

What the flight actually does (verified in source, `crates/rune-motion/src/scene/travel.rs:72-103`, `crates/rune/src/runtime/motion/flights.rs:374-449`):

- Source node is removed immediately; the destination starts at the source's **presented** rect (after its scroll/clip), with its velocity, corner radius, fill and opacity, then travels one root-space path to its own layout (`finish_match`, travel.rs:72-103). Radius and fill are separate tracks on `anim.x`/`anim.y` (travel.rs:93-96), so the same tween eases the corners too.
- Flights always use `Travel::Screen` (flights.rs:400), and `Travel::Screen` interpolates **one progress per axis** — with one `Anim` for both axes it is a straight path, but the two axes are independent tracks (`crates/rune-motion/README.md:200`).
- The destination's children keep their **final layout**, scaled uniformly to *cover* the moving frame and clipped to it. So a `pixels_fit(…, SurfaceFit::Fill)` picture zooms without distorting; a `SurfaceFit::Fit`/`Contain` picture visibly changes crop at landing. Text moves but keeps its point size.
- By default the flight paints **above the whole window**, outside ancestors' opacity/scale/blur/rounded clips (README.md:1910-1915) — ideal for a lightbox: the scrim's fade never dims the flying image.

Constraints that bite a lightbox:

| Rule | Consequence | Workaround |
|---|---|---|
| Animated commits only: `if instant \|\| tx.commit.lands() \|\| reduced_motion { return; }` (flights.rs:370) | No morph in `Tx::instant()`/`Tx::settle()` commits, and none under Reduce Motion (source exits, target enters in place) | Don't call `tx.instant()` on open/close; design the reduced-motion crossfade |
| Source must be *gone* from the new tree and target *newly mounted* in the same commit (flights.rs:378) | If the thumbnail strip also shows the current photo while the viewer is open, that duplicate blocks the return flight | Unmount/relocate the duplicate, or give the strip's active thumb a different `matched` id |
| `matched_motion` goes on the **destination** node (flights.rs:390-396) | Closing needs the *thumbnail* to carry `matched_motion` too | Put it on both |
| One target per id per window; two mounted elements sharing an id → last in tree order wins + debug warning (README.md:1927-1928) | Same as above | Keep ids unique among simultaneously mounted nodes |
| Destination clips apply | A viewer image inside a padded/clipped container gets cut mid-flight | `tx.unclipped_flights()` (`crates/rune/src/flight.rs:32-38`) or `matched_in_place()` to instead stay inside the destination's paint order/layers (motion.rs:345-367) |
| Curves other than `matched_motion`: `Tx::motion_curve` works too | `tx.motion_curve(Curve::tween(0.4, E))` drives the flight on a timed curve (verified by `crates/rune/src/runtime/tests/springs.rs:711-723`, midpoint ≈ 100/200 at t=0.2) | Either is fine; `matched_motion` is per-element and survives unrelated commits |
| Motion-gate lint | A handover must land within 2 pt of the source's last drawn rect on the same frame (`crates/rune/src/motion_gate/check.rs:51`) | Land the flight exactly on the source rect: don't also animate the thumbnail's own offset in the same commit |

Interruption is built in: matching back mid-flight starts from the *presented* rect and velocity (README.md:1918-1919; `match_geometry_from_flight`, travel.rs:53-70), and "a commit that leaves its layout alone doesn't re-time it" — so rebuilding the view every frame (counter, gesture state) will not restart the flight.

## 2. A time-based animation your code drives

There are three tiers. Pick by what must move.

**(a) Declarative renderer tween on a property.** Change the target, supply a tween curve:

```rust
pub fn frame_motion(self, anim: impl Into<Anim>) -> El        // el/motion.rs:170  (own layout rect)
pub fn opacity_motion(self, anim: impl Into<Anim>) -> El      // :179
pub fn offset_motion(self, anim: impl Into<Anim>) -> El       // :128
pub fn scale_motion(self, anim: impl Into<Anim>) -> El        // visuals/motion.rs:24
pub fn rotate_motion(self, anim: impl Into<Anim>) -> El       // visuals/motion.rs:50
// usage
let bar = el().key("bar").w(120.0).frame_motion(Curve::tween(0.24, Easing::EASE_OUT)); // doc example :163-169
```

Retargeting mid-flight keeps position and velocity (README.md:63, `Curve` docs curve.rs:9-12). Tweens default to `Blend::Additive` (Core Animation: the running curve continues, a new layer takes the delta to 0); chain `.merge()` (`AnimExt`, curve.rs:180) to instead start one segment from the sampled value/velocity — that is the "interrupt cleanly" knob.

**(b) Renderer-owned finite sequences (no app frames, no poll).** `El::sequence(Sequence)` / `El::looping(LoopSpec)` run on the shared render clock, are one-shot by default (hold the last pose), sleep when done, and honour Reduce Motion (`el/motion.rs:397-439`, `crates/rune-motion/src/sequence.rs`). Each `Beat` carries its own arriving-segment easing:

```rust
const SHRINK: &[Beat] = &[
    Beat::new(0.0).opacity(0.0).scale(0.94),
    Beat::new(0.28).opacity(1.0).scale(1.0).easing(Easing::cubic(0.2, 0.9, 0.25, 1.0)),
];
el().key("toast").sequence(Sequence::new(SHRINK).delay(0.05))
```

**Hard limit:** `Beat` only carries `opacity`, `scale`, `translate`, `rotate` (sequence.rs:6-15; README.md:1862-1877). There is **no** size, radius or fill in a `Sequence`, and `LoopSpec::easing` only affects slides (looping.rs:48-53). So the "morph" itself cannot be expressed as a `Sequence` — use (a) or `matched`.

**(c) Your own per-frame tween (explicit easing, interruption, gesture hand-off).** `AppSpec::poll` is `fn(&mut S, f64, &mut Tx) -> bool` (`crates/rune/src/tooling.rs:49`), called at the start of each frame with the window clock; `Tx::wake_after(Duration::ZERO)` from poll asks for the next frame at display rate (`crates/rune/src/el/tx.rs:229-247` — explicitly documented as the way to "step its own animation from the frame clock"). Publish into `Live` channels so no view rebuild is needed; `El::live_*` (`crates/rune/src/el.rs:513-572`) and `Live` (`crates/rune-core/src/live.rs:136-217`) are the app-facing sink:

```rust
struct S { t0: f64, dur: f64, from: f32, to: f32, running: bool, scrim: Live<f32> }

fn poll(s: &mut S, t: f64, tx: &mut Tx) -> bool {
    if !s.running { return false; }
    let x = (((t - s.t0) / s.dur) as f32).clamp(0.0, 1.0);
    let v = s.from + (s.to - s.from) * Easing::cubic(0.2, 0.9, 0.25, 1.0).eval(x);
    s.scrim.snap(v);                     // live.rs:186: land now, no spring, cancels motion
    if x >= 1.0 { s.running = false; } else { tx.wake_after(std::time::Duration::ZERO); }
    false                                // live values only → no commit
}
// view: el().fill(Color::BLACK).live_opacity(&s.scrim)
```

`Live` gives you the direct-manipulation and hand-off primitives: `snap(v)` (write as-is), `set(v)` (spring to it under a `smooth` binding), `set_with_velocity(v, vel)` (hand a flight over), `pulse(active, rest, hold)`, `get()`. `Live::smooth(spring)` / `smooth_with(anim)` produce a `Binding` that animates with **any** `Anim`, including a tween: `needle.live_rotation(angle.smooth_with(Curve::tween(0.2, Easing::EASE)))` (`live.rs:209-216`; real usage `examples/live-values/src/main.rs:113,137`). `Tween::linear(from, to, duration)` exists but is linear-only (`live.rs:10-29`).

For a value you want to sample yourself (shelf position, momentum, custom easing), keep `rune_motion::Animated<T>` in state — same math as the store, no ids (`crates/rune-motion/src/animated.rs`):

```rust
let mut a = Animated::new(Vec2 { x, y });
a.animate_to(target, Curve::tween(0.3, E), now);   // :46
let v = a.sample(now); let vel = a.velocity(now);  // :104, :113 — read mid-flight
a.release(vel, new_target, Curve::tween(0.2, E2), now); // :92 gesture/interruption hand-off
a.retarget(new_target, now);                        // :86 keeps the curve last used
a.is_settled(now) // :134 → stop following
```
then publish with `live.set_with_velocity(v, vel)` or `live.snap(v)` each poll. This is the only way to *read* a mid-flight value at will — the app owns it.

**What you cannot do:** read a renderer-owned spring/tween's current value on demand. `Live::get()` returns the last *published* value, not the smoothed sample (`live.rs:196-207`). App-visible reads are indirect: `El::on_drawn_layout` / `on_drawn_layout_tx` (where the frame drew it, one frame later, `crates/rune/src/el/layout_watch.rs:153-188`), `El::on_layout`, `Cx::layout_size`, or `Runtime::presented(key)` in headless tests (`crates/rune/src/runtime/elements.rs:607`). **Workaround for pinch-during-open:** don't fight the flight — put the pinch pan/zoom on a *child* of the matched element via `live_offset` / `live_scale` / `live_rotation`. The matched flight multiplies its own uniform scale on top, so gestures compose instead of needing to cancel the flight. If you must take over, close/reopen with `matched` (it continues from the presented rect and velocity for free) or own the whole morph with (c) + `live_rect`.

## 3. Backdrop opacity in sync

Use presence, not a second animation: `Transition::opacity()` makes node opacity follow the presence progress linearly (`Effect { opacity: 0.0, opacity_window: (0.0, 1.0) }`, `crates/rune-motion/src/transition.rs:78-80, 223-225`), and `transition_motion` installs *any* `Anim` as the presence curve — including a tween (`crates/rune-motion/src/scene/presence.rs:149-171`). Pass the **same curve** you gave the flight and `opacity(t) == presence(t) == travel(t)`:

```rust
const EASE: Easing = Easing::cubic(0.20, 0.95, 0.24, 1.0);

let scrim = el().key("scrim").absolute(0.0, 0.0).w_full().h_full()
    .fill(Color::BLACK.alpha(0.72))
    .transition(Transition::opacity())                                  // insertion+removal: opacity 0
    .transition_motion(Curve::tween(0.34, EASE), Curve::tween(0.26, EASE));
```

Notes:
- Mount the scrim in the **same commit** as the viewer. Entrances play only for commits an input in this window caused; a data-driven open needs `tx.animated()` (`el/tx.rs:437`, `el/motion.rs:239-246`).
- The scrim never dims the flying element (it paints above everything). After landing, the image is back in tree order, so put the scrim before it.
- Removals are forced to fade to 0 by `Effect::kit_rules` (`transition.rs:168-183`); use `.fade_last(0.01)` if an exit should hold opacity while it travels (`:337`).
- If you want the scrim driven by your own code instead (e.g. it must track a pull-down gesture), drop the transition and use `live_opacity(&live)` + `live.set/snap` — see §2(c). Do not do both (the two opacities multiply).

## 4. Cheat sheet: what's missing for this lightbox

| Need | Available | Gap / workaround |
|---|---|---|
| Morph rect+radius+opacity with duration + cubic-bezier | `matched` + `matched_motion(Curve::tween(..))` | Must be a *swap* in one animated commit; no simultaneous cross-fade of two matched surfaces |
| Duration+bezier for a *non-matched* layout change with animated corners | `.frame_motion(tween)` for the rect; `.motion(Spring)` for radius/fill (`el/motion.rs:87-98`) | Radius/fill have **no** per-element `Anim` override — only a `Spring` or a matched flight. `Spring::new(duration, bounce)` at bounce 0 is the closest non-matched approximation |
| Multi-keyframe custom curve on geometry | `Keyframes<T>` exists (`crates/rune-motion/src/keyframes.rs`) | Store-only; unreachable from app code. Emulate with `Animated` + your own `Easing` per segment, published through `Live` |
| Animate a corner radius live | — | No `live_radius` (`Property` list, `crates/rune-core/src/live.rs:257`). Use `matched`, or step `.radius(r)` per commit with `.motion(Spring::NONE)` to snap (mark `MotionIntent::STEP`) |
| Read the in-flight rect of a renderer animation | `on_drawn_layout` (1 frame late), headless `Runtime::presented` | No synchronous sample API for app code |
| Drive a frame-rate-independent tween without rebuilding the view | `poll` + `wake_after(ZERO)` + `Live::snap` | Poll itself runs every frame but returns into no commit; you must keep asking with `wake_after` |
| Stop motion for Reduce Motion / instant commits | Automatic (`set_reduced_motion`; flights.rs:370; presence uses `REDUCED_FADE`) | Your own §2(c) tween must check `Cx::is_reduced_motion()` yourself |
| Ignore motion-gate false positives on authored jumps | `.motion_intent(MotionIntent::CUT / STEP / OVERSHOOT)` (`el/motion.rs:80-85`) | Needed for `Live::snap`-driven steps |

References: `examples/matched/src/main.rs` (whole file, esp. 143-159 tile, 404-411 grid exit, 461-511 flight tests), `crates/rune-motion/README.md:43-71, 152-184`, `crates/rune/README.md:1830-1931`, `crates/rune/src/el/motion.rs:76-439`, `crates/rune-motion/src/{curve,easing,transition,sequence,looping,animated}.rs`, `crates/rune-motion/src/scene/{travel,presence}.rs`, `crates/rune/src/runtime/motion/flights.rs:343-449`.