# Exploratory run, 1,000 records

Job q33015, commit 98b4f2827cfef885afe9b9e71d3e64773cb7abf3,
rustc 1.99.1. Run with the command in study/README.md. Synthetic results
only. All 78 ordered lists per phase passed fixture checks. Host load was
high (one-minute load above four at exit). Exclude from performance claims.

The final initial-phase repetition of orichalcum spent 8,447 ns in ranking,
56,959 ns fetching documents and 7,057,008 ns in the trace join. The last
miss zznomatch spent 1,329,135 ns in the join. The initial query process
reported no physical reads. Full trace scan reported 92,352,512 bytes of
writes. Full audit scan reported 194,854,912. Investigate trace session
materialization and scan transaction frequency before tuning text scoring.
The counters include OS write traffic, not just final database sizes.

The first driver printed SQLite Row addresses for two trace plans. Omitted
those logs. The process pool also tried to remove a scratch directory after
fixture cleanup, emitting FileNotFoundError at interpreter shutdown after
verification. The driver now serializes plans as tuples and leaves temporary
pool resources in the queue-managed scratch parent.

![Warm query attribution and indexing costs](profile.svg)

Rebuild from the raw CSVs in this directory from the checkout root.

    python3 -B study/chart.py profile study/evidence/smoke1 '1,000 synthetic records   /   Exploratory run under load   /   Original Rust engine and Python scanners'

The chart sums elapsed nanoseconds per stage across queries. Its
percentages describe the share of elapsed engine time over this workload.
The 50 observations per phase include two passes over 25 distinct inputs.
CPU counters include only children already reaped at each boundary.
They can miss work in a persistent subprocess. Run transaction comparisons
before assigning a specific cause to the difference between elapsed and CPU time.

## Sensitivity check

Tiki job q33077, python3 -B study/check_oracle.py, passed on the stored
78 initial and 78 post-edit lists. It rejected a separate consistent
ordering or membership error on every one of the 26 queries, plus four
damaged responses covering trace context, excluded content, prompt
priority and audit excerpts. For the three larger sizes the job checked
only that the expected lists were defined and within the result limit.
Those checks do not certify engine output at scale.
