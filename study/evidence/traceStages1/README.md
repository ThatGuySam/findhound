# Where the trace join spends time

Job q33033 at 66c9a88b22f87cf4cd0e59dc7e755ce726a394cf ran
`bash study/trace-stages.sh 10000 traceStages1 4` via mq2. Both phases
passed 104 ordered result checks each. The 200 instrumented rows exclude
the separate audit subprocess. The test engine runs with a 150 ms
matching budget which starts *after* loading runs and gathering families.
High memory stalls and other CPU activity in stages.csv preclude claims
about idle latency.

Sum the nanoseconds in trace-stages.csv over the 126 joins with round
greater than zero and positive runs_ns, both phases together. This
excludes priming, bypasses and the separate audit command. Each share
weights observations by elapsed join time.

| Step | Total ms | Share |
| --- | ---: | ---: |
| Parse and open | 9.85 | 1.1% |
| Load ordered runs | 721.81 | 79.4% |
| Construct family lookup | 54.53 | 6.0% |
| Gather existing hits | 3.75 | 0.4% |
| Match steps | 20.15 | 2.2% |
| Load excerpts | 11.62 | 1.3% |
| Return and cleanup | 87.44 | 9.6% |

The initial and delta search processes each reported zero physical read
bytes. The populated query plan scans runs and sorts with a temporary
B-tree. This supports testing reuse of decoded session rows. A faster
family map alone leaves those reads, decoding and cleanup intact. The
lookup kernel also performs probes which can occur outside construction,
so 6% is not an upper bound on its combined effect.

Compare with the [separate CPU samples](../cpu-10000/README.md). That
fixture has fewer trace sessions, so do not pool or divide their timings.
