# Session lookup, independent implementations

![Microbenchmark at 200k](page.svg)

Job q33100 on Tiki, driver 9832dab9a5ebbf71447eb7ba8846a888457bbad3,
Rust 1.99.1, Blood 0.0.19 and Clang 23.1.5. See [inputs](sources.csv),
[raw timings](trials.csv), [statistics](summary.csv), [costs](cost.csv)
and [artifact sizes](artifacts.csv). Run via mq2 from the study checkout.

    python3 -B study/family_build.py family1 7d542efd8406ebbbf3942f317e2e615780a31360 84a3b7ed4faeaf956cc8a90cc2323ba86f48b8a8 24
    python3 -B study/kernel_chart.py local/study/family1

The build generated two exports with const byte pointers, size_t lengths
and uint64_t returns. The Rust host verified the C declarations before
linking the static Blood library. It checked empty, duplicated, mixed-case,
multilingual and embedded-NUL pairs, every query individually and ordered
checksums. A second implementation in Python verified workload sizes,
answers, order and position balance. The 4,096-key stress case was added
later and was not run here. Eight warmup rounds precede 24 measured ones.

**This is a loaded-host result.** The trial averaged 2.42 other busy cores,
16.47% CPU pressure, 30 pages swapped in and four out. These numbers
identify transfer candidates. They cannot support a language switch.

| Sessions | Native Rust map ms | Rust including packing ms | Blood including packing ms |
| ---: | ---: | ---: | ---: |
| 1,000 | 0.045 | 0.029 | 0.030 |
| 10,000 | 0.462 | 0.236 | 0.324 |
| 100,000 | 6.179 | 2.850 | 3.875 |
| 200,000 | 13.991 | 5.544 | 7.552 |

Medians for 80 lookups. Both optimized versions index distinct queries
and scan backward, skipping unlikely matches. They require the queries
in advance, whereas real helper traversal can discover more queries.
Rust rejects many candidates with bucket counts. Blood uses open
addressing and returns immediately when there are zero lookups. The
no_hits case is an empty query batch. Use excluded for 80 miss probes.
At 200k sessions the empty batch took 0.00088 ms in optimized Blood
and 1.36 ms in optimized Rust on prepacked bytes. Host packing lifted
these to 2.60 and 4.13 ms. Avoid a call entirely for an empty batch.

On the 200k page, the packed Rust baseline took 19.57 ms and the plain
Blood port took 30.53 ms. Plain Blood owns key copies, while Rust can
borrow validated string pairs and the packed Rust reader checks UTF-8.
The timed host compiles Rust inline as a module and links Blood as an
archive. Rust's separate staticlib is not used for calls and need not
retain non-exported symbols. Do not compare its size or build time to
the Blood archive as if the artifacts were equivalent. Host compilation
took 0.638 s, Blood library build 6.255 s. The full host was 4,739,856
bytes including Rust and Blood. Per-variant resource runs include fixture
construction, so their 54,484 KiB common floor masks small differences.
The one-call boundary probe is separate.
