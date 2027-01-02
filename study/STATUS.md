# Engine experiment

Base 4d607632311c7a083bd293fcc78fed75bdc1c01f on experiment/engine-study.
Independent baseline source review queued as q33005. Synthetic fixtures only.
Next run the instrumented production engine at 1k and 10k, inspect plans,
stage costs and disk traffic before selecting the matched Rust and Blood kernels.
No merge or installation. Keep bulky disposable output under ignored local/study.

The concurrent saved-index pilot at 116d631 covers full trace discovery and
the first three updates. The complementary residency experiment compares
that index after three edits with a full in-memory load. It times a parent
writing one query through a pipe until the ordered ID response, and times
the engine alone. The pilot limits traces and reviews to 1,000 transcripts.
It requests eviction of disposable DB and index pages only. Check cache.csv
for residual pages and launch read_bytes before claiming a disk-cold sample.
No eviction of executable, library or OS caches. Do not combine these two
fixtures in a single speed ratio.

    export PATH="$HOME/.cargo/bin:$PATH"
    cargo build --release --locked --offline --features engine-study -j2
    python3 -B study/residency.py 1000 3

Use mq2 for both commands. Outputs under local/study/pilot-1000.
