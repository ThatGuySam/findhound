# Reuse trace session rows during typing

The first 1,000-record pilot attributed 74.5% of warm engine time to
trace joining, excluding audit and round zero before edits. Test the
cost of retaining a single read connection and ordered session rows per
typing thread. Check database identity, mode and ownership on each
eligible request. Read data_version inside a transaction and refresh on
change. Always compute matches, filters and snippets afresh. The timer
must finish before another request can reuse that connection.

Compare against cd0f884 in the study checkout. Run the release tests
in a disposable home first. Then run the paired harness there with

    bash study/baseline.sh 1000 cache1 2 6 3 base=target/release/finder rows=../findhound-engine-trace/target/release/finder

Check response hashes and ordered IDs before interpreting latency.
Measure retained memory, writer concurrency and fresh-process overhead.
This candidate is experimental.
