"""Local MiniLM embeddings. Send only approved vectors and opaque locators to Vectorize."""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
import onnxruntime as ort
from tokenizers import Tokenizer

import store

BASE = store.ROOT
INDEX = store.overrides().get("vector_index", "findhound-v1")
WRANGLER = (
    Path.home() / ".npm/_npx/32026684e21afda6/node_modules/wrangler/bin/wrangler.js"
)


def encoder():
    tokenizer = Tokenizer.from_file("local/tokenizer.json")
    tokenizer.enable_truncation(max_length=128)
    options = ort.SessionOptions()
    options.intra_op_num_threads = 2
    model = ort.InferenceSession(
        "local/model_quint8_avx2.onnx", options, providers=["CPUExecutionProvider"]
    )

    def encode(text):
        tokens = tokenizer.encode(text)
        data = {
            "input_ids": [tokens.ids],
            "attention_mask": [tokens.attention_mask],
            "token_type_ids": [tokens.type_ids],
        }
        outputs = model.run(
            None,
            {
                k.name: np.array(data[k.name], dtype=np.int64)
                for k in model.get_inputs()
            },
        )
        vector = outputs[0][0].mean(axis=0)
        return vector / np.linalg.norm(vector)

    return encode


def cloud(action, *args):
    wrapper = ["node", str(WRANGLER)] if WRANGLER.exists() else ["wrangler"]
    p = subprocess.run(
        wrapper + ["vectorize", action, INDEX, *args],
        text=True,
        capture_output=True,
        env={**os.environ, "WRANGLER_HIDE_BANNER": "true"},
        timeout=90,
    )
    if p.returncode:
        raise SystemExit(
            "Vectorize request failed. Check wrangler whoami and index permissions."
        )
    start = p.stdout.find("{")
    if start < 0 and "Could not find" in p.stderr:
        return {"matches": []}
    return json.JSONDecoder().raw_decode(p.stdout[start:])[0]


def embed(db, count):
    import heapq

    old = dict(db.execute("SELECT id,mtime FROM embeddings"))
    approved = (
        set((BASE / "approved").read_text().splitlines())
        if os.getenv("APPROVED_ONLY")
        else None
    )
    fresh = (
        r
        for r in store.catalog(db)
        if old.get(r["key"]) != r["updated"]
        and (approved is None or r["key"] in approved)
    )
    batch = heapq.nlargest(count, fresh, key=lambda r: r["updated"])
    encode = encoder()
    db.isolation_level = "DEFERRED"
    for i, row in enumerate(batch):
        vec = encode(row["title"] + " " + row["text"][:1200])
        db.execute(
            "INSERT OR REPLACE INTO embeddings VALUES (?,?,?)",
            (row["key"], row["updated"], vec.tobytes()),
        )
        if i % 50 == 0:
            db.commit()
    db.commit()
    print(
        "Embedded",
        len(batch),
        "total",
        db.execute("SELECT count(*) FROM embeddings").fetchone()[0],
    )


def sync(db):
    allowed = set((BASE / "approved").read_text().splitlines())
    eligible = {
        r["key"]: r["updated"] for r in store.catalog(db) if r["key"] in allowed
    }
    with tempfile.NamedTemporaryFile("w", dir=BASE) as out:
        n = 0
        for key, mtime, raw in db.execute(
            "SELECT * FROM embeddings ORDER BY mtime DESC"
        ):
            if eligible.get(key) != mtime:
                continue
            print(
                json.dumps(
                    {"id": key, "values": np.frombuffer(raw, np.float32).tolist()}
                ),
                file=out,
            )
            n += 1
        out.flush()
        if n:
            result = cloud("upsert", "--file", out.name, "--json")
            print("Vectorize submitted", n, "accepted", result.get("count"))
        else:
            print("No approved vectors ready")


def query(db, remote, text):
    vec = encoder()(text)
    if remote:
        matches = cloud(
            "query", "--top-k", "12", *["--vector=" + str(float(x)) for x in vec]
        )["matches"]
        scores = {m["id"]: m["score"] for m in matches}
    else:
        scores = {
            k: float(vec @ np.frombuffer(v, np.float32))
            for k, v in db.execute("SELECT id,vec FROM embeddings")
        }
        if scores:
            live = {row["key"] for row in store.catalog(db)}
            scores = {k: v for k, v in scores.items() if k in live}
        scores = dict(sorted(scores.items(), key=lambda pair: -pair[1])[:12])
    if os.environ.get("FINDER_KEYS"):
        print(json.dumps(list(scores)))
        return
    rows = {r["key"]: r for r in store.catalog(db) if r["key"] in scores}
    hits = []
    for key, score in scores.items():
        row = rows.get(
            key,
            {
                "key": key,
                "title": "Source catalog unavailable",
                "links": {},
                "source": "Remote",
            },
        )
        row.pop("text", None)
        hits.append(dict(row, score=score))
    print(json.dumps(hits))


if __name__ == "__main__":
    db = store.connect()
    cmd = sys.argv[1]
    if cmd == "embed":
        embed(db, int(sys.argv[2]) if len(sys.argv) > 2 else 250)
    elif cmd == "sync":
        sync(db)
    else:
        query(db, cmd == "remote", " ".join(sys.argv[2:]))
