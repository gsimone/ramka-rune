# Owner decisions

- **Reference engine: Chrome desktop** for every [BROWSER-EMULATED] behaviour, on both native and web targets. Use the Chromium profile; skip WebKit-only quirks (e.g. the 140 ms no-scrollend navigation lock).
- **Raw input:** where Rune lacks per-finger touches / pointer type / wheel phases, use raw taps (web-sys pointer events on web, NSEvent on macOS) when a spike shows they are reliable; otherwise record the difference in docs/DEVIATIONS.md. Also DRAFT issues for anomalyco/rune under docs/rune-issues/*.md. Drafts only: never file issues, never push, never post anywhere.
- **Web demo:** full-window canvas; page scrolling is emulated inside Rune.
- **Sign-off bar:** motion + geometry parity (automated) AND pixel-level similarity gates for frosted chrome, icons and tooltips.
- **Defaults taken:** VirtualSlides (C-VIRTUAL) deferred until after v1; haptics follow parity with desktop Chrome (none); no physical touch devices are available for recordings.
- Repo will be public at github.com/gsimone/ramka-rune (MIT). Agents must not create the repo or push; the orchestrator does that.
