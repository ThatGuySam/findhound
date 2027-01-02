# Findhound engine experiments

Baseline engine at 4d607632311c7a083bd293fcc78fed75bdc1c01f. The ignored
release test measures saved catalog ranking, hydration and the trace join.
Each run generates a fresh synthetic home and removes it at exit. It leaves
ordered result identities, phase timings, SQLite plans and sizes in
`local/study/LABEL`. Peak RSS columns are cumulative high water marks.
The audit query includes the review subprocess in total time.

Run from the repository root on Tiki with a fresh alphanumeric label.

```sh
mq2 submit --class build --reserve-mb 2600 -- bash study/baseline.sh 1000 smoke1 3
```

## Progress

The harness is awaiting smoke validation. Check the log, query identities,
plans and resource counters before scaling. The initial and delta passes
open separate processes with the OS cache left alone. Neither measures a
cold disk. The three catalog updates measure publication only. Trace
updates include discovery. See method.md for the separate semantic workload.

## CPU profiles with full trace coverage

Run the profiling job separately from the latency measurements. It has its
own Cargo target, frame pointers and debug symbols. It samples the saved
index build and both search processes at 500 Hz. The audit subprocess is
omitted from Rust sampling. For the saved versus loaded comparison see
the complementary residency workload in STATUS.md. Both use flame.py.

```sh
mq2 submit --class build --reserve-mb 2600 --name findhound-trace-profile -- bash study/profile-traces.sh 10000 tracecpu1 10
```

Inspect the generated SVGs and folded stacks in local/study/tracecpu1.
Keep raw profiler files local because they contain process mappings.
File enumeration is sorted so that FTS row IDs repeat across runs.

Full-trace pilot handoff. Job q33022 runs the 10k profile after q33015.
Job q33024 independently checks the fixture and smoke results. Its local
report goes to local/study/verify-fixtures.md. These are preliminary checks.
Final independent validation must run against the eventual optimized commits.
This runner owns the full trace, semantic and fixture work. Coordinate
Rust and Blood assignments in STATUS.md before submitting either job to
avoid overlapping work with the residency experiment.

## Correctness checks

Each full-trace run checks identities, source labels, row limits, repeat
ordering, rare hits, negative filters and a query that only matches the
older snapshot. It also checks a catalog prompt against a reply-only hit,
the three edits, stale review entries, two helpers with repeated steps,
and suppression of a synthetic sensitive passage. To compare a candidate
against a verified reference across all queries, use both output directories
and the candidate round count. Run via mq2.

```sh
python3 -B study/check_results.py local/study/candidate 1000 3 local/study/smoke1
```

The semantic runner adds seven perfect matches for absent catalog keys.
It compares ordered top-12 scores against an independent selection over
unique fixture vectors, then checks the subprocess response against every
in-process repetition. quality.json records topic precision and scores.
The seven topics are coarse relevance labels for this synthetic data.
They do not estimate real-world MiniLM quality.
