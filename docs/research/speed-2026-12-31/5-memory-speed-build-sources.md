# Sources: rebuilding the index at memory speed

December 31, 2026. `read` means I saw quoted passages, a figure table or the code itself. `summary` means the fetch tool paraphrased the page, so it is not counted. Many pages came through a fetch tool that returns extracts, not whole pages.

Q1 physical floor. Q2 best real indexers. Q3 lowercase, tokenise, cores. Q4 posting lists and memory. Q5 SQLite. Q6 GPU. Q7 collecting.

| # | Kind | Status | Source | Question | What it gave |
| --- | --- | --- | --- | --- | --- |
| 1 | link | read | [Scry, local code search](https://web.stanford.edu/~kaicui/projects/scry) | Q2 | 366.4 MiB/s on a 16-core Ryzen 9 with files cached. Threads emit (trigram, chunk) pairs already in document order, then a stable radix sort. csearch 185, Zoekt 14.5 MiB/s |
| 2 | link | read | [Evaluating Apple Silicon for Data Processing, TUM](https://db.in.tum.de/~beischl/papers/Evaluating_Apple_Silicon_for_Data_Processing.pdf) | Q1 | M4 Pro CPU 251 GB/s in total and 52 GB/s on one core. M3 Ultra CPU only 253 of 819 GB/s |
| 3 | link | read | [Apple vs. Oranges, STREAM on M1 to M4](https://arxiv.org/html/2502.05317v1) | Q1 | Base chips: 59, 78, 92 and 103 GB/s for the CPU. The base GPU gets about the same |
| 4 | link | read | [AnandTech, M1 Max memory](https://at-web1.www.anandtech.com/show/17024/apple-m1-max-performance-review/2) | Q1 | One core 102 GB/s, four threads 224, all cores 243. Disagrees with TUM's one-core 52 on a different chip and test |
| 5 | link | read | [Reading a file in C on an M3 Pro](https://alessandrominali.github.io/reading_a_file.html) | Q1 | After purge: read() 6.55 GB/s, mmap then touch 0.61 GB/s. 3.9 GB/s on battery |
| 6 | link | read | [mmap and async, Huon Wilson, M1 Pro](https://huonw.github.io/blog/2024/08/async-hazard-mmap) | Q1 | 2 GiB, 8 threads: cached 0.063 s with read, 0.049 s with mmap. Cold: 0.62 s with read, 0.75 s with mmap |
| 7 | link | read | [mmap or read on macOS, saagarjha gist](https://gist.github.com/saagarjha/1a82fddb67f5870525e104cb2f5454e9) | Q1 | After purge, read 0.93 s and mmap 2.39 s on a 2021 MacBook Pro |
| 8 | link | read | [M5 and M4 MacBook Pro SSD, Tom's Hardware](https://www.tomshardware.com/laptops/macbooks/m5-macbook-pros-ssd-is-2-5x-faster-on-average-than-last-gen-m4-exceeding-apples-own-claims-m5-achieves-6-000-mb-s-across-both-read-and-write-speeds) | Q1 | M4 2,031 MB/s, M5 6,323 MB/s in Blackmagic, run by a YouTuber |
| 9 | link | read | [M4 MacBook Pro SSD speeds, MacRumors](https://forums.macrumors.com/threads/m4-mbp-ssd-speeds.2442283) | Q1 | M4 1 TB 3,319 MB/s and M4 Pro 2 TB 5,427 MB/s, quoted from reviews |
| 10 | link | read | [Don't stop early: case folding at memory speed, GitHub](https://github.blog/engineering/architecture-optimization/dont-stop-early-case-folding-source-code-at-memory-speed/) | Q3 | Apple M4, 5.7 KB buffer: over 45 GiB/s with no early exit, 3.1 with one. Mostly non-ASCII text falls to 0.9 to 3 GiB/s |
| 11 | link | read | [Locating identifiers quickly, ARM NEON, Lemire (mirror)](https://eklausmeier.neocities.org/lemire/blog/2023/09-04-locating-identifiers-quickly-arm-neon-edition) | Q3 | Apple M2: 10 to 17 GB/s with NEON tables against 0.5 GB/s for a lookup loop. It counts identifiers and does not index them |
| 12 | link | read | [Memory-level parallelism, Skylake and Apple A12, Lemire (mirror)](https://eklausmeier.neocities.org/lemire/blog/2018/11-13-memory-level-parallelism-intel-skylake-versus-apple-a12-a12x) | Q4 | Apple cores sustain far more than 10 outstanding misses, so scattered table writes hurt less |
| 13 | link | read | [Algorithms for Modern Processor Architectures, Lemire 2025](https://lemire.github.io/talks/2025/sea/sea2025.html) | Q3 | One byte per cycle is about 4 GB/s, slower than disk |
| 14 | link | thin | [Lemire talk abstract, CWI](https://dsdsd.da.cwi.nl/past_talks/Daniel-Lemire/) | Q3 | Abstract only |
| 15 | link | read | [brc-rs, 1BRC in Rust on an M1 Max](https://github.com/kahlstrm/brc-rs) | Q2 | 3.747 s on 10 cores. My arithmetic from the 13.8 GB file is 3.7 GB/s including reading |
| 16 | link | read | [1BRC in Rust, Berto](https://homes.di.unimi.it/berto/post/1brc/) | Q2 | 40.6 to 36.5 s single-threaded, then 5.0 s with threads on a Ryzen 5900x |
| 17 | link | read | [1BRC in Rust, nibtr](https://nibtr.github.io/posts/1brc-rs) | Q4 | String keys to bytes 73 to 59 s, own table instead of HashMap 23.4 to 21.1 s, threads 21.1 to 3.5 s |
| 18 | link | off-topic | [1BRC safe Rust, CamWass](https://github.com/CamWass/1brc) | Q2 | No timings |
| 19 | link | read | [Of tantivy's indexing, part 2](https://fulmicoton.com/posts/behold-tantivy-part2) | Q2 | 4 threads, 8 GB, 94 s: about 85 MB/s. Each thread builds its own segment in an arena that never frees |
| 20 | link | read | [tantivy README](https://github.com/quickwit-oss/tantivy) | Q2 | English Wikipedia in under 3 minutes on a desktop, hardware not given |
| 21 | link | read | [SeekStorm 3.3.5](https://docs.rs/crate/seekstorm/3.3.5) | Q2 | Vendor claim: 35K documents a second on a laptop, with no bytes given |
| 22 | link | thin | [SeekStorm ARCHITECTURE.md](https://docs.rs/crate/seekstorm/3.2.0/source/ARCHITECTURE.md) | Q2 | Does not describe parallel indexing |
| 23 | link | read | [The Performance Envelope of Inverted Indexing](https://arxiv.org/pdf/1910.11028) | Q2 | 48 threads of Lucene were limited by SSD writes near 500 MB/s. An in-memory index has no such write |
| 24 | link | read | [Typhoon, in-place LSD radix sort](https://irl.cs.tamu.edu/people/zelun/papers/bigdata2025-tr.pdf) | Q4 | 256M 32-bit keys a second on one Skylake-X thread, 1,869M on 8 |
| 25 | link | read | [To Partition, or Not to Partition, TUM](https://db.in.tum.de/~bandle/papers/bandle-partitionVsNonPartition.pdf) | Q4 | Radix partitioning clearly helped 1 of 59 TPC-H joins, so do not add it by reflex |
| 26 | link | read | [Rust Performance Book, hashing](https://nnethercote.github.io/perf-book/hashing.html) | Q4 | In rustc, going back to the default hasher cost 4 to 84% |
| 27 | link | thin | [A brutally effective hash function, Nethercote](https://nnethercote.github.io/2021/12/08/a-brutally-effective-hash-function-in-rust.html) | Q4 | No numbers returned |
| 28 | link | read | [rustc and jemalloc on macOS, thomcc](https://hackmd.io/@thomcc/rk6QsfpCq) | Q4 | macOS free is costly. Replacing the allocator gave cargo only 3 to 5% |
| 29 | link | read | [SQLite forum: table scan does not saturate NVMe](https://sqlite.org/forum/info/2ea98e5e6cffb52e) | Q5 | About 370 MB/s from one connection with the disk at 10%. Larger pages helped. Windows |
| 30 | link | read | [SQLite mmap documentation](https://sqlite.org/mmap.html) | Q5 | Avoids a page copy, but performance does not always increase |
| 31 | link | read | [SQLite forum: mmap on Darwin](https://sqlite.org/forum/forumpost/d3c42cefa5) | Q5 | An Apple engineer: no consistently measurable benefit on Darwin |
| 32 | link | read | [SQLite file format](https://sqlite.org/fileformat.html) | Q5 | Long values continue on a linked list of overflow pages |
| 33 | link | read | [35% faster than the filesystem, SQLite](https://www2.sqlite.org/fasterthanfs.html) | Q5 | SQLite beats many small files. Silent about one large file |
| 34 | link | read | [metal-json 0.1.0](https://docs.rs/crate/metal-json/0.1.0/source/README.md) | Q6 | M5 Max GPU 7.1 GB/s at 256 MiB against 3.3 for one simdjson thread. 0.5 to 0.9 ms dispatch cost. Author's benchmark |
| 35 | link | read | [Metal compute latency, Apple forum](https://developer.apple.com/forums/thread/46817) | Q6 | Empty dispatch 2.5 ms on an A9. Old |
| 36 | link | summary | [GPUTOK, GPU tokenizer](https://arxiv.org/html/2603.02597v1) | Q6 | The tool summarised it. 1.67 times tiktoken at the longest input |
| 37 | link | read | [simdjson on an M1, OpenBenchmarking](https://openbenchmarking.org/result/2205254-NE-APPLEM1SI08&export=html) | Q7 | 2.9 to 3.9 GB/s on ordinary JSON, on Linux |
| 38 | link | read | [sonic-rs](https://docs.rs/crate/sonic-rs/latest) | Q7 | Twitter document 0.56 ms against 2.90 for serde_json. x86, author's benchmark |
| 39 | link | read | [dumac, getattrlistbulk on macOS](https://healeycodes.com/maybe-the-fastest-disk-usage-program-on-macos) | Q7 | 409,500 files and 4,095 folders in 0.52 s warm on an M1 Pro. du 3.3 s |
| 40 | link | read | [pfind 0.1.0, macOS walk](https://docs.rs/crate/pfind/0.1.0/source/README.md) | Q7 | 1M files in 0.22 s on an M2 Max. 4 threads best and 6 clearly worse. Author's synthetic tree |
| 41 | link | read | [Global Kernel Locks in APFS, Szorc](https://gregoryszorc.com/blog/2018/10/29/global-kernel-locks-in-apfs/) | Q7 | readdir takes a global lock. 12 walks took 172 s, then 98 s on Mojave |
| 42 | link | read | [Lock contention in APFS, Apple forum 2025](https://developer.apple.com/forums/thread/800906) | Q7 | Still slower above 12 cores on an M3 Ultra. Apple is concerned about high core counts |
| 43 | link | thin | [Radar 45672132](https://openradar.appspot.com/45672132) | Q7 | Same author and claim as Szorc's post |
| 44 | link | summary | [ripgrep discussion 2472](https://www.github.com/BurntSushi/ripgrep/discussions/2472) | Q7 | The tool paraphrased it. A bare walk is best near 4 threads |
| 45 | link | read | [ripgrep is faster than..., BurntSushi](https://burntsushi.net/ripgrep/) | Q7 | Memory maps lose when opening thousands of small files |
| 46 | link | read | [Tuning your code for Apple silicon](https://developer.apple.com/tutorials/data/documentation/apple-silicon/tuning-your-code-s-performance-for-apple-silicon.md) | Q3 | At least three times as many work pieces as cores. Fixed splits leave fast cores waiting |
| 47 | link | read | [Command tools, threads and QoS, Oakley](https://eclecticlight.co/2025/09/10/command-tools-threads-and-qos/) | Q3 | Utility QoS and up normally goes to P cores and background to E cores |
| 48 | link | read | [M1 mini against M1 Pro at background QoS, Oakley](https://eclecticlight.co/2022/02/07/when-an-m1-mac-mini-is-faster-than-an-m1-pro-contention-and-core-allocation/) | Q3 | Background work depends on E-core count and clock |
| 49 | link | read | [M3 cores more versatile, Oakley](https://eclecticlight.co/2024/01/05/m3-cpu-cores-have-become-more-versatile/) | Q3 | M3 E core at 62% of a P core on integer loops. M1 E cores 40 to 60% |
| 50 | link | read | [M3 Pro NEON, Oakley](https://eclecticlight.co/2023/12/05/evaluating-m3-pro-cpu-cores-4-vector-processing-in-neon/) | Q3 | 1.2e9 per P thread against 2.4e8 per E thread |
| 51 | link | read | [M1 MacBook Air, Thomas Kaiser](https://github.com/ThomasKaiser/Knowledge/blob/master/articles/Exploring_Apple_Silicon_on_MacBookAir10.md) | Q3 | E cores add a third to a half of the P cores' work |
| 52 | link | read | [GitHub code search](https://github.blog/engineering/architecture-optimization/the-technology-behind-githubs-new-code-search/) | Q2 | Cluster ingest 120,000 documents a second. ripgrep reads a cached 13 GB in 2.77 s |
| 53 | link | off-topic | [memchr vs StringZilla](https://github.com/ashvardanian/memchr_vs_stringzilla) | Q3 | No Arm figures. Whitespace split 1.25 GB/s on Xeon |
| 54 | link | thin | [Rust PR 147436](https://github.com/rust-lang/rust/pull/147436) | Q3 | About case-insensitive equality, x86 only |
| 55 | link | thin | [To_upper speed, Rust internals](https://internals.rust-lang.org/t/to-upper-speed/13896) | Q3 | No numbers |
| 56 | link | thin | [TriSeek](https://sagartrivedi.dev/TriSeek/triseek-explained.html) | Q2 | No build speed |
| 57 | link | thin | [snapgrep](https://raw.githubusercontent.com/Owen718/snapgrep/main/README.md) | Q2 | 508 ms cold start for 17 MB, machine unclear |
| 58 | link | thin | [rdst](https://docs.rs/crate/rdst/latest) | Q4 | No benchmark table on the page |
| 59 | link | thin | [Memory is slow, disk is fast, HN mirror](https://hn.svelte.dev/item/45132710) | Q1 | Linux, 9 GB/s once pages are populated |
| 60 | link | summary | [HN mirror 45687796](https://hn.svelte.dev/item/45687796) | Q1 | Summary only |
| 61 | link | thin | [MacBook Pro M4 Pro, Notebookcheck](https://www.notebookcheck.net/Apple-MacBook-Pro-14-2024-M4-Pro-entry-laptop-review-Who-needs-the-M4-Pro.932642.0.html) | Q1 | Storage section cut off |
| 62 | link | blocked | [HN 45118111](https://news.ycombinator.com/item?id=45118111) | Q6 | Fetch service limit, tried twice |
| 63 | link | blocked | [AnandTech, M1 mini](https://anandtech.com/print/16252/mac-mini-apple-m1-tested) | Q1 | Redirects to the forum |
| 64 | code | read | [tantivy postings_writer.rs](https://github.com/quickwit-oss/tantivy/blob/c945bc11bdc5/src/postings/postings_writer.rs) | Q4 | One hash lookup for every token, then terms sorted at the end |
| 65 | code | read | [tantivy expull.rs](https://github.com/quickwit-oss/tantivy/blob/c945bc11bdc5/stacker/src/expull.rs) | Q4 | Lists grow as linked blocks in an arena, to avoid one Vec per term |
| 66 | code | read | [tantivy arena_hashmap.rs](https://github.com/quickwit-oss/tantivy/blob/c945bc11bdc5/stacker/src/arena_hashmap.rs) | Q4 | Keys are bytes in the arena, with no String per token |
| 67 | code | read | [tantivy index_writer.rs](https://github.com/quickwit-oss/tantivy/blob/c945bc11bdc5/src/indexer/index_writer.rs) | Q2 | At most 8 indexing threads |
| 68 | code | read | [tantivy lower_caser.rs](https://github.com/quickwit-oss/tantivy/blob/c945bc11bdc5/src/tokenizer/lower_caser.rs) | Q3 | Lowercases per token with an ASCII fast path, and drops the final sigma rule |
| 69 | code | read | [codesearch write.go](https://github.com/google/codesearch/blob/74a12a911a79/index/write.go) | Q4 | Two 12-bit radix passes. File order already holds, so only the trigram is sorted |
| 70 | code | read | [zoekt shard_builder.go](https://github.com/sourcegraph/zoekt/blob/5405482efa87/index/shard_builder.go) | Q4 | ASCII trigrams index a 2M-slot array directly. Only non-ASCII uses a map |
| 71 | code | read | [Rust alloc str.rs](https://github.com/rust-lang/rust/blob/528ecff3ed43/library/alloc/src/str.rs) | Q3 | to_lowercase is vectorised only up to the first non-ASCII character. The rest goes one char at a time |
| 72 | code | read | [casefold simple_fold.rs](https://github.com/github/rust-gems/blob/73c47f4792a8/crates/casefold/src/simple_fold.rs) | Q3 | The branch-free ASCII loop runs over the whole text and leaves non-ASCII bytes alone |
| 73 | code | read | [casefold lib.rs](https://github.com/github/rust-gems/blob/73c47f4792a8/crates/casefold/src/lib.rs) | Q3 | Simple folds only, so its output differs from to_lowercase |
| 74 | code | read | [rustc-hash lib.rs](https://github.com/rust-lang/rustc-hash/blob/d4175cea6c42/src/lib.rs) | Q4 | An integer key costs one add, one multiply and a rotate |
| 75 | code | read | [memchr vector.rs](https://github.com/BurntSushi/memchr/blob/9a179612d1a5/src/vector.rs) | Q3 | NEON has no movemask, so x86 bitmask code does not carry over directly |
| 76 | code | read | [simdjson arm64.cpp](https://github.com/simdjson/simdjson/blob/7ed5fb439a30/src/arm64.cpp) | Q3 | Classifies 64 bytes with table lookups and pairwise adds into a 64-bit mask |
| 77 | code | read | [simdjson arm64/simd.h](https://github.com/simdjson/simdjson/blob/7ed5fb439a30/include/simdjson/arm64/simd.h) | Q3 | The mask idioms to copy |
| 78 | code | read | [SeekStorm index_posting.rs](https://github.com/SeekStorm/SeekStorm/blob/890be13aceef/seekstorm/src/index_posting.rs) | Q4 | One hash map entry per term hash, inside a shard |
| 79 | code | thin | [SeekStorm index.rs](https://github.com/SeekStorm/SeekStorm/blob/890be13aceef/seekstorm/src/index.rs) | Q2 | Matched lines only: one shard per physical core by default |
| 80 | code | thin | [SeekStorm tokenizer.rs](https://github.com/SeekStorm/SeekStorm/blob/890be13aceef/seekstorm/src/tokenizer.rs) | Q3 | Matched lines only: lowercases the whole text first |
| 81 | code | read | [rdst mt_lsb_sort.rs](https://github.com/Nessex/rdst/blob/2625fac53f74/src/sorts/mt_lsb_sort.rs) | Q4 | Count per tile, prefix-sum, then each thread writes its own ranges. Stable |
| 82 | code | read | [rdst standard_tuner.rs](https://github.com/Nessex/rdst/blob/2625fac53f74/src/tuners/standard_tuner.rs) | Q4 | Changes algorithm several times by size, a sign that one size does not fit |
| 83 | code | read | [rusqlite row.rs](https://github.com/rusqlite/rusqlite/blob/83673365bc75/src/row.rs) | Q5 | get_ref returns text without copying. get::<String> copies |
| 84 | code | read | [SQLite vdbeapi.c](https://github.com/sqlite/sqlite/blob/59a3e7b62630/src/vdbeapi.c) | Q5 | Each column read takes the connection mutex and a bounds check |
| 85 | code | read | [dumac main.rs](https://github.com/healeycodes/dumac/blob/1ffbe3c38d10/src/main.rs) | Q7 | getattrlistbulk with a 128 KB buffer, one folder per rayon task |
| 86 | code | read | [ripgrep walk.rs](https://github.com/BurntSushi/ripgrep/blob/496a9db8afad/crates/ignore/src/walk.rs) | Q7 | Work-stealing, depth first, 12 threads at most |
| 87 | code | read | [Recall main.rs](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/src/main.rs) | Q4 | A String or HashMap probe per token, 8-byte positions, two forms of the text |
| 88 | code | read | [Recall store.rs](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/src/store.rs) | Q5 | Copies every column to a String, then into a JSON Value |
| 89 | code | read | [Recall preview.rs](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/src/preview.rs) | Q4 | tidy() walks every body one char at a time, for text that only shown rows need |
| 90 | code | read | [Recall missing.rs](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/src/missing.rs) | Q5 | Checks a file for each eligible Codex thread and lists all Claude Code folders at every load |
| 91 | code | read | [Recall store.py](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/store.py) | Q5 | The catalog view. Plan checked on an empty copy |
| 92 | code | read | [Recall sources.py](https://github.com/ThatGuySam/sams-thread-search/blob/7010e61/sources.py) | Q7 | One Python thread, every transcript line scanned, two hashes possible per record |
