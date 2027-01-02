"""Time production Files discovery through SQLite publication on disposable trees."""
import csv
from contextlib import nullcontext
import pstats
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from python_cost import attribution, resources
from run import repo, topics

suffixes = [".md", ".txt", ".rs", ".ts", ".pdf", ".py", ".swift", ".tsx"]
epoch = 1700000000


def path_for(root, i):
    return root/f"project-{i%32}"/f"part-{i//1024}"/f"note-{i}{suffixes[i%8]}"


def create(root, n):
    for i in range(n):
        p = path_for(root, i)
        if i % 1024 < 32:
            p.parent.mkdir(parents=True)
        p.write_text(topics[i%7] if i%8 < 2 else "unreadbody")
        os.utime(p, (epoch, epoch))
    for d in ["vendor", ".hidden", ".git", "legal-private", "private", "node_modules",
              "target", "custom", "worktree"]:
        folder = root/d
        folder.mkdir()
        (folder/"note.md").write_text("forbidden")
    (root/"worktree"/".git").write_text("gitdir: ../.git/worktrees/other")
    for name in ["passwords.txt", "secret.md", "credentials.txt", "token.md", ".env",
                 "private-key.md", "ignore.xyz"]:
        (root/name).write_text("forbidden")
    (root/"oversize.md").write_text("forbidden"*60000)
    (root/"alias.md").symlink_to(path_for(root, 0))


def verify(db, root, n, edited, changed):
    seen = bytearray(n)
    digest = hashlib.sha256()
    for uid, title, text, updated, source, links in db.execute(
            "SELECT uid,title,text,updated,source,links FROM records ORDER BY uid"):
        i = int(title.split(".")[0].removeprefix("note-"))
        p = path_for(root, i)
        body = topics[i%7] if i%8 < 2 else ""
        if edited and i < 3 and body:
            body += " changed"
        stamp = epoch + int(edited and i < 3)
        if (i < 0 or i >= n or seen[i] or uid != str(p) or title != p.name
                or text != (uid+" "+body).strip() or updated != stamp or source != "Files"
                or json.loads(links) != {"File":p.as_uri()}):
            raise ValueError(f"invalid metadata or body for row {i}")
        seen[i] = 1
        digest.update(json.dumps([i, title, body, stamp]).encode())
    if not all(seen):
        raise ValueError("missing file")
    delta = db.execute("SELECT count(*) FROM changed WHERE n>?", (changed,)).fetchone()[0]
    return digest.hexdigest(), delta


def run(tmp, out, n, profile=False):
    app, root = tmp/"app", tmp/"tree"
    app.mkdir()
    root.mkdir()
    for script in ["sources", "store", "tags", "places", "locate"]:
        shutil.copyfile(repo/(script+".py"), app/(script+".py"))
    sys.path.insert(0, str(app))
    os.environ.update(FINDER_ROOTS=str(root))
    import store
    if store.ROOT != tmp/"db" or store.CHECKOUT != app/"local":
        raise ValueError("unsafe paths")
    store.ROOT.mkdir()
    (store.ROOT/"overrides.json").write_text(json.dumps({"leave_out":["custom"]}))
    with resources(out) as stage, store.opened() as db, (out/"check.csv").open("x") as f:
        writer = csv.writer(f)
        writer.writerow("phase records changed rows_sha256 db_bytes".split())
        with stage(-1, "generate", ""):
            create(root, n)
        for trial, (phase, expected) in enumerate([("full", n), ("unchanged", 0),
                                                    ("three_edits", 3), ("repeat", 0)]):
            if phase == "three_edits":
                for i in range(3):
                    p = path_for(root, i)
                    with p.open("a") as stream:
                        stream.write(" changed")
                    os.utime(p, (epoch+1, epoch+1))
            changed = db.execute("SELECT coalesce(max(n),0) FROM changed").fetchone()[0]
            # Keep profiling overhead out of the latency datasets.
            stats = tmp/(phase+".prof")
            flags = ["-m", "cProfile", "-o", str(stats)] if profile else []
            parent = attribution(out, phase+"-ingest") if profile else nullcontext()
            with stage(trial, phase, ""), parent, subprocess.Popen(
                [sys.executable, "-B", *flags, str(app/"sources.py"), "--only", "Files"],
                cwd=app, stdout=subprocess.PIPE, text=True
            ) as child:
                bad = store.ingest(db, "local", child.stdout)
                if child.wait() or bad:
                    raise ValueError("scan failed")
            if profile:
                calls = pstats.Stats(str(stats)).strip_dirs().stats
                with (out/(phase+"-discover-calls.csv")).open("x") as stream:
                    table = csv.writer(stream)
                    table.writerow("file line function primitive calls self_s inclusive_s".split())
                    for key, entry in sorted(calls.items(), key=lambda item: -item[1][2]):
                        table.writerow([*key, *entry[:4]])
            digest, delta = verify(db, root, n, trial >= 2, changed)
            if delta != expected:
                raise ValueError(f"expected {expected} changed rows, got {delta}")
            size = sum(p.stat().st_size for p in store.ROOT.glob("*.sqlite*"))
            writer.writerow([phase, n, delta, digest, size])
            f.flush()
            print(phase, n, delta, flush=True)


if __name__ == "__main__":
    n, label, *flags = sys.argv[1:]
    if flags not in ([], ["--profile"]):
        raise ValueError("expected --profile")
    if not label.isalnum() or int(n) < 3:
        raise ValueError("invalid arguments")
    out = repo/"local"/"study"/label
    out.mkdir()
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as folder:
        os.environ.clear()
        os.environ.update(HOME=folder, TMPDIR=folder, PATH="/usr/bin:/bin",
                          FINDHOUND_HOME=folder+"/db", FINDHOUND_HOST="fixture")
        run(Path(folder), out, int(n), bool(flags))
