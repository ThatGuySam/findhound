"""Attribute the local semantic path and check catalog winner behavior."""
import csv
import io
import json
import os
import sys
import tempfile
from contextlib import redirect_stdout

from semantic import questions, repo, row
from python_cost import resources


def run(out, n, repeats):
    import store
    import vectors
    import numpy as np
    store.CHECKOUT = store.ROOT
    encode = vectors.encoder()

    def docs():
        for i in range(n):
            r = row(i)
            # Every tenth winner inherits tags from its older snapshot.
            if i % 10 == 0:
                r["tags"] = {}
            yield r

    def older():
        for i in range(0, n, 10):
            yield dict(row(i), key=f"old-{i}", updated=1, text="additional context")

    def invoke(q, keys):
        if keys:
            os.environ["FINDER_KEYS"] = "1"
        try:
            with redirect_stdout(io.StringIO()) as output:
                vectors.query(db, False, q)
            return json.loads(output.getvalue())
        finally:
            os.environ.pop("FINDER_KEYS", None)

    with store.opened() as db, resources(out) as stage, (out/"scores.csv").open("x") as f:
        log = csv.writer(f)
        log.writerow(["trial","query","rank","key","score","on_topic"])
        with store.change(db):
            store.replace(db, "local:fixture", docs())
            store.replace(db, "cloud:fixture", older())
        # Run the actual embedding loop with no fixture inference shortcut.
        with stage(-1, "full_embed", ""):
            vectors.embed(db, n)
        with stage(-1, "unchanged_embed", ""):
            vectors.embed(db, n)
        with store.change(db):
            for i in (1, 2, 3):
                store.insert(db, "local:fixture", row(i, True))
        with stage(-1, "three_edits_embed", ""):
            vectors.embed(db, n)
        if db.execute("SELECT count(*) FROM embeddings").fetchone()[0] != n:
            raise ValueError("unexpected number of vectors")
        # Make lost snapshot keys and absent keys perfect query matches.
        with store.change(db):
            for i, q in enumerate(questions):
                raw = encode(q).tobytes()
                db.executemany("INSERT INTO embeddings VALUES(?,1,?)",
                               [(f"old-{i*10}", raw), (f"missing-{i}", raw)])
        db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
        # Independent expected ordering, including ties after INSERT OR REPLACE.
        # Original embedding order is newest first. The three rewrites move
        # keys to the tail in descending timestamp order.
        order = [i for i in reversed(range(n)) if i not in (1, 2, 3)] + [3, 2, 1]
        keys = [row(i)["key"] for i in order]
        blobs = dict(db.execute("SELECT id,vec FROM embeddings"))
        if list(blobs)[:n] != keys:
            raise ValueError("unexpected embedding traversal")
        for i in (0, 1, 2, 3, 42):
            r = row(i, i in (1, 2, 3))
            text = r["title"]+" "+r["text"]
            if i % 10 == 0:
                text += " additional context"
            if encode(text[:len(r["title"])+1201]).tobytes() != blobs[r["key"]]:
                raise ValueError("embedding input changed")
        del blobs
        with (out/"counts.csv").open("x") as counts:
            writer = csv.writer(counts)
            writer.writerow(["records", "embeddings", "unique_vectors", "db_bytes"])
            writer.writerow([n, *db.execute("SELECT count(*), count(DISTINCT vec) FROM embeddings").fetchone(),
                             store.file().stat().st_size])
        vectors.encoder = lambda: encode
        for trial in range(repeats):
            for q, topic in zip(questions, [0, 0, 0, 1, 2, 3, 6]):
                with stage(trial, "inference", q):
                    vec = encode(q)
                with stage(trial, "read_embeddings", q):
                    rows = list(db.execute("SELECT id,vec FROM embeddings"))
                with stage(trial, "dot", q):
                    scores = {k:float(vec @ np.frombuffer(raw, np.float32)) for k, raw in rows}
                del rows
                with stage(trial, "catalog_keys", q):
                    live = {r["key"] for r in store.catalog(db)}
                with stage(trial, "filter_sort", q):
                    active = {k:s for k, s in scores.items() if k in live}
                    best = sorted(active, key=active.get, reverse=True)[:12]
                with stage(trial, "hydrate", q):
                    docs_by_key = {r["key"]:r for r in store.catalog(db) if r["key"] in best}
                if len(live) != n or not live.issuperset(keys) or best != sorted(
                        keys, key=scores.get, reverse=True)[:12]:
                    raise ValueError("incorrect snapshot keys or tied ranks")
                expected = []
                for rank, k in enumerate(best, 1):
                    r = docs_by_key[k]
                    r.pop("text")
                    i = int(k.replace("-", ""), 16)-1
                    if r["tags"] != row(i)["tags"]:
                        raise ValueError("lost inherited tags")
                    expected.append(dict(r, score=scores[k]))
                    log.writerow([trial, q, rank, k, scores[k], int(i%7 == topic)])
                del scores, live, active
                for keys_only in ([True, False] if trial%2 == 0 else [False, True]):
                    with stage(trial, "keys" if keys_only else "full", q):
                        result = invoke(q, keys_only)
                    if result != (best if keys_only else expected):
                        raise ValueError("actual semantic response differs")
            f.flush()


if __name__ == "__main__":
    n, label, repeats = sys.argv[1:]
    if not label.isalnum() or int(n) < 100 or int(repeats) < 1:
        raise ValueError("invalid fixture")
    out = repo/"local"/"study"/label
    out.mkdir()
    os.chdir(repo/"local"/"study"/"minilm")
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
        os.environ.clear()
        os.environ.update(HOME=tmp, FINDHOUND_HOME=tmp, TMPDIR=tmp, PATH="/usr/bin:/bin",
                          FINDHOUND_HOST="fixture", OPENBLAS_NUM_THREADS="1")
        run(out, int(n), int(repeats))
