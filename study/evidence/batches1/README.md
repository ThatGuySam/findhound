# Fewer SQLite commits during indexing

Run q33060 in experiment/engine-batches at 0a16392090cfc032e1efbd76e96239658f6c489d.
The driver loads the original scanners from 4d607632311c7a083bd293fcc78fed75bdc1c01f.

    python3 -B study/batches.py 1000 4 batches1

Each block used 1,000 synthetic documents including 625 Claude and 125
Codex transcripts. Each engine ran first twice. The table reports medians
across four blocks. Use the individual rows in batches.csv to inspect
variation. There were no host pressure readings in this pilot.

| Pass | Original ms | Batched ms | Commits before / after | Bytes written before / after |
|---|---:|---:|---:|---:|
| Audit full | 9,902.78 | 224.59 | 625 / 10 | 191,246,336 / 3,313,664 |
| Trace full | 3,614.89 | 350.88 | 750 / 12 | 94,212,096 / 2,084,864 |
| Audit unchanged | 23.48 | 24.54 | 0 / 0 | 0 / 0 |
| Trace unchanged | 9.39 | 9.00 | 0 / 0 | 0 / 0 |
| Audit three edits | 71.63 | 49.93 | 3 / 1 | 991,232 / 319,488 |
| Trace three edits | 132.86 | 107.85 | 3 / 1 | 450,560 / 153,600 |

Full audit and trace scans were 44.1× and 10.3× faster by ratios of
medians. Unchanged audit time rose 4.5%. One batched audit refresh took
123.7 ms, worse than its paired original. The three edits were appended
again for the trace fixture, so both trace variants began with one extra
line in those three files. Compare within each row only. The 10k driver
restores files between scanners. Parent CPU excludes workers. Peak RSS
is cumulative and write_bytes measures OS traffic, not final DB size.

Every pass required equality of all sorted review rows or all runs, steps
and FTS term positions. Job q33059 passed 14 scanner tests. Job q33080
passed three further tests of rollback, visibility, retry and large
sessions and verified 156 ordered search lists in a separate run.
The candidate keeps SQLite durability settings. Readers see committed
groups of up to 64 files at once and an interruption can require replay
of a whole group. The error injection tests do not simulate a power loss.
