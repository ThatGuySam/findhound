# Before the key

December 31, 2026.

## Short answer

Recall can have the next answer ready before the finger moves. It cannot light the screen before the key, and warm search is already a small part of that wait. In order:

1. Remove a hidden wait of up to 1.5 s and keep the app running behind a hotkey.
2. Work out the answer for every next letter while the current one is on screen.
3. Freeze the list under a press.

Untimed so far: whether step 2 finishes between fast keystrokes.

## What we found in Recall

- **The first search after a pause can block.** If the last check of open apps is over 10 s old, the search waits for a Python helper, [up to 1.5 s](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/src/live.rs).
- **Escape on an empty box [quits the GPUI app](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/native/gpui/src/main.rs).** The next use pays the 3.1 s launch again.
- **Search runs inside the key handler,** so its time adds directly to typing delay. Nothing is cached, even for backspace.

## The floor

| Step | Time | Kind |
| --- | --- | --- |
| Key starts moving to USB packet, Apple Magic | [15 ms](https://danluu.com/keyboard-latency/) | Measured |
| Wait for a 120 Hz refresh | 4.2 ms average | Arithmetic |
| Scan to mid-screen | 4.2 ms | Arithmetic |

**About 23 ms** to first light with software taking no time. A [0.93 ms custom keyboard](https://michael.stapelberg.ch/posts/2021-05-08-keyboard-input-latency-qmk-kinesis/) plus 4 ms of key travel gives about 13 ms. At 60 Hz the display part doubles to 16.7 ms. One MacBook Pro panel then needs [24.5 ms to brighten](https://www.notebookcheck.net/Apple-MacBook-Pro-16-2024-review-Enormous-battery-life-and-better-performance-of-the-M4-Pro.917793.0.html) from black to white.

**Where we are.** Zed reports [24 to 26 ms](https://zed.dev/blog/this-month-in-gpui-2026-11) from key press to pixels for GPUI at 120 Hz, without naming the instrument. A separate test with generated keys got [24.7 ms at 100 Hz](https://developer.apple.com/forums/thread/841189). If neither includes the keyboard, my estimate is 40 ms in total, about 17 ms of it macOS and framework. Recall's 4.4 ms median search comes on top, about a tenth.

Recall's pinned GPUI already draws right after a key press. Bluetooth, the built-in keyboard and the test display are unmeasured.

## Ready before the key

**Time available.** People average [239 ms between keys, fast typists about 120 ms](https://www.pokristensson.com/pubs/DhakalEtAlCHI2018.pdf). A quarter of presses overlap the previous key, so count from key-down. [Pul's domain search](https://ruurtjan.com/articles/p99-0ms-autocomplete-for-240-million-domain-names) counts from key-up.

**The simple way.** 37 next characters at 4.4 ms each is 163 ms. That fits an average typist, not a fast one. At the 10.4 ms p95 it takes 385 ms and misses both.

**The better way (inference from the code).** Every place where "resea" starts a word is also a place where "rese" does. One pass over the current matches can note the following letter and fill all the next lists together. The exceptions:

- Going from three letters to four switches from titles to full text. Precompute those lists when the index is built.
- Phrase and exact-title bonuses need a check per letter.

**Hit rate.** If the work finishes, any ordinary next letter is a hit. A trailing space changes nothing, and backspace comes from the cache. Paste, mid-word edits and very fast bursts run a normal search.

**First screen.** Compute the empty list and all single letters after each index change. Show one [resident panel](https://raw.githubusercontent.com/p0deje/Maccy/master/Maccy/FloatingPanel.swift) on the hotkey. Open apps and recent use may choose what to warm, never what enters a visible list.

**Battery (estimate).** 163 ms at [1.3 to 3 W](https://eclecticlight.co/2024/11/25/inside-m4-chips-cpu-power-energy-and-mystery/) is 0.2 to 0.5 J a key. A thousand keys a day is about 0.1 to 0.2% of a 70 Wh battery. Skip it in Low Power Mode.

## Nothing moves

KDE's launcher let Enter act on stale results: someone typed "inkscape" and [got Input Method](https://bugs.kde.org/show_bug.cgi?id=519579). Its fix holds Enter until the answer fits the text, or 750 ms pass.

- **Click:** remember the row's key at mouse-down and open that on release. Recall's GPUI rows are identified by position, so a list swapped mid-click would open the wrong item. Lists change only on input today, so this matters once results arrive on their own.
- **Return after typing:** open the top result for the full text typed, never an older list.
- **Return after arrow keys:** open the highlighted row.
- **New data:** hold it until the next keystroke.

## "Faster than possible", honestly

- **True:** "The answer was ready before you pressed the key." Publish the lead time.
- **True and larger:** finding it in four letters instead of ten saves about 1.4 s of typing.
- **False:** "zero latency" or "beats physics".

## Strongest evidence against

Speculation removes about 4 ms from roughly 40. In one study, [20 ms versus 200 ms](https://epub.uni-regensburg.de/55007/1/text-input-latency.pdf) made no significant difference to copying text, though correcting it was slower. Step 1 matters far more.

## Checks to run

1. **Pause, on the Mac:** send a query, wait 12 s, send another. Pass: reply within 10 ms.
2. **Next letters:** for 200 real queries, build every next-letter list at each prefix. Pass: p99 under 100 ms, with rows identical to `ranked()`.

## Receipt

Links read 57, from 37 sites. Code files read 26. Pages came as extracts from a fetch tool; four that gave only a paraphrase are not counted. [Log](4-before-the-key-sources.md). Skill: chat edition of ae2ec0c, without its counting script. RTINGS was unreadable. No timings were run.
