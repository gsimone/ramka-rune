# DRAFT — Web: canvas logical size at a fractional device pixel ratio

> Draft for anomalyco/rune, written by ramka-rune (DEVIATIONS R3). **Not filed.** Rune rev `cbe95190`.

## What's missing
At DPR 2.625 a 412 × 839 CSS px window gives a canvas of 412.19 × 838.86 logical px: the backing store is a
whole number of device pixels (1082 = round(412 × 2.625)) and the logical size is derived back from it, so
layout runs 0.19 px wider than the page's CSS viewport.

## Why
Layouts that tile the viewport (a carousel of 100 %-wide slides) accumulate the difference: slide 5 sits
0.95 px and slide 9 1.7 px away from the browser's position, which an app emulating a DOM page cannot remove.

## Proposed fix
Keep the logical (layout) size at the CSS size (`innerWidth` × `innerHeight`) and let the device-pixel backing
store differ by the rounding, as the browser does for its own layout.
