"""Run from checkout root with the engine-study release binary. Linux only."""
import csv
import hashlib
import json
import os
from pathlib import Path
import resource
import sqlite3
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager

import host_load
from paired import usage

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "target/release/finder"
QUERIES = ["", "d", "de", "dep", "depl", "deploy", "deploy cache", "deploy -repo:r3",
           "repo:r3", "status:active -project:p1", "zebrafuse", "deply", "restore previous version",
           "réparer", "検索", "проверка", "traceneedle", "audit:claude", "nomatchxyz"]
clock = time.perf_counter_ns


def counters(pid="self"):
    fields = dict(line.split(":") for line in Path(f"/proc/{pid}/io").read_text().splitlines())
    return [int(fields[k]) for k in ("rchar", "read_bytes", "write_bytes")]


@contextmanager
def measure(label):
    before = counters()
    def cpu_ns():
        return int(1e9 * sum(r.ru_utime+r.ru_stime for r in
                             (resource.getrusage(0), resource.getrusage(-1))))
    cpu = cpu_ns()
    start = clock()
    yield
    elapsed = clock() - start
    used = cpu_ns() - cpu
    io = [v-u for u, v in zip(before, counters())]
    phases.writerow([n, label, elapsed, used, resource.getrusage(0).ru_maxrss, *io])
    print(n, label, round(elapsed/1e6, 2), "ms", flush=True)


def uid(i):
    return f"01234567-1234-4567-89ab-{i:012d}"


def prompt(i):
    topic = ["deploy cache", "rollback release", "réparer le moteur", "検索", "проверка", "deploy"][i % 6]
    return f"{topic} branch{i%199} task{i}" + (" zebrafuse" if i == 0 else "")


def generate(i):
    folder = home / ".claude/projects" / f"worktree{i%64}"
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / (uid(i)+".jsonl")
    def event(kind, body):
        return json.dumps(dict(type=kind, timestamp="2026-12-28T01:00:00Z",
                               cwd=f"/synthetic/p{i%8}/tree{i%64}",
                               message=dict(role=kind, model="claude-test", content=body)),
                          ensure_ascii=False, separators=(",", ":"))+"\n"
    data = event("user", prompt(i))
    data += event("assistant", "I skipped attachments." if i % 113 == 0 else "Build finished.")
    if i % 101 == 0:
        data += event("assistant", [{"type":"tool_use", "name":"Shell",
                                    "input":{"command":"echo traceneedle"}}])*2
    if i % 500 == 0:
        data += event("user", "long transcript deploy cache " * 128)*16
    path.write_text(data)
    return path


def doc(i, body):
    return dict(key=f"synthetic-{i}", host="study", source="Claude Code", uid=uid(i),
                title=f"Worktree {i%64} issue {i}", text=body, updated=1798000000-i,
                links={}, tags=dict(repo=f"r{i%16}", project=f"p{i%8}",
                                    status="active" if i%3 else "settled"))


def evict(mode):
    # Only the disposable databases and index. Never drop global caches.
    for p in sorted(home.iterdir()):
        if p.is_file() and (p.suffix == ".index" or ".sqlite" in p.name):
            with p.open("rb") as f:
                os.fsync(f.fileno())
                os.posix_fadvise(f.fileno(), 0, 0, os.POSIX_FADV_DONTNEED)
            resident = int(subprocess.check_output(["fincore", "-bnro", "RES", str(p)]))
            cache.writerow([n, mode, p.name, p.stat().st_size, resident])


def engine(mode, rounds, state=""):
    label = mode + state
    env = os.environ.copy()
    if profile and state == "-warm":
        env.update(LD_PRELOAD="libprofiler.so", CPUPROFILE=str(out / (mode+".prof")),
                   CPUPROFILE_FREQUENCY="500")
    cpu, load = usage(), host_load.snapshot()
    session_start = clock()
    with subprocess.Popen([BINARY, "engine-study", mode], cwd=home, text=True, env=env,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        if mode == "build":
            assert proc.wait() == 0
            return
        startup = int(proc.stdout.readline())
        launch = clock() - session_start
        phases.writerow([n, label+"-launch", launch, "", "", *counters(proc.pid)])
        phases.writerow([n, label+"-open", startup])
        for r in range(rounds):
            for q in QUERIES:
                before = counters(proc.pid)
                start = clock()
                print(q, file=proc.stdin, flush=True)
                result = proc.stdout.readline()
                wall = clock()-start
                rank, hydrate, total, ids = json.loads(result)
                io = [v-u for u,v in zip(before, counters(proc.pid))]
                digest = hashlib.sha256(json.dumps(ids).encode()).hexdigest()
                queries.writerow([n, label, r, q, wall, rank, hydrate, total, len(ids), digest, *io])
                if r == 0:
                    print(json.dumps([n, label, q, ids]), file=answers)
        status = Path(f"/proc/{proc.pid}/status").read_text().splitlines()
        hwm = next(int(line.split()[1]) for line in status if line.startswith("VmHWM:"))
        proc.stdin.close()
        if proc.wait():
            raise RuntimeError("search worker failed")
    duration = clock()-session_start
    cpu = usage()-cpu
    if duration < launch + wall:
        raise ValueError("invalid session interval")
    sessions.writerow([n, label, duration, cpu, hwm, *host_load.delta(load)])


def run():
    import sources, steps, store, review
    store.CHECKOUT = home / "empty"
    assert store.ROOT == home and sources.HOME == home
    with measure("generate"):
        paths = [generate(i) for i in range(n)]
    with measure("jsonl"):
        rows = [doc(i, "\n".join(sources.read_transcript(p, "Claude Code")["prompts"]))
                for i,p in enumerate(paths)]
        assert all(r["text"].startswith(prompt(i)) for i,r in enumerate(rows))
    with store.opened() as db:
        with measure("insert"), store.change(db):
            store.replace(db, "local:Claude Code", rows)
        with measure("overlap"), store.change(db):
            store.replace(db, "copy:Claude Code", rows[::10])
        for sql in ["SELECT id,uid,identity,source,updated,length(text) FROM records WHERE snapshot='local:Claude Code'",
                    "SELECT * FROM catalog", "SELECT id FROM records WHERE identity='example'"]:
            for row in db.execute("EXPLAIN QUERY PLAN "+sql):
                plans.writerow([n, sql, *row])
        db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
        with measure("saved-build-wall"):
            engine("build", 0)
        with measure("refresh-three"), store.change(db):
            for row in rows[:3]:
                row["updated"] += 1
                row["text"] += " modified"
            store.replace(db, "local:Claude Code", rows[:3], retain=(r["uid"] for r in rows[3:]))
    # Release the synthetic generator's working set before starting workers.
    del rows
    # Limit the initial trace pilot independently of the catalog.
    subset = paths[:min(n, 1000)]
    sources.claude_paths = lambda: subset
    steps.PATHS = {"Claude Code": sources.claude_paths}
    from contextlib import closing
    with closing(sqlite3.connect(home/"traces.sqlite")) as db:
        db.executescript(steps.SCHEMA)
        with measure("trace-scan"):
            assert not steps.scan(db, workers=2)
        for p in subset[:3]:
            with p.open("a") as f:
                f.write('{"type":"system"}\n')
        with measure("trace-three"):
            assert not steps.scan(db, workers=2)
    with closing(sqlite3.connect(home/"claude-review.sqlite")) as db:
        db.execute("CREATE TABLE reviews(path TEXT PRIMARY KEY,stamp TEXT,hits TEXT)")
        with measure("review-scan"):
            assert not review.scan(db)
            db.commit()
    del paths
    if startup:
        from startup import run as launches
        launches(BINARY, home, out, n, int(sys.argv[2]))
        return
    for mode in ["saved", "loaded"]:
        evict(mode)
        with measure(mode+"-evicted-wall"):
            engine(mode, 1, "-evicted")
        with measure(mode+"-warm-wall"):
            engine(mode, int(sys.argv[2]), "-warm")
    for p in home.iterdir():
        if p.is_file():
            sizes.writerow([n, p.name, p.stat().st_size])
    if combined:
        from startup import run as launches
        launches(BINARY, home, out, n, 2)
    if profile:
        with (ROOT/"study/empty-plans.csv").open() as f:
            sql = {r["phase"]: r["sql"] for r in csv.DictReader(f)
                   if r["sql"] and not r["phase"].startswith("semantic_")}
        data = "".join(f"{key}\t{stmt}\n" for key, stmt in sql.items())
        lines = subprocess.check_output([ROOT/"target/study-profile/sql_counters"],
                                        text=True, input=data).splitlines()
        assert [line.split("\t")[1] for line in lines] == list(sql)
        stats = table("bundled", "sqlite phase returned fullscan_steps sorts vm_steps plan")
        stats.writerows(line.split("\t") for line in lines)


if __name__ == "__main__":
    sys.path.insert(0, str(ROOT))
    n = int(sys.argv[1])
    if sys.argv[3:] not in ([], ["--profile"], ["--startup"], ["--combined"]):
        raise SystemExit("expected SIZE ROUNDS [--profile|--startup|--combined]")
    combined = sys.argv[3:] == ["--combined"]
    startup = sys.argv[3:] == ["--startup"]
    profile = sys.argv[3:] == ["--profile"]
    if profile:
        BINARY = ROOT / "target/study-profile/release/finder"
        # Do not start a profiler inside the separate audit Python process.
        QUERIES.remove("audit:claude")
    out = ROOT / "local/study" / (f"cpu-{n}" if profile else f"pilot-{n}")
    if combined:
        out = ROOT / "local/study" / f"combined-{n}"
    if startup:
        out = ROOT / "local/study" / f"startup-{n}"
    out.mkdir(parents=True)
    if combined:
        BINARY = Path(os.environ["STUDY_BINARY"]).resolve(strict=True)
    rev = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    with BINARY.open("rb") as binary:
        digest = hashlib.file_digest(binary, "sha256").hexdigest()
    (out/"source.txt").write_text(f"{rev} driver checkout\n{digest} executable SHA256\n")
    def table(name, header):
        w = csv.writer((out/(name+".csv")).open("w", newline="", buffering=1))
        w.writerow(header.split())
        return w
    sessions = table("sessions", "n mode wall_ns cpu_s engine_peak_kib "+" ".join(host_load.fields))
    phases = table("phases", "n phase ns tree_cpu_ns self_maxrss_kib rchar read_bytes write_bytes")
    queries = table("queries", "n mode round query wall_ns rank_ns hydrate_ns engine_ns count sha256 rchar read_bytes write_bytes")
    plans = table("plans", "n sql id parent unused plan")
    cache = table("cache", "n mode file size resident_bytes")
    sizes = table("sizes", "n file bytes")
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp, (out/"ids.jsonl").open("w") as answers:
        home = Path(tmp).resolve()
        (home/".synthetic").write_text("findhound-study")
        path = os.environ["PATH"]
        os.environ.clear()
        os.environ.update(PATH=path, HOME=tmp, FINDHOUND_HOME=tmp, FINDHOUND_HOST="study",
                          TMPDIR=str(home.parent), PYTHONDONTWRITEBYTECODE="1")
        os.chdir(tmp)
        run()
