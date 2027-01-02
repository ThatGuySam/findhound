# Identical binary calibration

Tiki jobs q33029 and q33064 at f2c9c2f84f0e34e1ee43eb8feefded1f59f25069.
Both sides used the same binary, with SHA-256 recorded in binaries.csv.

    bash study/baseline.sh 1000 paired1 2 2 3 left=target/release/finder right=target/release/finder
    python3 -B study/paired_report.py local/study/paired1 2 3

Two blocks, reversing order in block two. Each value below divides
the left sum of elapsed wall times by the right for the same block.
Read these as variation under load. Neither block qualified as idle.
This checks ordered identities on the clocked runs and full documents
in an untimed replay. It predates use of the full document handshake
on each query in the trace comparison.

| Warm workload | Before edits, range | After edits, range |
|---|---:|---:|
| Typing | 1.031–1.096 | 1.013–1.028 |
| Search without audit | 0.976–1.036 | 1.017–1.024 |
| Audit | 0.978–0.995 | 1.002–1.009 |

The 1k [trace trial](../exact1) showed at least a 1.417 ratio for
typing and 1.910 for search with row reuse in every block. The much
smaller incremental difference between rows and links needs more
evidence. Two blocks on another workload cannot establish a noise
threshold or a confidence interval for a different experiment.
