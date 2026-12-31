# Same top 80, no text scan

Dec 31, 2026. Nothing built or timed. Code: Recall main at 7010e61.

## Answer

**Yes, for everything except the exact-phrase bonus.** Precompute one 4-bit "how well does this word match this record" value, add those values across all 95,295 records, and open text only for finalists that could win the phrase bonus. My estimate is 20 to 150 µs for most searches, against 4.4 ms median and 10.4 ms p95 today.

Phrase checks have no safe worst case yet. Result rows also still read text: [`preview::line`](https://github.com/thatguysam/sams-thread-search/blob/7010e61/src/preview.rs) can lowercase a whole excerpt for each of 80 rows.

## Today's score, exactly

Query: remove filters, join words with one space, lowercase, split on non-alphanumerics, keep 16 terms. Repeated terms count again.

| Per matched term | Whole word | Word start |
| --- | --- | --- |
| Title | 80 | 60 |
| Body, only if title missed | 74 | 54 |

Then add:

- All terms matched: 10.
- Not a file: 12, plus `6 − body bytes/200` (minimum 0), plus `round(32 × 2^(−days/60))`.
- Not a file, all of 2+ terms matched, and the raw query appears in the body between word boundaries: 24.
- Title equals the query: 60. Otherwise, bounded in the title: 12 if the title starts with it, 8 if not.
- Missing file: −40, never below 0.

Files and places need every term. Ties: larger raw `updated`, then later catalog row.

## Where equality is easy to break

1. **The four-letter gate.** For "search my", a chat containing "searing" and "my" is a hit through "my" alone. A chat with only "my" is not. Keep the set of records for each long term's first four letters.
2. **Short words.** One term under 4 letters searches titles only. Several short terms scan every body. Today's index has no body entries for them, so the new one must.
3. **Phrases use raw text.** Punctuation and newlines matter, and words past the 16th count. Matches don't overlap: "a a" fails in "ba a a". Run the current `exact_word` on finalists.
4. **Recency moves** at a different moment for each record. Compute it per query. Rust says [`exp2` precision varies by platform and version](https://github.com/rust-lang/rust/blob/master/library/std/src/num/f64.rs), so build its 361-day table at startup with the same call.
5. **Unicode.** Use the same Rust functions, and rebuild a saved index when [`UNICODE_VERSION`](https://doc.rust-lang.org/nightly/core/unicode/index.html) changes. Greek final sigma depends on the next letter, so lowercase whole strings.
6. **Mixed seconds and milliseconds.** Ties compare raw values; age converts them.

A word match is a property of whole tokens, so a sorted word list gives exactly the same strength as substring search. I derived that from the code; it is untested.

## Design

- **Sorted words, entries stored in the same order.** "sear" is then one straight read.
- **One 32-bit entry per word and record:** record number plus title and body strength. A range keeps the maximum of each.
- **Ready-made rows for busy prefixes.** Any prefix with over 32,000 entries gets a 48 KB row, 4 bits per record. No term then costs more than 32,000 entries or one row. Meilisearch shows why: a trial that stored fewer prefixes took one search from [977 µs to 8.7 ms](https://www.github.com/meilisearch/meilisearch/pull/4273).
- **Number records by tie order.** Equal scores then resolve themselves.
- **Add everything, then check phrases** in order of best possible score. Stop when the next record cannot beat 80th place. Only records with every term as a whole body word qualify.

Close precedent: NYU added and thresholded byte arrays of about 98,000 entries per query term in [22 µs with 128-bit SIMD](https://par.nsf.gov/servlets/purl/10519415) on an Intel core. Apple's NEON is also 128-bit.

## Overkill here

- **WAND, block-max, MaxScore, impact order.** On 10 million documents, Elastic found full evaluation [faster from 8 terms, and 2.5× faster at 24](https://www.elastic.co/blog/speedups-top-k-queries-high-frequency-terms).
- **Compression.** I estimate 18 million entries, or 72 MB raw. Memory today is 822 MB.
- **Faster text scanning.** 206 MB at the M1's [59 GB/s](https://arxiv.org/html/2502.05317v1) takes 3.5 ms, and 2.0 ms on an M4 at 103 GB/s.

## Physical floor

An M1 memory miss costs about [96 ns](https://7-cpu.com/cpu/Apple_M1.html).

- **One word, answer precomputed:** about 10 misses, 1 µs.
- **Nine common words:** 9 × 48 KB = 429 KB, or 7 µs at 59 GB/s.
- **Showing it:** a 120 Hz frame lasts 8,333 µs.

The median already fits in one frame. The visible gain is in slow searches; memory may gain more.

## Evidence against

If common words co-occur but never as the phrase, thousands of texts may need checking. At an assumed 0.3 µs each, 10,000 cost 3 ms, and far more from a cold disk. The fix is an index of common word pairs: HathiTrust cut average queries [from 459 to 68 ms for 40% more index](https://old.www.hathitrust.org/blogs/large-scale-search/slow-queries-and-common-words-part-2.html).

## Checks to run

1. **Equality.** Old and new `ranked()` on 20,000 generated queries covering the six cases, with a fixed clock. Pass: zero differences in score, time or record.
2. **Counts, no new engine.** Pass: at most 25 million entries, 100 MB of rows, and p99 of 1,000 phrase checks.
3. **Adding nine rows on the Mac.** Pass: under 100 µs.

## Receipt

45 links and 27 code files read. Run ID unavailable; skill chat edition of ae2ec0c, counted without its script. Web pages arrived as excerpts, and jpountz's posts only as summaries. New-design timings are estimates. Saved only, not committed. Arithmetic and log: `3-query-floor-sources.md`.
