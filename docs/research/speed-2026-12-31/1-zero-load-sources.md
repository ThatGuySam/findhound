# Sources: zero load

Skill: chat edition of ae2ec0c. Counted by a local script, not `count_log.py`. Most web pages came through a fetch tool that returns short quotes and paraphrase, not full pages; code and `raw` docs were opened directly.

Q1 file layout, Q2 fault cost and cache, Q3 alternatives, Q4 safety, Q5 consistency, Q6 process launch.

| # | Kind | Status | Source | Question | What it gave |
| --- | --- | --- | --- | --- | --- |
| 1 | link | read | [zoekt design doc](https://github.com/sourcegraph/zoekt/blob/5405482efa8700113962a0ea3a9522956478c5c6/doc/design.md) | Q1 | Shard is one file laid out for mmap, about 3.5x corpus; version in file name |
| 2 | link | read | [tgrep README](https://github.com/microsoft/tgrep/blob/c29abaed8b4db560db7642f06156e996034defff/README.md) | Q1 | 16-byte sorted lookup entries, 6-byte postings, mapped reader plus live overlay in a server |
| 3 | link | thin | [tgrep BENCHMARKS (searched, not read through)](https://github.com/microsoft/tgrep/blob/c29abaed8b4db560db7642f06156e996034defff/BENCHMARKS.md) | Q2 | macOS results come from shared runners with much spread |
| 4 | link | read | [XNU pageout_scan.md](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/doc/vm/pageout_scan.md) | Q2 | Clean file pages are freed, anonymous pages go to the compressor; 2 anonymous picked per file page |
| 5 | link | read | [Scry project page](https://web.stanford.edu/~kaicui/projects/scry) | Q1,Q6 | New process per query 1.13-5.35 ms on 453 MiB index, Linux, file cache warm; says cold means new process |
| 6 | link | read | [Apple forum 851167](https://developer.apple.com/forums/thread/851167) | Q6 | One tool saw 634-833 ms before main; DTS: macOS never a speed demon at starting processes |
| 7 | link | read | [Apple forum 813195](https://developer.apple.com/forums/thread/813195) | Q6 | Empty program 893 us launch, 454 us of it libSystem setup; Mac not stated |
| 8 | link | read | [Page fault latency experiment](https://ddumbying.vercel.app/experiments/pagefault-latency) | Q2 | Linux/Intel minor fault median about 1 us, 100 runs |
| 9 | link | read | [Oakley, SSD read speed 2020](https://eclecticlight.co/2020/12/28/internal-ssds-can-read-files-at-extreme-speed/) | Q2 | M1 mini about 2.8 GB/s file reads after a restart |
| 10 | link | read | [Persistent trigram IDE index](https://arxiv.org/pdf/2403.03751v1) | Q1 | Index in LMDB with deltas per commit; no crash or consistency discussion |
| 11 | link | read | [Apple forum 849633, APFS rename](https://developer.apple.com/forums/thread/849633) | Q4 | F_FULLFSYNC if a renamed file must survive power loss |
| 12 | link | read | [Crotty et al, MMAP in DBMS](https://www.pdl.cmu.edu/ftp/Database/p13-crotty.pdf) | Q2,Q4 | Four mmap problems; may suit read-only data that fits in memory |
| 13 | link | read | [Eini reply](https://ayende.com/blog/196161-c/re-are-you-sure-you-want-to-use-mmap-in-your-database-management-system) | Q4 | Crash and restart is a fair answer to SIGBUS |
| 14 | link | read | [Chu reply (Symas)](https://www.symas.com/post/are-you-sure-you-want-to-use-mmap-in-your-dbms) | Q4 | Read-only map stays clean, so memory is reclaimed without writes |
| 15 | link | read | [Oakley, app launch in Tahoe](https://eclecticlight.co/2025/09/30/do-apps-launch-faster-in-macos-tahoe/) | Q6 | Calibre in a VM 0.59-0.66 s warm, 10.4 s first run in quarantine |
| 16 | link | read | [Oakley, checking code takes longer](https://eclecticlight.co/2025/05/04/last-week-on-my-mac-checking-code-can-take-longer-now/) | Q6 | 200 KB tool 0.3 s in Sequoia, 0.126 s of it malware scan; cause disputed |
| 17 | link | read | [Tsai roundup of slow launches](https://mjtsai.com/blog/2025/04/30/why-some-apps-sometimes-launch-extremely-slowly/) | Q6 | syspolicyd scans blamed for occasional multi-second launches |
| 18 | link | read | [Oakley, Sonoma launch steps](https://eclecticlight.co/2024/08/27/launching-apps-in-sonoma-14-6-1-full-security/) | Q6 | Recently run app: checks can take under 0.1 s |
| 19 | link | read | [Kapoulkine, page fault queue](https://zeux.io/2014/12/21/page-fault-queue/) | Q2 | About 680 ns per 4 KB fault, older hardware |
| 20 | link | off-topic | [Radar FB8914231](https://openradar.appspot.com/FB8914231) | Q4 | Signed code written through mmap is killed; not our data file |
| 21 | link | read | [Tunney, mmap in llama.cpp](https://jart.dev/mmap/) | Q1,Q2 | File matches memory layout; only first load after reboot is slow; 100x Linux, 10x macOS claimed |
| 22 | link | read | [plocate](https://plocate.sesse.net/) | Q1 | Trigram postings on disk, 27M files in milliseconds, io_uring not mmap |
| 23 | link | read | [SQLite FTS5](https://sqlite.org/fts5.html) | Q3 | Trigram needs 3+ characters; prefix indexes; external content must be kept in sync |
| 24 | link | thin | [filesystem-dev 2019](https://lists.apple.com/archives/filesystem-dev/2019/Dec/msg00000.html) | Q2 | One report of very slow faults past 2 GB on Mojave |
| 25 | link | read | [Oakley, SSD expectations 2022 (comments)](https://eclecticlight.co/2022/04/22/what-performance-to-expect-from-ssds/) | Q2 | 4K QD1 reads: M1 mini 16,088, Mac Studio 12,505 IOPS, posted by readers and author |
| 26 | link | read | [OS primitives benchmark](https://www.bitsnbites.eu/benchmarking-os-primitives/) | Q6 | Process launch about 10x slower on macOS than Linux |
| 27 | link | read | [Beranek, process spawning](https://kobzol.github.io/rust/2024/01/28/process-spawning-performance-in-rust.html) | Q3 | Fork cost grows with parent memory; 1 GiB about 0.5 ms each on Linux |
| 28 | link | read | [Cursor fast regex search](https://cursor.com/blog/fast-regex-search) | Q1,Q5 | Maps only the lookup table, postings read from second file, edits layered on a commit |
| 29 | link | read | [Colascione, portable dumper](https://lwn.net/Articles/707619/) | Q3 | Heap image in a mappable file still needs relocations |
| 30 | link | thin | [LWN comment on Emacs 27 dumper](https://lwn.net/Articles/924739/) | Q3 | Portable dumper replaced unexec |
| 31 | link | read | [syntext architecture](https://docs.rs/crate/syntext/1.0.4/source/docs/ARCHITECTURE.md) | Q1,Q4 | One immutable mapped file per segment, checksum in footer |
| 32 | link | read | [Apple, virtual memory](https://developer.apple.com/library/ios/documentation/Performance/Conceptual/ManagingMemory/Articles/AboutMemory.html) | Q2 | Soft versus hard faults; unmodified pages are taken back without writing |
| 33 | link | read | [Sublime HQ, using mmap](https://sublimetext.com/blog/articles/2019/05) | Q4 | SIGBUS from network drives; handlers clash with Mach exceptions on macOS |
| 34 | link | read | [SQLite mmap](https://sqlite.org/mmap.html) | Q4 | I/O error on mapped file can't be caught; not always faster |
| 35 | link | read | [rkyv FAQ](https://rkyv.org/faq.html) | Q1,Q4 | Validation costs time; checksums can stand in for it |
| 36 | link | read | [WWDC22 Link fast notes](https://www.wwdcnotes.com/notes/wwdc22/110362) | Q6 | dyld steps 1-4 cached since 2017 |
| 37 | link | read | [Lucene list on preload](https://www.mail-archive.com/java-user@lucene.apache.org/msg51056.html) | Q2 | Preload guarantees nothing; warm with sample queries, only for chosen files |
| 38 | link | thin | [HN 7710317](https://news.ycombinator.com/item?id=7710317) | Q2 | One comment: mmap 20% faster than read on OS X |
| 39 | link | thin | [HN 32894530](https://news.ycombinator.com/item?id=32894530) | Q6 | First-launch delays reported, no numbers |
| 40 | link | read | [Apple, updating Mac software](https://developer.apple.com/documentation/security/updating-mac-software.md) | Q4,Q6 | Replace binaries with rename, never in place |
| 41 | link | read | [Raycast deep dive](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast.md) | Q3 | Resident launcher: 350-450 MB typical; hidden windows torn down |
| 42 | link | read | [Fault policy on Apple Silicon](https://himanshuat.com/blogs/the-fault-policy-not-the-page-size) | Q2 | mmap 1.2-1.3x faster than read under a third of RAM, slower near RAM; WILLNEED doubled major faults |
| 43 | link | read | [Gigabyte of logs](https://dev.to/ahmed_memon_f17e868877740/a-gigabyte-of-logs-in-110-milliseconds-131f) | Q2 | Linux: mmap about even with read, fault-around cuts faults 16x |
| 44 | link | read | [Slow load, sandbox container](https://michelf.ca/blog/2018/slow-load-time-code-sign-sandbox-container/) | Q6 | 22.6 s before main from signing identities; 308 ms after |
| 45 | link | off-topic | [mmap populate gist](https://gist.github.com/edwintorok/0a458872c594f98946dc2743df56b9d5) | Q2 | Anonymous memory only |
| 46 | link | read | [zoekt issue 1109](https://github.com/sourcegraph/zoekt/issues/1109) | Q4 | Replacing a mapped file on network storage makes later page reads fault |
| 47 | link | thin | [rust issue 55920](https://github.com/rust-lang/rust/issues/55920) | Q4 | Asks for F_FULLFSYNC in sync_all |
| 48 | link | read | [APFS checkpoint paper](https://arxiv.org/html/2511.18323v1) | Q4 | Atomic write 3.87-4.55 ms median, 20 ms p99 with directory sync; plain fsync |
| 49 | link | off-topic | [Oakley caches 2026](https://eclecticlight.co/2026/09/02/caches-and-purging-in-macos-tahoe/) | Q2 | Disk caches, not page cache |
| 50 | link | off-topic | [Oakley caches 2023](https://eclecticlight.co/2023/02/04/caches-buffers-and-swap/) | Q2 | No page cache rule |
| 51 | link | off-topic | [darwin-dev 2012](https://lists.apple.com/archives/darwin-dev/2012/Sep/msg00005.html) | Q2 | grep bypassing the cache |
| 52 | link | off-topic | [Launcher tiers](https://dev.to/serhiy_a149d8bc6468aa1a97/how-we-made-our-mac-launcher-feel-instant-by-killing-slow-providers-h82) | Q3 | Streams late results in, which Sam rules out; no figures |
| 53 | link | thin | [CMU mmap page](https://db.cs.cmu.edu/mmap-cidr2022/) | Q4 | Pointer to the paper |
| 54 | link | blocked | [Apple Silicon mmap vs read, full paper](https://himanshuat.com/research/mmap-vs-read-apple-silicon) | Q2 | Fetch failed twice; open first |
| 55 | link | blocked | [elimelt I/O paths](https://github.com/elimelt/web/pull/359) | Q2 | Rate limited twice |
| 56 | link | blocked | [HN 45135399](https://news.ycombinator.com/item?id=45135399) | Q2 | Rate limited |
| 57 | link | thin | [MacRumors disk speeds](https://forums.macrumors.com/threads/disk-speed-testing-on-apple-silicon-amorphousdiskmark-blackmagic-etc-merged.2378298/page-3) | Q2 | Figures are in images |
| 58 | code | read | [zoekt indexfile_unix.go](https://github.com/sourcegraph/zoekt/blob/5405482efa8700113962a0ea3a9522956478c5c6/index/indexfile_unix.go) | Q1,Q4 | Shared read-only map; each read is bounds-checked |
| 59 | code | read | [zoekt toc.go](https://github.com/sourcegraph/zoekt/blob/5405482efa8700113962a0ea3a9522956478c5c6/index/toc.go) | Q1,Q4 | Format and feature versions with read/write minimums |
| 60 | code | read | [zoekt read.go](https://github.com/sourcegraph/zoekt/blob/5405482efa8700113962a0ea3a9522956478c5c6/index/read.go) | Q4 | Cheap length checks at open; comment says not exhaustive |
| 61 | code | read | [zoekt watcher.go](https://github.com/sourcegraph/zoekt/blob/5405482efa8700113962a0ea3a9522956478c5c6/search/watcher.go) | Q5 | Version parsed from file name; swap detected by file identity |
| 62 | code | read | [zoekt builder.go](https://github.com/sourcegraph/zoekt/blob/5405482efa8700113962a0ea3a9522956478c5c6/index/builder.go) | Q4 | Temp file then rename; no sync seen in writeShard |
| 63 | code | read | [tantivy footer.rs](https://github.com/quickwit-oss/tantivy/blob/c945bc11bdc5784e73a7f00a4d1f7516b4e2c116/src/directory/footer.rs) | Q4 | Footer has magic, version, CRC; open checks magic and version |
| 64 | code | read | [tantivy mmap_directory/mod.rs](https://github.com/quickwit-oss/tantivy/blob/c945bc11bdc5784e73a7f00a4d1f7516b4e2c116/src/directory/mmap_directory/mod.rs) | Q4 | atomic_write: same-folder temp, sync, rename |
| 65 | code | read | [livegrep dump_load.cc](https://github.com/livegrep/livegrep/blob/4ad96abb764f8de526e5103847e4f35d2bc0a4d2/src/dump_load.cc) | Q1 | Maps the file but still loads file lists and builds trees |
| 66 | code | read | [livegrep dump_load.h](https://github.com/livegrep/livegrep/blob/4ad96abb764f8de526e5103847e4f35d2bc0a4d2/src/dump_load.h) | Q1 | Packed header of section offsets and counts |
| 67 | code | read | [memmap2 lib.rs](https://github.com/RazrFalcon/memmap2-rs/blob/c5b70be5cf437f723a992ea5aabfc5b8bdc0c849/src/lib.rs) | Q4 | Mapping is unsafe if the file changes; truncation gives SIGBUS |
| 68 | code | read | [fst raw/mod.rs](https://github.com/BurntSushi/fst/blob/5907b4739793b3d5d7061eaa3f85274e09769d6a/src/raw/mod.rs) | Q1,Q4 | Open does no copy or checksum; verify() is separate |
| 69 | code | read | [codesearch read.go](https://github.com/google/codesearch/blob/74a12a911a79b901d1158c48d011b2da1b090fc9/index/read.go) | Q1,Q4 | Trailer holds offsets; slices bounds-checked; 256-byte posting blocks |
| 70 | code | read | [git midx.c](https://github.com/git/git/blob/b8df996a24bc06948c56486b388fbc1434fcb18b/midx.c) | Q4 | Size, magic, version at open; full hash only in verify |
| 71 | code | read | [git read-cache.c](https://github.com/git/git/blob/b8df996a24bc06948c56486b388fbc1434fcb18b/read-cache.c) | Q4 | Index hash check can be off by flag |
| 72 | code | read | [SQLite os_unix.c](https://github.com/sqlite/sqlite/blob/59a3e7b62630ef5a8e5b5e90f3cdb23c0895ba0d/src/os_unix.c) | Q4 | Falls back to ordinary reads if mmap fails |
| 73 | code | read | [llama-mmap.cpp](https://github.com/ggml-org/llama.cpp/blob/4a1463166047b40dcb533ef91d66d15a485e9f75/src/llama-mmap.cpp) | Q2 | WILLNEED on wanted ranges, RANDOM on lazy ones |
| 74 | code | read | [LMDB mdb.c](https://github.com/LMDB/lmdb/blob/ba47717cc87753f86f24135c17bfaaa82d5daf53/libraries/liblmdb/mdb.c) | Q4 | Two header pages; newest transaction number wins |
| 75 | code | read | [XNU vm_object.c](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/osfmk/vm/vm_object.c) | Q2 | SSD read-ahead starts at 32 KB/2, one 16 KB page, grows with use, max 1 MB/8 |
| 76 | code | read | [XNU vm_map.c](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/osfmk/vm/vm_map.c) | Q2 | WILLNEED loops page by page in the calling thread |
| 77 | code | read | [XNU vm_fault.c](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/osfmk/vm/vm_fault.c) | Q2 | Pre-fault runs the ordinary fault path if page is unmapped |
| 78 | code | read | [XNU kern_mman.c](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/kern/kern_mman.c) | Q2 | madvise mapping; WILLNEED supported |
| 79 | code | read | [XNU ux_exception.c](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/uxkern/ux_exception.c) | Q4 | Bad access other than invalid address becomes SIGBUS |
| 80 | code | read | [XNU memory_object_types.h](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/osfmk/mach/memory_object_types.h) | Q2 | Largest single transfer 1 MB |
| 81 | code | read | [rkyv api/checked.rs](https://github.com/rkyv/rkyv/blob/d963abc24301a571605a9bafd963dfed72187fd7/rkyv/src/api/checked.rs) | Q1,Q4 | Safe access runs check_bytes first |
| 82 | code | read | [rust std unix fs (master, not pinned)](https://github.com/rust-lang/rust/blob/master/library/std/src/sys/fs/unix.rs) | Q4 | sync_all and sync_data use F_FULLFSYNC on Apple |
| 83 | code | read | [tgrep reader.rs](https://github.com/microsoft/tgrep/blob/c29abaed8b4db560db7642f06156e996034defff/tgrep-core/src/reader.rs) | Q1,Q4 | Maps two files, but decodes all file names at open |

Findhound's own files, read but not counted: src/store.rs, src/main.rs, src/palette.rs, src/live.rs, src/missing.rs, store.py (schema and change).
