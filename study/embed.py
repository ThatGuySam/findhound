"""Measure exact MiniLM input reuse including the default batch and unique control."""
import csv
import hashlib
import io
import os
from contextlib import redirect_stdout
from pathlib import Path
import subprocess
import sys
import tempfile

from projection import load
from python_cost import resources
from run import repo, row


def compare(home, out, n, rounds):
    import store
    store.CHECKOUT = home
    assert store.ROOT == home
    patch = (repo/"study/embed.patch").read_bytes()
    engines = [("original", load(home, "original", b"")),
               ("reuse", load(home, "reuse", patch))]
    expected = {}
    with store.opened() as db, resources(out) as stage, (out/"checks.csv").open("x", buffering=1) as f:
        log = csv.writer(f)
        log.writerow("block position engine corpus phase rows distinct_inputs sha256".split())

        for corpus, limit in [("default", 250), ("repeat", n), ("unique", n), ("approved", n)]:
            def doc(i, edit=False):
                r = row(i, edit)
                if corpus == "unique":
                    r["title"] += f" document {i}"
                return r

            approved = {doc(i)["key"] for i in range(0, n, 4)}
            if corpus == "approved":
                (home/"approved").write_text("\n".join(sorted(approved)))
                os.environ["APPROVED_ONLY"] = "1"
            for block in range(rounds):
                for pos, (name, engine) in enumerate(engines[::1 if block%2 == 0 else -1]):
                    with store.change(db):
                        db.execute("DELETE FROM embeddings")
                        store.replace(db, "local:fixture", (doc(i) for i in range(n)))
                    db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
                    selected = [doc(i) for i in reversed(range(n))
                                if corpus != "approved" or doc(i)["key"] in approved][:limit]
                    inputs = {r["title"]+" "+r["text"][:1200] for r in selected}
                    keys = {r["key"] for r in selected}
                    phases = ["first"] if corpus == "default" else ["first", "unchanged", "edited"]
                    for phase in phases:
                        if phase == "edited":
                            with store.change(db):
                                for i in (1, 2, 4):
                                    store.insert(db, "local:fixture", doc(i, True))
                        with redirect_stdout(io.StringIO()) as output, stage(block, name+"_"+phase, corpus):
                            engine.embed(db, limit)
                        rows = list(db.execute("SELECT id,mtime,vec FROM embeddings ORDER BY rowid"))
                        if {r[0] for r in rows} != keys:
                            raise ValueError("wrong selected keys")
                        identity = corpus, phase
                        response = output.getvalue(), rows
                        if expected.setdefault(identity, response) != response:
                            raise ValueError(("embedding bytes, order, mtime or count changed", identity))
                        digest = hashlib.sha256()
                        for key, stamp, raw in rows:
                            digest.update(key.encode()+stamp.to_bytes(8)+raw)
                        log.writerow([block, pos, name, corpus, phase, len(rows),
                                      len(inputs) if phase == "first" else "", digest.hexdigest()])
            os.environ.pop("APPROVED_ONLY", None)


if __name__ == "__main__":
    size, label, rounds = sys.argv[1:]
    if not label.isalnum() or int(size) < 250 or int(rounds) < 2 or int(rounds)%2:
        raise ValueError("SIZE LABEL EVEN_ROUNDS")
    out = repo/"local/study"/label
    out.mkdir()
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True)
    os.chdir(repo/"local/study/minilm")
    with (out/"source.txt").open("x") as f:
        f.write(revision)
        for path in (Path("local/model_quint8_avx2.onnx"), Path("local/tokenizer.json"),
                     repo/"vectors.py", repo/"store.py", repo/"study/embed.patch"):
            with path.open("rb") as data:
                f.write(f"{hashlib.file_digest(data, 'sha256').hexdigest()}  {path.name}\n")
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
        os.environ.clear()
        os.environ.update(HOME=tmp, FINDHOUND_HOME=tmp, TMPDIR=tmp, PATH="/usr/bin:/bin",
                          FINDHOUND_HOST="fixture", OPENBLAS_NUM_THREADS="1")
        compare(Path(tmp), out, int(size), int(rounds))
