"""Ablate two catalog reads while retaining Findhound's local MiniLM and scoring."""
import contextlib
import csv
import hashlib
import importlib.util
import io
import itertools
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

from semantic import questions, check_ranking
from run import repo, row
from python_cost import resources


def load(home, name, patch):
    folder = home/name
    folder.mkdir()
    for script in ("vectors.py", "store.py"):
        shutil.copyfile(repo/script, folder/script)
    if patch:
        subprocess.run(["patch", "--batch", "--fuzz=0", "-p1"], cwd=folder, input=patch, check=True)
    spec = importlib.util.spec_from_file_location(name, folder/"vectors.py")
    engine = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(engine)
    return engine


def ask(engine, db, q):
    with contextlib.redirect_stdout(io.StringIO()) as stream:
        start = time.perf_counter_ns()
        engine.query(db, False, q)
        ns = time.perf_counter_ns()-start
    return stream.getvalue().encode(), ns


def reverse_ties(db, out, engines, inputs, expected, encode):
    """Probe the existing unspecified SQL tie order, outside timed blocks."""
    import numpy as np
    import store
    by_key = {key: raw for raw, keys in inputs.items() for key in keys}
    # Preserve blobs and mtimes. Reinsert only live vectors. Stale matches
    # were already rejected by the first pass and must never contribute.
    with store.change(db):
        db.execute("DELETE FROM embeddings WHERE id NOT LIKE 'absent-%'")
        db.executemany("INSERT INTO embeddings VALUES(?,?,?)",
                       ((key, 1700000000+int(key.replace("-", ""), 16)-1, by_key[key])
                        for key in sorted(by_key, reverse=True)))
    scan = [k for k, _ in db.execute("SELECT id,vec FROM embeddings") if k in by_key]
    if len(scan) != len(by_key) or set(scan) != set(by_key):
        raise ValueError("vector set changed on reinsertion")
    with (out/"ties.csv").open("x", newline="") as stream:
        w = csv.writer(stream)
        w.writerow(["query", "descending_scan", "positions_changed", "original_ids", "reinserted_ids"])
        descending = scan == sorted(by_key, reverse=True)
        for q in questions:
            vec = encode(q)
            scores = {raw: float(vec @ np.frombuffer(raw, np.float32)) for raw in inputs}
            order = sorted(scan, key=lambda key: -scores[by_key[key]])[:12]
            replies = [ask(engine, db, q)[0] for engine in engines.values()]
            actual = [(r["key"], r["score"]) for r in json.loads(replies[0])]
            if len(set(replies)) != 1 or actual != [(k, scores[by_key[k]]) for k in order]:
                raise ValueError(f"changed tie behavior on {q}")
            old = [r["key"] for r in json.loads(expected[q])]
            w.writerow([q, descending, sum(a != b for a, b in zip(old, order, strict=True)),
                        "|".join(old), "|".join(order)])


def execute(home, out, n, rounds):
    import store
    store.CHECKOUT = home
    assert store.ROOT == home
    patch = (repo/"study/projection.patch").read_bytes()
    engines = {name: load(home, name, diff) for name, diff in [
        ("original", b""), ("keys", patch.split(b"@@ -150", 1)[0]), ("both", patch)]}
    assert len(set(Path(e.__file__).read_bytes() for e in engines.values())) == 3
    encode = engines["original"].encoder()
    for e in engines.values():
        e.encoder = lambda: encode
    permutations = list(itertools.permutations(engines))
    expected = {}
    with store.opened() as db, resources(out) as stage, (out/"responses.csv").open("x", buffering=1) as log:
        writer = csv.writer(log)
        writer.writerow("block position engine mode query ns response_sha256".split())
        with store.change(db):
            store.replace(db, "local:fixture", (row(i) for i in range(n)))
            store.replace(db, "copy:fixture", (dict(row(i), updated=1, text="older copy")
                                               for i in range(0, n, 10)))
        # Share inference only for identical encoder inputs. Every key is scored.
        cache, inputs = {}, {}
        with store.change(db):
            for r in store.catalog(db):
                text = r["title"]+" "+r["text"][:1200]
                if text not in cache:
                    cache[text] = encode(text).tobytes()
                raw = cache[text]
                inputs.setdefault(raw, []).append(r["key"])
                db.execute("INSERT INTO embeddings VALUES(?,?,?)", (r["key"], r["updated"], raw))
            for i, q in enumerate(questions):
                db.execute("INSERT INTO embeddings VALUES(?,?,?)", (f"absent-{i}", 0, encode(q).tobytes()))
        db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
        assert sum(map(len, inputs.values())) == n
        for q in questions:
            raw, _ = ask(engines["original"], db, q)
            hits = json.loads(raw)
            check_ranking(hits, encode(q), inputs)
            expected[q] = raw
            os.environ["FINDER_KEYS"] = "1"
            try:
                for engine in engines.values():
                    keys = json.loads(ask(engine, db, q)[0])
                    if keys != [r["key"] for r in hits]:
                        raise ValueError("key-only ordering changed")
            finally:
                del os.environ["FINDER_KEYS"]
        print("verified top-12 and key-only replies", n, len(cache), flush=True)
        for block in range(-1, rounds):
            for j, q in enumerate(questions):
                order = permutations[(max(0, block)+j) % len(permutations)]
                for pos, name in enumerate(order):
                    engine = engines[name]
                    for mode in (["process", "resident"] if block == 0 else ["resident"]):
                        with stage(block, name+"-"+mode, q):
                            if mode == "resident":
                                raw, ns = ask(engine, db, q)
                            else:
                                t = time.perf_counter_ns()
                                raw = subprocess.check_output([sys.executable, "-B", engine.__file__, "semantic", q])
                                ns = time.perf_counter_ns()-t
                        if raw != expected[q]:
                            raise ValueError(f"output changed for {name} {q} {mode}")
                        writer.writerow([block, pos, name, mode, q, ns, hashlib.sha256(raw).hexdigest()])
        reverse_ties(db, out, engines, inputs, expected, encode)
        # Exercise a catalog key collision with a second identity, a stale vector,
        # and an empty vector table independently of the measured trials.
        with store.change(db):
            example = json.loads(ask(engines["original"], db, questions[0])[0])[0]["key"]
            store.replace(db, "local:collision", [dict(row(n+20), key=example, title="second identity")])
        assert db.execute("SELECT count(*) FROM catalog WHERE key=?", (example,)).fetchone()[0] == 2
        for case in ("collision", "stale", "empty"):
            if case != "collision":
                with store.change(db):
                    db.execute("DELETE FROM embeddings" + (" WHERE id NOT LIKE 'absent-%'" if case == "stale" else ""))
            answers = [ask(engine, db, questions[0])[0] for engine in engines.values()]
            if len(set(answers)) != 1 or (case != "collision" and json.loads(answers[0])):
                raise ValueError(case)
            print("passed", case, flush=True)


if __name__ == "__main__":
    size, label, rounds = sys.argv[1:]
    if not label.isalnum() or int(size) < 1000 or int(rounds) <= 0 or int(rounds)%6:
        raise ValueError("SIZE LABEL ROUNDS with a multiple of six measured blocks")
    out = repo/"local/study"/label
    out.mkdir()
    rev = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True)
    os.chdir(repo/"local/study/minilm")
    with (out/"source.txt").open("x") as f:
        f.write(rev)
        for path in (Path("local/model_quint8_avx2.onnx"), Path("local/tokenizer.json"),
                     repo/"vectors.py", repo/"store.py", repo/"study/projection.patch"):
            with path.open("rb") as data:
                f.write(f"{hashlib.file_digest(data, 'sha256').hexdigest()}  {path.name}\n")
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
        os.environ.clear()
        os.environ.update(HOME=tmp, FINDHOUND_HOME=tmp, TMPDIR=tmp, PATH="/usr/bin:/bin",
                          FINDHOUND_HOST="fixture", OPENBLAS_NUM_THREADS="1")
        execute(Path(tmp), out, int(size), int(rounds))
