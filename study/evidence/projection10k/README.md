# MiniLM query projection at 10k

q33089 ran `local/study/minilm/local/env/bin/python -B study/projection.py 10000 projection10k 6`.
See [1k protocol](../projection1/README.md) and source.txt for hashes.
10,000 live vectors from 282 distinct strings, 1,000 extra older copies,
seven stale matches. Top 12, exact scores, key-only results, full JSON,
key collision, stale-only and empty cases passed. Every query changed
all 12 key positions on reverse insertion, identically in all variants.

| Variant | Resident median ms | Range ms | Median CPU ms | Fresh process median ms |
| --- | ---: | ---: | ---: | ---: |
| Original | 297.98 | 261.23–1604.24 | 343.69 | 795.93 |
| Select live keys | 213.39 | 183.79–332.46 | 269.59 | 756.14 |
| Also fetch only selected rows | 124.96 | 103.59–391.01 | 189.33 | 655.47 |

The first change reduced resident median time by 28.4%. The second
reduced that median by another 41.4%, or 58.1% overall. Each resident
series has 42 calls after warmup. Each fresh series has seven launches
without cache eviction. Individual resident calls are too short to meet
the study's host-idleness test. These are exploratory observations.
