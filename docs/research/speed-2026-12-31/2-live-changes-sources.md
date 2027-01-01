# Sources: live changes

Read December 31, 2026. Code is the default branch that day, because commit lookups were unavailable. Web pages came through a fetch tool that returned short quotations with some paraphrase. A page counts as read only where it returned relevant quotations; paraphrase alone is marked thin.

| # | Kind | Status | Source | Question | What it gave |
| --- | --- | --- | --- | --- | --- |
| 1 | link | read | [Using the FSEvents framework](https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/UsingtheFSEventsFramework/UsingtheFSEventsFramework.html) | Detect | Dropped or coalesced events mean rescanning; history replay needs a UUID and event ID check |
| 2 | link | read | [FSEvents technology overview](https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/TechnologyOverview/TechnologyOverview.html) | Detect | Built for passive monitoring of trees; Apple points to kqueue for single files |
| 3 | link | read | [Kernel queues guide](https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/KernelQueues/KernelQueues.html) | Detect | One open descriptor per watched file |
| 4 | link | read | [FSEvents security](https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/FileSystemEventSecurity/FileSystemEventSecurity.html) | Detect | Only root is guaranteed all events; a volume can disable the log |
| 5 | link | read | [Watchman config docs](https://github.com/facebook/watchman/blob/main/website/docs/config.md) | Detect | Default latency 10 ms; journal resync off since December 2021 over possible correctness issues |
| 6 | link | read | [Watchman troubleshooting](https://github.com/facebook/watchman/blob/main/website/docs/troubleshooting.md) | Detect | Overflow leads to a full recrawl; limits cannot be tuned directly on macOS |
| 7 | link | read | [Watchman clockspec](https://github.com/facebook/watchman/blob/main/website/docs/clockspec.md) | Sync | Change clocks avoid the races that timestamps have |
| 8 | link | read | [tgrep README](https://github.com/microsoft/tgrep/blob/main/README.md) | Overlay | Mapped index plus live overlay; saves at 5,000 mutations; queue overflow triggers reconciliation |
| 9 | link | read | [Tantivy architecture](https://github.com/quickwit-oss/tantivy/blob/main/ARCHITECTURE.md) | Overlay | Immutable segments, alive bitsets, searchers pinned to a snapshot |
| 10 | link | read | [Minisketch README](https://github.com/bitcoin-core/minisketch/blob/master/README.md) | Sync | Sketch size follows the difference, not the set size |
| 11 | link | read | [cr-sqlite README](https://github.com/vlcn-io/cr-sqlite/blob/main/README.md) | Sync | Multi-writer merge; inserts 2.5x slower; changes queried by db_version |
| 12 | link | read | [Negentropy README](https://github.com/hoytech/negentropy/blob/master/README.md) | Sync | Range fingerprints; an update is a delete plus an insert |
| 13 | link | read | [DERP README](https://github.com/tailscale/tailscale/blob/main/derp/README.md) | Remote | Relay is the fallback when a direct path fails |
| 14 | link | read | [SQLite pragmas](https://www.sqlite.org/pragma.html) | Detect | data_version changes when another connection commits; compare on one connection only |
| 15 | link | read | [sqlite3_rsync](https://www.sqlite.org/rsync.html) | Sync | 500 MB database syncs in about 20 KB when similar; copies a whole database |
| 16 | link | read | [SQLite WAL](https://www.sqlite.org/wal.html) | Detect | WAL is overwritten from the start, not truncated, so size is no signal |
| 17 | link | read | [SQLite WAL format](https://www.sqlite.org/walformat.html) | Detect | iChange counter goes up with each transaction |
| 18 | link | read | [SQLite session extension](https://www.sqlite.org/sessionintro.html) | Sync | Records only changes made through its own connection setup; needs primary keys |
| 19 | link | read | [Visualizing Lucene merges, 2011](https://blog.mikemccandless.com/2011/02/visualizing-lucenes-segment-merges.html) | Overlay | Merging cost 13 to 14 times the index size in a hard live-update case |
| 20 | link | thin | [Lucene near-real-time search, 2011](https://blog.mikemccandless.com/2011/06/lucenes-near-real-time-search-is-fast.html) | Overlay | Paraphrase only: mean reopen 57 ms once a second |
| 21 | link | read | [Scry](https://web.stanford.edu/~kaicui/projects/scry) | Overlay | Fixed index plus in-memory modified files; reports 0.116 ms save to searchable |
| 22 | link | read | [Everything FAQ](https://www.voidtools.com/faq/) | Detect | USN journal means no missed changes while closed |
| 23 | link | read | [plocate](https://plocate.sesse.net/) | Overlay | Trigram postings; the page has nothing on incremental update |
| 24 | link | read | [Range-based set reconciliation](https://logperiodic.com/rbsr.html) | Sync | About 3 round trips for a million items (their estimate) |
| 25 | link | read | [notify issue 147](https://github.com/notify-rs/notify/issues/147) | Detect | No FSEvents event until the file descriptor closes |
| 26 | link | thin | [Honker on Hacker News](https://brianlovin.com/hn/47963316) | Detect | Mostly paraphrase: 1 ms data_version polling, criticised for battery |
| 27 | link | thin | [Apple filesystem-dev, May 2016](https://lists.apple.com/archives/filesystem-dev/2016/May/msg00006.html) | Detect | Paraphrase: NOTE_WRITE may be late for unflushed or memory-mapped writes |
| 28 | link | read | [Apple filesystem-dev, December 2012](https://lists.apple.com/archives/filesystem-dev/2012/Dec/msg00001.html) | Detect | Suggests EVFILT_VNODE when each flush matters |
| 29 | link | read | [SQLite forum: observing operations](https://sqlite.org/forum/forumpost/f9af7ad0fa?t=h&hist) | Detect | Practitioner pairs data_version with a directory watch |
| 30 | link | read | [SQLite forum: cross-process notification](https://sqlite.org/forum/info/d2586c18e7197c39c9a9ce7c6c411507c3d1e786a2c4889f996605b236fec1b7?t=c) | Detect | Update hooks work only inside the writing process |
| 31 | link | read | [Tailscale forum: high round trip](https://forum.tailscale.com/t/high-round-trip-and-jitter-direct-vs-tunnel/141) | Remote | Relayed tunnel 65 ms average against 14 ms direct |
| 32 | link | read | [Tailscale connection types](https://tailscale.com/docs/reference/connection-types) | Remote | Direct is usually the fastest |
| 33 | link | read | [Tailscale performance](https://tailscale.com/docs/reference/best-practices/performance.md) | Remote | Direct nearly always lowers latency |
| 34 | link | read | [Tailscale poor performance](https://tailscale.com/docs/reference/troubleshooting/poor-performance-tailnet) | Remote | tailscale status and ping show the path in use |
| 35 | link | read | [Tailscale more throughput](https://tailscale.com/blog/more-throughput) | Remote | Vendor test: 0.126 ms average ping in one AWS zone, 7 to 13 Gb/s |
| 36 | link | read | [voidtools on journals](https://voidtools.com/forum/viewtopic.php?p=51144) | Detect | Default journal holds about a day; after that it reindexes |
| 37 | link | read | [voidtools on speed](https://voidtools.com/forum/viewtopic.php?p=50915) | Detect | Reads the file table once, then follows the journal |
| 38 | link | read | [Apple energy: timers](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/Timers.html) | Battery | Use dispatch sources or FSEvents in place of polling timers |
| 39 | link | read | [Apple energy: concepts](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/FundamentalConcepts.html) | Battery | Every wake has a fixed cost; batch work |
| 40 | link | read | [GitHub code search](https://github.blog/engineering/architecture-optimization/the-technology-behind-githubs-new-code-search/) | Overlay | Delta indexing halves ingest; compaction handles deletions |
| 41 | link | read | [Apple forum 757382](https://developer.apple.com/forums/thread/757382) | Detect | Apple engineer: FSEvents is deliberately not as soon as it happens |
| 42 | link | read | [Apple forum 849819](https://developer.apple.com/forums/thread/849819) | Detect | fseventsd runaway memory, probes over 8 s, macOS 15 to 27; Apple agrees there are bugs |
| 43 | link | read | [Codex issue 28224](https://github.com/openai/codex/issues/28224) | Detect | 36,211 log rows in 15 s; do not watch logs_2.sqlite |
| 44 | link | thin | [AI CLI disk writes](https://dev.classmethod.jp/en/articles/ai-coding-cli-ssd-write-issues-investigation/) | Detect | Folder sizes only, no write rates |
| 45 | link | read | [File watcher trust](https://dev.to/catdad/what-happens-when-you-can-no-longer-trust-your-file-watcher-15d8) | Detect | A macOS watcher build kept failing |
| 46 | link | read | [Spotlight indexing, August 2025](https://eclecticlight.co/2025/08/04/a-deeper-dive-into-spotlight-indexing-and-local-search/) | Overlay | Finished about 6.7 s after file creation, one test |
| 47 | link | thin | [Spotlight indexing, October 2026](https://eclecticlight.co/2026/10/20/how-spotlight-indexes-in-golden-gate/) | Overlay | Paraphrased log times, similar total |
| 48 | link | read | [Misclicking live search](https://website-3.pages.dev/posts/misclicking-live-search) | Adopt | Slow results should not reorder fast ones |
| 49 | link | read | [GNOME Shell issue 104](https://gitlab.gnome.org/GNOME/gnome-shell/-/issues/104) | Adopt | Late results on top cause wrong selections |
| 50 | link | read | [Firefox bug 1391293](https://bugzilla.mozilla.org/show_bug.cgi?id=1391293) | Adopt | Keep old results until the new set is ready |
| 51 | link | thin | [Changing results during use](https://www.microsoft.com/en-us/research/?p=215223) | Adopt | Abstract: changes above the first click hurt |
| 52 | link | read | [Syncthing protocol](https://docs.syncthing.net/specs/bep-v1) | Sync | Index ID plus max sequence selects a delta |
| 53 | link | read | [Elasticsearch consistent scoring](https://www.elastic.co/guide/en/elasticsearch/reference/8.19/consistent-scoring.html) | Ranking | Deleted documents still affect statistics and scores |
| 54 | link | read | [Elasticsearch near real time](https://www.elastic.co/guide/en/elasticsearch/reference/8.19/near-real-time.html) | Overlay | New segment is searchable before it is flushed to disk |
| 55 | link | read | [FSEvents and volume journals, 2017](https://eclecticlight.co/2017/09/12/watching-macos-file-systems-fsevents-and-volume-journals/) | Detect | History can be lost on bad unmounts; FAT32 and EXFAT unreliable |
| 56 | link | read | [Using CRDTs in the wild](https://jlongster.com/using-crdts-in-the-wild) | Sync | Append-only messages with a Merkle check; the log keeps growing |
| 57 | link | read | [Restic chunking, 2015](https://restic.net/blog/2015-09-12/restic-foundation1-cdc/) | Sync | Only changed chunks are saved; example pieces near 1 MiB |
| 58 | link | thin | [rsync technical report](https://rsync.samba.org/tech_report/node2.html) | Sync | One sentence quoted |
| 59 | link | thin | [Range reconciliation paper](https://arxiv.org/abs/2212.13567) | Sync | Abstract only |
| 60 | link | thin | [SQLSync on Hacker News](https://news.ycombinator.com/item?id=38489307) | Sync | Off the exact question |
| 61 | link | thin | [macOS watching on Hacker News](https://hn.svelte.dev/item/47508710) | Detect | Comments: FSEvents wide, kqueue narrow |
| 62 | link | thin | [Bazel NoDefer change](https://bazel.googlesource.com/bazel/+/2988e10c32eeff702139b1776178aff283ebfe51) | Detect | Commit title only |
| 63 | link | duplicate | [Git FSMonitor patch mail](https://lore.kernel.org/6f1e3acc-c223-9e27-0aa4-328f4a0ed452@jeffhostetler.com/) | Detect | Same text as the Git source file |
| 64 | link | off-topic | [Dart issue 61551](https://github.com/dart-lang/sdk/issues/61551) | Detect | A pipe bug, not FSEvents |
| 65 | link | blocked | [FSEventStreamCreate reference](https://developer.apple.com/documentation/coreservices/1443980-fseventstreamcreate) | Detect | Needs JavaScript |
| 66 | link | blocked | [Watchexec FSEvents page](https://watchexec.github.io/docs/macos-fsevents.html) | Detect | Withdrawn |
| 67 | code | read | [xnu: vfs_vnops.c](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/vfs/vfs_vnops.c) | Detect | vn_close raises FSE_CONTENT_MODIFIED only if the file was written |
| 68 | code | read | [xnu: kpi_vfs.c](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/vfs/kpi_vfs.c) | Detect | VNOP_WRITE posts NOTE_WRITE after each success |
| 69 | code | read | [xnu: vfs_fsevents.c](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/vfs/vfs_fsevents.c) | Detect | Same event, file and process within 1 s is dropped; 4,096 event default |
| 70 | code | read | [watchman: fsevents.cpp](https://github.com/facebook/watchman/blob/main/watchman/watcher/fsevents.cpp) | Detect | NoDefer, 10 ms latency, UUID check before replay |
| 71 | code | read | [watchman: kqueue_and_fsevents.cpp](https://github.com/facebook/watchman/blob/main/watchman/watcher/kqueue_and_fsevents.cpp) | Detect | kqueue at the root, FSEvents below |
| 72 | code | read | [git: fsm-listen-darwin.c](https://github.com/git/git/blob/master/compat/fsmonitor/fsm-listen-darwin.c) | Detect | 1 ms latency; 100 ms dropped events in its 100,000-file test |
| 73 | code | read | [libuv: fsevents.c](https://github.com/libuv/libuv/blob/v1.x/src/unix/fsevents.c) | Detect | 50 ms latency; does not replay history |
| 74 | code | read | [tgrep: live.rs](https://github.com/microsoft/tgrep/blob/main/tgrep-core/src/live.rs) | Overlay | Upsert removes the old entry; deletions are a path set |
| 75 | code | read | [tgrep: hybrid.rs](https://github.com/microsoft/tgrep/blob/main/tgrep-core/src/hybrid.rs) | Overlay | Filters overridden base entries, then adds live ones; reader swapped by Arc |
| 76 | code | read | [tantivy: log_merge_policy.rs](https://github.com/quickwit-oss/tantivy/blob/main/src/indexer/log_merge_policy.rs) | Overlay | Merges at 8 segments; deletions ignored by default |
| 77 | code | read | [tantivy: bm25.rs](https://github.com/quickwit-oss/tantivy/blob/main/src/query/bm25.rs) | Ranking | Scores depend on collection totals, unlike Findhound |
| 78 | code | read | [lucene: SearcherManager.java](https://github.com/apache/lucene/blob/main/lucene/core/src/java/org/apache/lucene/search/SearcherManager.java) | Adopt | Refresh in the background, not in the query |
| 79 | code | read | [lucene: ControlledRealTimeReopenThread.java](https://github.com/apache/lucene/blob/main/lucene/core/src/java/org/apache/lucene/search/ControlledRealTimeReopenThread.java) | Adopt | A search can wait for a specific generation |
| 80 | code | read | [lucene: PendingDeletes.java](https://github.com/apache/lucene/blob/main/lucene/core/src/java/org/apache/lucene/index/PendingDeletes.java) | Overlay | Copy-on-write deletion bits keep old readers valid |
| 81 | code | read | [sqlite: wal.c](https://github.com/sqlite/sqlite/blob/master/src/wal.c) | Detect | Change check compares a shared-memory header, no page reads |
| 82 | code | read | [sqlite: sqlite3_rsync.c](https://github.com/sqlite/sqlite/blob/master/tool/sqlite3_rsync.c) | Sync | --continuous wakes on kqueue for the WAL and sends changed pages |
| 83 | code | read | [codex: recorder.rs](https://github.com/openai/codex/blob/main/codex-rs/rollout/src/recorder.rs) | Detect | Writer keeps the file open and flushes every line |
| 84 | code | read | [vector: mod.rs](https://github.com/vectordotdev/vector/blob/master/lib/file-source/src/file_watcher/mod.rs) | Tail | Tracks device, inode and offset; resumes from a checkpoint |
| 85 | code | read | [coreutils: tail.c](https://github.com/coreutils/coreutils/blob/master/src/tail.c) | Tail | Restarts when size falls below the read position; calls it a heuristic |
| 86 | code | read | [syncthing: indexhandler.go](https://github.com/syncthing/syncthing/blob/main/lib/model/indexhandler.go) | Sync | Delta if index IDs match, full copy otherwise |
| 87 | code | read | [fsearch: fsearch_database_index_store.c](https://github.com/cboxdoerfer/fsearch/blob/master/src/fsearch_database_index_store.c) | Overlay | Applies a change to every sorted list and open result view |
| 88 | code | thin | [notify: fsevent.rs](https://github.com/notify-rs/notify/blob/main/notify/src/fsevent.rs) | Detect | Matching lines only: rescan flags |
| 89 | code | thin | [notify: lib.rs](https://github.com/notify-rs/notify/blob/main/notify-debouncer-full/src/lib.rs) | Detect | Matching lines only: 500 ms default debounce |
| 90 | code | thin | [tailscale: magicsock.go](https://github.com/tailscale/tailscale/blob/main/wgengine/magicsock/magicsock.go) | Remote | Constants only: heartbeats every 3 s, session idle after 45 s |
| 91 | code | thin | [tailscale: endpoint.go](https://github.com/tailscale/tailscale/blob/main/wgengine/magicsock/endpoint.go) | Remote | Matching lines only: heartbeats stop when idle |
| 92 | code | thin | [litestream: db.go](https://github.com/benbjohnson/litestream/blob/main/db.go) | Detect | Matching lines only: 1 s monitor, WAL salt checks |
| 93 | code | fetched | [sqlite: sqlite3session.c](https://github.com/sqlite/sqlite/blob/master/ext/session/sqlite3session.c) | Sync | Not read beyond the header |
| 94 | code | fetched | [cr-sqlite: changes_vtab.rs](https://github.com/vlcn-io/cr-sqlite/blob/main/core/rs/core/src/changes_vtab.rs) | Sync | Opening lines only |
| 95 | code | fetched | [zoekt: merge.go](https://github.com/sourcegraph/zoekt/blob/main/index/merge.go) | Overlay | Not opened |
| 96 | code | read | [Findhound: src/store.rs](https://github.com/ThatGuySam/findhound/blob/7010e61/src/store.rs) at 7010e61 | Overlay | Polls each second and rebuilds everything |
| 97 | code | read | [Findhound: src/main.rs](https://github.com/ThatGuySam/findhound/blob/7010e61/src/main.rs) at 7010e61 | Ranking | Scores per document; ties by position |
| 98 | code | read | [Findhound: src/palette.rs](https://github.com/ThatGuySam/findhound/blob/7010e61/src/palette.rs) at 7010e61 | Adopt | Keeps copies of the list on screen; new index used by the next search |
| 99 | code | read | [Findhound: src/live.rs](https://github.com/ThatGuySam/findhound/blob/7010e61/src/live.rs) at 7010e61 | Adopt | Open tabs merged at query time |
| 100 | code | read | [Findhound: src/missing.rs](https://github.com/ThatGuySam/findhound/blob/7010e61/src/missing.rs) at 7010e61 | Ranking | Marks and score penalties depend on files outside the store |
| 101 | code | read | [Findhound: store.py](https://github.com/ThatGuySam/findhound/blob/7010e61/store.py) at 7010e61 | Sync | Version rises on every change() call, even with no changed rows; updates keep the row ID |
| 102 | code | read | [Findhound: sources.py](https://github.com/ThatGuySam/findhound/blob/7010e61/sources.py) at 7010e61 | Tail | Prompts only, newest first, 6,000 characters |
| 103 | code | read | [Findhound: peer](https://github.com/ThatGuySam/findhound/blob/7010e61/peer) at 7010e61 | Sync | Sends the scanner over SSH and returns every record |
