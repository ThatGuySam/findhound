# Blood trace lookup

Both exports borrow the host-validated slice for one call. A key spans the
entire record, including both little-endian lengths. Equal bytes therefore
imply equal field boundaries and contents, even for empty strings, embedded
NULs and multibyte UTF-8. All offsets and checksum arithmetic use `u64`.
Only the hash multiplications wrap. Both paths finish the lookups
before folding answers in query order and release all storage on return.

## Plain

`family_plain` reserves a `Map<Vec<u8>, u64>` for N runs. It copies each
run key into the map in input order, overwriting the value on repeats.
Queries use borrowed byte slices to find the corresponding value or zero.
The copies and allocation costs are part of this measurement. The native
Rust baseline can borrow the original strings.

For B packed record bytes and D bytes in distinct run keys, expected time
is O(B + N + Q) with well-distributed hashes. Extra space is O(N + D + Q),
plus a temporary key during insertion. Heavy collisions can increase the
number of comparisons per operation to O(N).

## Optimized

`family_optimized` records N + 1 boundaries while locating the queries.
It indexes only distinct requested pairs, retaining the first query number
for each pair and a sequence of those numbers for replay. The table uses
linear probing and stays at most half full. Each slot holds a 48-bit tag
and a 16-bit query number. Zero denotes an empty slot.

The fingerprint samples the first, middle and last eight bytes and the
record length. The two length words guarantee eight bytes even when both
fields are empty. Every tag hit requires full record equality. For example,
two long keys differing only between samples still probe separately.

Scanning runs backward makes the first exact hit final. The scan stops
when every distinct query has a hit. A miss requires scanning all runs.
Solved entries remain in the table to preserve probe chains.

For U distinct queries and C bytes compared for equality, expected time
is O(N + Q + C) with well-distributed fingerprints. Shared samples can
force O((N + Q) × U) probes plus the byte comparisons. Extra space is
O(N + Q), including 8 × (N + 1) bytes of run offsets. The reverse pass
trades that storage and a second traversal for fewer key copies and the
chance to stop early. The host should measure the effect across hit rates,
duplicate counts and keys with common prefixes and suffixes.

## Matched transfer

Starting from `84a3b7e`, I copied the bucket calculation from
`7d542ef:study/kernel.rs` into the optimized Blood path. It rotates the
first and middle words by 17 and 37 bits, combines them with the last
word, then folds and multiplies the sample. The bucket uses the same
high bits and power-of-two size as Rust. Zero queries still return
before allocating or walking the runs.

Each bucket counts distinct unanswered pairs. Only a new table entry
increments it. Only the first exact match in reverse order decrements
it. A repeated run for an answered pair therefore cannot hide a different
pair with the same samples. A zero count skips both the fingerprint and
the probe. A positive count still requires the original lookup, including
full byte equality even when both hashes collide.

The per-call filter adds two bytes per bucket, at most 64 KiB for 4096
queries. At most one eighth of the buckets start occupied. Long scans
with uniformly distributed, unrelated runs should save
probes. Short scans may lose time to allocation and initialization. If
all samples collide, the filter can add work on every run without saving
a probe. The worst-case bounds above still apply.

The transfer and source review took about two minutes. An exact
token count was unavailable. The lead will compile with Blood 0.0.19 and
check exact indices, batch checksums, collision cases and timings through
`mq2`. The first trial ran under heavy CPU load, so its medians alone
cannot establish a language advantage.

## Build and verification

From the repository root, the lead can run this in the queued build
environment with a writable scratch directory in `TMPDIR`.

```sh
out=$(mktemp -d "$TMPDIR/findhound-blood.XXXXXXXX")
cp study/kernel.blood "$out/"
cd "$out"
"$HOME/.blood/toolchains/v0.0.19/blood" build kernel.blood --release \
  --emit staticlib --emit-header kernel.h -o libkernel.a
```

Use the generated header for the host ABI. The initial implementation
and source review took about four minutes. An exact
generated-token count was unavailable. No build or test was run during
implementation. Compare with the trace stage timings before attributing
any end-to-end improvement to lookup.
