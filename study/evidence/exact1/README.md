# Verified trace search at 1,000 records

Tiki q33078, harness 66c9a88b22f87cf4cd0e59dc7e755ce726a394cf.
See builds.csv for the three source commits, binaries.csv for the hashes
used in the trial, and study/README.md for the verified build commands.
Base uses the original engine. Rows retains trace sessions within one
thread. Links also precomputes helper relationships.

    bash study/baseline.sh 1000 exact1 2 6 3 --verified base=local/study/certified1/base rows=local/study/certified1/rows links=local/study/certified1/links
    python3 -B study/paired_report.py local/study/exact1 6 3

The six blocks repeat three cyclic orders twice, balancing positions.
They do not balance every predecessor. All 3,780 timed responses across
both phases, including first and priming queries, passed full document
comparison after the timer stopped. The reference passed the fixture
check for 52 ordered lists per phase. The independent pilot review found
the quoted project filter matches substrings as implemented. Only 9 of
the top 80 exactly matched Orchard 2. Treat that as compatibility with
existing behavior. The amended marker appears in both catalog and trace,
so this pilot alone cannot certify separate refresh paths.

| Workload | Base p50 / p95 / p99 ms | Rows | Links |
|---|---:|---:|---:|
| Typing before edits | 2.02 / 2.76 / 2.97 | 1.11 / 1.55 / 1.69 | 1.11 / 1.45 / 1.71 |
| Typing after edits | 1.98 / 2.78 / 2.87 | 1.10 / 1.57 / 2.06 | 1.05 / 1.41 / 1.60 |

All blocks included, 108 warm typing responses per cell. Wall time
starts with the query pipe write and ends on receipt of ordered IDs.
This excludes UI, debounce and additional document verification. Only
one initial block and no post-edit block met the strict idle screen.
The combined initial p99 remained above 125 ms for all three engines.
Audit medians were 122–124 ms. Launch plus first response had medians
of 21–22 ms. Neither showed a clear improvement. Inspect latency.csv
for screened populations and speedup.csv for between-block variability.

![All six blocks](comparison-all.svg)

See also the [quiet](comparison-quiet.svg) and [strict idle](comparison-idle.svg)
subsets. The latter has no qualifying post-edit block.

The [separate mutation test](../refresh1/checks.csv) in q33112 verified
19 cases on each of the three binaries. They agreed on trace-only additions
and deletions while open, a catalog-only edit after reopening the saved
index, suppression of the changed sensitive line before and after trace
refresh, positive excerpt controls and audit stale-stamp handling. This
checks display masking. It does not establish storage-level redaction.
