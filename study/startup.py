"""Time a fresh production CLI process per query against the residency fixture."""
import csv
import hashlib
import json
import os
from pathlib import Path
import random
import subprocess
import time

from check_residency import oracle, require
from paired import busy


def pages(files):
    result = subprocess.check_output(["fincore", "-bnro", "RES", *files], text=True)
    return sum(map(int, result.split()))


def execute(binary, saved, query):
    env = dict(os.environ, FINDHOUND_SAVED=str(int(saved)))
    args = [str(binary), "search", "--fields", "source,uid", query]
    fd = os.memfd_create("synthetic-results")
    try:
        # No pipe backpressure. Stop the clock at process exit, before reading counters.
        ticks = busy()
        start = time.perf_counter_ns()
        pid = os.posix_spawn(binary, args, env, file_actions=[(os.POSIX_SPAWN_DUP2, fd, 1)])
        os.waitid(os.P_PID, pid, os.WEXITED | os.WNOWAIT)
        elapsed = time.perf_counter_ns() - start
        ticks = busy()-ticks
        try:
            lines = Path(f"/proc/{pid}/io").read_text().splitlines()
            io = {k: int(v) for k, v in (line.split(":") for line in lines)}
        finally:
            _, status, usage = os.wait4(pid, 0)
        require(os.waitstatus_to_exitcode(status) == 0, f"finder failed for {query}")
        raw = os.pread(fd, os.fstat(fd).st_size, 0)
        ids = [[d["source"], d["uid"]] for d in map(json.loads, raw.splitlines())]
        cpu = usage.ru_utime + usage.ru_stime
        other = (ticks / os.sysconf("SC_CLK_TCK") - cpu) * 1e9 / elapsed
        return ids, [elapsed, round(1e9 * cpu),
                     usage.ru_maxrss, usage.ru_minflt, usage.ru_majflt,
                     io["rchar"], io["read_bytes"], io["write_bytes"], other]
    finally:
        os.close(fd)


def run(binary, home, folder, n, rounds):
    require(home == Path.cwd() == Path(os.environ["FINDHOUND_HOME"]) == Path.home()
            and (home/".synthetic").read_text() == "findhound-study", "unsafe store")
    require((home/"search.index").stat().st_size > 0, "missing saved index")
    require(rounds > 0 and rounds % 2 == 0, "use even rounds to balance launch order")
    expected = oracle(n)
    rng = random.Random(94617)
    cases = ["deploy", "zebrafuse", "traceneedle", "status:active -project:p1", "audit:claude"]
    with (folder/"startup.csv").open("x", newline="", buffering=1) as output:
        writer = csv.writer(output)
        writer.writerow("n round position query saved_allowed page_state resident_before resident_after total_file_bytes elapsed_ns cpu_ns maxrss_kib minflt majflt rchar read_bytes write_bytes other_busy_cores data_state ids_sha256".split())
        for r in range(rounds):
            rng.shuffle(cases)
            for q in cases:
                # Every pair starts with its own eviction, so even the second
                # engine pays the cold file cost. The repeat is a new process.
                for pos in (0, 1):
                    saved = (pos + r) % 2 == 0
                    files = sorted(p for p in home.iterdir()
                                   if p.is_file() and (p.name == "search.index" or ".sqlite" in p.name)
                                   and p.stat().st_size > 0)
                    for p in files:
                        with p.open("rb") as f:
                            os.fsync(f.fileno())
                            os.posix_fadvise(f.fileno(), 0, 0, os.POSIX_FADV_DONTNEED)
                    for state in ("eviction-requested", "repeat"):
                        present = [p for p in files if p.exists()]
                        size = sum(p.stat().st_size for p in present)
                        before = pages(present)
                        ids, metrics = execute(binary, saved, q)
                        after = pages([p for p in present if p.exists()])
                        require(ids == [entry[:2] for entry in expected[q]],
                                f"CLI order mismatch for {q}, saved={saved}, {state}")
                        digest = hashlib.sha256(json.dumps(ids).encode()).hexdigest()
                        # Evidence about this launch only. Files include the main
                        # databases and saved index, excluding executables and JSONL.
                        read_bytes = metrics[6]
                        data_state = "unclassified"
                        if state == "eviction-requested" and before == 0 and read_bytes > 0:
                            data_state = "data-evicted-with-reads"
                        elif state == "repeat" and before > 0 and read_bytes == 0:
                            data_state = "repeat-no-reads"
                        writer.writerow([n, r, pos, q, int(saved), state, before, after,
                                         size, *metrics, data_state, digest])
    print("Verified", rounds*len(cases)*4, "fresh CLI results")
