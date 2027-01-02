# Audit subprocess pilot

q33131. Run python3 -B study/audit_worker.py 1000 audit1 20.
One thousand synthetic transcripts, 100 omissions. Six queries per
block include pagination, no results and a masked passage. Alternate
order per query and block. Compare the original Python entry point
with the same function in a resident child over a pipe. Both open
SQLite on every request. No query response is cached.

| Variant | Requests | p50 ms | p95 ms | p99 ms |
|---|---:|---:|---:|---:|
| Fresh Python | 120 | 135.33 | 155.39 | 188.13 |
| Resident child | 120 | 7.02 | 9.95 | 14.34 |

The resident process also took 112.87 ms to signal readiness once.
Measure through receipt of the full JSON reply. Exclude warmup and two
mutation blocks. Every response matched byte for byte including stale
stamp rejection and reappearance after refresh. The measured child
excludes Rust metadata lookup and UI work. Parent resource intervals
cannot account for CPU or memory in the still-running resident process.
An integrated implementation would need a bounded lifetime, restart
after failure, safe shutdown and invalidation on configuration changes.
