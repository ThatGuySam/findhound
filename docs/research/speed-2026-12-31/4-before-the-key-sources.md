# Sources: before the key

Skill: chat edition of ae2ec0c. Read December 31, 2026.

Q1 ready early, Q2 key to light, Q3 perception, Q4 battery, Q5 nothing moves.

Web pages came through a fetch tool that returns extracts, not whole pages. `read` means it returned exact passages or tables for the part that matters. `summary` means only a paraphrase came back, and it is not counted. Crate rows point at the published archive; the file is named in the row. Files on `main` or `master` were read December 31, 2026 without a commit id.

| # | Kind | Status | Source | Question | What it gave |
| --- | --- | --- | --- | --- | --- |
| 1 | link | read | [Pul, p99 0 ms autocomplete](https://ruurtjan.com/articles/p99-0ms-autocomplete-for-240-million-domain-names) | Q1 | Asks for the typed letter plus every next one at key-down. His 0 ms is counted from key-up; budget 121 ms at p99 for one typist |
| 2 | link | read | [HN discussion of Pul, via zeli](https://zeli.app/story/49505219.md) | Q1 | Commenters object that key-up adds delay and key-down is the honest zero |
| 3 | link | read | [Luu, Keyboard latency](https://danluu.com/keyboard-latency/) | Q2 | Movement start to USB packet. Apple Magic by USB 15 ms, others up to 60; rounded to 5 ms |
| 4 | link | read | [Luu, Computer latency](https://danluu.com/input-lag/) | Q2 | 2014 MacBook Pro 100 ms. Work is a few ms; handoffs and buffering are the rest |
| 5 | link | summary | [Luu, Terminal latency](https://danluu.com/term-latency/) | Q2 | Terminal.app about 6 ms idle median, key event to screen capture |
| 6 | link | read | [Fatin, Typing with pleasure](https://pavelfatin.com/typing-with-pleasure/) | Q2 | Splits keyboard, sync, monitor; editors can process in 0-1 ms |
| 7 | link | read | [Ink & Switch, Slow software](https://www.inkandswitch.com/slow-software/) | Q2,Q3 | Cycles stack. Tap threshold 69 ms mean; typing limit unsettled |
| 8 | link | read | [Hume, Latency tester 2020](https://thume.ca/2020/05/20/making-a-latency-tester/) | Q2 | macOS native editors about 33 ms at 60 Hz with injected keys; 35 vs 53 ms top vs bottom of one screen |
| 9 | link | read | [Hume, Fixing my keyboard](https://thume.ca/2017/12/29/fixing-my-keyboards-latency/) | Q2 | Firmware loop cut from 30 ms to 0.7 ms, so keyboards need not be slow |
| 10 | link | read | [Hume, Streaming latency 2022](https://thume.ca/2022/05/15/latency-testing-streaming/) | Q2 | Local Chrome near 40 ms, which he calls close to the macOS minimum |
| 11 | link | read | [Zed, 120 FPS](https://zed.dev/blog/120fps) | Q2 | Frames kept coming for 1 s after input so ProMotion stays fast |
| 12 | link | read | [Zed, This month in GPUI Nov 2026](https://zed.dev/blog/this-month-in-gpui-2026-11) | Q2 | Median typing latency 47.5 to 24-26 ms at 120 Hz. Instrument and Mac not named |
| 13 | link | summary | [Zed commit, direct to display](https://git.secluded.site/zed/commit/098adf3bdd9b875b8dcf360888d1aa0068265005) | Q2 | Opaque layer makes direct presentation possible |
| 14 | link | read | [Apple forum 841189](https://developer.apple.com/forums/thread/841189) | Q2 | External measurement, 200 per run: 24.7 ms at 100 Hz launched normally, 16.3 ms run directly. Cause unknown |
| 15 | link | read | [Apple forum 711033](https://developer.apple.com/forums/thread/711033) | Q2 | Queued frames move CPU-to-display from 16 to 50 ms |
| 16 | link | read | [Apple forum 763426](https://developer.apple.com/forums/thread/763426) | Q2 | A third drawable can hold a frame back; Apple says two are fine within budget |
| 17 | link | read | [WWDC21 10147](https://developer.apple.com/videos/play/wwdc2021/10147/) | Q2 | Adaptive-Sync shows a frame as soon as it is done; 8-25 ms windows |
| 18 | link | read | [Levien, The compositor is evil, via hacklines](https://hacklines.com/en/editions/203479/click) | Q2 | Compositing adds about a frame and a half |
| 19 | link | read | [HN on swapchain pacing](https://news.ycombinator.com/item?id=28963392) | Q2 | Games delay work to just before the deadline to sample input late |
| 20 | link | read | [Oakley, WindowServer](https://eclecticlight.co/2022/02/19/explainer-windowserver/) | Q2 | WindowServer routes events in and composites on the way out |
| 21 | link | read | [lofibucket, DWM latency](https://lofibucket.com/articles/dwm_latency.html) | Q2 | Windows 7 GVim 14 ms composited, 5 without. Author doubts own Windows 10 numbers |
| 22 | link | read | [Stapelberg, QMK latency 2021](https://michael.stapelberg.ch/posts/2021-05-08-keyboard-input-latency-qmk-kinesis/) | Q2 | Best keyboard reports in 0.93 ms; deferred debounce adds 5 ms |
| 23 | link | read | [Wooting, keyboard speed (vendor)](https://wooting.io/post/what-influences-keyboard-speed) | Q2 | Vendor. Polling steps 1-8 ms; repeats Luu on travel |
| 24 | link | read | [Apple forum 796428, BLE interval](https://developer.apple.com/forums/thread/796428) | Q2 | 11.25 ms Bluetooth LE HID interval may be accepted, never promised; reply concerns iOS |
| 25 | link | read | [Yet another latency measuring device](https://epub.uni-regensburg.de/45570/1/yet-another-latency-measuring-device.pdf) | Q2 | Photo sensor method within 2.64 ms; sensor position on screen matters |
| 26 | link | read | [comex, Terminal latency tool](https://gist.github.com/comex/cc6b3df7217f698b9017b97a56a3ea5b) | Q2 | Swift screen capture times key to frame without hardware |
| 27 | link | read | [Notebookcheck, MacBook Pro 16 2024](https://www.notebookcheck.net/Apple-MacBook-Pro-16-2024-review-Enormous-battery-life-and-better-performance-of-the-M4-Pro.917793.0.html) | Q2 | Panel takes 24.5 ms to rise black to white, 41.2 ms both ways |
| 28 | link | read | [Dhakal et al., 136M keystrokes](https://www.pokristensson.com/pubs/DhakalEtAlCHI2018.pdf) | Q1 | 238.7 ms between keys on average, about 120 fast; keys held 116 ms; 25% overlap |
| 29 | link | read | [Letter predictability](https://ar5iv.labs.arxiv.org/html/0710.4516) | Q1 | Next letter carries 3.8 bits first, 2 second, about 0.7 from the fifth |
| 30 | link | read | [Google patent US8271471](https://patents.google.com/patent/US8271471) | Q1 | Search engine sends results for predicted queries before typing ends |
| 31 | link | summary | [Chrome, Prerender pages](https://developer.chrome.com/blog/prerender-pages) | Q1,Q4 | Acts on confidence cutoffs and stops under battery and memory pressure |
| 32 | link | read | [Chromium, Omnibox prerender intent](https://groups.google.com/a/chromium.org/g/blink-dev/c/ogegRwcRlcs) | Q1 | Speculates only when confident; no gain figures given |
| 33 | link | read | [Libretro, Run-ahead guide](https://docs.libretro.com/guides/runahead/) | Q3 | Costs CPU per frame ahead; too many frames shows a rollback |
| 34 | link | read | [Libretro forum, preemptive frames](https://forums.libretro.com/t/runahead-vs-preemptive-frames/43130) | Q3 | Users report recomputing only on input changes is steadier for some |
| 35 | link | read | [Outatime tech report](https://microsoft.com/en-us/research/wp-content/uploads/2016/02/outatime_techreport2014.pdf) | Q1,Q4 | Masks up to 250 ms by speculating at most four paths, for 1.5-4.5x bandwidth |
| 36 | link | read | [PC Gamer, Stadia negative latency](https://www.pcgamer.com/google-says-stadia-will-be-faster-than-local-gaming-hardware-in-two-years) | Q3 | Negative latency was prediction; wrong guesses cost a visible correction |
| 37 | link | read | [Kasahara et al., Preemptive Action](https://lab.plopes.org/published/2019-CHI-AgencyEMS.pdf) | Q3 | Muscle stimulation 80 ms early kept agency; 12 people per study, questionnaire |
| 38 | link | read | [IEEE Spectrum on the same work](https://spectrum.ieee.org/enabling-superhuman-reflexes-without-feeling-like-a-robot) | Q3 | Awareness of intention lags about 200 ms, per the researchers |
| 39 | link | read | [emg2qwerty](https://ar5iv.labs.arxiv.org/html/2410.20081) | Q3 | Muscle signal leads motion by tens of ms; 7-11% letter errors after personal training |
| 40 | link | read | [Stetson et al. 2006](https://bme.vt.edu/content/dam/fbri_vtc_vt_edu/publications/montague-publications/1-s2.0-S0896627306006271-main.pdf) | Q3 | After practice with a 135 ms delay, a flash inside about 44 ms seems to come before the key |
| 41 | link | read | [Action-sensation recalibration study](https://pmc.ncbi.nlm.nih.gov/articles/PMC2766625) | Q3 | The brain shifts by a fixed share of an accustomed delay under about 200 ms |
| 42 | link | read | [Kaaresoja thesis](https://theses.gla.ac.uk/7075) | Q3 | Visual button feedback guideline 30-85 ms, touchscreens |
| 43 | link | read | [Regensburg, text input latency](https://epub.uni-regensburg.de/55007/1/text-input-latency.pdf) | Q3 | 31 people, 20 vs 200 ms: copying not significantly slower, correcting 38.9 vs 46.5 s |
| 44 | link | summary | [Impact Activation](https://userinterfaces.aalto.fi/impact_activation/resources/impact-activation_CameraReady.pdf) | Q3 | Buttons fire part way down a press of about 100 ms |
| 45 | link | read | [KDE 455239](https://bugs.kde.org/show_bug.cgi?id=455239) | Q5 | Fast Enter launched the previous search's top item |
| 46 | link | read | [KDE 519579](https://bugs.kde.org/show_bug.cgi?id=519579) | Q5 | Typed inkscape, launched Input Method. Fix queues Enter until the answer fits the text or 750 ms |
| 47 | link | read | [KDE 472164](https://bugs.kde.org/show_bug.cgi?id=472164) | Q5 | Slow sources can still swap the top result under Enter |
| 48 | link | read | [KDE 442987](https://bugs.kde.org/show_bug.cgi?id=442987) | Q5 | Maintainers split on making Enter wait |
| 49 | link | read | [KDE 480531](https://bugs.kde.org/show_bug.cgi?id=480531) | Q5 | Item under the keyboard cursor must not change once someone navigates |
| 50 | link | read | [KDE 340494](https://bugs.kde.org/show_bug.cgi?id=340494) | Q5 | Results pushed the target away while the pointer approached |
| 51 | link | read | [GNOME 104](https://gitlab.gnome.org/GNOME/gnome-shell/-/issues/104) | Q5 | Late results take over the selection; asks to append below |
| 52 | link | read | [GNOME 6725](https://gitlab.gnome.org/GNOME/gnome-shell/-/issues/6725) | Q5 | Reporter expected the result shown as selected to open |
| 53 | link | read | [Launchpad 1158044](https://launchpad.net/bugs/1158044) | Q5 | Unity dash had the same leaping results, never fixed there |
| 54 | link | read | [Misclicking live search, 2021](https://website-3.pages.dev/posts/misclicking-live-search) | Q5 | Keep slow sources from reordering fast ones |
| 55 | link | read | [web.dev, CLS](https://web.dev/articles/cls) | Q5 | Movement within 500 ms of input counts as expected; it is a scoring rule, not a safety window |
| 56 | link | read | [Chen, press and release](https://devblogs.microsoft.com/oldnewthing/20061216-13/?p=28703%2F) | Q5 | Acting on release allows cancelling by dragging off |
| 57 | link | read | [Apple, Energy fundamentals (archive)](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/FundamentalConcepts.html) | Q4 | Scattered work costs more than batched bursts |
| 58 | link | read | [Apple, QoS classes (archive)](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/PrioritizeWorkAtTheTaskLevel.html) | Q4 | Priority classes for work the user is and is not waiting on |
| 59 | link | read | [Oakley, E cores 2022](https://eclecticlight.co/2022/05/03/running-tasks-on-e-cores-can-use-a-third-of-the-energy-of-p-cores/) | Q4 | Same job 3.1 J on E cores in about 5 s, 10.3 J on P cores in 0.6 s |
| 60 | link | read | [Oakley, M4 power 2024](https://eclecticlight.co/2024/11/25/inside-m4-chips-cpu-power-energy-and-mystery/) | Q4 | 1.3-3 W per busy P core thread, 0.11-0.28 W per E core thread |
| 61 | link | read | [Raycast, technical deep dive (vendor)](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast.md) | Q1 | Keeps windows warm because cold ones lag; no latency figures |
| 62 | link | thin | [Rune startup research note](https://raw.githubusercontent.com/anomalyco/rune/82b73d2d929fd175a4c2fcefd82e9bb3b5ed3c00/research/13-research-latency-startup.md) | Q2 | Framework design note, mostly estimates |
| 63 | link | blocked | [RTINGS keyboard latency](https://www.rtings.com/keyboard/tests/latency) | Q2 | Login wall |
| 64 | link | blocked | [RTINGS Magic Keyboard comparison](https://www.rtings.com/keyboard/tools/compare/logitech-mx-keys-apple-magic-keyboard-with-touch-id-and-numeric-keypad/1687/28306) | Q2 | Numbers missing from the text |
| 65 | link | blocked | [Notebookcheck MacBook Pro 14 M4](https://www.notebookcheck.net/Apple-MacBook-Pro-14-M4-review-The-M4-base-model-with-important-improvements.923443.0.html) | Q2 | Response times past the fetched part |
| 66 | link | blocked | [KDE ResultsView.qml on lxr](https://lxr.kde.org/source/plasma/milou/lib/qml/ResultsView.qml) | Q5 | Came back as binary |
| 67 | link | off-topic | [Chromium Mac delegated rendering](https://chromium.org/developers/design-documents/chromium-graphics/mac-delegated-rendering) | Q2 | No latency content |
| 68 | link | thin | [Blur Busters thread on Levien](https://forums.blurbusters.com/viewtopic.php?p=73308) | Q2 | Quotes only |
| 69 | link | duplicate | [emg2qwerty on arXiv](https://arxiv.org/html/2410.20081v1) | Q3 | Fetch service cap twice; read on ar5iv |
| 70 | code | read | [Recall src/live.rs](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/src/live.rs) | Q1 | After 10 s without a check, a search blocks up to 1.5 s for a Python helper |
| 71 | code | read | [Recall src/palette.rs](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/src/palette.rs) | Q1,Q5 | Queries answered one at a time, no cache; actions refer to the last answered list |
| 72 | code | read | [Recall src/main.rs](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/src/main.rs) | Q1 | From four letters on, longer words share one candidate list; query is trimmed, so a space changes nothing |
| 73 | code | read | [Recall native/search.rs](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/native/search.rs) | Q1,Q5 | filter() blocks the caller until the whole reply arrives |
| 74 | code | read | [Recall native/gpui/src/main.rs](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/native/gpui/src/main.rs) | Q1,Q5 | Search runs in the key handler; rows are named by position; Escape on an empty box quits |
| 75 | code | read | [Recall native/rune/src/main.rs](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/native/rune/src/main.rs) | Q1,Q5 | Search runs inside view(); presses carry a row position |
| 76 | code | read | [gpui 0.3.0 src/window.rs](https://static.crates.io/crates/gpui/gpui-0.3.0.crate) | Q2 | Pending changes are laid out before the next key is handled; presents on after fast input |
| 77 | code | read | [gpui 0.3.0 src/elements/div.rs](https://static.crates.io/crates/gpui/gpui-0.3.0.crate#div.rs) | Q5 | Press is remembered per element id, and release runs the listener from the current frame |
| 78 | code | read | [gpui_platform_macos 0.3.0 src/window.rs](https://static.crates.io/crates/gpui_platform_macos/gpui_platform_macos-0.3.0.crate) | Q2 | draw_after_input draws right after key-down if nothing was presented this tick |
| 79 | code | read | [gpui_platform_macos 0.3.0 src/display_link.rs](https://static.crates.io/crates/gpui_platform_macos/gpui_platform_macos-0.3.0.crate#display_link.rs) | Q2 | CADisplayLink on macOS 14+, CVDisplayLink before |
| 80 | code | read | [gpui_platform_apple 0.3.0 src/display_link.rs](https://static.crates.io/crates/gpui_platform_apple/gpui_platform_apple-0.3.0.crate) | Q2 | Link pauses when idle; one early draw allowed per tick |
| 81 | code | read | [gpui_platform_apple 0.3.0 src/metal_renderer.rs](https://static.crates.io/crates/gpui_platform_apple/gpui_platform_apple-0.3.0.crate#metal_renderer.rs) | Q2 | Opaque layer, so direct presentation is possible; presents at once |
| 82 | code | read | [Rune window/surface.rs](https://raw.githubusercontent.com/anomalyco/rune/82b73d2d929fd175a4c2fcefd82e9bb3b5ed3c00/crates/rune-host/src/window/surface.rs) | Q2 | Three drawables by default; an app can ask for two |
| 83 | code | read | [fzf cache.go](https://raw.githubusercontent.com/junegunn/fzf/v0.60.0/src/cache.go) | Q1 | Reuses any cached prefix or suffix to narrow the next search |
| 84 | code | read | [fzf matcher.go](https://raw.githubusercontent.com/junegunn/fzf/v0.60.0/src/matcher.go) | Q1 | Caches whole answers per query, dropped when the data changes; new input cancels a scan |
| 85 | code | read | [nucleo lib.rs](https://raw.githubusercontent.com/helix-editor/nucleo/master/src/lib.rs) | Q1 | Keeps the old snapshot until the new one is complete; recommends a 10 ms wait |
| 86 | code | read | [nucleo pattern.rs](https://raw.githubusercontent.com/helix-editor/nucleo/master/src/pattern.rs) | Q1 | Appending a letter only rechecks earlier matches |
| 87 | code | read | [RetroArch runahead.c](https://raw.githubusercontent.com/libretro/RetroArch/v1.21.0/runahead.c) | Q3 | Preemptive frames replay only when input changed |
| 88 | code | read | [QMK sym_eager_pk.c](https://raw.githubusercontent.com/qmk/qmk_firmware/0.27.0/quantum/debounce/sym_eager_pk.c) | Q2 | Reports the first edge, then ignores bounce |
| 89 | code | read | [QMK sym_defer_g.c](https://raw.githubusercontent.com/qmk/qmk_firmware/0.27.0/quantum/debounce/sym_defer_g.c) | Q2 | Waits a quiet 5 ms before reporting |
| 90 | code | read | [instant.page 5.2.0](https://raw.githubusercontent.com/instantpage/instant.page/v5.2.0/instantpage.js) | Q1 | Prefetches after 65 ms of hover, or on press |
| 91 | code | read | [Chromium autocomplete_action_predictor.cc](https://raw.githubusercontent.com/chromium/chromium/main/chrome/browser/predictors/autocomplete_action_predictor.cc) | Q1 | Hits over hits plus misses; 0.5 to prerender, 0.3 to preconnect, three hits minimum |
| 92 | code | read | [Chromium search_prefetch_service.cc](https://raw.githubusercontent.com/chromium/chromium/main/chrome/browser/preloading/prefetch/search_prefetch/search_prefetch_service.cc) | Q1,Q4 | Work starts on mouse-down or Enter-down; weaker arrow-key guesses respect saver modes |
| 93 | code | read | [Ghostty renderer/Thread.zig](https://raw.githubusercontent.com/ghostty-org/ghostty/v1.1.3/src/renderer/Thread.zig) | Q2 | Updates at once on wake, but draws on the display's tick when vsync is on |
| 94 | code | read | [Ghostty renderer/Metal.zig](https://raw.githubusercontent.com/ghostty-org/ghostty/v1.1.3/src/renderer/Metal.zig) | Q2 | Opaque layer; vsync is a user setting |
| 95 | code | read | [Maccy FloatingPanel.swift](https://raw.githubusercontent.com/p0deje/Maccy/master/Maccy/FloatingPanel.swift) | Q1 | Keeps one panel and only orders it front; no show animation |
