# Rust trace lookup

`study/kernel.rs` implements the synthetic lookup contract at `5055697`.
All storage is local to one call. The byte entry points rely on the host's
length and UTF-8 checks. Malformed input is outside the contract.

## Design

`native` mirrors `Family::new` in `src/traces.rs`. It collects borrowed
string pairs and zero-based run positions into a standard `HashMap`.
Later inserts overwrite earlier positions. Each lookup adds one on a hit
and returns zero on a miss. `plain` decodes the two fields with safe
`str::from_utf8` and uses the same map and lookup code. This includes
UTF-8 validation in the byte baseline. Neither path copies string data.

`optimized` walks the length prefixes once, recording run boundaries to
reach the queries. It gives each distinct query one answer slot and keeps
the slot numbers in query order. The map keys borrow whole encoded records.
The two fixed-width lengths preserve field boundaries even with empty
strings, embedded NULs or identical concatenations of different pairs.

The reverse scan visits the latest run first. A counter for each bucket
tracks how many distinct pending keys share a sample of the first, middle
and last eight bytes. These reads can overlap. An empty bucket rules out
a hit. Otherwise the map checks the entire record. Only a successful
removal sets the answer and decrements the counter, so collisions cannot
hide another pending key. The scan stops when the map empties. Unmatched
slots stay zero. All three paths finish the lookups before computing the
ordered checksum, including repeated queries.

## Cost and limits

Let B be the total encoded bytes, R the number of runs visited in reverse,
and C the bytes of all queries plus runs that pass the filter. Under
expected hash table costs, `plain` and `native` take O(N + Q + B) time.
`optimized` takes O(N + Q + R + C) time, with R at most N and C at most B.
All three reserve O(N + Q) auxiliary space. The optimized map reserves
for Q keys. Its N + 1 offsets use about 2.29 MiB at the run limit on a
64-bit target, and its bucket counters use at most 64 KiB.

One missing query forces a full reverse scan. Similar sampled bytes can
send many misses to the map. The forward walk and offsets still cost time
even when the reverse scan ends early. The optimization also requires the
whole query batch up front. Parent traversal can discover new keys as it
goes, so this result alone cannot predict end-to-end trace performance.
Compare the measured component share with `trace-stages.csv` before
drawing an engine conclusion.

## Build and handoff

From the repository root, the standalone Rust 2021 library build command
for the lead's queued build is

```sh
rustc --edition=2021 --crate-name trace_kernel --crate-type=rlib -C opt-level=3 \
  study/kernel.rs -o "$TMPDIR/libtrace_kernel.rlib"
```

Source review only. The common host owns compilation, synthetic correctness
checks and timing, including separate packing measurements. No performance
results are claimed here. An exact generated-token count was unavailable.
