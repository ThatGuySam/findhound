# Calibration using the verified protocol

q33133. All three labels in this directory denote the same base binary.
See binaries.csv. Six blocks repeat the cyclic orders twice. Three warm
repetitions per block. Full document checks passed on all 3,780 replies.

    bash study/baseline.sh 1000 verifiedAA 2 6 3 --verified base=local/study/certified1/base rows=local/study/certified1/base links=local/study/certified1/base
    python3 -B study/paired_report.py local/study/verifiedAA 6 3

Median paired typing ratios across label comparisons and phases were
0.978–1.031. Individual block ratios ranged from 0.703 to 1.489.
For all warm non-audit queries the median ratios were 1.007–1.034
and the extremes 0.893 and 1.262. The 1k row reuse improvement exceeded
the typical calibration variation. Small differences between row reuse
and helper links need more data. Calibration under load measures noise
in this particular trial and does not establish a universal threshold.
