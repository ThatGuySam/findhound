# Reusing MiniLM inputs within an indexing batch

Tiki q33090. Run with the pinned model and environment from study/minilm.sh.

    local/study/minilm/local/env/bin/python -B study/embed.py 1000 reuse1 4

Medians across four alternating blocks on a busy host. All 80 invocations
passed exact comparisons of ordered keys, timestamps, vector bytes and
reported counts. See source.txt for the source tree and model hashes.
The patch uses a 256-entry cache for exact input strings and skips
constructing the encoder on empty batches. No data crosses invocations.

| Corpus | Keys / distinct inputs | First pass, original → reuse (s) | Unchanged (ms) | Edited (ms) |
|---|---:|---:|---:|---:|
| Default limit | 250 / 224 | 5.28 → 8.03 | — | — |
| Repetition | 1,000 / 236 | 43.42 → 10.17 | 368 → 11 | 411 → 431 |
| Unique | 1,000 / 1,000 | 38.21 → 37.99 | 204 → 13 | 367 → 490 |
| Approved only | 250 / 66 | 9.38 → 3.65 | 265 → 8 | 377 → 336 |

Three documents changed in the edited trial, one eligible under the
approval restriction. Default-batch reuse ranged from 4.55 to 11.68 s.
The observed default regression and mixed edit results rule out a
blanket recommendation. The no-change improvement merits a separate
patch if skipping model initialization and its errors is acceptable.
The large repetition speedup depends on reuse distance and cannot
predict the benefit on a private collection.

## Original engine stage profiles

Jobs q33066 and q33067 used the same model on an overlapping fixture.

    local/study/minilm/local/env/bin/python -B study/semantic_stages.py 1000 embed1 4
    local/study/minilm/local/env/bin/python -B study/semantic_stages.py 10000 embed10k1 4

Full embedding took 20.38 s and 190.95 s, one observation each.
With 10k live records the median full resident query took 309.52 ms
across 28 observations. Isolated medians were 115.60 ms for catalog
keys and 109.18 ms for metadata, versus 17.75 ms for dot products.
These separately measured components are non-additive. See
[1k](../embed1), [10k](../embed10k1) and [projection](../projection1).
The [10k retrieval-only fixture](../semantic10k1) reuses identical
input strings at setup and lacks older copies. Keep it separate.
