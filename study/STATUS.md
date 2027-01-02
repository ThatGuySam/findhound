# Engine experiment

Base 4d607632311c7a083bd293fcc78fed75bdc1c01f on experiment/engine-study.
Independent baseline source review queued as q33005. Synthetic fixtures only.
Next run the instrumented production engine at 1k and 10k, inspect plans,
stage costs and disk traffic before selecting the matched Rust and Blood kernels.
No merge or installation. Keep bulky disposable output under ignored local/study.

The concurrent saved-index pilot at 116d631 covers full trace discovery and
the first three updates. The complementary residency experiment compares
that index after three edits with a full in-memory load. It times a parent
writing one query through a pipe until the ordered ID response, and times
the engine alone. The pilot limits traces and reviews to 1,000 transcripts.
It requests eviction of disposable DB and index pages only. Check cache.csv
for residual pages and launch read_bytes before claiming a disk-cold sample.
No eviction of executable, library or OS caches. Do not combine these two
fixtures in a single speed ratio.

    export PATH="$HOME/.cargo/bin:$PATH"
    cargo build --release --locked --offline --features engine-study -j2
    python3 -B study/residency.py 1000 3

Use mq2 for both commands. Outputs under local/study/pilot-1000.

The shared renderer is study/flame.py (the implementation from
alternate-renderer.py). Leave it in place for both runners. This session
owns residency.py and profile-residency.sh. The other session owns run.py,
profile-traces.sh, semantic.py and the full trace corpus. Keep those files separate.

    mq2 submit --class build --reserve-mb 2600 --name findhound-resident-cpu -- bash study/profile-residency.sh 10000 30

The profile process omits audit:claude because review.py is a separate
process. Profile samples include opening the index and producing the JSON
reply. Keep .prof files local and compare timings only in unprofiled runs.

Check every residency answer with a separate fixture oracle. Run via mq2.

    python3 -B study/check_residency.py local/study/pilot-1000 1000 3
    python3 -B study/check_residency.py local/study/cpu-10000 10000 30 --profile

This checks the first ordered identity lists and every repetition's digest
in both modes. A successful unprofiled check writes steady.csv. It excludes
the first round and separates audit subprocess time. Serial throughput is
the reciprocal of average latency, excluding driver think time. Tail cells
stay blank when a tail would contain less than one observation.
The oracle is specific to this corpus and does not replace independent QA.

## Fresh CLI processes

Run after the residency oracle passes, with an even number of rounds.

    python3 -B study/residency.py 1000 2 --startup

Each query invokes the production search command with source and uid
fields, including saved-index integrity checks and any fallback. The
saved_allowed column records permission to use the saved index. It does
not prove a cache hit. The audit preset bypasses ranking in either mode.
Both calls start new processes. Only the first requests file eviction.
Read resident_before and read_bytes to distinguish actual storage reads
from cache hits. The repeated process can still incur misses. In startup.csv,
data-evicted-with-reads requires zero resident data pages immediately
before the launch and positive process read_bytes. Repeat-no-reads
requires at least one resident page and zero process read_bytes. Keep
unclassified observations separate. These counters cannot identify the
file responsible for a physical read. Other busy cores is quantized at
the host tick rate and unreliable for launches shorter than a few ticks. The file
set covers database and index files, excluding transcripts, libraries and
executables. The parent verifies every ordered result before writing a row.
CPU and peak RSS come from wait4, with I/O read before reaping the child.
Profile and residency timings use different endpoints and deadlines.
Keep fresh process timings separate from warm keystroke latency.

## Blood interoperability

This session owns study/boundary, a toolchain and calling-cost probe only.
The full trace session should coordinate both matched optimization jobs
after profiling and record the selected kernel and budgets here. There are
no optimization agent assignments from the residency session.

    bash study/boundary/run.sh

Run through mq2 after baseline. The shared Rust host reads the two endpoint
bytes in each variant. It verifies the generated header before linking,
checks results including empty and single-byte inputs and pays for trap
checks. Each batch has 4096 calls. Compare a direct Rust function, one
Blood thread entry per batch and one per call. Negative rounds are warmup.
The 24 measured rounds balance all six orders. These are calling costs only.
They do not establish the cost of adapting a search data structure or the
speed of either language on the selected kernel.

## Rust compilation cost

    mq2 submit --class build --reserve-mb 2600 --scratch-mb 1800 --name findhound-build-cost -- python3 -B study/build_cost.py 4d607632311c7a083bd293fcc78fed75bdc1c01f rustBase1

Repeat with the candidate hash and a new label. Only the release build
starts with a completely empty target. Debug check, test compilation and
execution reuse earlier artifacts as Cargo normally would. The second call
of each compilation command is unchanged. Use the shared dependency cache
offline. The isolated snapshot supplies the Rust sources, icons, completions
and test module when present. Check test-run.log for coverage. The costs
belong to Findhound's default Rust build. Compare the two isolated kernel
builds separately. Linux wait4 peak RSS is a high-water mark, not the sum
of concurrent workers' memory. Store raw logs under local/study/LABEL.

## Published controls

The [published archive](https://github.com/BuilderIO/agent-native/raw/df0380701d9ab553cb51bd084ad498bd596bdd9e/packages/docs/public/videos/blood/measurements.zip)
supplies the values in published.csv. From the checkout root, recompute with

    python3 -B study/archive.py local/study/measurements.zip > study/published.csv

The digest is pinned. The script uses the archive's equality flags, which
cannot independently prove output equivalence. It excludes negative search
rounds and resize round zero. Its eight resize medians match the two summary
files to their published precision.

In search, the patch reduces median time on log50m.txt by 51.4% initially
and 52.8% on replay. On dense.txt the median instead rises 0.1% and 0.2%,
well within the observed dispersion. The rebuilt Blood searcher goes from
12.73 ms on log50m.txt to 48.07 ms on dense.txt. Keep common and rare
Findhound queries separate. In resize, the optimized Blood median is 4.9%
lower in the initial sample and 2.1% lower on replication. Both optimized
implementations use eight workers while the plain ones use one. Comparing
plain with optimized therefore combines changes to code and concurrency.
These are published measurements from other workloads, outside the Tiki
results. See method.md for the corresponding source changes.

## Preliminary SQL evidence

At 9ac6d4b, run `python3 -B study/planner.py > study/empty-plans.csv`.
Python SQLite 3.54.1, in-memory schema, no application imports, no records
or optimizer statistics. This shows plan shape only. Confirm against
populated data and the bundled SQLite before attributing elapsed time.
A temporary B-tree does not prove disk traffic. The SQLite plan for an
FTS virtual table uses the word SCAN even for its MATCH access path.

* The trace join reads and sorts the runs table before querying FTS.
  Even a common word that already fills the result list can incur this
  work because helper threads must first collapse into their parents.
  Separate the family lookup from FTS and excerpt reads in the profile.
* The saved build orders the catalog once, then asks each worker to read
  an ID range. Each plan materializes copies and scans the identity index
  to identify duplicates. The row ID restriction applies to the outer
  records read. Compare one and multiple workers with different overlap.
* One-record hydration uses a primary-key seek and indexed identity
  lookups. It still includes two possible temporary sorts. Compare this
  with the bulk catalog work before changing individual row lookup.
* store.replace reads every entry in a snapshot, including length(text).
  Catching up the saved index instead seeks by change number. Time these
  phases separately when only three transcripts change.
* Local semantic search scans embeddings, then walks the catalog for
  active keys and again for displayed results when scores are present
  and FINDER_KEYS is unset. Both walks use the duplicate-aware view.
  Compare catalog time with vector math before choosing a kernel.

## Trace attribution

    mq2 submit --class build --reserve-mb 2600 --name findhound-stages -- bash study/trace-stages.sh 10000 traceStages1 4

The test binary compiled with engine-study timestamps the trace join.
The feature-free release test and both shipped and feature-built non-test
binaries omit these markers. Use trace-stages.csv for attribution only.
Open includes query parsing. Runs covers SQL and string allocation.
Family builds the parent lookup. Gather merges existing hits and determines
insertion position. Match includes the deadline thread, FTS and ordering.
Excerpts includes filtering, hydration, deduplication and passage reads.
Return includes cleanup and any early exit after the last recorded mark.
Zero indicates a skipped phase or a duration below clock resolution.
The separate audit subprocess has no trace stages. The driver checks
coverage against both initial and delta runs after checking correctness.

## Complete response comparison

The paired runner now follows each phase with one untimed pass per
variant. Rebuild every binary with the current engine-study feature.
The reference test saves its first full result list for each query
in the disposable home. The verifier compares canonical JSON digests
for every ordered document including links, excerpts, labels and tags.
It separately checks the synthetic redaction marker, tool step types and
parent attribution. Only hashes go to initial-responses.csv and
delta-responses.csv. Audit responses include temporary paths, so compare
only within one fixture. An excerpt lost to the trace deadline is a
mismatch requiring investigation. The timed protocol still sends IDs
and review rules. Use the paired timings for comparison, since the
reference test process now also writes a correctness artifact.

## Full-trace pilot and assignments

The 1k pilot at 98b4f28 passed 156 ordered result-list checks.
See study/evidence/smoke1 for raw CSV, limitations and cleanup warning.
The setup verified both MiniLM digests. The independent review suggested
repeated session-map construction and catalog window queries as candidates.
No larger run or production change has been validated yet.

Matched agents q33057 and q33058 own experiment/engine-rust and
experiment/engine-blood respectively, starting at 5055697. Review their
commits and invoke the common host with both exact hashes via mq2.

    python3 -B study/family_build.py family1 RUST_HASH BLOOD_HASH 24

Check each isolated library build and linkage before collecting final
measurements. The host checks each lookup individually and together.
Report native Rust separately. Packed calls exclude host serialization,
measured as pack. Blood calls include trap checks and amortize thread
entry over the process. Use the boundary probe for standalone entry cost.

Transaction candidate 033c5d5 on experiment/engine-batches has scanner
tests q33059 and paired full, unchanged and three-edit scans q33060.
Inspect those results in the batches worktree. Keep the baseline worktree
free of production edits until all original measurements have run.

## Trace reuse trials

Candidate 651c8e1 lives on experiment/engine-trace-cache. Release tests
and build q33061 precede q33062 in the study checkout.

    bash study/baseline.sh 1000 cache1 2 6 3 base=target/release/finder rows=../findhound-engine-trace/target/release/finder
    python3 -B study/paired_report.py local/study/cache1 6 3
    bash study/baseline.sh 10000 cache10k1 2 6 5 base=target/release/finder rows=../findhound-engine-trace/target/release/finder
    python3 -B study/paired_report.py local/study/cache10k1 6 5

The smaller report q33063 gates the larger trial and report q33065.
The separate A/A report q33064 uses paired1 with 2 blocks and 3 repeats.
Read the logs and process counters before retaining any results. Check
binary hashes against the build revisions before changing either target.

## MiniLM scale sequence

Semantic scripts at b6e25c8 use the pinned local/study/minilm environment
with local CPU inference only. q33066 runs semantic_stages.py 1000 embed1 4.
Its success gates q33067 with 10000 embed10k1 4. These measure actual
embedding costs and individual operators. q33019 gates q33068 with
semantic.py 10000 semantic10k1 3, which gates q33069 and q33070 with
100000 semantic100k1 3 and 200000 semantic200k1 3. These larger query
fixtures reuse inference for identical input strings only. Retain quality,
resource and profile CSVs separately. Check timing noise before comparing
with any candidate. No production Python query changes in this checkout.

## Physical file indexing

At d27f62b, q33071 runs the file_scan.py workload for 1000 files1k
and 10000 files10k. On success q33072 runs 100000 files100k and
200000 files200k. Verify check.csv and resources.csv in each directory.
The fixture tests Files discovery, exclusions and metadata-only sources
under the same storage conditions as text files. Its three changes are
independent of the trace and semantic refreshes.

## Parent links

Experiment/engine-trace-family at 6bdaf09 extends 651c8e1 with a sparse
helper lookup and parent links. q33073 runs release tests, including the
mid-request snapshot check, and builds the feature binary. q33074 needs
the cache1 report and runs the three-binary 10k comparison in study/cache.md
on the candidate branch. Check links10k1 response hashes, ID validation,
cold observations and peak memory. Compare rows to links within blocks.

## Bundled SQLite control

The residency profile (q33023) builds study/sql_counters.rs against the
same release rusqlite artifact. After the last measured request it opens
the populated fixture read-only and drains the baseline SELECT statements
in empty-plans.csv, excluding Python semantic work. Compare bundled.csv
with the schema-only plans. Worker range is the first quarter of IDs,
hydrate and winner refer to ID 1 with an overlapping copy, changes reads
the latest three sequence numbers, FTS searches traceneedle. Fullscan
steps and sort operations describe SQLite VM work, not physical reads.
The residency sessions.csv clock spans the Rust child and includes parent
think time. Peak memory is the Rust process high-water mark sampled before
shutdown. Other busy cores includes driver CPU and may be noisy for short
runs. The driver revision and engine binary digest are in source.txt.

The host now times eight cases including both optimized calls with host
packing. The original 24-round command is still balanced. Inspect
summary.csv, artifacts.csv and the resources rows of cost.csv after the
two independent kernel commits arrive. The earlier Rust trace validation
jobs q33077 and q33078 exercise the full fixture oracle and the optional
verified protocol respectively. The verified trial uses certified1 and
exact1 as described in study/README.md.

## Saved index build trial

    python3 -B study/build_matrix.py worker10k 10000 6 0da7502

Use mq2, build class with 2600 MiB and 1800 MiB scratch. The Python
driver uses the checkout's fixture helpers. It builds a private copy of
the specified Rust revision with two study switches. One selects 1, 2
or 4 workers (normally 2 on a four-core host), the other replaces a
temporary vector per prefix partition with a binary search directly
over existing word offsets. No production files in the checkout change.
The script compares every index digest to the first single-worker build
in each overlap group. Check job success, not just the presence of rows.

Each group uses the same logical records and zero, 10% or 50% additional
rows with duplicate identities. Order the six variants cyclically with
one warm-up block (-1). This measures a fresh build in a new process
with warm source data, including durable writes and no global eviction.
The previous index moves aside before timing to prevent saved::write
from skipping a build. Compare within each overlap group only. Include
worker CPU and peak RSS even when elapsed times are indistinguishable.

## Agent accounting

The independent profile took 104 seconds after 5,895 seconds queued.
Keep queue delay separate from execution and agent budgets. Attribute
usage only to a unique worker matched by assigned checkout and execution
window, with a total that agrees with the local usage meter. Cached
input is part of input. Compute uncached input by subtraction and count
output once. The private aggregate ledger is in ignored local/study.
Keep per-session data, worker logs, credentials, subscription balances
and account configuration out of the repository and benchmark inputs.
If billing supplies no per-run charge, leave the amount unknown.
The matched time and generation ceilings are assignments. Verify
actual use and report deviations before comparing development cost.

## Local semantic projection trial

The residency session owns study/projection.py and study/projection.patch
for catalog lookup after the semantic1 profile. No changes to vectors.py
in this checkout. Keep the same encoder, dot products, selection, tie
order and remote branch. Compare full responses and FINDER_KEYS.

    local/study/minilm/local/env/bin/python -B study/projection.py 1000 projection1 6

Use mq2 with the environment from minilm.sh. The semantic1 call profile
shows 2,000 unpack calls and 4,000 JSON decodes for one 1k lookup.
Compare the original to keys (only project live keys) and both (also
hydrate the top keys without loading transcript text). Run all six
orders per query with warm resident MiniLM, including query encoding.
Block -1 is warmup. Keep first-process observations separate. They
include model startup with no OS eviction. This fixture adds older
copies for 10% of the catalog, so compare within the run only.
Check every score and ID against the fixture oracle, then require
byte-identical JSON including metadata. Check FINDER_KEYS and a
second identity sharing a key, deleted documents and no vectors.
The workload uses valid catalog data. The projected queries no longer
decode unrelated malformed JSON, a possible change in error behavior.

## MiniLM indexing

The semantic1 run (q33019) found 236 distinct model input strings in
1,000 synthetic documents. This is deliberate repetition, not an estimate
of real-world reuse. It retrieved the expected topic for all 12 slots on
calendar import, 東京, réunion and مواعيد العمل, and none on calnedar,
move appointments between accounts and fix compilation errors. Scores
and ordering matched the exact fixture calculation on all seven prompts.
Keep those misses visible when comparing performance.

    local/study/minilm/local/env/bin/python -B study/embed.py 1000 reuse1 4

Use mq2 with the pinned local model. This session owns embed.py and
embed.patch. Compare exact input reuse inside one embed invocation with
the original. Defer loading the encoder on empty batches. Measure the
default limit separately from a full pass and include all-unique input
and approved-only controls. The unchanged phase isolates skipped model
setup. Three changes exercise cache lifetime. Require equal printed counts,
keys, order, timestamps and every vector byte. A no-op can now succeed
without model files, an observable change in error handling. No change
to the live app or cloud paths. Keep this separate from projection.py.

## Pilot handoff

See study/evidence/pilot-1000 (q33020 and q33026), cpu-10000 (q33023,
answer check q33027) and traceStages1 (q33033). The warm trace profile
puts loading sessions at 79.4% of measured join time. Prioritize
testing row reuse. Ignore the failed session-level clocks in the two
residency runs. Commit 85cdd5e fixed those and the SQL changes probe.

q33028 gates q33096, q33097, q33098 and q33099 in order. Run
`bash study/scale-residency.sh SIZE 21` for 1000, 10000, 100000 and
200000. The pinned binary is the q33016 pilot. For a local rebuild
set STUDY_BINARY and STUDY_SHA256 to the new path and matching digest.
Check local/study/combined-SIZE and job exit. Each includes 40 fresh
launches. q33082 is the worker trial, q33088 and q33089 test projection.

## Kernel job and trace test handoff

The residency session queued **q33100** with the two agent revisions.
Do not duplicate family1. Check local/study/family1/cost.csv and the
stage logs, then trials.csv and summary.csv. Reproduce with

    python3 -B study/family_build.py family1 7d542efd8406ebbbf3942f317e2e615780a31360 84a3b7ed4faeaf956cc8a90cc2323ba86f48b8a8 24

Both trace candidate test builds q33061 and q33073 failed E0505 in
the replacement test. The closure borrows file again after remove_file.
The trace owner should borrow &file there on both branches, rerun release
tests, and replace the failed dependent comparisons. No release tests
passed in those jobs. Treat q33078 as a separate experiment.

## Test retry and 10k verification

The previous test handoff is resolved in source. The residency session
made only the &file test fix on each branch. Release tests q33101
at 4c1c5f2 and q33102 at 474b280 run with disposable HOME and
FINDHOUND_HOME, then cargo build --release --features engine-study.
Use --locked --offline -j2 and -- --test-threads=1 on cargo test.
Check both jobs before claiming test success. q33103 after q33102
reuses the certified1 executables from q33078. Only cfg(test) code
differs on the corrected branches. Compare binary hashes with builds.csv.

    bash study/baseline.sh 10000 exact10k 2 6 5 --verified base=local/study/certified1/base rows=local/study/certified1/rows links=local/study/certified1/links
    python3 -B study/paired_report.py local/study/exact10k 6 5

The trace owner still handles publishing exact1 and exact10k, scheduling
larger checkpoints, and any further candidate changes. Do not duplicate
the release test jobs or the verified 10k run. The older ID-only paired
jobs did not run. Separate them from these fully verified observations.

## Full trace fixtures and first comparison

The independent fixture review q33024 matched all 156 ordered lists.
It flagged a shared delta marker, project substrings, excerpt timeout,
tied helpers and limited semantic labels. See the ignored verify-fixtures.md.
The positive excerpt controls and full response verification now cover
more cases. Still exercise independent edits and refreshes before shipping.

Published raw q33078 results in study/evidence/exact1, q33022 profiles
in tracecpu1 and q33083 reader trials in literals1. q33110 draws charts
for exact1. There is no complete idle post-edit block in that run.
Checkpoint smoke q33084 passed both replays and finished cleanup.

q33104 through q33109 are a dependency chain, in this order for
N=100000 then N=200000, each with 2200 MB reserved.

    python3 -B study/checkpoint.py N seedN prepare
    python3 -B study/checkpoint.py N seedN trace
    python3 -B study/checkpoint.py N seedN audit

q33111 follows q33106 with 3200 MB. Keep study/run.py and fixture
dependencies unchanged until both checkpoints finish. Check for trace
deadline failures and do not relax the reference to admit missing hits.

    STUDY_SEED=seed100000 bash study/baseline.sh 100000 exact100k 2 6 3 --verified base=local/study/certified1/base rows=local/study/certified1/rows links=local/study/certified1/links
    python3 -B study/paired_report.py local/study/exact100k 6 3

After validation schedule the 200k comparison. Retain the seeds until
all trials pass, then use checkpoint.py finish with the trial labels.

## Independent refresh controls

    python3 -B study/refresh.py refresh1 certified1

Use mq2. The same three open engines must observe a trace-only append,
a changed line containing a secret before and after rescanning, and
deletion of that transcript. The positive control is a different live
reply. Check that stale audit entries disappear and return after review
refresh. Reopen saved engines to exercise a catalog-only overlay.
Require the expected IDs and full response hash equality throughout.

## Scanner results and kernel budgets

See study/evidence/batches1 for the full q33060 results. q33113 compares
10k at experiment/engine-batches 342c1a7 with host counters and worker
CPU. Command in study/batches.md on that branch. Inspect batches10k.

The first kernel assignments both finished inside their 1,200 s / 12,000
generated-token ceilings. Rust 202 s and 6,719 generated tokens, Blood
256 s and 8,758. Uncached input was 30,752 and 57,456 tokens respectively.
These are observed counts for the two independent implementations only.
They exclude the common harness, queue time, later fixes and reviews.
Charges are unknown. Keep separate equal ceilings for the transfer pass.
Initial source review found a reverse query table in both implementations.
Rust removes resolved keys after a bucket test. Blood uses open addressing
and leaves solved entries in place. The plain Blood map copies keys.
Review generated ABI and family1 results before the transfer experiment.

## File scan attribution and URL guard

The parser candidate acba0fb on experiment/engine-literals contains
only places.py and test_places.py changes from the original application.
Job q33114 runs test_places and test_sources under a disposable HOME.

The Files pilot q33071 at 1k and 10k verified all file IDs, metadata,
contents, exclusions and changed counts (full, zero, three, zero). See
study/evidence/files1k and files10k. With 10k records the scanner took
2.026 s full, 1.081 s unchanged, 1.126 s for three changes and 1.085 s
for the repeat under load. Use an instrumented pass to attribute time.

    python3 -B study/file_scan.py 10000 filesprofile1 --profile

Keep instrumented runs separate. Parent ingest can block waiting for
a child pipe. Do not add the two profiles or use them for timing claims.

## Startup, worker and projection results

q33027 passed all 1,116 CPU profile replies. See study/evidence/startup-1000
for q33028, worker10k for q33082 and projection1 for q33088. No worker
default change supported. The semantic patch preserved each fixed
database's order and scores, including reversed insertion. The original
itself changes ties across rebuilds. q33089 gates q33129 and q33130
for projection100k and projection200k, six rounds each.

Boundary job q33030 failed before compilation because Blood needs a
package. Revision 3f16c08 creates a package with explicit export names,
locks it and builds by package name. Both the probe retry q33128 and
family job q33100 can use Tiki's local Clang 23.1.5 from the earlier
Findhound toolchain if clang is absent from PATH. Check family1 logs
before deciding on a retry. No changes to either agent kernel.

## Scale and audit response time

See study/evidence/files200k and reuse1 for q33072 and q33090. No-change
MiniLM refresh is promising but the default batch regressed under load.
The 200k Files scanner still took 24.75 s for three changes. Inspect
filesprofile1 before adjusting discovery or ingest.

    python3 -B study/audit_worker.py 1000 audit1 20
    python3 -B study/audit_worker.py 10000 audit10k 20

Run the second job only after the first passes. The original review.py
entry point runs unchanged in both subprocesses. Compare fresh launches
against a resident child using a private pipe and a new DB connection per
request. Check pagination, exact response bytes, expected identities,
stale stamps, refresh, order and redaction. Exclude block -1 and final
two mutation blocks. Audit only, no Rust naming or UI. No daemon install.

## Same-binary calibration

Published q33029 and q33064 in study/evidence/paired1. The three-way
trace comparison repeats three cyclic orders twice, balancing positions
only. Corrected the previous wording in exact1. q33114 passed all 20
places and sources tests at acba0fb. Next compare identical verified
binaries with the same six blocks, three repeats, cold sequence,
verification handshake and cyclic positions used in exact1.

    STUDY_SEED is unset for this run.
    bash study/baseline.sh 1000 verifiedAA 2 6 3 --verified base=local/study/certified1/base rows=local/study/certified1/base links=local/study/certified1/base
    python3 -B study/paired_report.py local/study/verifiedAA 6 3

The labels rows and links here denote positions in the schedule only.
Verify all three hashes are identical before reading the calibration.

## Transfer assignments in progress

The residency session owns the family1 publication and both kernel
transfer jobs on the Rust and Blood branches. Do not submit duplicates.
The main trace session should collect the two transfer usage counts
with the same accounting as for q33057 and q33058.

Transfer workers q33155 Rust and q33156 Blood each have a 20 minute
and 12,000 generated token ceiling. Same model and effort. See ignored
local/study/{rust,blood}-transfer.txt. Check their exact commits and
compare with family1 using the same host plus the new collision stress
case. The host now forces 4,096 distinct colliding query samples and a
4,096-fold duplicate. Check both after cross-transfer. No source from
these kernel branches is linked to production Findhound.

q33101 passed 45 tests and q33102 passed 47, each with one ignored
study harness. q33157 repeats build_cost.py for 474b280 rustLinks1.
See evidence/rustBase1, family1, projection10k and combined-1000.

## Files candidates and separate refresh checks

q33112 passed 57 response checks, including independent trace, audit
and catalog mutations. q33110 created all three charts. See exact1.
q33115 profiled the 10k scanner. Published filesprofile1 removes transient
memory addresses from callable names. The unchanged pass called insert
10,000 times. The child opened over 10,000 files and serialized all rows.

experiment/engine-files at d4df367 reduces repeated path and stat work,
keeping the permission check. 1cbf659 tests a separate full comparison
before writing unchanged file records. It adds a second SQL pass and
may regress performance. Benchmark each alone and together with

    python3 -B study/files_compare.py 10000 filesCompare1 4

This uses four balanced orders. Run test_store.Store, test_sources and
test_places with the combined versions in a disposable environment.

## Independent scanner validation

q33113 passed all 24 paired checks. See study/evidence/batches10k.
q33162 renders the chart from the same CSV in local/study/batches10k.
Copy scans.svg to the evidence folder and link it after validation.
q33163 is the independent review of transaction batching and URL guards.
Read local/study/verify-scanners.md before changing the candidates.
Reproduce the graphic from the study worktree with

    python3 -B study/batch_chart.py study/evidence/batches10k

## Exact score comparison

The completed four-scale retrieval baseline is summarized in
study/evidence/semantic200k1. The 200k profile shows two full catalog
reads. In parallel with the separate projection work isolate vector
scoring and contiguous access without changing the model.

    local/study/minilm/local/env/bin/python -B study/vector_math.py math1 5

Compare the scalar operation, exact byte reuse, NumPy vecdot with and
without packing, and matrix multiplication on identical MiniLM vectors.
Reject any differing score bits even if top-12 order appears unchanged.
The unique control is small. Repeated-input reuse is an upper-bound
experiment. No database lookup, filtering or inference in timed kernels.

## Matched calibration, audit and cold excerpt failure

q33133 passed 3,780 checks with identical verified binaries. See
verifiedAA. q33131 passed all audit comparisons. See audit1 for the
separate child process limits. q33103 failed on the first cold base
tracequartz query at block 3, after nine complete sessions. Preserve
the failed evidence in exact10k-failed and exclude it from speedups.
The failure path in paired.py now records timing and empty positions.
q33176 runs all three preparation steps on seed10000, q33177 runs
warm10k and q33178 runs cold10k after it. Use the same verified command
as exact10k with STUDY_SEED=seed10000 and the new output name. Add
--warm-pages after --verified for warm10k only. Both use six blocks,
five repeats. Preserve the original typing deadlines. Finish the seed
only after evaluating both. The 100k and 200k seeds are separate.

Transfer accounting from the two worker checkouts for q33155 and q33156
matches the private usage totals. Rust 33,376 uncached input and 4,529
output tokens. Blood 30,356 uncached input and 2,866 output. Including
the initial assignments the Rust pair used 64,128 uncached input and
11,248 output, the Blood pair 87,812 uncached input and 11,624 output.
This excludes common harness and review work. No per-run billing data.

## File test retry

q33160 ran 34 tests. Two host-identity tests failed because the runner
set FINDHOUND_HOST=fixture. store.computer prioritizes that override
over the tests' mocked socket hostname. q33161 never started. q33179
reruns the same source at 1cbf659 without FINDHOUND_HOST and with
disposable HOME, TMPDIR and FINDHOUND_HOME. q33180 then runs the
filesCompare1 matrix. No production change or test suppression.

    python3 -B -m unittest -v test_store.Store test_sources test_places
