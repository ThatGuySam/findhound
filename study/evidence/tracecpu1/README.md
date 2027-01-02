# Rust CPU samples at 10,000 records

Job q33022, checkout 66c9a88b22f87cf4cd0e59dc7e755ce726a394cf.

    bash study/profile-traces.sh 10000 tracecpu1 10

Frame pointers, debug symbols and gperftools sampling at 500 Hz.
The profile excludes audit, which runs in a separate Python process.
All 250 result lists per phase passed. Use the folded stacks and
graphs to locate work. Instrumented elapsed times include profiler
overhead. The build has just 92 samples. Do not infer small differences.
The separate Python call profiles cover the scanner, including a sample
of 1,000 transcript reads. The SQLite plans are in plans.txt.

![Build, 92 samples](build.svg)
![Initial search, 787 samples](initial.svg)
![Search after three edits, 795 samples](delta.svg)
