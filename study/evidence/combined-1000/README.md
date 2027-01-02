# Residency and command startup at 1k

q33096 ran `bash study/scale-residency.sh 1000 21` at the revision in
source.txt. q33016 binary as in [the first pilot](../pilot-1000/README.md).
All 836 ordered responses and 40 fresh command launches passed.
Separate timings for cold launches and repeats are in startup.csv.
sessions.csv now has valid independent clocks. Neither warm session
meets the idle screen. Saved runs precede loaded runs, so avoid causal
speed comparisons. The 360 non-audit warm requests in each mode include
20 repetitions of 18 different inputs. Wall latency ends on receipt
of the ID response, excluding display. The saved p50, p95 and p99 were
1.40, 2.40 and 3.08 ms, with 701 serial requests per second excluding
driver pauses. The separate audit subprocess had a median of 125 ms.
