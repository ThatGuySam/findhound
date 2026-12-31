# Sources: same top 80, no text scan

Dec 31, 2026. Read: 45 links and 27 code files (7 are Recall's own). Counted from this table; the skill's script was not available.

Most web pages came through a fetch tool that returns excerpts, quotes and figures, not whole pages. A link is `read` only if those bore on a question; summaries and paraphrases are `thin`. Outside code was opened on its main branch on this date, because commit IDs could not be looked up.

Questions: Q1 what exactly must be reproduced. Q2 which index design. Q3 can scanning text win. Q4 physical floor.

## Arithmetic behind the estimates (none measured)

- Entries: 206 MB / 95,295 = 2,162 bytes, about 330 words, about 190 different words per record. 95,295 x 190 = 18 million. x 4 bytes = 72 MB.
- Stored rows: 95,295 records x 4 bits = 48 KB. At most 18M / 32,000 = 563 busy prefixes per prefix length, so 27 MB per length.
- Adding one row: 95,295 / 16 = 5,956 steps x about 10 instructions, 4 per cycle at 3.2 GHz = about 5 us.
- Listed term: up to 32,000 entries x about 1 ns = 32 us.
- Phrase check: one 96 ns miss plus about 2 KB scanned at 15 to 30 GB/s = 0.2 to 0.3 us. Eighty = 24 us.
- Typical search: one to four terms at 5 to 32 us, plus 24 us = roughly 20 to 150 us.
- Age: `ranked()` reads the clock once per non-file candidate. At a guessed 25 ns that is up to 1 ms for 39,000 records. Reading it once per query is worth timing first.

## Log

| # | Kind | Status | Source | Question | What it gave |
| --- | --- | --- | --- | --- | --- |
| 1 | link | read | [Fast Disjunctive Candidate Generation Using Live Block Filtering, WSDM 2021](https://par.nsf.gov/servlets/purl/10519415) | Q2,Q4 | Table 6: summing and thresholding 8-bit arrays, 25.2M docs/256 = 98,458 entries per term: 304 us scalar, 22 SSE, 12 AVX2, one i7-7820X core. Excludes loading and decompression. Fetched twice |
| 2 | link | read | [Ding and Suel, Block-Max WAND, SIGIR 2011](https://research.engineering.nyu.edu/~suel/papers/bmw.pdf) | Q2 | 225.7 ms exhaustive OR to 27.9 ms on 25.2M pages; gains come from skipping 3.8M evaluations |
| 3 | link | read | [Block-Max MaxScore paper (bmm.pdf)](https://research.engineering.nyu.edu/~suel/papers/bmm.pdf) | Q2 | 27 to 33 ms; 96.95% of terms occur in fewer than 128 documents |
| 4 | link | read | [Mallia et al., Index Compression and DAAT Query Processing](https://par.nsf.gov/servlets/purl/10171629) | Q2 | Codec choice changes MaxScore from 5.9 to 13.9 ms; ordering gives 2 to 3 times |
| 5 | link | read | [Faster Learned Sparse Retrieval with Block-Max Pruning, 2024](https://arxiv.org/pdf/2405.01117) | Q2 | Exact if blocks run until threshold beats the next bound; blocks as small as 8 docs |
| 6 | link | read | [Wacky Weights in Learned Sparse Representations](https://arxiv.org/pdf/2110.11540v1) | Q2 | WAND 619 ms and BMW 681 ms, both slower than exhaustive 553 ms, when weights are flat |
| 7 | link | read | [Top-K Threshold Estimation, 2024](https://arxiv.org/html/2412.10701v1) | Q2 | Stored term pairs raise the starting threshold; triples add little |
| 8 | link | read | [Anytime Ranking on Document-Ordered Indexes](https://arxiv.org/pdf/2104.08976v1) | Q2 | Pruning still has a long tail; range bounds cost 3.1 GiB |
| 9 | link | read | [Crane et al., DAAT vs SAAT, WSDM 2017](https://www.cs.otago.ac.nz/homepages/andrew/papers/2017-1.pdf) | Q2 | Impact order slightly slower than WAND but far steadier |
| 10 | link | read | [Elastic, top-k queries with many or frequent terms](https://www.elastic.co/blog/speedups-top-k-queries-high-frequency-terms) | Q2 | 10M Wikipedia docs, 400K to 4M docs per term: exhaustive wins from 8 terms, 2.5x at 24 |
| 11 | link | read | [Elastic, Block-max WAND](https://www.elastic.co/blog/faster-retrieval-of-top-hits-in-elasticsearch-with-block-max-wand) | Q2 | Term queries 3 to 7x faster; requires non-negative scores |
| 12 | link | read | [From MaxScore to Block-Max WAND, ECIR 2020](https://cs.uwaterloo.ca/~jimmylin/publications/978-3-030-45442-5_3.pdf) | Q2 | Gain falls to 1.3 to 1.5x at k=1000; not a drop-in replacement |
| 13 | link | read | [RISE, Rust inverted index library, 2026](https://arxiv.org/pdf/2606.07187) | Q2 | Counter-evidence: on 50M docs BMW 3.8 ms vs exhaustive 73 ms |
| 14 | link | read | [Wang and Lin, Brute Force Scans, ICTIR 2015](https://cs.uwaterloo.ca/%7Ejimmylin/publications/Wang_Lin_ICTIR2015.pdf) | Q3 | Scanning 16M tweets came within 2x of Lucene on one thread, but not ahead |
| 15 | link | read | [Lin, Search Engines in the Browser](https://arxiv.org/pdf/1410.4500) | Q2 | Lucene median 0.8 ms on 1.12M tweets |
| 16 | link | read | [CompleteSearch, CIDR 2007](https://cidrdb.org/cidr2007/papers/cidr07p09.pdf) | Q2 | Prefix-range blocks: 3 ms vs 33 ms average, 26 vs 384 ms at p99, similar size |
| 17 | link | read | [Bast et al., Output-sensitive autocompletion search](https://link.springer.com/article/10.1007/s10791-008-9048-x) | Q2 | Prefix ranges cost the sum of their lists; vocabulary blocks help |
| 18 | link | read | [Efficient and Effective Query Auto-Completion, 2020](https://arxiv.org/pdf/2005.06213) | Q2,Q4 | Record numbers in score order make short-prefix top-k a few us |
| 19 | link | read | [SIMD Compression and Intersection of Sorted Integers](https://arxiv.org/pdf/1401.6399) | Q2 | 0.7 cycles per integer decoded; bitmaps for dense lists help |
| 20 | link | read | [On Slicing Sorted Integer Sequences](https://arxiv.org/pdf/1907.01032) | Q2 | About 0.6 ns per integer; bitmap when dense, array when sparse |
| 21 | link | read | [SQLite FTS5 documentation](https://sqlite.org/fts5.html) | Q2 | Prefix query without a prefix index needs a range scan; size by detail level |
| 22 | link | read | [Mozilla decision record 0008, FTS prefix config](https://searchfox.org/mozilla-mobile/source/application-services/docs/adr/0008-fts-prefix-config.md) | Q2 | Counter-evidence: at 10,000 items prefix indexes were not worth it |
| 23 | link | read | [Meilisearch PR 4273, prefix thresholds](https://www.github.com/meilisearch/meilisearch/pull/4273) | Q2 | Threshold 100 to 500 and length 4 to 3 made one search 976.8 us to 8.7 ms. Closed, not merged |
| 24 | link | read | [Lucene TwoPhaseIterator 10.3.2](https://lucene.apache.org/core/10_3_2/core/org/apache/lucene/search/TwoPhaseIterator.html) | Q1 | Approximate first, confirm once |
| 25 | link | read | [Slow queries, Berlin Buzzwords 2017](https://2017.berlinbuzzwords.de/sites/2017.berlinbuzzwords.de/files/media/documents/bbuzz_2017_slow_queries.pdf) | Q1 | Phrase: approximation is the conjunction, confirmation checks positions |
| 26 | link | read | [HathiTrust, Slow Queries and Common Words 2](https://old.www.hathitrust.org/blogs/large-scale-search/slow-queries-and-common-words-part-2.html) | Q1 | Common-word pairs: 459 to 68 ms average, index 40% larger; 500,000 volumes |
| 27 | link | read | [7-cpu, Apple M1](https://7-cpu.com/cpu/Apple_M1.html) | Q4 | RAM = 18 cycles + 91 ns; L2 18 cycles |
| 28 | link | read | [Apple vs. Oranges, M-series STREAM](https://arxiv.org/html/2502.05317v1) | Q3,Q4 | CPU 59, 78, 92, 103 GB/s for M1 to M4 |
| 29 | link | read | [AnandTech, M1 Max](https://at-web1.www.anandtech.com/show/17024/apple-m1-max-performance-review/2) | Q3,Q4 | One core 102 GB/s, all CPUs 243 GB/s |
| 30 | link | read | [Columnar scan bandwidth law, 2026](https://arxiv.org/pdf/2606.22423) | Q4 | M4: 70 GB/s scan, 93 triad |
| 31 | link | read | [Succinct bit vectors on Apple Silicon](https://arxiv.org/pdf/2605.25528) | Q4 | Rank under 2 ns; 128-byte cache lines |
| 32 | link | read | [Eclectic Light, memory and storage](https://eclecticlight.co/2024/03/06/apple-silicon-memory-and-internal-storage/?like_comment=93724) | Q4 | 128 KB L1 data; SSD 6 to 7 GB/s |
| 33 | link | read | [memchr_vs_stringzilla](https://github.com/ashvardanian/memchr_vs_stringzilla) | Q3 | Long lines: StringZilla 17.8, memmem 15.4 GB/s; by StringZilla's author |
| 34 | link | read | [StringZilla README](https://raw.githubusercontent.com/ashvardanian/StringZilla/main/README.md) | Q3 | Vendor figure: random 5-byte word 34.6 GB/s on M5 Pro |
| 35 | link | read | [memchr README](https://raw.githubusercontent.com/BurntSushi/memchr/master/README.md) | Q3 | Rare-byte prefilter; reuse compiled searchers |
| 36 | link | read | [HN 45304807, ripgrep author](https://hn.svelte.dev/item/45304807) | Q3 | Says memchr is generally faster in his tests, but they are close |
| 37 | link | read | [HN 44274001, ripgrep author](https://hn.svelte.dev/item/44274001) | Q3 | Building the searcher once matters |
| 38 | link | read | [ripgrep is faster than...](https://burntsushi.net/ripgrep/) | Q3 | Common bytes defeat the fast skip; first 100,000 characters only |
| 39 | link | read | [memchr 2.4 announcement](https://users.rust-lang.org/t/memchr-2-4-now-has-an-implementation-of-memmem/59173) | Q3 | Time saved by staying in the vector loop |
| 40 | link | read | [HN 36071397, indexes vs scans](https://news.ycombinator.com/item?id=36071397) | Q3 | Scan wins when a query touches about a quarter of the data; first 100,000 characters |
| 41 | link | read | [Elastic, Index sorting in 6.0](https://www.elastic.co/blog/index-sorting-elasticsearch-6-0) | Q2 | Documents are visited in document order, so sort order allows early stop |
| 42 | link | read | [Rust core::unicode](https://doc.rust-lang.org/nightly/core/unicode/index.html) | Q1 | UNICODE_VERSION is the version char and str use |
| 43 | link | read | [Zoekt design](https://raw.githubusercontent.com/sourcegraph/zoekt/main/doc/design.md) | Q2 | Positions cost 3x corpus; checks candidates against original content |
| 44 | link | read | [nucleo README](https://raw.githubusercontent.com/helix-editor/nucleo/master/README.md) | Q3 | Reject non-matches first; sorting is cheap beside matching |
| 45 | link | read | [Search Benchmark, the Game README](https://raw.githubusercontent.com/quickwit-oss/search-benchmark-game/master/README.md) | Q2 | English Wikipedia, warm, one thread: not our workload |
| 46 | link | thin | [Vectorized evaluation of disjunctive queries](https://jpountz.github.io/2025/10/11/vectorized-evaluation-of-disjunctive-queries.html) | Q2 | Fetch tool gave a summary only |
| 47 | link | thin | [Compilation vs. vectorization](https://jpountz.github.io/2025/08/28/compiled-vs-vectorized-search-engine-edition.html) | Q2 | Summary only |
| 48 | link | thin | [LUCENE-10639](https://jira.apache.org/jira/browse/LUCENE-10639) | Q2 | Paraphrase only |
| 49 | link | thin | [Fast phrase querying with combined indexes](https://scispace.com/pdf/fast-phrase-querying-with-combined-indexes-1h1h0pephl.pdf) | Q2 | Paraphrase only: partial pair index 13% size, half the time |
| 50 | link | thin | [Tail Latency in Multi-Stage Retrieval](https://arxiv.org/pdf/1704.03970) | Q2 | Paraphrase only |
| 51 | link | thin | [Elasticsearch index sorting](https://www.elastic.co/docs/reference/elasticsearch/index-settings/sorting) | Q2 | Paraphrase only |
| 52 | link | thin | [How expensive are cache misses](https://publish.obsidian.md/alikiki/How+expensive+are+cache+misses%3F+-+I) | Q2 | Results only in an image |
| 53 | link | thin | [Lucene CHANGES](https://raw.githubusercontent.com/apache/lucene/main/lucene/CHANGES.txt) | Q2 | Search matches only |
| 54 | link | thin | [fff README](https://raw.githubusercontent.com/dmtrKovalenko/fff.nvim/main/README.md) | Q2 | Search matches only |
| 55 | link | thin | [tantivy ARCHITECTURE](https://raw.githubusercontent.com/quickwit-oss/tantivy/main/ARCHITECTURE.md) | Q2 | Search matches only |
| 56 | link | off-topic | [Performance Envelope of Inverted Indexing](https://arxiv.org/pdf/1910.11028) | Q2 | About indexing writes |
| 57 | link | off-topic | [Apple Silicon in Scientific Computing](https://arxiv.org/pdf/2211.00720) | Q4 | No usable per-core figure |
| 58 | link | off-topic | [SIMD myths busted](https://lucisqr.substack.com/p/simd-myths-busted-block-loads-steal) | Q3 | AMD only |
| 59 | link | off-topic | [HN 12564442, ripgrep](https://news.ycombinator.com/item?id=12564442) | Q3 | Relevant comments not in the part read |
| 60 | link | blocked | [Reddit mirror, memchr vs StringZilla](https://reddit.zackpollard.pro/r/rust/comments/1ayngf6/memchr_vs_stringzilla_benchmarks_up_to_7x) | Q3 | Refused by the session's permission check; not retried |
| 61 | link | blocked | [Bahle et al., auxiliary index](https://ir.webis.de/anthology/2002.sigirconf_conference-2002.29) | Q1 | Listing only |
| 62 | code | read | [Recall main.rs](https://github.com/thatguysam/sams-thread-search/blob/7010e61/src/main.rs) | Q1 | Scoring, candidate gate, tie order |
| 63 | code | read | [Recall store.rs](https://github.com/thatguysam/sams-thread-search/blob/7010e61/src/store.rs) | Q1 | Catalog order; rebuild on change |
| 64 | code | read | [Recall tags.rs](https://github.com/thatguysam/sams-thread-search/blob/7010e61/src/tags.rs) | Q1 | Query split, joined with one space; filter rules |
| 65 | code | read | [Recall missing.rs](https://github.com/thatguysam/sams-thread-search/blob/7010e61/src/missing.rs) | Q1 | Penalty 40, set after load |
| 66 | code | read | [Recall preview.rs](https://github.com/thatguysam/sams-thread-search/blob/7010e61/src/preview.rs) | Q1 | Row text can lowercase a whole excerpt |
| 67 | code | read | [Recall live.rs](https://github.com/thatguysam/sams-thread-search/blob/7010e61/src/live.rs) | Q1 | Open tabs merge after the top 80 |
| 68 | code | read | [Recall palette.rs](https://github.com/thatguysam/sams-thread-search/blob/7010e61/src/palette.rs) | Q1 | 80 rows rendered per search |
| 69 | code | read | [Lucene MaxScoreBulkScorer](https://raw.githubusercontent.com/apache/lucene/main/lucene/core/src/java/org/apache/lucene/search/MaxScoreBulkScorer.java) | Q2 | Adds term by term into a window; needs a float rounding guard we avoid with whole numbers |
| 70 | code | read | [Lucene DenseConjunctionBulkScorer](https://raw.githubusercontent.com/apache/lucene/main/lucene/core/src/java/org/apache/lucene/search/DenseConjunctionBulkScorer.java) | Q2 | 4,096-doc bitset windows for dense clauses |
| 71 | code | read | [Lucene MultiTermQueryConstantScoreBlendedWrapper](https://raw.githubusercontent.com/apache/lucene/main/lucene/core/src/java/org/apache/lucene/search/MultiTermQueryConstantScoreBlendedWrapper.java) | Q2 | Prefix ranges: lists up to 512 docs merged into one bitset |
| 72 | code | read | [Lucene EdgeNGramTokenFilter](https://raw.githubusercontent.com/apache/lucene/main/lucene/analysis/common/src/java/org/apache/lucene/analysis/ngram/EdgeNGramTokenFilter.java) | Q2 | Prefixes counted in code points, like Recall |
| 73 | code | read | [Lucene CommonGramsFilter](https://raw.githubusercontent.com/apache/lucene/main/lucene/analysis/common/src/java/org/apache/lucene/analysis/commongrams/CommonGramsFilter.java) | Q1 | Pairs only where one word is common |
| 74 | code | read | [tantivy buffered_union.rs](https://raw.githubusercontent.com/quickwit-oss/tantivy/main/src/query/union/buffered_union.rs) | Q2 | 4,096-doc window of bitsets and scores |
| 75 | code | read | [tantivy automaton_weight.rs](https://raw.githubusercontent.com/quickwit-oss/tantivy/main/src/query/automaton_weight.rs) | Q2 | Pattern query ORs every matching list into one bitset |
| 76 | code | read | [PISA ranked_or_taat_query.hpp](https://raw.githubusercontent.com/pisa-engine/pisa/main/include/pisa/query/algorithm/ranked_or_taat_query.hpp) | Q2 | Whole exhaustive algorithm is one short loop |
| 77 | code | read | [PISA simple_accumulator.hpp](https://raw.githubusercontent.com/pisa-engine/pisa/main/include/pisa/accumulator/simple_accumulator.hpp) | Q2 | One score per document, cleared each query |
| 78 | code | read | [PISA lazy_accumulator.hpp](https://raw.githubusercontent.com/pisa-engine/pisa/main/include/pisa/accumulator/lazy_accumulator.hpp) | Q2 | Avoids clearing; not needed at 95,000 |
| 79 | code | read | [PISA maxscore_query.hpp](https://raw.githubusercontent.com/pisa-engine/pisa/main/include/pisa/query/algorithm/maxscore_query.hpp) | Q2 | Splits terms by bound; branch on every document |
| 80 | code | read | [BMP search.rs](https://raw.githubusercontent.com/pisa-engine/BMP/main/src/search.rs) | Q2 | Buckets by upper bound, stops when threshold wins: the finalist loop |
| 81 | code | read | [BMP live_block.rs](https://raw.githubusercontent.com/pisa-engine/BMP/main/src/query/live_block.rs) | Q2 | Plain loop adding byte arrays into 16-bit sums |
| 82 | code | read | [Meilisearch words_prefix_docids.rs](https://raw.githubusercontent.com/meilisearch/meilisearch/main/crates/milli/src/update/new/words_prefix_docids.rs) | Q2 | Stores the union for chosen prefixes |
| 83 | code | read | [memchr memmem/mod.rs](https://raw.githubusercontent.com/BurntSushi/memchr/master/src/memmem/mod.rs) | Q1 | Matches do not overlap |
| 84 | code | read | [memchr packedpair.rs](https://raw.githubusercontent.com/BurntSushi/memchr/master/src/arch/generic/packedpair.rs) | Q3 | One vector per step, two-byte filter |
| 85 | code | read | [SQLite fts5_index.c](https://raw.githubusercontent.com/sqlite/sqlite/master/ext/fts5/fts5_index.c) | Q2 | Direct lookup if the prefix length is indexed, otherwise scans many terms |
| 86 | code | read | [Rust char/methods.rs](https://raw.githubusercontent.com/rust-lang/rust/master/library/core/src/char/methods.rs) | Q1 | is_alphanumeric uses Unicode tables beyond ASCII |
| 87 | code | read | [Rust alloc str.rs](https://raw.githubusercontent.com/rust-lang/rust/master/library/alloc/src/str.rs) | Q1 | Final sigma depends on neighbours |
| 88 | code | read | [Rust std num/f64.rs](https://raw.githubusercontent.com/rust-lang/rust/master/library/std/src/num/f64.rs) | Q1 | exp2 precision varies by platform and version |
| 89 | code | thin | [tantivy phrase_scorer.rs](https://raw.githubusercontent.com/quickwit-oss/tantivy/main/src/query/phrase_query/phrase_scorer.rs) | Q1 | Function names only |
| 90 | code | thin | [fst map.rs](https://raw.githubusercontent.com/BurntSushi/fst/master/src/map.rs) | Q2 | Doc comment only |
| 91 | code | fetched | [Lucene WANDScorer](https://raw.githubusercontent.com/apache/lucene/main/lucene/core/src/java/org/apache/lucene/search/WANDScorer.java) | Q2 | Not read |
| 92 | code | fetched | [PISA block_max_wand_query.hpp](https://raw.githubusercontent.com/pisa-engine/pisa/main/include/pisa/query/algorithm/block_max_wand_query.hpp) | Q2 | Not read |
| 93 | code | fetched | [roaring-rs inherent.rs](https://raw.githubusercontent.com/RoaringBitmap/roaring-rs/main/roaring/src/bitmap/inherent.rs) | Q2 | Not read |
| 94 | code | fetched | [zoekt eval.go](https://raw.githubusercontent.com/sourcegraph/zoekt/main/index/eval.go) | Q2 | Not read |
