# SPIKES — wave-0 Rune risk spikes (PLAN §5.2)

Owner: W0-SPIKES. Each row gets a verdict, evidence (test name / trace) and the package cards it changes.

| # | Question | Verdict | Evidence | Affects |
|---|---|---|---|---|
| S1 | Touch vs mouse, drag routing | _pending_ | `spikes/tests/s01_touch.rs` | I-INPUT, B-THUMBS |
| S2 | Two-finger touch order | _pending_ | `s02_multitouch.rs` | I-INPUT |
| S3 | Frame driver, clock, input_time | _pending_ | `s03_frame_clock.rs` | I-BIND, I-INPUT |
| S4 | Pose composition | _pending_ | `s04_pose.rs` | B-SLIDES |
| S5 | Owned flight | _pending_ | `s05_flight.rs` | I-FLIGHT |
| S6 | Measurement freshness | _pending_ | `s06_measure.rs` | I-BIND (ctx.rs `Lb::begin`) |
| S7 | Modal and focus | _pending_ | `s07_modal_focus.rs` | B-OVERLAY, C-KEYS |
| S8 | Wheel / magnify data | _pending_ | `s08_wheel_magnify.rs` | I-INPUT |
| S9 | Web build, raw DOM | _pending_ | `s09_web.rs` | I-RAWINPUT |
| S10 | macOS NSEvent monitor | _pending_ | `s10_macos_monitor.rs` | I-RAWINPUT |
| S11 | Page scrolling | _pending_ | `s11_page_scroll.rs` | I-BIND, D-PAGE |
