# Reducing catalog work in local MiniLM retrieval

Job q33088 ran
`local/study/minilm/local/env/bin/python -B study/projection.py 1000 projection1 6`.
See source.txt for the driver revision and all model and patch hashes.
The 1,000 records share 236 distinct model inputs and include 100
additional older copies. Seven perfect matches point to removed keys.

Six balanced orders per question after warmup, 42 resident measurements
per variant, including encoding each question with the same loaded
MiniLM. Compare within this fixture. Wall time comes from responses.csv.
CPU comes from the surrounding resources.csv interval.

| Variant | Median wall ms | Range ms | Median CPU ms |
| --- | ---: | ---: | ---: |
| Original | 45.37 | 38.38–284.05 | 81.37 |
| Keys only for live set | 40.50 | 32.68–153.03 | 70.11 |
| Also hydrate only selected keys | 31.80 | 26.54–196.86 | 56.90 |

The two changes together lowered the observed median by 29.9%. The
spread and host pressure rule out treating this as an idle result.
The seven fresh process samples per variant include model startup,
without data eviction. Their medians were 849.91, 572.31 and 781.36 ms
respectively. These are too few and variable to conclude that the
second change helps fresh launches.

Every timed response matched the baseline byte for byte. Keys and
scores also matched the independent fixture calculation. The collision,
stale-only and empty cases passed. Reversing insertion order changed
10 to 12 positions per query in the original and both variants. On
each fixed database they agreed. The fixture has many equal scores.
The existing sort preserves SQL scan order among ties, and that order
is unspecified. A deterministic secondary sort would change semantics.

The patch preserves the [baseline quality limitations](../semantic1/README.md).
On malformed data the original can fail while decoding unrelated rows
which these projections skip. Keep this a candidate pending broader
validation and a decision on error behavior.
