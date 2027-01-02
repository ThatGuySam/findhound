# Original application build cost

Job q33031 ran the following through mq2, from the experimental checkout.

    python3 -B study/build_cost.py 4d607632311c7a083bd293fcc78fed75bdc1c01f rustBase1

See source.txt, cost.csv and binary.txt. Default features, dependencies
cached offline, clean target for the first release build. Check and test
reuse artifacts in that target. No host idle screen. 44 tests passed,
none failed, none ignored. The first release build took 103.49 s,
the initial check 13.55 s and test compilation 10.93 s. The unchanged
calls took 77, 45 and 35 ms. Running the tests took 1.56 s.
