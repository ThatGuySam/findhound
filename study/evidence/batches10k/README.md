# SQLite batching at 10,000 records

Tiki job q33113 ran four alternating blocks from experiment/engine-batches
at 342c1a70db15f407aa86e41c088c23e53a3c8d44 using the original scanner
sources from 4d607632311c7a083bd293fcc78fed75bdc1c01f. Each block has
6,250 Claude and 1,250 Codex files. Both scanners see the same three edits.
The remaining 2,500 Files records do not enter the transcript scanners.

    python3 -B study/batches.py 10000 4 batches10k

| Pass | Original median ms | Batched median ms | Paired time ratio range | Commits |
|---|---:|---:|---:|---:|
| Audit full | 140,404.07 | 2,276.38 | 49.99–73.43 | 6,250 → 98 |
| Trace full | 40,170.24 | 2,347.07 | 14.53–41.62 | 7,500 → 118 |
| Audit unchanged | 210.63 | 209.92 | 0.99–1.02 | 0 → 0 |
| Trace unchanged | 75.26 | 78.20 | 0.90–1.04 | 0 → 0 |
| Audit three edits | 258.22 | 231.28 | 1.08–1.14 | 3 → 1 |
| Trace three edits | 165.57 | 157.40 | 1.05–1.16 | 3 → 1 |

Ratios divide original by batched wall time in the same block. No
block met the idle screen. Full original audit time fell from 169.6 s
to 112.2 s across blocks. Full original trace time ranged from 33.7 s
to 102.5 s. Contention and swapping limit the speedup estimate.
Median writes fell from 1,920,278,528 to 33,824,768 bytes on audit
and 937,969,664 to 31,653,888 on traces. Median combined CPU time
fell from 10.31 to 0.85 s and 5.60 to 1.73 s respectively. The full
scan improvement carries over from [1k](../batches1). Benefits were
smaller for three edits. Unchanged trace time rose 3.9% in the median.

Every one of the 24 paired checks compared either all review rows or
all runs, steps and FTS positions. No difference was reported. Reader
visibility and retry granularity change with batching. See [1k tests](../batches1)
for limits and injected failures. The driver counts commits via the
same SQLite trace callback in both variants. It records parent peak RSS
cumulatively. OS write bytes are not the database size.
