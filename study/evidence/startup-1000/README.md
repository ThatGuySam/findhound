# Fresh command pilot

q33028 at the driver revision in source.txt ran
`python3 -B study/residency.py 1000 2 --startup`. Binary q33016 as
described in [the residency pilot](../pilot-1000/README.md). All
40 launches returned the expected source IDs in order. One new process
per observation, timed from spawn through exit. Two shuffled rounds
balance whether the saved index is allowed first. Eight observations per
ordinary search cell, four audit observations per state. These are
exploratory medians under load, in milliseconds.

| Path | Data evicted with physical reads | Repeat without physical reads |
| --- | ---: | ---: |
| Saved allowed | 17.26 | 8.68 |
| Forced full load | 32.49 | 25.42 |
| Audit, both settings combined | 135.08 | 129.96 |

The four search inputs are deploy, zebrafuse, traceneedle and the active
status filter excluding project p1. Audit goes directly to a Python
subprocess. There was no attempt to evict libraries, code or transcripts.
The saved option can fall back. One cannot infer a cache hit from the
flag alone. Short times make the CPU tick estimate noisy. The wait4
peak memory includes children and can include the parent's memory at
process creation. Do not treat it as incremental engine memory.
