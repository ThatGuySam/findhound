# Original MiniLM retrieval across four scales

Tiki jobs q33019, q33068, q33069 and q33070. Use the pinned CPU model
in study/minilm.sh and run the commands below from the checkout.

    local/study/minilm/local/env/bin/python -B study/semantic.py 1000 semantic1 2
    local/study/minilm/local/env/bin/python -B study/semantic.py 10000 semantic10k1 3
    local/study/minilm/local/env/bin/python -B study/semantic.py 100000 semantic100k1 3
    local/study/minilm/local/env/bin/python -B study/semantic.py 200000 semantic200k1 3

| Documents | New process ms | Encode ms | Given a vector ms | Given a vector CPU s | DB bytes |
|---|---:|---:|---:|---:|---:|
| [1,000](../semantic1) | 495.28 | 18.37 | 18.16 | 0.036 | 3,485,696 |
| [10,000](../semantic10k1) | 749.44 | 21.49 | 209.63 | 0.268 | 34,013,184 |
| [100,000](../semantic100k1) | 3,304.93 | 29.78 | 2,569.61 | 2.381 | 339,562,496 |
| 200,000 | 5,747.04 | 21.25 | 5,234.48 | 4.815 | 679,243,776 |

Medians under load. Seven new process runs per size with populated OS
caches. The other columns use separate intervals across 14 observations
at 1k and 21 at each larger size. The 200k supplied-vector range was
4.78–10.08 seconds. Median physical read delta was zero at each size.
The 200k median logical read count was 1,565,156,604 bytes. The separate
call profile shows 400,000 record unpacks and 800,000 JSON decodes for
a 12-hit request. The parent high-water mark reached 227,288 KiB with
the synthetic fixture in memory.

Each supplied-vector response matched the same query in a fresh process.
Scores and order passed the fixture calculation. At every scale calendar
import, 東京, réunion and مواعيد العمل scored 12/12 for topic relevance.
Calnedar, move appointments between accounts and fix compilation errors
scored 0/12. Beyond 1k there were only 282 unique model inputs. Repeated
vectors and ties limit generalization. No inference or model change was
used to improve retrieval scores. Test the catalog projection first.
