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

## Matched transfer

Starting from Rust `7d542ef`, I adapted the empty batch return and linear
probing table from Blood `84a3b7e:study/kernel.blood`. Only `optimized`
and its private helpers changed. For Q = 0 the header alone determines
the zero checksum. Otherwise the forward walk saves run boundaries to
reach the queries and allow a reverse scan.

Rust's original first, middle and last eight-byte samples supply both
the bucket index and the fingerprint. The samples may overlap. Folding
the two halves of the fingerprint selects the first probe. Each 64-bit
slot holds a 48-bit tag and a one-based ID for a distinct borrowed record.
Even the all-zero record for two empty strings gets a nonzero entry.
An empty slot ends a miss. A matching tag requires comparing the entire
record, including both lengths, so different field splits, embedded NULs
and differences outside the samples remain distinguishable.

Duplicate queries reuse the same ID in the ordered ID list. Each bucket
counts distinct unanswered keys. The first exact hit in reverse order
sets the last one-based run index and decrements both the bucket and
the total once. Solved slots stay occupied so probes can pass them,
including across wraparound. Earlier runs cannot overwrite an answer.
Empty buckets skip probing, and zero remaining keys ends the scan.
Missing answers stay zero. The checksum reads IDs in the original order
after all lookups. All vectors drop on return.

## Cost and limits

For Q = 0, `optimized` now takes constant time and space. For other
batches, let P be the total slots probed and C the bytes compared for tag matches.
`optimized` takes O(N + Q + P + C) time. Reusing the sample avoids hashing
whole records on filter hits. At most half the table fills, guaranteeing
an empty slot. Adversarial samples can still force O(Q) probes and full
comparisons per lookup. A missing query forces a full reverse scan.

All three paths use O(N + Q) auxiliary space. At the limits on a 64-bit
target, N + 1 offsets cost about 2.29 MiB. The slots, borrowed slice
references and bucket counters each use up to 64 KiB, plus about 64 KiB
combined for query order and answers.

The forward walk and offsets still cost time even when the reverse scan
ends early. The optimization also requires the whole query batch up front.
Parent traversal can discover new keys as it goes, so this result alone
cannot predict end-to-end trace performance.
Compare the measured component share with `trace-stages.csv` before
drawing an engine conclusion.

## Build and handoff

From the repository root, the standalone Rust 2021 library build command
for the lead's queued build is

```sh
rustc --edition=2021 --crate-name trace_kernel --crate-type=rlib -C opt-level=3 \
  study/kernel.rs -o "$TMPDIR/libtrace_kernel.rlib"
```

Source review only. The lead owns compilation, synthetic correctness
checks and timing, including separate packing measurements. Heavy CPU
load affected the first trial. Repeat under comparable conditions before
drawing conclusions. An exact generated-token count was unavailable.
