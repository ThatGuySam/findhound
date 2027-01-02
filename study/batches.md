# Transaction experiment

Pilot q33015 found high write traffic for both Python scanners. Keep
durability settings intact. Group up to 64 files per commit, flushing
trace data when the accumulated step count reaches 1,024. A single large
session stays atomic. Parsing runs outside the SQLite writer transaction.
A failure can roll back the pending group. The next scan still sees old
stamps. Existing save() callers retain one-session transaction behavior.

Run from the batches worktree using mq2. The driver alternates order and
checks all review rows, runs, steps and FTS term positions after each pass.
The trace callback counts commits in both cases. Parent CPU excludes pool
workers. Wall times include discovery and the normal worker pool.

    python3 -B study/batches.py 1000 4 batches1

Check the two scanner test modules in a disposable home, then compare the
full-trace runner against the saved 1k CSVs before recommending release.

## Reader visibility and retry

    python3 -B -m unittest -v test_scan_batches

Run in a disposable home through mq2. A second SQLite connection observes
the committed group while an injected error aborts the next group. Retry
must publish the two missing sessions. Repeat with replacements and check
the FTS hits and byte offsets after recovery. Stale review hits should
stay hidden after a failed update. A 1,025-step session must publish as
a unit even though it exceeds the target size.

This changes progress visibility. The end state after a successful scan
should be identical, but a concurrent reader may wait for as many as 64
files before seeing them. An aborted scan may need to replay the entire
last batch. The failure checks do not establish filesystem crash durability.

The initial four 1k blocks at 0a16392 applied the three-file edit once
in review and again in trace. Each scanner pair saw the same files.
For the larger experiment, restore all three originals between scanners
to hold content constant across scanner types. Collect host counters
and CPU used by reaped workers for every pass.

    python3 -B study/batches.py 10000 4 batches10k
