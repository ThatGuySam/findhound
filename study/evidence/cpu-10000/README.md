# CPU attribution with 10,000 records

Job q33023 ran `bash study/profile-residency.sh 10000 30` at the
revision in source.txt. The 500 Hz profiles include startup and replies,
excluding the audit subprocess. Only the first 1,000 transcripts have
trace and review coverage. The profiled runs include an initial pass
and 29 repeated passes. Treat all timings as instrumented observations
under load. The session clock bug described in the [pilot](../pilot-1000/README.md)
also invalidates wall_ns and other_busy_cores in this sessions.csv.

* [Saved index flamegraph](saved.svg) and [stacks](saved.folded).
  156 of 419 samples include finder::traces::runs.
* [Loaded catalog flamegraph](loaded.svg) and [stacks](loaded.folded).
  163 of 908 samples include finder::traces::runs. 383 include
  finder::Index followed by places in a symbolized stack.

Counts are inclusive. Sample counts can overlap. Inspect symbol names
with care because optimized code can merge functions. Raw profiler
mappings stay local. The separate [trace timings](../traceStages1/README.md)
include the full transcript workload.

## SQLite 3.54.1

After timing, the same bundled SQLite library drained the SELECTs in
[the baseline plans](../../empty-plans.csv) on the populated databases.
The first-quarter worker probe returned 2,750 rows but still incurred
10,999 full-scan steps and 1,003 sort operations. The trace runs probe
incurred 999 full-scan steps and a sort. The FTS lookup returned 20
step rows with zero full-scan steps and zero sorts. These are VM
counters, not disk reads. The refresh statement used an index but
returned all 10,000 rows from that snapshot.

The changes probe used max(n)-3 and returned two rows. The update
trigger issues two sequence numbers per update, so this diagnostic
missed one identity. It does not control the saved index or actual
refresh. Commit 85cdd5e uses the fourth newest row as the lower bound
and asserts a count of three in future probes.

q33027 verified all 1,116 ordered replies using
`python3 -B study/check_residency.py local/study/cpu-10000 10000 30 --profile`.
This covers both storage modes, the eviction pass and all profiled rounds.
