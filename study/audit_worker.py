"""Isolate the cost of invoking unmodified review.main in a fresh process."""
import csv
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import time

from python_cost import resources
from run import repo, row, transcript


def worker():
    home = Path(os.environ["FINDHOUND_HOME"])
    if home != Path.home() or (home/".synthetic").read_text() != "audit-pilot":
        raise ValueError("expected isolated fixture")
    sys.path.insert(0, str(repo))
    import review
    print("ready", flush=True)
    for line in sys.stdin:
        sys.argv = ["review.py", "--", json.loads(line)]
        if review.main():
            raise RuntimeError("review failed")
        sys.stdout.flush()


def compare(out, home, n, rounds):
    sys.path.insert(0, str(repo))
    import review
    path = home/"claude-review.sqlite"

    def document(i):
        return home/(row(i)["uid"]+".jsonl")

    def record(i):
        p = document(i)
        return str(p), review.stamp(p), json.dumps(list(review.inspect_file(p)))

    # Untimed load. All documents have the same date. Every tenth has
    # an omission. Populate via the production inspector in one transaction.
    def rows():
        for i in range(n):
            text = "".join(transcript(0 if i%10 == 0 else 1))
            text = text.replace(row(0 if i%10 == 0 else 1)["uid"], row(i)["uid"])
            if i == 20:
                text = text.replace("last page.", "last page. token=synthetic_private_marker")
            document(i).write_text(text)
            yield record(i)

    db = sqlite3.connect(path)
    with db:
        db.execute("CREATE TABLE reviews(path TEXT PRIMARY KEY,stamp TEXT,hits TEXT)")
        db.executemany("INSERT INTO reviews VALUES(?,?,?)", rows())
    keys = [row(i)["uid"] for i in reversed(range(0, n, 10))]
    cases = ["", "omission", "page:2", "zznomatch", "page:1", row(20)["uid"]]
    with resources(out) as stage, (out/"audit.csv").open("x", buffering=1) as f:
        log = csv.writer(f)
        log.writerow("block position variant query ns hits sha256".split())
        start = time.perf_counter_ns()
        with subprocess.Popen([sys.executable,"-B",str(Path(__file__).resolve()),"--worker"],
                              stdin=subprocess.PIPE,stdout=subprocess.PIPE) as child:
            if child.stdout.readline() != b"ready\n":
                raise ValueError("worker did not start")
            (out/"launch_ns.txt").write_text(str(time.perf_counter_ns()-start)+"\n")
            for block in range(-1, rounds+2):
                if block == rounds:
                    with document(n-10).open("a") as stream:
                        stream.write("{}\n")
                    keys.pop(0)
                if block == rounds+1:
                    with db:
                        db.execute("INSERT OR REPLACE INTO reviews VALUES(?,?,?)", record(n-10))
                    keys.insert(0,row(n-10)["uid"])
                for idx, q in enumerate(cases):
                    expected = (keys[80:160] if q == "page:2" else [] if q == "zznomatch"
                                else [q] if q == cases[-1] else keys[:80])
                    replies = []
                    for pos, variant in enumerate(["fresh","resident"][::1 if (block+idx)%2 == 0 else -1]):
                        with stage(block,variant,q):
                            begin = time.perf_counter_ns()
                            if variant == "fresh":
                                raw = subprocess.check_output([sys.executable,"-B",str(repo/"review.py"),"--",q])
                            else:
                                child.stdin.write(json.dumps(q).encode()+b"\n")
                                child.stdin.flush()
                                raw = child.stdout.readline()
                            elapsed = time.perf_counter_ns()-begin
                        docs = json.loads(raw)
                        if ([d["uid"] for d in docs] != expected or b"synthetic_private_marker" in raw
                                or any(d["rule"] != "omission" for d in docs)):
                            raise ValueError((block,q,variant,len(docs),len(expected)))
                        if q == cases[-1] and docs[0]["excerpt"] != "[sensitive passage hidden]":
                            raise ValueError("expected masked excerpt")
                        replies.append(raw)
                        log.writerow([block,pos,variant,q,elapsed,len(docs),hashlib.sha256(raw).hexdigest()])
                    if replies[0] != replies[1]:
                        raise ValueError("audit output mismatch")
            child.stdin.close()
            if child.wait(timeout=10):
                raise RuntimeError("worker failed")
    db.close()


if __name__ == "__main__":
    if sys.argv[1:] == ["--worker"]:
        worker()
    else:
        n, label, rounds = sys.argv[1:]
        if not label.isalnum() or int(n)%10 or int(n)<1000 or int(rounds)<2 or int(rounds)%2:
            raise ValueError("SIZE LABEL EVEN_ROUNDS")
        out = repo/"local/study"/label
        out.mkdir()
        with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
            os.environ.clear()
            os.environ.update(HOME=tmp, FINDHOUND_HOME=tmp, TMPDIR=tmp, PATH="/usr/bin:/bin",
                              FINDHOUND_HOST="fixture")
            (Path(tmp)/".synthetic").write_text("audit-pilot")
            compare(out,Path(tmp),int(n),int(rounds))
