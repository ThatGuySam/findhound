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
