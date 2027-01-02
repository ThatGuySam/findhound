# Reuse trace session rows during typing

The first 1,000-record pilot attributed 74.5% of warm engine time to
trace joining, excluding audit and round zero before edits. Test the
cost of retaining a single read connection and ordered session rows per
typing thread. Check database identity, mode and ownership on each
eligible request. Read data_version inside a transaction and refresh on
change. Always compute matches, filters and snippets afresh. The timer
must finish before another request can reuse that connection.

Compare against cd0f884 in the study checkout. Run the release tests
in a disposable home first. Then run the paired harness there with

    bash study/baseline.sh 1000 cache1 2 6 3 base=target/release/finder rows=../findhound-engine-trace/target/release/finder

Check response hashes and ordered IDs before interpreting latency.
Measure retained memory, writer concurrency and fresh-process overhead.
This candidate is experimental.

## Helper links

This branch adds parent resolution to the cache at 651c8e1. Build a
temporary lookup only when the snapshot has helpers. Preserve the most
recent row for each source and UID. Retain parent links and a sorted list
of active helper row numbers. Top-level sessions no longer allocate cycle
tracking. The command path builds the same structure once per request.
This is a combined optimization, so its incremental gain includes all
three changes. Measure dense helper workloads separately before shipping.

A WAL test commits a parent edit and a full text deletion after the cached
rows are checked, before matching starts. The current query must see the
original snapshot and the next one must see both changes. Other tests
cover repeated keys, cross-source cycles, missing parents and self-links.

Build via the same isolated release test and feature build as the row
cache. In the original study tree, after both candidates pass, run

    bash study/baseline.sh 10000 links10k1 2 6 5 base=target/release/finder rows=../findhound-engine-trace/target/release/finder links=../findhound-engine-family/target/release/finder
    python3 -B study/paired_report.py local/study/links10k1 6 5
