"""Supplementary work attribution. Never mix instrumented passes with latency trials."""
import cProfile
import csv
import host_load
from contextlib import contextmanager
from pathlib import Path
import pstats
import resource
import time


@contextmanager
def attribution(out, name):
    profiler = cProfile.Profile()
    with profiler:
        yield
    stats = pstats.Stats(profiler).strip_dirs()
    with (out/(name+"-calls.csv")).open("x") as log:
        writer = csv.writer(log)
        writer.writerow(["file", "line", "function", "primitive", "calls", "self_s", "inclusive_s"])
        for key, entry in sorted(stats.stats.items(), key=lambda item: -item[1][2]):
            writer.writerow([*key, *entry[:4]])


def snapshot():
    self_usage = resource.getrusage(resource.RUSAGE_SELF)
    child = resource.getrusage(resource.RUSAGE_CHILDREN)
    counters = dict(line.split(":") for line in Path("/proc/self/io").read_text().splitlines())
    return (self_usage.ru_utime + self_usage.ru_stime + child.ru_utime + child.ru_stime,
            int(counters["rchar"]), int(counters["read_bytes"]), int(counters["write_bytes"]),
            self_usage.ru_maxrss, child.ru_maxrss)


@contextmanager
def resources(out):
    with (out/"resources.csv").open("x", buffering=1) as log:
        writer = csv.writer(log)
        writer.writerow("trial phase query wall_ns cpu_s rchar read_bytes write_bytes self_peak_kib children_peak_kib".split()+host_load.fields)

        @contextmanager
        def stage(trial, phase, query):
            host = host_load.snapshot()
            before = snapshot()
            t = time.perf_counter_ns()
            yield
            elapsed = time.perf_counter_ns()-t
            after = snapshot()
            writer.writerow([trial, phase, query, elapsed,
                             *(y-x for x,y in zip(before[:4], after[:4])), *after[4:], *host_load.delta(host)])

        yield stage
