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

## Interleaved full-trace comparison

Give baseline.sh the record count, a fresh label, reference repetitions,
balanced block count, warm repetitions per process and two or more
NAME=PATH arguments for binaries built with the engine-study feature.
For an A/A calibration, use the same binary twice.

```sh
mq2 submit --class build --reserve-mb 2600 --name findhound-paired-calibration -- bash study/baseline.sh 1000 paired1 2 2 3 left=target/release/finder right=target/release/finder
```

Each binary builds its own saved index over the same database before
the three edits. The runner restores that file before launching each
process, so a change to a Rust source stamp cannot force a fallback to
a different search mode. Builds run once in argument order. Treat them
as setup observations. For queries, rotate argument order by one in each
successive block. Every variant occupies every position equally often.
For two variants, six blocks cover all three first queries in both orders.

The process CSV records launch through ready, internal open, OS reads,
the engine's peak resident memory before exit, CPU including waited
children, and estimated concurrent cores used outside the child process.
The latter includes driver work and is noisy for short sessions. Cold
attempts evict only the disposable active index and SQLite files. Check
resident bytes and physical reads. The first response, one priming pass
and warm passes are identified separately in the pairs CSV. Wall time
includes pipe transfer and engine serialization through the ordered ID
response. Query I/O is the engine's process accounting. The trial fails
on a mismatch with the reference, including mismatched audit rules.
Check both initial and delta files and successful job exit before analysis.

The full-trace fixture uses five Claude Code records, one Codex record
and two file records per eight catalog entries. The two extra Claude Code
helpers have no independent catalog entries. Codex data comes from an
in-memory event generator that emits session metadata, a user question,
a reply, an irrelevant progress event and, in one session, repeated tool
calls and results. The test requires one matching conversation with the
correct step type, no match for the irrelevant event and no result when
the matching source is excluded. All session IDs are synthetic.

## Reading paired results

After the trial and correctness checks exit successfully, use the same
block and repetition counts, for example

    python3 -B study/paired_report.py local/study/cache1 6 3

The report verifies session order, query coverage and full response
checks. It keeps all blocks in one population. A second population
requires every variant in a block to have estimated outside use of at
most one core, with 0.1 core tolerance below zero for tick rounding.
This is a noise screen, insufficient to certify idle hardware. Empty
populations produce no rows. Inspect process counters separately.

The six prefixes from c through calendar form the typing workload.
Search includes every warm request except the separate audit process.
All includes that process. A query row covers a single exact input.
Use the reciprocal of mean wall latency for serial query throughput,
excluding driver pauses. The engine timer ends before serialization.
Launch counts process creation through index readiness. Launch plus
first sums that interval and first response time, excluding driver
instrumentation between them. Check resident bytes and storage reads
before describing any first query as cold.

Percentiles use nearest rank with at least 20 observations for p95 and
100 for p99. The median uses the midpoint for even samples. Each ratio
divides baseline total time by candidate total time on the same block.
Report the median and range across blocks. Repeated keystrokes inside
one process are correlated. Avoid interpreting them as independent trials.

## Physical files and exclusions

    python3 -B study/file_scan.py 1000 files1k

Run through mq2. Each size uses an independent, temporary tree and a
fresh home. Unlike the three catalog inserts in run.py, this times a
fresh sources.py process walking the full directory set, the pipe and
store.ingest publication together. All four scans follow generation,
with no OS cache eviction. The first starts with an empty catalog. Two
text files and one source file change after the unchanged pass. The
final pass repeats the edited state. Check the triggered change count
and every stored path, link, title, timestamp and body outside timing.
The extra entries test ignored trees, a secondary worktree, a symlink,
a configured exclusion, sensitive filenames and an oversized text file.
The digest excludes the disposable root prefix. Disk size includes
SQLite sidecars. This measures Files alone, separate from JSONL traces.

Render a paired comparison only after checking the run and calculating
latency.csv. The first variant is the reference. Use quiet in place of
all for the noise-screened population when it contains both phases.

    python3 -B study/chart.py all local/study/cache1 '1,000 synthetic records / six paired blocks'

The separate baseline attribution chart and raw data are in
[evidence/smoke1](evidence/smoke1/README.md).

### Oracle sensitivity

Run `python3 -B study/check_oracle.py` via mq2. It verifies all ordered
pilot results, then consistently reverses or changes the expected hits
for one query at a time in a scratch copy. Each altered run must fail.
For the four specified corpus sizes, short matching conversations fill
the 80 slots before file and long-transcript matches are needed. Fixed
dates give these conversations equal age bonuses. The fixture therefore
determines the exact order for all common prefixes and phrase queries.

Full responses are verified in a separate pass. The comparison rejects
blank excerpts on the trace-only targets even if both variants lost
them. Timed replies carry IDs and audit rules only. This cannot detect
a transient excerpt loss confined to a timed request.

### Validating every timed answer

For stronger checks use these commands in the study checkout through
mq2. The build uses separate temporary source directories and shares
dependency artifacts. Only the feature-gated study protocol is patched.
The baseline checkout supplies review.py for every variant. Keep the
build manifest, compiler version, patch hash and binaries.csv together.

    bash study/verified_build.sh certified1 base=cd0f884 rows=651c8e1 links=6bdaf09
    bash study/baseline.sh 1000 exact1 2 6 3 --verified base=local/study/certified1/base rows=local/study/certified1/rows links=local/study/certified1/links
    python3 -B study/paired_report.py local/study/exact1 6 3

The driver records wall time and I/O at the same ID endpoint, then
requests the full ordered documents from that exact invocation. The
engine waits for the request before serializing. Compare verified_sha256
with the reference and the separate replay. Verification adds CPU,
peak memory, cache activity and time between requests. Keep these runs
separate from ordinary ID-only sessions and their throughput estimates.

### Reusable large fixtures

The checkpoint smoke command builds a synthetic seed, replays the edits
twice in separate processes, checks both against the committed pilot and
disposes of the fixture. Run through mq2.

    bash study/checkpoint-smoke.sh seed1

For large runs, use the following sequence as separate queue jobs with
success dependencies. Finish only after all comparisons on that seed.
Supply the desired paired binary arguments to baseline.sh as above.

    python3 -B study/checkpoint.py 100000 seed100k prepare
    python3 -B study/checkpoint.py 100000 seed100k trace
    python3 -B study/checkpoint.py 100000 seed100k audit
    STUDY_SEED=seed100k bash study/baseline.sh 100000 original100k 2
    python3 -B study/checkpoint.py 100000 seed100k finish original100k

The seed lives in a unique, private directory under Tiki's disk-backed
agent scratch root. The ignored fixture.json identifies it. Never publish
that file. Each stage requires matching source hashes and earlier completion
markers. The trial clones the database directory, keeping the original
paths for the synthetic JSONL files because the audit stamp includes
their inode. An exclusive lock protects those files. Only three known
appends are reversed, after checking the original bytes and file identity.
Each replay gets its own output label and CSVs. Stage timers exclude cloning
and restoration. Report the full scans separately from subsequent queries.
A failed query can use a fresh trial label. Inspect any interrupted stage
before retrying. Keep enough disk for both the seed and the trial.
