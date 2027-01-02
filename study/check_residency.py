"""Check ordered answers against fixture arithmetic without importing the engine or generator."""
import argparse
import csv
import hashlib
import json
import math
from pathlib import Path


def oracle(n):
    if n < 1000:
        raise ValueError("Top-80 shortcut requires at least 1000 synthetic records")
    # Timestamps decrease with i. The long records at multiples of 500
    # lose the brevity bonus. There are over 80 short full matches for
    # each common term before any partial or long record is needed.
    def first(predicate):
        result = []
        for i in range(n):
            if predicate(i):
                result.append(i)
                if len(result) == 80:
                    break
        return result

    deploy = first(lambda i: i % 6 in (0, 5) and i % 500 != 0)
    # Only the first thousand transcripts are in the secondary databases.
    # Equal event times break ties by descending uid for trace, path for audit.
    cases = {
        "": list(range(80)),
        "d": [], "de": [], "dep": [], "depl": deploy, "deploy": deploy,
        "deploy cache": first(lambda i: i % 6 == 0 and i % 500 != 0),
        "deploy -repo:r3": first(lambda i: i % 6 in (0, 5) and i % 500 != 0 and i % 16 != 3),
        "repo:r3": first(lambda i: i % 16 == 3),
        "status:active -project:p1": first(lambda i: i % 3 != 0 and i % 8 != 1),
        "zebrafuse": [0],
        "deply": [], "restore previous version": [],
        "réparer": first(lambda i: i % 6 == 2 and i % 500 != 0),
        "検索": [],  # Two characters, title only.
        "проверка": first(lambda i: i % 6 == 4 and i % 500 != 0),
        "traceneedle": list(reversed(range(0, 1000, 101))),
        "audit:claude": sorted(range(0, 1000, 113),
                               key=lambda i: f"worktree{i%64}/{i:012}", reverse=True),
        "nomatchxyz": [],
    }
    return {q: [["Claude Code", f"01234567-1234-4567-89ab-{i:012}",
                 "omission" if q == "audit:claude" else None] for i in indexes]
            for q, indexes in cases.items()}


def require(condition, failure):
    if not condition:
        raise ValueError(failure)


def verify(folder, n, rounds, profile):
    expected = oracle(n)
    if profile:
        del expected["audit:claude"]
    counts = {f"{mode}-{state}": rounds if state == "warm" else 1
              for mode in ("saved", "loaded") for state in ("evicted", "warm")}
    pending = {(label, q) for label in counts for q in expected}
    with (folder/"ids.jsonl").open() as answers:
        for line in answers:
            size, label, q, ids = json.loads(line)
            require(size == n and (label, q) in pending, f"unexpected answer {label} {q!r}")
            pending.remove((label, q))
            if ids != expected[q]:
                for i in range(max(len(ids), len(expected[q]))):
                    if ids[i:i+1] != expected[q][i:i+1]:
                        raise ValueError(f"{label} {q!r} at {i}: got {ids[i:i+1]}, expected {expected[q][i:i+1]}")
    require(not pending, f"missing answers {pending}")
    fingerprints = {q: hashlib.sha256(json.dumps(ids).encode()).hexdigest()
                    for q, ids in expected.items()}
    rows = []
    expected_keys = {(label, r, q) for label in counts for r in range(counts[label]) for q in expected}
    with (folder/"queries.csv").open() as src:
        for row in csv.DictReader(src):
            q = row["query"]
            key = row["mode"], int(row["round"]), q
            require(key in expected_keys and int(row["n"]) == n, f"unexpected trial {key}")
            expected_keys.remove(key)
            require(row["sha256"] == fingerprints[q] and int(row["count"]) == len(expected[q]),
                    f"ordered IDs changed in {key}")
            require(0 <= int(row["rank_ns"]) + int(row["hydrate_ns"]) <= int(row["engine_ns"])
                    <= int(row["wall_ns"]), f"bad timing in {key}")
            rows.append(row)
    require(not expected_keys, f"missing {len(expected_keys)} trials")
    print(f"Verified all {len(rows)} ordered results against fixture expectations")
    return rows


def summary(folder, rows):
    # Never include the first pass in a steady-state percentile.
    with (folder/"steady.csv").open("w", newline="") as out:
        w = csv.writer(out)
        w.writerow(["mode", "workload", "clock", "samples", "p50_ms", "p95_ms", "p99_ms",
                    "serial_qps", "mean_ms", "sd_ms"])
        for label in ("saved-warm", "loaded-warm"):
            for audit in (False, True):
                group = [r for r in rows if r["mode"] == label and int(r["round"]) > 0
                         and (r["query"] == "audit:claude") == audit]
                if not group:
                    continue
                for metric in ("wall_ns", "engine_ns"):
                    vals = sorted(int(r[metric])/1e6 for r in group)
                    size = len(vals)
                    mean = sum(vals)/size
                    sd = math.sqrt(sum((v-mean)**2 for v in vals)/size)
                    # Suppress percentiles if fewer than one sample occupies the tail.
                    quantiles = [vals[math.ceil(size*p/100)-1] if size*(100-p) >= 100 else ""
                                 for p in (50, 95, 99)]
                    w.writerow([label, "audit" if audit else "mixed", metric[:-3], size,
                                *quantiles, 1000/mean, mean, sd])


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("size", type=int)
    parser.add_argument("rounds", type=int)
    parser.add_argument("--profile", action="store_true")
    args = parser.parse_args()
    data = verify(args.folder, args.size, args.rounds, args.profile)
    if not args.profile:
        summary(args.folder, data)
