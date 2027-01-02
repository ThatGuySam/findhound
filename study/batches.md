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
