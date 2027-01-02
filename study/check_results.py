"""Check the full-trace fixture by construction, without using the engine."""
import csv
from pathlib import Path
import sys
import uuid


def expected(n, mode):
    def newest(step, limit, skip=0):
        # Review hits and trace-only hits tie on timestamp, then sort by ID.
        return [i for i in reversed(range(0, n, step)) if i%4 != 3 and i >= skip
                and (step != 101 or i%8 != 4)][:limit]

    # At all four study sizes at least 80 short conversations have the
    # exact title word or prefix. They outrank files and long transcripts.
    # Age bonuses are zero for the fixed 2023 timestamps. Updated time
    # breaks remaining ties, with the three edits below the top 80.
    def top(match):
        hits = []
        for i in reversed(range(n)):
            if i%4 != 3 and i%100 and match(i):
                hits.append(i)
                if len(hits) == 80:
                    return hits
        raise ValueError("fixture too small for common-term ranking checks")

    calendar = top(lambda i: i%7 == 0)
    return {
        **dict.fromkeys(("c", "ca", "cal", "cale", "calen", "calendar", "calendar import"), calendar),
        "calendar -status:archived": top(lambda i: i%7 == 0 and i%5),
        "東京": top(lambda i: i%7 == 2),
        "réunion": top(lambda i: i%7 == 3),
        "overlapping": top(lambda i: i%10 == 0),
        "calnedar": [],
        "move appointments between accounts": [],
        "zznomatch": [],
        "ignoredzircon": [],
        "calltanzanite": [4],
        "resultjasper": [4],
        "calltanzanite -source:codex": [],
        "orichalcum": [42],
        "promptberyl": [5, 6],
        "helperagate": [5],
        "hiddenopal": [8],
        "tracequartz": newest(997, 40),
        # The review index is deliberately not refreshed after three edits.
        # Review results ignore a transcript if its stamp is stale.
        "audit:claude": newest(101, 80, 3 if mode == "delta" else 0),
        "amended": [2, 1, 0] if mode == "delta" else [],
        'project:"Orchard 2" -source:files': [
            i for i in range(n-1, -1, -1)
            if str(i%32).startswith("2") and i%4 != 3
        ][:80],
    }


def decode(identity, n):
    source, uid = identity.split(":")
    i = uuid.UUID(uid).int-1
    if not 0 <= i < n or source != ("Files" if i%4 == 3 else "Codex" if i%8 == 4 else "Claude Code"):
        raise ValueError(f"unexpected identity {identity}")
    return i


def verify(folder, n, rounds, queries, reference=None):
    for mode in ("initial", "delta"):
        oracle = expected(n, mode)
        if set(queries) - oracle.keys():
            raise ValueError("missing fixture expectation")
        first = {}
        if reference:
            with (reference/f"{mode}.csv").open() as f:
                first = {r["query"]: r["ids"] for r in csv.DictReader(f) if r["round"] == "0"}
            if set(first) != set(queries):
                raise ValueError("different reference workload")
        with (folder/f"{mode}.csv").open() as f:
            rows = csv.DictReader(f)
            for t in range(rounds):
                for q in queries:
                    r = next(rows)
                    if (r["round"], r["query"]) != (str(t), q):
                        raise ValueError(f"missing or reordered row {mode} {t} {q}")
                    ids = [decode(k, n) for k in r["ids"].split("|") if k]
                    if len(ids) > 80 or len(ids) != len(set(ids)):
                        raise ValueError(f"limit or duplicate failure {q}")
                    if ids != oracle[q]:
                        raise ValueError(f"{mode} {t} {q}: got {ids}, expected {oracle[q]}")
                    if first.setdefault(q, r["ids"]) != r["ids"]:
                        raise ValueError(f"result order changed {mode} {t} {q}")
            if next(rows, None) is not None:
                raise ValueError("unexpected extra results")
        print(mode, "verified", rounds*len(queries), "result lists")


if __name__ == "__main__":
    from run import queries
    folder, n, rounds, reference = sys.argv[1:]
    verify(Path(folder), int(n), int(rounds), queries, Path(reference))
