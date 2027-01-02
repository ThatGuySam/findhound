"""Check the session lookup experiment independently of the Rust host."""
from collections import Counter, defaultdict
import csv
from pathlib import Path
import statistics
import sys

variants = ("native", "pack", "rust_plain", "rust_optimized", "blood_plain",
            "blood_optimized", "rust_with_pack", "blood_with_pack")


def check(ok, reason):
    if not ok:
        raise ValueError(reason)


def oracle(n):
    # Use the numeric part of each generated UID. Source is a function of
    # that number, except for deliberately missing lookups.
    ids = [i - i%11 if i%23 == 0 else i for i in range(n)]
    answer = {uid:i for i,uid in enumerate(ids, start=1)}
    def source_len(uid):
        return 5 if uid%4 == 0 else 11
    run_bytes = 8 + sum(44+source_len(uid) for uid in ids)
    page = [ids[(i*7919)%n] for i in range(80)]
    page[7], page[21] = page[0], None
    for name, queries in [("no_hits", []), ("rare", [ids[n//2]]), ("page", page), ("excluded", page)]:
        size, digest = run_bytes, 0
        for uid in queries:
            if uid is None:
                size += 8+5+7
            else:
                size += 44 + (5 if name == "excluded" else source_len(uid))
            index = 0 if name == "excluded" else answer.get(uid, 0)
            digest = (digest*1000003 + index)%4294967291
        yield name, (len(queries), size, digest)


def report(out, rounds):
    check(rounds > 0 and rounds%8 == 0, "need balanced rounds")
    cases = {(n, name):values for n in (1000,10000,100000,200000) for name,values in oracle(n)}
    runs = defaultdict(dict)
    with (out/"trials.csv").open() as f:
        for r in csv.DictReader(f):
            case = int(r["n"]),r["workload"]
            q, size, digest = cases[case]
            v, t, pos = r["variant"],int(r["round"]),int(r["position"])
            check((int(r["lookups"]),int(r["bytes"])) == (q,size), "wrong workload")
            check(int(r["output"]) == (size if v=="pack" else digest), "wrong answer")
            check(-8 <= t < rounds and 0 <= pos < 8 and v in variants, "unexpected trial")
            block = runs[case,t]
            check(pos not in block and int(r["wall_ns"]) > 0, "duplicate or invalid time")
            block[pos] = v,int(r["wall_ns"])
    rows = []
    for case in cases:
        positions, transitions = Counter(), Counter()
        series = defaultdict(list)
        for t in range(-8,rounds):
            block = runs[case,t]
            check(set(v for v,_ in block.values()) == set(variants), "missing variant")
            if t < 0:
                continue
            for pos in range(8):
                v, ns = block[pos]
                series[v].append(ns)
                positions[v,pos] += 1
                if pos:
                    transitions[block[pos-1][0],v] += 1
        for v in variants:
            check(all(positions[v,i] == rounds//8 for i in range(8)), "position imbalance")
            check(all(transitions[v,w] == rounds//8 for w in variants if w!=v), "order imbalance")
            times = series[v]
            ratio = [a/b for a,b in zip(series["native"],times)]
            rows.append([*case,v,rounds,min(times),statistics.median(times),max(times),
                         statistics.stdev(times),statistics.median(ratio) if v!="pack" else ""])
    with (out/"summary.csv").open("x") as f:
        w = csv.writer(f,lineterminator="\n")
        w.writerow("n workload variant rounds min_ns median_ns max_ns sd_ns paired_native_over_variant".split())
        w.writerows(rows)


if __name__ == "__main__":
    report(Path(sys.argv[1]), int(sys.argv[2]))
