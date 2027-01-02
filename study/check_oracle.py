"""Replay the committed pilot and verify that corrupt answers fail closed."""
import csv
import os
from pathlib import Path
import tempfile

from check_results import expected, verify
from response_check import fingerprint
from run import queries, repo


def rejects(fn, *args):
    try:
        fn(*args)
    except ValueError:
        return
    raise AssertionError("accepted a corrupt answer")


def main():
    for n in [1000, 10000, 100000, 200000]:
        for phase in ("initial", "delta"):
            oracle = expected(n, phase)
            if oracle.keys() != set(queries) or any(len(a) > 80 for a in oracle.values()):
                raise ValueError("incomplete or oversized expectation")
    folder = repo/"study"/"evidence"/"smoke1"
    verify(folder, 1000, 3, queries)
    with (folder/"initial.csv").open() as stream:
        rows = list(csv.DictReader(stream))
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
        for q in queries:
            altered = []
            for row in rows:
                if row["query"] == q:
                    ids = row["ids"].split("|") if row["ids"] else []
                    changed = ids[::-1] if len(ids) > 1 else [] if ids else rows[0]["ids"].split("|")[:1]
                    row = dict(row, ids="|".join(changed))
                altered.append(row)
            with (Path(tmp)/"initial.csv").open("w", newline="") as stream:
                writer = csv.DictWriter(stream, rows[0].keys())
                writer.writeheader()
                writer.writerows(altered)
            # The mutation is identical on all rounds. A mere repeatability
            # check would pass and try to open the absent delta file.
            rejects(verify, Path(tmp), 1000, 3, queries)
    rejects(fingerprint, "tracequartz", [{"found":"In a reply", "text":""}])
    rejects(fingerprint, "hiddenopal", [{"text":"synthetic_private_marker"}])
    rejects(fingerprint, "promptberyl", [{"found":"In a reply"}, {"text":"promptberyl"}])
    rejects(fingerprint, "audit:claude", [{"rule":"omission", "excerpt":""}])
    print("Rejected", len(queries), "consistent ID mutations and four damaged responses")


if __name__ == "__main__":
    main()
