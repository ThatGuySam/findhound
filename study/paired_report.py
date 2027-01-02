"""Summarize complete interleaved sessions. Keep the original row-level CSVs."""
import csv
import host_load
import math
import statistics
import sys
from collections import defaultdict
from pathlib import Path

from run import queries

prefix = queries[:6]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def summary(values):
    ordered = sorted(values)
    n = len(ordered)
    def tail(p):
        return ordered[(n*p+99)//100-1] / 1e6 if n*(100-p) >= 100 else ""
    return [n, statistics.median(values)/1e6, tail(95), tail(99),
            statistics.mean(values)/1e6, n*1e9/sum(values)]


def analyze(folder, blocks, repeats):
    def read(name):
        with (folder/(name+".csv")).open(newline="") as f:
            return list(csv.DictReader(f))

    variants = [row["variant"] for row in read("binaries")]
    count = len(variants)
    require(count >= 2 and len(set(variants)) == count and blocks % count == 0
            and min(blocks, repeats) > 0, "bad design")
    design = [(b, p, variants[(b+p)%count]) for b in range(blocks) for p in range(count)]
    output, comparisons = [], []
    verified = set()
    for phase in ("initial", "delta"):
        checks = read(phase+"-responses")
        require([(r["variant"], r["query"]) for r in checks] ==
                [(v, q) for v in variants for q in queries], "missing response check")
        for r in checks:
            require(len(r["reference_sha256"]) == 64 and
                    r["reference_sha256"] == r["actual_sha256"], "response mismatch")
        hashes = {(r["variant"],r["query"]):r["actual_sha256"] for r in checks}
        sessions = read(phase+"-process")
        def key(r):
            return int(r["block"]), int(r["position"]), r["variant"]
        require(list(map(key, sessions)) == design, "missing session")
        noisy = {int(r["block"]) for r in sessions
                 if not -0.1 <= float(r["other_busy_cores"]) <= 1.0}
        active = {int(r["block"]) for r in sessions if not host_load.idle(r)}
        data = defaultdict(lambda: defaultdict(lambda: defaultdict(list)))
        timings = iter(read(phase+"-pairs"))
        for s in sessions:
            b, _, v = key(s)
            def add(group, measurement, ns):
                require(ns > 0, "invalid time")
                data[group, measurement][v][b].append(ns)
            launch = int(s["launch_ns"])
            add("launch", "wall", launch)
            add("open", "engine", int(s["open_ns"]))
            first = ["calendar", "tracequartz", "orichalcum"][b//count%3]
            for i in range(-1, repeats+1):
                state = "first" if i < 0 else "prime" if i == 0 else "warm"
                for q in ([first] if i < 0 else queries):
                    r = next(timings)
                    require(key(r) == key(s) and r["query"] == q and int(r["round"]) == i
                            and r["state"] == state, "unexpected timing order")
                    digest = r.get("verified_sha256", "")
                    verified.add(bool(digest))
                    if digest:
                        require(digest == hashes[v, q], "timed response differs from replay")
                    wall = int(r["wall_ns"])
                    if i < 0:
                        add("launch_and_first", "wall", launch+wall)
                        add("first_"+q, "wall", wall)
                    if i <= 0:
                        continue
                    groups = ["all", "query "+q]
                    if q != "audit:claude":
                        groups.append("search")
                    if q in prefix:
                        groups.append("typing")
                    for name in groups:
                        add(name, "wall", wall)
                        add(name, "engine", int(r["total_ns"]))
        require(next(timings, None) is None, "extra timings")
        for (group, metric), series in data.items():
            for population, omitted in [("all", set()), ("quiet", noisy), ("idle", active)]:
                included = sorted(set(series[variants[0]]) - omitted)
                if not included:
                    continue
                meta = [phase, population, group, metric, len(included)]
                for v in variants:
                    output.append([*meta, v, *summary([t for b in included for t in series[v][b]])])
                    if v == variants[0]:
                        continue
                    ratios = [sum(series[variants[0]][b])/sum(series[v][b]) for b in included]
                    comparisons.append([*meta, variants[0], v, min(ratios),
                                        statistics.median(ratios), max(ratios),
                                        sum(x > 1 for x in ratios)])
    require(len(verified) == 1, "partial verification coverage")
    print("Timed validation:", "full documents" if True in verified else "ordered identities")
    columns = "phase population workload endpoint blocks "
    for name, fields, rows in [
        ("latency", "variant n median_ms p95_ms p99_ms mean_ms reciprocal_mean_hz", output),
        ("speedup", "baseline variant min_ratio median_ratio max_ratio faster_blocks", comparisons),
    ]:
        with (folder/(name+".csv")).open("w", newline="") as f:
            writer = csv.writer(f, lineterminator="\n")
            writer.writerow((columns+fields).split())
            writer.writerows(rows)


if __name__ == "__main__":
    folder, blocks, repeats = sys.argv[1:]
    analyze(Path(folder), int(blocks), int(repeats))
