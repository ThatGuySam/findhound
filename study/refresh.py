"""Check separate catalog and trace changes with the same warm trace readers."""
from contextlib import ExitStack
import csv
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile

import run
from response_check import fingerprint


def exercise(builds, log):
    import store
    import steps
    run.prepare(16)
    run.trace()
    run.audit()
    root = run.root
    (root/".synthetic").write_text("findhound-study")
    env = dict(os.environ, HOME=str(root), STUDY_RESPONSES="1")
    subprocess.run([builds["base"], "engine-study", "build"], check=True, env=env)

    def readers(stack):
        active = {}
        for name, binary in builds.items():
            proc = stack.enter_context(subprocess.Popen(
                [binary, "engine-study", "saved"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                env=env, text=True))
            int(proc.stdout.readline())
            active[name] = proc
        return active

    def check(phase, query, ids, excerpt=None):
        digests = set()
        for name, proc in active.items():
            print(query, file=proc.stdin, flush=True)
            docs = json.loads(proc.stdout.readline())
            if [d["uid"] for d in docs] != [run.row(i)["uid"] for i in ids]:
                raise ValueError((phase, name, query, "wrong IDs"))
            if excerpt is not None and (docs[0].get("found") != "In a reply"
                                        or excerpt not in docs[0]["text"]):
                raise ValueError((phase, name, query, "wrong excerpt"))
            if query == "catalogcitrine" and docs and "found" in docs[0]:
                raise ValueError("unexpected trace attribution")
            if phase.endswith("_secret") and query == "tracespinel" and docs[0]["text"] != "":
                raise ValueError("sensitive excerpt")
            digest = fingerprint(query, docs)
            log.writerow([phase, query, name, len(ids), digest])
            digests.add(digest)
        if len(digests) != 1:
            raise ValueError((phase, query, "variant disagreement"))

    def path(i):
        return run.home/"sessions"/(run.row(i)["uid"]+".jsonl")

    def rescan():
        with sqlite3.connect(root/"traces.sqlite") as db:
            db.row_factory = sqlite3.Row
            if steps.scan(db, workers=1):
                raise ValueError("scan failed")
        db.close()

    with ExitStack() as stack:
        active = readers(stack)
        check("before", "catalogcitrine", [])
        check("before", "tracespinel", [])
        check("before", "tracequartz", [0], "tracequartz")
        check("before", "hiddenopal", [8])
        check("before", "audit:claude", [0])
        with path(0).open("a") as f:
            f.write(json.dumps(dict(type="user", message=dict(content="another question")))+"\n")
        with path(1).open("a") as f:
            f.write(json.dumps(dict(type="assistant", message=dict(content="tracespinel")))+"\n")
        check("stale", "audit:claude", [])
        check("stale", "tracespinel", [])
        rescan()
        check("appended", "tracespinel", [1], "tracespinel")
        check("appended", "catalogcitrine", [])
        run.audit()
        check("rescanned", "audit:claude", [0])
        # Replace the excerpt at the original byte offset before and after indexing.
        path(1).write_text(path(1).read_text().replace(
            "tracespinel", "tracespinel password=synthetic_private_marker"))
        for phase in ("stale_secret", "indexed_secret"):
            if phase == "indexed_secret":
                rescan()
            check(phase, "tracespinel", [1])
            check(phase, "tracequartz", [0], "tracequartz")
        path(1).unlink()
        rescan()
        check("deleted", "tracespinel", [])
        check("deleted", "tracequartz", [0], "tracequartz")

    with store.opened() as db, store.change(db):
        doc = run.row(2, True)
        doc["text"] += " catalogcitrine"
        store.insert(db, "local:fixture", doc)
    with ExitStack() as stack:
        active = readers(stack)
        check("catalog_only", "catalogcitrine", [2])
        check("catalog_only", "tracespinel", [])
        check("catalog_only", "audit:claude", [0])


if __name__ == "__main__":
    label, build = sys.argv[1:]
    if not label.isalnum() or not build.isalnum():
        raise ValueError("invalid names")
    run.out = run.repo/"local/study"/label
    run.out.mkdir()
    directory = run.out.parent/build
    builds = {}
    with (directory/"builds.csv").open() as f:
        for r in csv.DictReader(f):
            name = r["variant"]
            binary = directory/name
            if hashlib.sha256(binary.read_bytes()).hexdigest() != r["binary_sha256"]:
                raise ValueError(name)
            builds[name] = binary
    assert set(builds) == {"base","rows","links"}
    sys.path.insert(0, str(run.repo))
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
        run.home = Path(tmp)
        run.root = run.home/"benchmark"
        run.root.mkdir()
        run.profile = False
        scratch = os.environ["TMPDIR"]
        os.environ.clear()
        os.environ.update(HOME=tmp, FINDHOUND_HOME=str(run.root), TMPDIR=scratch,
                          FINDHOUND_HOST="fixture", PATH="/usr/bin:/bin")
        run.configure()
        with (run.out/"checks.csv").open("x", buffering=1) as f, open(os.devnull,"w") as sink:
            run.stats = csv.writer(sink)
            log = csv.writer(f)
            log.writerow(["phase","query","engine","count","response_sha256"])
            exercise(builds, log)
