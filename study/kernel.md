# Trace lookup comparison

Measure the known-session map in src/traces.rs Family::new and the lookup
inside starter and top. This is a component of the measured trace join.
Treat file access, SQLite decoding, parent traversal and answer hydration
as separate work. Compare the component's share with trace-stages.csv
before drawing an engine conclusion.

Input is one borrowed byte slice. The first two little-endian u32 values
are N runs and Q lookups. Next are N+Q records in order. Each is a
little-endian u32 byte count for source, that many UTF-8 bytes, a
little-endian u32 byte count for uid, then those UTF-8 bytes. No padding.
Inputs are generated and validated in the host. Strings can be empty,
non-ASCII or contain NUL. A key is the pair, case sensitive. Each query
returns the last matching one-based run index, zero if absent. No persistent
state between invocations. N <= 300000, Q <= 4096. Complete all lookups
before returning an ordered checksum. Start at zero, then for each answer
set h = (h * 1000003 + answer) % 4294967291 using u64. For correctness the
host also calls each kernel with one lookup at a time, returning the exact
index. A timed batch includes input decoding, index construction if any,
lookups, digest and cleanup. Measure host packing separately. Include
original native Rust on borrowed string pairs with no packing overhead.

Both implementation assignments use the same model, effort, 20 minutes
and 12,000 generated tokens as ceilings including fixes. Log actual usage
when available. The common host handles build and test jobs. Produce one
literal map-based version and one optimized version independently. Transfer
the better approach in the next round under matched budgets. No assumption
of a language advantage. This microbenchmark cannot establish a ship case
without end-to-end validation.
