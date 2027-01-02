# Findhound engine experiments

Baseline engine at 4d607632311c7a083bd293fcc78fed75bdc1c01f. The ignored
release test measures saved catalog ranking, hydration and the trace join.
Each run generates a fresh synthetic home and removes it at exit. It leaves
ordered result identities, phase timings, SQLite plans and sizes in
`local/study/LABEL`. Peak RSS columns are cumulative high water marks.
The audit query includes the review subprocess in total time.

Run from the repository root on Tiki with a fresh alphanumeric label.

```sh
mq2 submit --class build --reserve-mb 2600 -- bash study/baseline.sh 1000 smoke1 3
```

## Progress

The harness is awaiting smoke validation. Check the log, query identities,
plans and resource counters before scaling. The initial and delta passes
open separate processes with the OS cache left alone. Neither measures a
cold disk. The three catalog updates measure publication only. Trace
updates include discovery. A separate semantic workload is still needed.
