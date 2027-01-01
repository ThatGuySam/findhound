# Can Findhound open with nothing to load?

December 31, 2026. Nothing built or timed. Skill: chat edition of ae2ec0c.

## Short answer

Yes. Build the index at save time, in a file that needs no unpacking, and map it at launch. I estimate a floor of about 2 ms with the file already in memory, or 75 ms after a restart if a search must read all the text.

But the first search also waits up to 1.5 seconds for a Python check of open tabs. Measure that first.

## What Findhound does now

- `palette.rs` starts the open-tabs check only after the index has loaded. The first search waits for it, for at most 1.5 s (`live.rs`). So does any search when the last check is over 10 s old.
- `missing.rs` walks the Claude Code folder and checks Codex files on every load, and its marks change scores.

## The floor

**File already in memory**

- Starting a process: an empty Mac program took [0.89 ms](https://developer.apple.com/forums/thread/813195) (Mac not stated).
- Touching pages: 206 MB is 12,573 pages of 16 KB. At about [1 µs each on Linux](https://ddumbying.vercel.app/experiments/pagefault-latency), touching all of them is 13 ms.
- [Scry](https://web.stanford.edu/~kaicui/projects/scry) starts, searches a 453 MB index and exits in 1.1 to 5.4 ms. (Linux, cached.)

So about 2 ms for a rare word. With today's scoring added (4.4 ms median, 10.4 ms p95), I expect 6 to 25 ms before drawing.

**First search after a restart**

- One small read takes 62 to 80 µs, from [12,505 to 16,088 reads a second](https://eclecticlight.co/2022/04/22/what-performance-to-expect-from-ssds/) on two Macs.
- Reading all 206 MB in order at [2.8 GB/s](https://eclecticlight.co/2020/12/28/internal-ssds-can-read-files-at-extreme-speed/) takes 74 ms.
- Reading it one page at a time takes 0.8 to 1.0 s. macOS [starts with one 16 KB page](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/osfmk/vm/vm_object.c) on an SSD and grows from there.

**What cannot be beaten:** the first read from the SSD, starting a process, and the next screen refresh. A security scan can add to the first run after an update: one 200 KB tool took [0.3 s](https://eclecticlight.co/2025/05/04/last-week-on-my-mac-checking-code-can-take-longer-now/).

## How other tools do it

[Zoekt](https://github.com/sourcegraph/zoekt/blob/5405482efa8700113962a0ea3a9522956478c5c6/doc/design.md) and [codesearch](https://github.com/google/codesearch/blob/74a12a911a79b901d1158c48d011b2da1b090fc9/index/read.go) use sorted tables and offsets inside one mapped file. [tgrep](https://github.com/microsoft/tgrep/blob/c29abaed8b4db560db7642f06156e996034defff/tgrep-core/src/reader.rs) and [livegrep](https://github.com/livegrep/livegrep/blob/4ad96abb764f8de526e5103847e4f35d2bc0a4d2/src/dump_load.cc) map the file but still unpack parts of it.

## Recommended design

1. **Build at save time.** Every commit triggers a rebuild that reads rows and generation in one transaction. Save the missing-file marks too, and refresh them later. The background schedule is off by default, so don't rely on it.
2. **One new file each time, never edited.** Order it: header, word table, postings, titles and scoring numbers, search text, display text. Keep today's record order, which breaks ties.
3. **Publish safely.** Write a temporary file in the same folder, sync, then rename, as [tantivy](https://github.com/quickwit-oss/tantivy/blob/c945bc11bdc5784e73a7f00a4d1f7516b4e2c116/src/directory/mmap_directory/mod.rs) does.
4. **Check cheaply at open.** Check length, format version, header checksum and end marker. Bounds-check every offset. Checksum the rest in the background and rebuild if it is damaged. Until that finishes, a flipped byte could give a wrong result.
5. **Match it to the store.** The generation number alone is not enough. A recreated store restarts at 0, and a power cut could undo a commit whose number is then reused (inferred). Add a random value to each commit. Also record the engine build and a hash of `overrides.json`, which changes the index without changing the generation.
6. **If the file is behind, show it anyway.** Switch to the newer one only on the next keystroke, so nothing moves.
7. **Warm it.** Ask macOS to read the lookup tables at launch, then the text, on a background thread. The request [blocks its caller](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/osfmk/vm/vm_map.c).

**Crash risk.** If a mapped file is shortened or the disk fails, macOS kills the reader with SIGBUS. [Catching that is awkward on a Mac](https://sublimetext.com/blog/articles/2019/05). The engine is a separate process, so the window can restart it with ordinary reads. Do the same on network drives, where [swapping a mapped file broke readers](https://github.com/sourcegraph/zoekt/issues/1109).

## Alternatives

- **Keep the engine running.** This also removes process start. Alone, it holds today's 822 MB and still loads after a restart. Mapped pages are [freed under pressure, while ordinary memory is compressed](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/doc/vm/pageout_scan.md).
- **SQLite FTS5.** It stays in step with the store. Its trigram search [needs three characters](https://sqlite.org/fts5.html), and Findhound's scoring is still needed.

## Strongest evidence against

- Mapping moves the cost to the first search. A common word reads most of the text, which could take a second after a restart.
- On one Apple Silicon Mac, mapping was [1.2 to 1.3 times faster than reading](https://himanshuat.com/blogs/the-fault-policy-not-the-page-size) for files under a third of memory, but slower near full memory.
- Database researchers [advise against mmap](https://www.pdl.cmu.edu/ftp/Database/p13-crotty.pdf), except perhaps for read-only data that fits in memory. Findhound fits that.

## Checks to run on a Mac

1. Time launch to first result with `FINDHOUND_LIVE=0` and without.
2. Write today's index to a flat file and time a six-letter word, "r" and "research". Pass: 25 ms p95 when warm, 150 ms after a restart, and identical results in identical order.
3. Stop the writer at 100 random moments, then shorten and corrupt copies. Pass: no crash, and every bad file is found and rebuilt.

## Receipt

40 links and 26 code files read, 27 sites, 20 sources cited. Most web pages came as short quotes and paraphrase.

**Would not load:** [mmap against read on Apple Silicon](https://himanshuat.com/research/mmap-vs-read-apple-silicon).

**Open:** page-touch cost on Apple Silicon, how long the file stays cached, index size, open-tabs time.
