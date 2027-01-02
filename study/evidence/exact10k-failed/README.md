# Failed cold-page verification at 10k

q33103, driver dc89fb73036e2bdfef59767dd88c544cd999ca45.
After three complete initial blocks, the next request failed the
tracequartz excerpt check in fingerprint. That is block 3, position 0,
base, first request after requested eviction. Ordered identities had
passed. The previous session reported 49.64% host I/O pressure. The
Rust engine only reads an excerpt if time remains in its 150 ms trace
budget. Timeout is plausible, but the original harness did not log
the failed request's timing, so the cause remains unconfirmed.

    bash study/baseline.sh 10000 exact10k 2 6 5 --verified base=local/study/certified1/base rows=local/study/certified1/rows links=local/study/certified1/links

The raw files are partial. Exclude this run from performance claims.
The next trials record failed document timing and empty excerpt positions.
A separate pre-read trial tests warm data without changing deadlines.
