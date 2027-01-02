"""Isolate saved-index construction costs on one populated synthetic database."""
import csv
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

import host_load
from residency import ROOT, doc, prompt

sys.path.insert(0, str(ROOT))


def edit(path, old, new):
    source = path.read_text()
    if source.count(old) != 1:
        raise ValueError(f"unexpected source in {path}")
    path.write_text(source.replace(old, new))


def compile_probe(rev, work, out):
    files = ["Cargo.toml", "Cargo.lock", "src", "completions", "native/icons.swift"]
    source = subprocess.check_output(["git", "archive", rev, "--", *files])
    subprocess.run(["tar", "-xf", "-", "-C", work], input=source, check=True)
    # A single test binary keeps the saved index's source stamp identical.
    edit(work/"src/saved.rs", "let threads = cores.div_ceil(2).min(THREADS);",
         '''let threads = std::env::var("STUDY_WORKERS").map(|s| s.parse::<usize>().unwrap())
            .unwrap_or(cores.div_ceil(2).min(THREADS));
        assert!((1..=4).contains(&threads));''')
    fast = work/"src/fast.rs"
    edit(fast, "    while let Some((p, a, b)) = stack.pop() {",
         '''    let direct = std::env::var_os("STUDY_SLICE").is_some();
    while let Some((p, a, b)) = stack.pop() {''')
    edit(fast, '''            let e = i
                + (i..b)
                    .collect::<Vec<_>>()
                    .partition_point(|&j| word(j)[p.len()] <= c);''',
         '''            let e = i + if direct {
                wend[i..b].partition_point(|&offset| text[offset as usize + p.len()] <= c)
            } else {
                (i..b).collect::<Vec<_>>().partition_point(|&j| word(j)[p.len()] <= c)
            };''')
    env = dict(os.environ, PATH=str(Path.home()/".cargo/bin")+":/usr/bin:/bin",
               CARGO_TARGET_DIR=str(work/"target"))
    subprocess.run(["cargo", "build", "--offline", "--locked", "--release",
                    "--features", "engine-study", "-j2"], cwd=work, env=env, check=True)
    binary = work/"target/release/finder"
    version = subprocess.check_output(["rustc", "-Vv"], text=True, env=env)
    (out/"source.txt").write_text(rev+"\n"+hashlib.sha256(binary.read_bytes()).hexdigest()+"\n"+version)
    return binary


def trial(binary, workers, direct):
    path = Path("search.index")
    if path.exists():
        path.rename("previous.index")
    env = dict(os.environ, STUDY_WORKERS=str(workers))
    if direct:
        env["STUDY_SLICE"] = "1"
    load = host_load.snapshot()
    t = time.perf_counter_ns()
    with subprocess.Popen([binary, "engine-study", "build"], env=env) as p:
        os.waitid(os.P_PID, p.pid, os.WEXITED | os.WNOWAIT)
        wall = time.perf_counter_ns()-t
        io = dict(line.split(":") for line in Path(f"/proc/{p.pid}/io").read_text().splitlines())
        _, status, usage = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    pressure = host_load.delta(load)
    if p.returncode:
        raise RuntimeError("build failed")
    with path.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    return [wall, usage.ru_utime+usage.ru_stime, usage.ru_maxrss, int(io["read_bytes"]),
            int(io["write_bytes"]), path.stat().st_size, *pressure, digest]


def run(binary, home, out, n, blocks):
    os.environ.clear()
    os.environ.update(HOME=str(home), FINDHOUND_HOME=str(home), FINDHOUND_HOST="study",
                      PATH="/usr/bin:/bin", TMPDIR=str(home.parent))
    os.chdir(home)
    (home/".synthetic").write_text("findhound-study")
    import store
    store.CHECKOUT = home/"empty"
    assert store.ROOT == home
    rows = [doc(i, prompt(i)+(" deploy cache"*256 if i % 500 == 0 else "")) for i in range(n)]
    variants = [(w, direct) for w in (1, 2, 4) for direct in (0, 1)]
    with (out/"builds.csv").open("x", buffering=1, newline="") as f:
        writer = csv.writer(f)
        writer.writerow("n copies block position workers slice wall_ns cpu_s peak_kib read_bytes write_bytes index_bytes".split()
                        + host_load.fields + ["index_sha256"])
        for copies in (0, n//10, n//2):
            with store.opened() as db:
                with store.change(db):
                    if not copies:
                        store.replace(db, "local:Claude Code", rows)
                    else:
                        store.replace(db, "copy:Claude Code", rows[:copies])
                count, = db.execute("SELECT count(*) FROM catalog").fetchone()
                assert count == n
                db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
            reference = None
            for block in range(-1, blocks):
                for pos in range(len(variants)):
                    workers, direct = variants[(pos+max(0, block)) % len(variants)]
                    result = trial(binary, workers, direct)
                    writer.writerow([n, copies, block, pos, workers, direct, *result])
                    if reference is None:
                        reference = result[-1]
                    if result[-1] != reference:
                        raise ValueError("saved index bytes differ")
            print(n, copies, "identical index bytes", reference, flush=True)


if __name__ == "__main__":
    label, size, rounds, revision = sys.argv[1:]
    if not label.isalnum() or int(size) < 1000 or int(rounds) <= 0 or int(rounds)%6:
        raise ValueError("expected LABEL SIZE BLOCKS REVISION with blocks a positive multiple of six")
    out = ROOT/"local/study"/label
    out.mkdir(parents=True)
    rev = subprocess.check_output(["git", "rev-parse", "--verify", "--end-of-options", revision+"^{commit}"], text=True).strip()
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as scratch:
        work = Path(scratch).resolve()
        binary = compile_probe(rev, work, out)
        home = work/"synthetic"
        home.mkdir()
        run(binary, home, out, int(size), int(rounds))
