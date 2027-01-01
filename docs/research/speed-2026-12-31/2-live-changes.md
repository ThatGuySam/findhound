# Making a new message searchable as it is written

December 31, 2026. Local changes, other computers, and adopting updates. Reading only. Nothing was measured on a Mac.

## Short answer

Yes. Today's cost follows the collection because every change rebuilds the whole index. Indexing one record costs about 0.06 ms by our own numbers.

1. Give each record a change number and keep a small in-memory overlay above the big index.
2. Watch active chat logs with kqueue, and folders with FSEvents.
3. Check active files again when the search window opens. This costs almost nothing when idle.

The main uncertainty is how fast macOS delivers these events.

## The floor

**Local, about 0.2 to 0.5 ms (estimate).** Building took 5.3 s for 95,000 records, or 56 µs each, plus 12 µs for SQL and JSON. The rest is the wake-up, a short read and a pointer swap. Scry reports [0.116 ms from save to searchable](https://web.stanford.edu/~kaicui/projects/scry), without saying how it was timed.

**Remote, one network trip more.** Light in fibre takes about 5 µs per km, so 1,000 km costs 5 ms one way. That cannot be beaten. Nearby, a 3 KB record takes 0.24 ms at 100 Mb/s. Add 0.06 ms of travel (half a [0.126 ms datacentre ping](https://tailscale.com/blog/more-throughput)) and work at both ends: roughly 1 ms wired, my estimate. Wi-Fi is unmeasured.

**Today:** a manual scan of about a minute, up to 1 s of polling, then a full reload (3.1 s launch on the test Mac).

## What the evidence says

**FSEvents alone would miss live chats.** The macOS kernel raises "content modified" [when a written file is closed](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/vfs/vfs_vnops.c), and [a developer reported the same](https://github.com/notify-rs/notify/issues/147). Codex [keeps its log open](https://github.com/openai/codex/blob/main/codex-rs/rollout/src/recorder.rs) and flushes each line. The kernel also [drops an identical event within a second](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/vfs/vfs_fsevents.c), so a last quick append may go unannounced (my inference).

**kqueue reports each write.** The kernel [posts it after every successful write](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/vfs/kpi_vfs.c). It needs one open file per watch, so use it only for recent logs. Watchman [combines both](https://github.com/facebook/watchman/blob/main/watchman/watcher/kqueue_and_fsevents.cpp).

**SQLite apps work the same way.** SQLite's own sync tool [uses kqueue on the WAL file on macOS](https://github.com/sqlite/sqlite/blob/master/tool/sqlite3_rsync.c). Then [`data_version`](https://www.sqlite.org/pragma.html) confirms a commit. Don't use WAL size, because [the file is overwritten from the start](https://www.sqlite.org/wal.html). Skip Codex's log database: one report counted [36,211 inserts in 15 seconds](https://github.com/openai/codex/issues/28224).

**Events are hints.** Apple says dropped events [require a full scan](https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/UsingtheFSEventsFramework/UsingtheFSEventsFramework.html). Watchman turned off journal replay by default over [possible correctness issues](https://github.com/facebook/watchman/blob/main/website/docs/config.md).

**An overlay is proven.** tgrep keeps [a fixed index plus a live one that wins](https://github.com/microsoft/tgrep/blob/main/tgrep-core/src/hybrid.rs). Spotlight took [about 7 seconds](https://eclecticlight.co/2025/08/04/a-deeper-dive-into-spotlight-indexing-and-local-search/) in one test.

## Ranking can stay identical

Many engines drift because [deleted documents still count in their statistics](https://www.elastic.co/guide/en/elasticsearch/reference/8.19/consistent-scoring.html). Findhound's `ranked()` uses no collection-wide statistics, so a score is the same in any segment. These need care:

- Ties fall back to document position. Compare `(rank, snapshot, id)` instead, across segments.
- A changed copy can change which duplicate wins. Recompute that conversation.
- Update source counts, tag counts, first tag spellings and "File missing" marks.
- Use one clock reading per search. Rebuild fully when aliases change.

## Recommended design

1. **Change numbers.** Stamp changed rows and record deletions. The app reads only newer rows. Today `change()` raises the version even when nothing changed, which triggers a full reload.
2. **Overlay.** Hide the old copy, search both, sort once, swap one pointer. Merge in the background at about 1,000 records (a judgment).
3. **Tail reader.** Store file identity, offset, first prompt, folder, links and the newest 6,000 characters of prompts. Read to the last full line. Start over if the file shrinks or is replaced.
4. **Safety net.** Recheck active files when the window opens and about 1.1 s after an event. Sweep everything occasionally.
5. **Other computers.** Copy Syncthing: [an index ID plus the last sequence number](https://docs.syncthing.net/specs/bep-v1), then only newer records. A reset ID means one full copy. Each computer owns its records, so cr-sqlite and sketches add little.

**Battery.** Apple advises [events over timers](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/Timers.html). Remove the 1-second poll. Connect to other computers only while the window is open.

**Nothing moves.** Keep the list on screen tied to its snapshot. Adopt new data only when the query changes or the window reopens. The engine already works this way.

## Strongest evidence against

- `fseventsd` has open bugs: one report shows [notifications passing 8 seconds](https://developer.apple.com/forums/thread/849819).
- Sending differences may not fix the 55 s. The other computer still scans everything, and nobody has split scan time from transfer time.
- Live updates require something running there. Today's scanner leaves nothing behind.
- Findhound indexes prompts from these logs, not replies.

## Smallest checks, on a Mac

1. Hold a file open and append 1,000 lines at random 10 to 300 ms gaps. **Pass:** kqueue plus a read to the end finds every line, p95 under 5 ms. Expect FSEvents to stay silent until close.
2. Open, append and close twice, 300 ms apart. Does FSEvents announce the second?
3. Apply 10,000 random edits, then compare overlay and full rebuild. **Pass:** identical results, order and counts.
4. Time the peer's scan separately from its transfer.

## Receipt

51 links and 29 code files read (8 are Findhound's); see [the log](2-live-changes-sources.md). Skill: chat edition of ae2ec0c. Counting script not used. Code came from default branches, not pinned commits. Saved, not committed.
