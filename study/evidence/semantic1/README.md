# MiniLM pilot on 1,000 synthetic documents

Tiki job q33019. Reproduction tree b8368a9b6d4c6c5d914834241b850c1dca25d0c0.
Use study/minilm.sh to set up the hashed model and tokenizer, then run
from the checkout with a fresh label.

    local/study/minilm/local/env/bin/python -B study/semantic.py 1000 semantic1 2

| Phase | Observations | Min ms | Median ms | Max ms |
|---|---:|---:|---:|---:|
| New Python process, full query | 7 | 489.05 | 495.28 | 510.72 |
| Resident model, encode only | 14 | 17.79 | 18.37 | 20.14 |
| Query given a vector | 14 | 17.87 | 18.16 | 19.16 |

Use this pilot for attribution only. Host I/O pressure ranged from 14.4%
to 40.7% during the process and supplied-vector measurements. The
corresponding read_bytes deltas were zero. The new processes had access
to populated OS caches. The resident components were timed separately.
Do not sum their medians or infer a speedup from these different scopes.

The 3,485,696-byte database contained 1,000 live vectors and seven
stale perfect matches. Only 236 different inputs needed encoding in
fixture setup. This shortcut makes setup unsuitable for estimating full
index time. The separate profile shows two catalog scans, 2,000 unpacked
rows and 4,000 JSON decodes for 12 returned hits. See plans.txt for
the temporary sorts and joins. Profile timings include a fresh encoder.

All 14 supplied-vector responses matched the corresponding subprocess JSON.
The independent score and order check passed on all seven queries.
The fixture measures topic precision at 12, with a single assigned topic
per query. Calendar import, 東京, réunion and مواعيد العمل scored 12/12.
Calnedar, move appointments between accounts and fix compilation errors
scored 0/12. Preserve these observations when evaluating optimizations.
These labels and repetitive documents cannot establish general relevance.
