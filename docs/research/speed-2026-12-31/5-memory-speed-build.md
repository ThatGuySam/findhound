# Rebuilding the whole index at memory speed

December 31, 2026. Question: can Findhound rebuild from scratch in tens of milliseconds for 206 MB of text?

## Short answer

Probably, on a Pro or Max Mac, once the text is in memory or the file cache: **about 40 to 80 ms**. Expect nearer 100 ms on a base Mac. Nobody has measured this. A cold start cannot match it, because reading 206 MB from the SSD takes 31 to 101 ms by itself.

Do these first: stop tidying every body, stop sorting the text inside SQLite, and replace the word map with a numbered table built on all cores. Plain Rust is enough.

## The floor

| Step for 206 MB | Speed | Time |
|---|---|---|
| Memory, M4 Pro, all cores | [251 GB/s](https://db.in.tum.de/~beischl/papers/Evaluating_Apple_Silicon_for_Data_Processing.pdf) | 0.8 ms |
| Memory, base M4 | [103 GB/s](https://arxiv.org/html/2502.05317v1) | 2 ms |
| SSD, M3 Pro | [6.55 GB/s](https://alessandrominali.github.io/reading_a_file.html) | 31 ms |
| SSD, base M4 | [2.03 GB/s](https://www.tomshardware.com/laptops/macbooks/m5-macbook-pros-ssd-is-2-5x-faster-on-average-than-last-gen-m4-exceeding-apples-own-claims-m5-achieves-6-000-mb-s-across-both-read-and-write-speeds) | 101 ms |

Memory rows are one read pass. A build also writes, so its true floor is a few times higher.

Real tools are far from it:
- [Scry](https://web.stanford.edu/~kaicui/projects/scry): 0.38 GB/s on 16 AMD cores, for the harder job of indexing every trigram.
- [A Rust 1BRC entry on an M1 Max](https://github.com/kahlstrm/brc-rs): about 3.7 GB/s including reading, or 1.5% of that chip's [243 GB/s](https://at-web1.www.anandtech.com/show/17024/apple-m1-max-performance-review/2). At that rate, 206 MB takes 56 ms.

Findhound's index is much simpler than Scry's, so I infer the second is the fairer guide.

## What the code shows

- **SQLite sorts the text.** On an empty copy of the schema, the query plan walks records in identity order, looks up each row, then puts all twelve columns, text included, through a sort. The real one may differ.
- **Tidying is wasted at load.** Ranking uses the original words. Only shown rows need `tidy()`.
- **Lowercasing slows at the first curly quote.** Rust's [`to_lowercase`](https://github.com/rust-lang/rust/blob/528ecff3ed43/library/alloc/src/str.rs) is vectorised up to the first non-ASCII character, then goes one character at a time. GitHub's loop without the early exit reached [45 GiB/s on an M4](https://github.blog/engineering/architecture-optimization/dont-stop-early-case-folding-source-code-at-memory-speed/).
- **The word map is unnecessary.** Four lowercase letters or digits have only 36⁴ = 1,679,616 combinations. [Zoekt](https://github.com/sourcegraph/zoekt/blob/5405482efa87/index/shard_builder.go) indexes an array directly for ASCII trigrams and keeps a map for the rest.

## Simplest design

1. Ask SQLite for row numbers in catalog order, without text. Then read text in row order with `get_ref`, which [does not copy](https://github.com/rusqlite/rusqlite/blob/83673365bc75/src/row.rs), into one large buffer.
2. Cut the records into about 64 consecutive pieces and let threads take the next free piece. Apple advises [at least three pieces per core](https://developer.apple.com/tutorials/data/documentation/apple-silicon/tuning-your-code-s-performance-for-apple-silicon.md).
3. Lowercase ASCII in one pass. Send non-ASCII characters through Rust's own rules, and any text containing Σ through `to_lowercase`, so output stays identical.
4. Turn each word's first four characters into a number. Use a 210 KB bitmap per thread to skip repeats within a record. Words with non-ASCII in the first four characters go to a small side map.
5. Count per prefix, add up the offsets, then let each thread write its own ranges. Records are already in order, so nothing needs sorting.
6. Store positions as `u32`, not `usize`.

My estimate for steps 3 to 5 is 130 ms on one fast core, assuming 34 million words at 3 ns each. That is 25 to 35 ms on a base Mac's eight cores, before page faults and SQLite.

**SQLite is then the wall.** One connection scanned at [about 370 MB/s](https://sqlite.org/forum/info/2ea98e5e6cffb52e) in one Windows report, which would be 560 ms here. If step 1 stays slow, keep a derived text file beside the database: private permissions, stamped with the generation, safe to delete. Read it with `read()`. On an M3 Pro, cold `mmap` was [ten times slower](https://alessandrominali.github.io/reading_a_file.html).

## What to avoid

- **GPU.** One project parsed 256 MiB of JSON at [7.1 GB/s on an M5 Max GPU, against 3.3 for one CPU thread](https://docs.rs/crate/metal-json/0.1.0/source/README.md). Several CPU cores should match that.
- **A new allocator as the fix.** It gave cargo [3 to 5%](https://hackmd.io/@thomcc/rk6QsfpCq). Remove the allocations.
- **All cores for walking folders.** macOS was fastest with [4 threads, and clearly worse at 6](https://docs.rs/crate/pfind/0.1.0/source/README.md).

## Collecting files

Walking is not the minute: [409,500 files took 0.52 s](https://healeycodes.com/maybe-the-fastest-disk-usage-program-on-macos) on an M1 Pro. The likely cost is Python scanning every file and transcript line on one thread. Profile before porting.

## Strongest case against

A saved index avoids the rebuild altogether. Fast rebuilding then matters for first run, format changes and repair.

## Check to run

Time steps 3 to 5 on text already in memory, on this machine, with 1 and 4 threads.

- Pass: 500 ms or less on one thread and 200 ms or less on four, against about 4.3 s today for the same work.
- Pass: every posting list is identical to today's.
- Fail: over 1 s on one thread.
- Then repeat on a base Mac and a Pro, cached and after `sudo purge`.

## Receipt

45 links and 27 code files read, 6 of them Findhound's own. 28 sites. Skill: chat edition of ae2ec0c. Counted by my own script. Many pages were seen as extracts. No second-agent review, as the brief ruled out agents. Not read: Hacker News item 45118111 (fetch limit). Unknown: page fault cost on Macs, word and posting counts in the real data. Saved only, not committed.
