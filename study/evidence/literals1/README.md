# Transcript reader experiment

Tiki job q33083. Reproduce with the harness from 66c9a88.

    python3 -B study/prefilter.py 20000 24 literals1

Median milliseconds for a full 20,000-line read, after warmup. The
control reimplements places.scan in the driver with both switches off.
Each variant occupies each position six times across all 24 permutations.
The rare fixture still contains incidental links.

| Deployment pattern | Original | Control | Require https:// | Also guard escape regex |
|---|---:|---:|---:|---:|
| Every 199 lines | 140.01 | 140.61 | 109.90 | 109.84 |
| Every line | 323.04 | 328.48 | 332.71 | 292.01 |

All comparisons passed for line results, side effects and the full
transcript. Literal filtering alone regressed 3.0% on the dense fixture.
The combination saved 21.5% and 9.6% against original respectively.
This is a parser experiment across all host conditions. The ratios do
not measure an end-to-end indexing gain. Each of the three URL patterns
currently requires the exact lowercase scheme. Revisit the prefilter if
a future deployment or artifact pattern can match without it.
