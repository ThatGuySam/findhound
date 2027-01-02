"""Compare transaction sizes against the pinned Python sources on disposable stores."""
import csv
import hashlib
import host_load
import os
from pathlib import Path
import resource
import sqlite3
import subprocess
import sys
import tempfile
import time
from contextlib import ExitStack, closing

from run import repo, row, transcript, io_counts

BASE = "4d607632311c7a083bd293fcc78fed75bdc1c01f"


def fingerprint(db, kind):
    h = hashlib.sha256()
    queries = ["SELECT * FROM reviews ORDER BY path"]
    if kind == "trace":
        db.execute("CREATE VIRTUAL TABLE IF NOT EXISTS temp.vocab USING fts5vocab(main,words,instance)")
        queries = ["SELECT * FROM runs ORDER BY id", "SELECT * FROM steps ORDER BY id",
                   "SELECT term,doc,col,offset FROM vocab ORDER BY term,doc,col,offset"]
    for query in queries:
        for values in db.execute(query):
            h.update(repr(values).encode())
            h.update(b"\n")
    return h.digest()


def trial(home, n, writer, block):
    import steps, review, original_steps, original_review
    files = home/str(block)
    files.mkdir()
    for source in ["Claude Code", "Codex"]:
        (files/source).mkdir()
    changed = []
    for i in range(n):
        doc = row(i)
        if doc["source"] == "Files":
            continue
        p = files/doc["source"]/(doc["uid"]+".jsonl")
        p.write_text("".join(transcript(i)))
        if i < 3:
            changed.append(p)
    paths = {"Claude Code": lambda: sorted((files/"Claude Code").glob("*.jsonl")),
             "Codex": lambda: sorted((files/"Codex").glob("*.jsonl"))}
    steps.PATHS = original_steps.PATHS = paths
    review.sources.claude_paths = paths["Claude Code"]
    def children():
        r = resource.getrusage(resource.RUSAGE_CHILDREN)
        return r.ru_utime+r.ru_stime

    for kind, cases in [("review",[original_review, review]), ("trace",[original_steps, steps])]:
        # Both scanners start with the same unedited transcript files.
        for i, p in enumerate(changed):
            p.write_text("".join(transcript(i)))
        with ExitStack() as stack:
            dbs = {}
            for module in cases:
                db = stack.enter_context(closing(sqlite3.connect(files/module.__name__)))
                if kind == "trace":
                    db.execute("PRAGMA journal_mode=WAL")
                    db.executescript(steps.SCHEMA)
                else:
                    db.execute("CREATE TABLE reviews(path TEXT PRIMARY KEY,stamp TEXT,hits TEXT)")
                dbs[module] = db
            for phase in ["full", "unchanged", "three"]:
                if phase == "three":
                    for p in changed:
                        with p.open("a") as f:
                            f.write('{"type":"assistant","message":{"content":"I skipped the appendix."}}\n')
                for index, module in enumerate(cases[::-1] if block%2 else cases):
                    db = dbs[module]
                    commits = 0
                    def observe(stmt):
                        nonlocal commits
                        if stmt == "COMMIT":
                            commits += 1
                    db.set_trace_callback(observe)
                    host = host_load.snapshot()
                    child = children()
                    before = io_counts()
                    cpu = time.process_time_ns()
                    start = time.monotonic_ns()
                    failed = module.scan(db, workers=2) if kind == "trace" else module.scan(db)
                    wall = time.monotonic_ns()-start
                    cpu = time.process_time_ns()-cpu
                    after = io_counts()
                    db.set_trace_callback(None)
                    if failed or db.in_transaction:
                        raise ValueError("scan failed or left an open transaction")
                    writer.writerow([n,block,index,kind,phase,module.__name__,commits,wall,cpu,
                                     resource.getrusage(0).ru_maxrss,
                                     *(after[k]-before[k] for k in ("rchar","read_bytes","write_bytes")),
                                     children()-child, *host_load.delta(host)])
                if len({fingerprint(db, kind) for db in dbs.values()}) != 1:
                    raise ValueError(f"{kind} {phase} data mismatch")
                print("verified", kind, phase, flush=True)


if __name__ == "__main__":
    n, rounds, label = sys.argv[1:]
    if not label.isalnum() or int(rounds)%2 or int(rounds)<2:
        raise ValueError("need even positive rounds and an alphanumeric label")
    out = repo/"local"/"study"/label
    out.mkdir(parents=True)
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
        home = Path(tmp)
        for mod in ("steps", "review"):
            (home/f"original_{mod}.py").write_bytes(
                subprocess.check_output(["git", "show", f"{BASE}:{mod}.py"], cwd=repo))
        sys.path[:0] = [tmp, str(repo)]
        os.environ.clear()
        os.environ.update(PATH="/usr/bin:/bin", HOME=tmp, TMPDIR=str(home.parent),
                          FINDHOUND_HOME=tmp, FINDHOUND_HOST="fixture")
        with (out/"batches.csv").open("x", buffering=1) as f:
            writer = csv.writer(f, lineterminator="\n")
            writer.writerow("n block position kind phase module commits wall_ns parent_cpu_ns parent_peak_kib rchar read_bytes write_bytes children_cpu_s".split()+host_load.fields)
            for block in range(int(rounds)):
                trial(home, int(n), writer, block)
