# Comparison design

The starting point is Steve Sewell’s [article](https://github.com/BuilderIO/agent-native/blob/df0380701d9ab553cb51bd084ad498bd596bdd9e/packages/docs/content/articles/is-blood-really-faster-than-rust.md).
These sources describe other machines and applications. They supply hypotheses only.

* The [Turbo patch](https://github.com/BuilderIO/agent-native/blob/df0380701d9ab553cb51bd084ad498bd596bdd9e/mods/photocraft/photocraft-turbo/changes.patch)
  shares lookup tables across render bands, converts shared tiles once and
  has a guarded opaque-pixel path. In Findhound the analogous questions
  are whether repeated transcript inputs need repeated inference and
  whether successive keystrokes rebuild the same trace relationships.
  Invalidate on changes, including changes by a second SQLite connection.
* The [measurements archive](https://github.com/BuilderIO/agent-native/raw/df0380701d9ab553cb51bd084ad498bd596bdd9e/packages/docs/public/videos/blood/measurements.zip)
  includes a common Rust host, matched plain and optimized resize kernels,
  initial and replication trials and separate agent resource records.
  Preserve inputs, output order and worker counts. Include dispatch and
  marshaling costs separately from the kernel.
* In the archive's v6-rg/rg.patch the matcher checks the pattern structure
  first. The alternative literal has to occur in every match. A sample of
  up to 32 KiB selects the alternative when there are at least 64 prefix
  occurrences and at most 80% as many alternative hits. Full matching
  remains authoritative. The timings include dense input, warmups with
  negative round numbers, trial position and output equality. For Findhound,
  a missing query word cannot by itself disqualify a partial conversation
  match. Test rare and common terms separately. The existing steps.py reader
  already checks byte markers before calling json.loads.

SHA-256 digests of the pinned archive and Turbo patch respectively

```
54b1ebc5260de39ba6d7011638f1403c2ad8d37d4487c691e439d4684168cdda
07a17cb1526da0f2bf626b616c36c48dc9e3c49b77c292b4fda5932c374b2e34
```

## Local semantic baseline

The local implementation is Python, SQLite, ONNX Runtime and NumPy.
The Rust command launches it. A language comparison of a scoring kernel
must keep the same normalized float32 vectors and active keys. Check ties
and stale embeddings, plus IDs and scores after hydration. Do not call the
remote query or sync paths.

```sh
job=$(mq2 submit --class light --reserve-mb 600 --name findhound-minilm-setup -- bash study/minilm.sh)
mq2 submit --class test --reserve-mb 1200 --name findhound-minilm-smoke --after "$job" -- local/study/minilm/local/env/bin/python -B study/semantic.py 1000 semantic1 2
```

The model and Python versions follow setup. The runner uses a fresh store
and a dedicated checkout folder for model files. Its fixture setup embeds
identical strings once. This setup time cannot stand in for production
embedding throughput. Each fresh Python query includes startup and model
loading. The in-process measurements separate inference from the existing
query function, including SQLite reads, ranking, hydration and JSON encoding.
Process startup leaves the filesystem cache intact.

First smoke jobs q33018 and q33019. Check the setup log and semantic CSV
under local/study before running the larger cases. The first keyword smoke
job is q33015 and the independent profile is q33005.

## Python attribution

The trace profiling run also measures steps.read on up to 750 Claude Code
and 250 Codex fixtures, and review.inspect_file on the Claude Code subset. The semantic run
profiles one complete local query after timing and checks its reply again.
Its plans.txt comes from the SELECT statements actually issued in that pass.
The calls CSV reports elapsed seconds inside a function and including its
callees, so the inclusive column must never be summed. These passes carry
profiler overhead and are only for attribution.

The semantic resources CSV counts process CPU plus waited child CPU.
Linux read_bytes tracks storage traffic and rchar counts logical reads,
including pipes. The outer wall timer also covers the capture context.
Use semantic.csv for latency. The two RSS fields are cumulative high-water
marks for the driver and its largest child respectively.

### Semantic indexing and stage attribution

Run in the same pinned MiniLM environment through mq2.

    local/study/minilm/local/env/bin/python -B study/semantic_stages.py 1000 embed1 4

This separate workload uses the production embedding loop, including
session construction on full, unchanged and three-edit refreshes.
One in ten catalog entries has an older copy with a different key,
extra text and inherited tags. Perfect matches for removed and losing
keys must be filtered. Check the traversal order after replacement,
sampled vector bytes and top twelve ordered keys and scores. Precision
labels are in scores.csv. Do not combine timings with semantic.py,
which has different inputs and insertion order.

Keys and full are whole in-process queries with a reusable encoder.
Keys exercises the mode requested by Rust. Full includes hydration.
Other rows are isolated steps in a reconstruction of the query with
materialized vector reads to time NumPy separately. Their sum can differ
from the streaming implementation. Use the whole queries for latency.

## Host load screen

Tiki has four physical cores (Intel Core i5-6600K, 3.50 GHz), four
hardware threads and 6 MiB of L3 cache. The kernel reported 16,227,228
KiB of RAM. Load averages alone cannot distinguish CPU use and disk waits.

Before reading paired outcomes, define an idle subsample. For each
process, measure system CPU ticks after excluding idle and I/O wait.
Subtract driver and reaped child CPU. Divide by the sample duration
for estimated external cores. Capture the change in Linux pressure
stall totals for CPU, memory and I/O as a percentage of elapsed time.
Count swap pages in both directions. These are whole-system counters
and include pressure the benchmark creates. The sampling starts before
process launch, after the disposable data eviction attempt. Reading
these counters falls outside the per-query timer.

Include a paired block in the idle population only when **all** its
processes have at least 0.5 seconds of exposure, estimated external
load between −0.1 and 0.25 cores, at most 2% CPU stall, at most 0.1%
memory stall and zero swap traffic. Negative tolerance accounts for
tick resolution. Keep I/O pressure visible without filtering on it,
because file reads during startup are part of the experiment. Inspect
residual data residency, physical reads, order balance and I/O separately.
This screen estimates low contention and cannot prove exclusive hardware
access. Always retain the all-block distribution. Do not pool those
observations with a separate idle run. Missing counters do not qualify.

The same counters accompany the full-trace stages, Python resource
observations and kernel build and trial rows. Very short stages and
individual calls inside a longer trial do not establish host idleness
independently. The earlier quiet population uses a looser CPU-only
screen and includes driver load. Never relabel it as idle.

## What the published trials show

In the [archived data](published.csv), the first 24 log trials put stock
ripgrep at 38.54 ms median and the patch at 18.73 ms. On dense input they
took 38.47 and 38.51 ms. Replay medians were 39.12 and 18.46 ms on the
log and 38.84 and 38.91 ms on dense input. The separate rebuilt search
tool took 12.73 ms on the log and 48.07 ms on dense input. A change in
input distribution reversed the comparison. For resize, the first
optimized eight-worker medians were 45.76 ms in Rust and 43.52 ms in
Blood. Replication gave 49.46 and 48.42 ms with wider ranges. Plain
resize ran with one worker. Ratios between plain and optimized combine
algorithm and worker count.

### Required literal in the transcript reader

    python3 -B study/prefilter.py 20000 24 literals1

Run via mq2. The existing places.scan already checks five hints on
every byte line. Every expression producing a stored hostname or a
returned URL requires the literal https://. Replacing backslash escape
sequences with newlines cannot create it. Check that literal first,
retaining the hint test to preserve current behavior. In a separate
step, skip the escape regex when there is no backslash. Never use this
rule to skip reading user prompts or detecting created files.

Profile the original transcript reader before timing. Verify each
line's URLs and mentions and each complete result, including prompts
and created paths. Compare original, a control with both switches off,
the literal guard alone and both guards. Use all 24 permutations after
one untimed-for-analysis warmup round. One workload contains a deployment
or artifact example every 199 lines, the other on every line. The cases
measure warm local input. Timings include reader setup and collecting
the resulting maps. Treat a dense regression as a cost even if the rare
workload improves. No production changes to places.py in this experiment.
