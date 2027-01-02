# Build parallelism and prefix search

q33082 ran `python3 -B study/build_matrix.py worker10k 10000 6 0da7502`.
Driver introduced in 704f651. source.txt lists the Rust revision before
the experimental edits, the instrumented binary digest and toolchain.
Each of the three overlap groups yielded identical index bytes across
all 42 builds, including the six warmups. Groups differ intentionally.
The slice change replaces the per-prefix range vector with a direct
partition search over the existing offsets.

Median milliseconds across six balanced blocks, excluding block -1.
Each column corresponds to an independent series. Two workers is the
ordinary setting when the engine sees four CPUs.

| Copies added | Workers | Original wall | Direct slice wall | Original CPU |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 1 | 108.03 | 107.58 | 90.42 |
| 0 | 2 | 80.73 | 79.07 | 90.73 |
| 0 | 4 | 73.27 | 68.01 | 103.95 |
| 1,000 | 1 | 162.26 | 174.32 | 118.68 |
| 1,000 | 2 | 142.45 | 176.52 | 128.32 |
| 1,000 | 4 | 183.31 | 179.12 | 163.56 |
| 5,000 | 1 | 261.05 | 247.45 | 211.74 |
| 5,000 | 2 | 226.33 | 216.58 | 274.27 |
| 5,000 | 4 | 259.37 | 358.18 | 430.33 |

Increasing the worker count raises CPU cost as overlap grows. The
[bundled SQLite probe](../cpu-10000/bundled.csv) shows how a limited
worker range can still require global duplicate detection. Direct slice
timings vary in both directions. With 5,000 extra copies and four
workers they range from 262.7 to 460.9 ms against 219.4 to 346.5 ms.
These short samples under load justify neither changing the worker
default nor claiming that removing the allocation helps overall.
