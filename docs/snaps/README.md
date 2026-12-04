# Snapshots (headless `--snap` lane)

Rendered by `docs/snaps/render.sh` (Rune `--snap`, light theme, scale 1). Images upload over the first ~3 s of
virtual time, so interactions start at t = 3 s. Compared by eye against Chromium screenshots of
https://ramka.dev (Playwright, DPR 1, light) taken on 2026-12-04, and numerically against SPEC-ui-acceptance UI-630.

| File | Shows | Versus spec / live |
|---|---|---|
| `home-1280x720.png` | homepage gallery section, 4 columns | tile rects = UI-630 (tile 0 at 152,140 235×156.67); live tiles identical (live page has the hero above the section, not ported) |
| `home-412x839.png` | 3 columns, "+2" tile | column assignment and heights = UI-630 412; matches live |
| `open-1280x720.png` | viewer at index 0, snug | media 448.75,72 382.5×510, chrome, caption, strip = UI-630; identical layout to live |
| `open-412x839.png` | viewer <md | media 0,107.83 412×549.33, Close only, strip 12,741 = UI-630; matches live |
| `morph-mid-1280x720.png` | open morph ≈100 ms into the 360 ms flight, root crossfade | flight between tile and media, page dissolving; timing checked in `demo/tests/e2e.rs` |
| `zoomed-1280x720.png` | double-click zoom 2× | image edges x 258–1022 as live (`matrix(2,…)`), chrome rules: toggle hidden, capsule/Close kept |
| `pull-mid-1280x720.png` | touch pull +160 px (scene `pull`) | item 477.4,194.1 325.1×433.5 (scale 0.85); live after the same CDP touch moves: 478,196 325×434 |
