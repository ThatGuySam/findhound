"""Measure Findhound's local MiniLM path with synthetic vectors only.

Run with the environment made by study/minilm.sh from the checkout root.
"""
import contextlib
import csv
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

from run import repo, row
from python_cost import attribution, resources

sys.path.insert(0, str(repo))
questions = ["calendar import", "calnedar", "move appointments between accounts",
             "fix compilation errors", "東京", "réunion", "مواعيد العمل"]


def check_ranking(result, vec, inputs):
    # The fixture inserts in catalog order. Python's stable sort resolves ties
    # in that order. Compute a score once per distinct normalized input.
    import numpy as np
    leaders = []
    for raw, keys in inputs.items():
        score = float(vec @ np.frombuffer(raw, np.float32))
        leaders.extend((score, key) for key in keys[:12])
    leaders.sort(key=lambda x: (-x[0], x[1]))
    if [(r["score"], r["key"]) for r in result] != leaders[:12]:
        raise ValueError("semantic IDs, ordering or scores differ from fixture")


def profile(n, rounds, out):
    import store
    import vectors
    store.CHECKOUT = store.ROOT
    original = vectors.encoder
    # The command opens a store that normally adopts old files from the
    # checkout. Give its scripts an empty checkout, too.
    app = store.ROOT/"app"
    app.mkdir()
    for script in ("vectors.py", "store.py"):
        shutil.copyfile(repo/script, app/script)
    expected = {}
    relevant = dict(zip(questions, [0, 0, 0, 1, 2, 3, 6]))
    with (out/"semantic.csv").open("x", buffering=1) as log, resources(out) as stage:
        writer = csv.writer(log)
        writer.writerow(["round", "phase", "query", "ns", "ids"])
        quality = {}
        with store.opened() as db:
            with store.change(db):
                store.replace(db, "local:fixture", (row(i) for i in range(n)))
            start = time.perf_counter_ns()
            encode = original()
            writer.writerow([-1, "encoder_load", "", time.perf_counter_ns()-start, ""])
            # Only identical input strings share inference. Each key still has a full vector.
            cache, inputs = {}, {}
            start = time.perf_counter_ns()
            with store.change(db):
                for r in store.catalog(db):
                    text = r["title"] + " " + r["text"][:1200]
                    if text not in cache:
                        cache[text] = encode(text).tobytes()
                    inputs.setdefault(cache[text], []).append(r["key"])
                    db.execute("INSERT INTO embeddings VALUES(?,?,?)",
                               (r["key"], r["updated"], cache[text]))
            writer.writerow([-1, "fixture_vectors", "", time.perf_counter_ns()-start, ""])
            print(n, "vectors from", len(cache), "unique inputs", flush=True)
            assert db.execute("SELECT count(*) FROM embeddings").fetchone()[0] == n
            # A perfect vector match for each query is absent from the catalog.
            # The engine must exclude it before selecting the top twelve.
            with store.change(db):
                for i, q in enumerate(questions):
                    db.execute("INSERT INTO embeddings VALUES(?,?,?)",
                               (f"removed-{i}", 0, encode(q).tobytes()))
            db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
            for trial in range(rounds):
                for q in questions:
                    if trial == 0:
                        with stage(trial, "process", q):
                            start = time.perf_counter_ns()
                            cold = subprocess.check_output([sys.executable, "-B", str(app/"vectors.py"),
                                                            "semantic", q])
                            elapsed = time.perf_counter_ns()-start
                        expected[q] = json.loads(cold)
                        ids = "|".join(r["key"] for r in expected[q])
                        writer.writerow([trial, "process", q, elapsed, ids])
                    start = time.perf_counter_ns()
                    vec = encode(q)
                    writer.writerow([trial, "encode", q, time.perf_counter_ns()-start, ""])
                    vectors.encoder = lambda: lambda text: vec
                    try:
                        with stage(trial, "query_without_encoder", q), contextlib.redirect_stdout(io.StringIO()) as output:
                            start = time.perf_counter_ns()
                            vectors.query(db, False, q)
                            elapsed = time.perf_counter_ns()-start
                        result = json.loads(output.getvalue())
                    finally:
                        vectors.encoder = original
                    if trial == 0:
                        check_ranking(result, vec, inputs)
                        hits = [int(r["key"].replace("-", ""), 16) for r in result]
                        precision = sum((k-1)%7 == relevant[q] for k in hits)/12
                        quality[q] = dict(precision_at_12=precision, scores=[r["score"] for r in result])
                        (out/"quality.json").write_text(json.dumps(quality, indent=2))
                    if result != expected[q]:
                        raise ValueError("semantic subprocess mismatch for "+q)
                    writer.writerow([trial, "query_without_encoder", q, elapsed,
                                     "|".join(r["key"] for r in result)])


            # Collect only the SELECT statements from the synthetic query.
            # Run after all measurements so callbacks do not perturb trials.
            sql = []
            db.set_trace_callback(sql.append)
            try:
                with attribution(out, "semantic"), contextlib.redirect_stdout(io.StringIO()) as output:
                    vectors.query(db, False, questions[0])
            finally:
                db.set_trace_callback(None)
            if json.loads(output.getvalue()) != expected[questions[0]]:
                raise ValueError("profiling changed results")
            with (out/"plans.txt").open("x") as f:
                print("database bytes", store.file().stat().st_size, file=f)
                for stmt in sql:
                    if stmt.lstrip().upper().startswith("SELECT"):
                        print(stmt, *db.execute("EXPLAIN QUERY PLAN "+stmt), sep="\n", file=f)


if __name__ == "__main__":
    n, label, rounds = sys.argv[1:]
    if not label.isalnum():
        raise ValueError(label)
    out = repo/"local"/"study"/label
    out.mkdir()
    os.chdir(repo/"local"/"study"/"minilm")
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
        os.environ.clear()
        os.environ.update(HOME=tmp, FINDHOUND_HOME=tmp, TMPDIR=tmp, PATH="/usr/bin:/bin",
                          FINDHOUND_HOST="fixture", OPENBLAS_NUM_THREADS="1")
        profile(int(n), int(rounds), out)
