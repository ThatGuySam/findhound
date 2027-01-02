# Residency smoke test

q33020 ran `python3 -B study/residency.py 1000 3` at the driver revision
in source.txt. The q33016 executable was built with engine-study and
cached dependencies. Its last known committed source inputs were
98b4f2827cfef885afe9b9e71d3e64773cb7abf3. A clean tree at compile time
was not independently recorded. q33026 ran
`python3 -B study/check_residency.py local/study/pilot-1000 1000 3`
and verified all 152 ordered replies against the fixture arithmetic.

Both eviction attempts left zero bytes resident in the measured files.
Launch read_bytes was 278,528 with the saved index and 172,032 when
loading the catalog. Both warm launches reported zero physical reads.
This measures index readiness in the probe without a full checksum,
excluding the first query. These samples cannot establish a speed ratio.

**Invalid columns** in sessions.csv are wall_ns and other_busy_cores.
The inner timer replaced the outer start point. Use the independent
outer phase timers in phases.csv and per-request timers in queries.csv.
The raw failed measurements remain here for audit. Commit 85cdd5e
separates the timers, checks for a truncated session and measures host
pressure. Treat this pilot as a functionality check only.
