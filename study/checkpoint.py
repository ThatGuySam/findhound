"""Run each large synthetic fixture stage as a separate, ordered queue job."""
import csv
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

import host_load
import run

scratch = Path.home()/".cache"/"agent-scratch"
data = run.repo/"local"/"study"
stages = ["prepare", "trace", "audit", "search"]


def signature(n):
    h = hashlib.sha256(str(n).encode())
    for name in ["study/run.py", "store.py", "steps.py", "review.py", "sources.py", "locate.py"]:
        h.update((run.repo/name).read_bytes())
    return h.hexdigest()


def replay_inputs(home, metadata):
    # SQLite stores absolute transcript paths and review stamps include inodes.
    # Restore the three deterministic appends in place before repeating a trial.
    for i, (inode, modified) in enumerate(metadata):
        p = home/"sessions"/(run.row(i)["uid"]+".jsonl")
        clean = "".join(run.transcript(i)).encode()
        appended = (json.dumps(dict(type="user",message=dict(content="amended")))+"\n").encode()
        if p.is_symlink() or p.stat().st_ino != inode or p.stat().st_nlink != 1:
            raise ValueError("changed fixture identity")
        current = p.read_bytes()
        if current == clean+appended:
            with p.open("r+b") as f:
                f.truncate(len(clean))
        elif current != clean:
            raise ValueError("unexpected input modification")
        if p.stat().st_mtime_ns != modified:
            os.utime(p, ns=(modified, modified))


def main():
    n, label, phase, *args = sys.argv[1:]
    n = int(n)
    if not label.isalnum() or phase not in [*stages,"finish"] or n not in (1000,10000,100000,200000):
        raise ValueError("bad fixture")
    directory = data/label
    marker = directory/"fixture.json"
    if phase == "prepare":
        directory.mkdir(mode=0o700)
        home = Path(tempfile.mkdtemp(prefix="findhound-study-", dir=scratch))
        metadata = dict(home=home.name, signature=signature(n), label=label)
        marker.write_text(json.dumps(metadata))
        (home/"owner.json").write_text(marker.read_text())
        (home/"seed").mkdir()
    metadata = json.loads(marker.read_text())
    home = scratch/metadata["home"]
    if (home.parent != scratch or not home.name.startswith("findhound-study-")
            or home.is_symlink() or home.stat().st_uid != os.getuid()
            or metadata != dict(home=home.name, signature=signature(n), label=label)
            or (home/"owner.json").read_text() != marker.read_text()):
        raise ValueError("foreign fixture or changed source")
    with (home/"lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if phase == "finish":
            if not args or not all(t.isalnum() and (data/t/"search.done").is_file()
                                   and (data/t/"seed.txt").read_text() == label for t in args):
                raise ValueError("expected completed trials belonging to this fixture")
            if (home/"benchmark").exists() or not (home/"seed"/"synthetic-only").is_file():
                raise ValueError("inspect unfinished fixture")
            shutil.rmtree(home)
            (directory/"finish.done").write_text("\n".join(args)+"\n")
            return
        for earlier in stages[:stages.index(phase)]:
            if not (directory/(earlier+".done")).is_file():
                raise ValueError("missing "+earlier)
        run.out = directory
        run.root = home/"seed"
        if phase == "search":
            trial, binary, rounds, *paired = args
            if not trial.isalnum():
                raise ValueError("bad trial")
            run.out = data/trial
            run.out.mkdir(mode=0o700)
            (run.out/"seed.txt").write_text(label)
            replay_inputs(home, json.loads((home/"inputs.json").read_text()))
            run.root = home/"benchmark"
            if run.root.exists():
                raise ValueError("inspect interrupted trial before retry")
            subprocess.run(["cp","-a","--reflink=auto",home/"seed",run.root],check=True)
        done = run.out/(phase+".done")
        if done.exists():
            raise ValueError("stage already complete")
        revision = subprocess.check_output(["git","rev-parse","HEAD"], cwd=run.repo,text=True)
        run.home = home
        run.profile = False
        sys.path.insert(0,str(run.repo))
        tmp = os.environ["TMPDIR"]
        os.environ.clear()
        os.environ.update(HOME=str(home), TMPDIR=tmp, FINDHOUND_HOME=str(run.root),
                          FINDHOUND_HOST="fixture", PATH="/usr/bin:/bin")
        run.configure()
        with (run.out/(phase+"-stages.csv")).open("x", buffering=1) as f:
            run.stats = csv.writer(f)
            run.stats.writerow("stage wall_ns cpu_s self_peak_kib children_peak_kib rchar read_bytes write_bytes".split()+host_load.fields)
            if phase == "prepare":
                run.prepare(n)
                paths = [home/"sessions"/(run.row(i)["uid"]+".jsonl") for i in range(3)]
                (home/"inputs.json").write_text(json.dumps([(p.stat().st_ino,p.stat().st_mtime_ns) for p in paths]))
            elif phase == "trace":
                run.trace()
            elif phase == "audit":
                run.audit()
            else:
                try:
                    run.search(n, binary, int(rounds), paired)
                finally:
                    # This is the per-trial clone, never the prepared store.
                    if run.root == home/"benchmark" and (run.root/"synthetic-only").is_file():
                        shutil.rmtree(run.root)
                    replay_inputs(home, json.loads((home/"inputs.json").read_text()))
        done.write_text(revision)


if __name__ == "__main__":
    main()
