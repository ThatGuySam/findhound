"""Interleave feature-built Findhound binaries over one synthetic store on Linux."""
import csv
import host_load
import hashlib
import json
import os
from pathlib import Path
import resource
import subprocess
import time
from contextlib import contextmanager

clock = time.perf_counter_ns


def usage():
    r = resource.getrusage(resource.RUSAGE_CHILDREN)
    return r.ru_utime + r.ru_stime


def busy():
    with open("/proc/stat") as f:
        ticks = list(map(int, f.readline().split()[1:9]))
    return sum(ticks) - ticks[3] - ticks[4]


def counters(pid):
    fields = Path(f"/proc/{pid}/io").read_text().splitlines()
    io = {k: int(v) for k, v in (line.split(":") for line in fields)}
    return [io[k] for k in ("rchar", "read_bytes", "write_bytes")]


def evict(root, warm=False):
    files = sorted(p for p in root.iterdir()
                   if p.name == "search.index" or ".sqlite" in p.name)
    for path in files:
        with path.open("rb") as f:
            if warm:
                while f.read(1024*1024):
                    pass
            else:
                os.fsync(f.fileno())
                os.posix_fadvise(f.fileno(), 0, 0, os.POSIX_FADV_DONTNEED)
    res = subprocess.check_output(["fincore", "-bnro", "RES", "--", *files], text=True)
    sizes = list(map(int, res.split()))
    if len(sizes) != len(files):
        raise ValueError("incomplete cache accounting")
    return sum(p.stat().st_size for p in files), sum(sizes)


@contextmanager
def swap(root, label):
    active = root/"search.index"
    parked = root/"reference.index"
    own = root/(label+".saved")
    active.rename(parked)
    try:
        if own.exists():
            own.rename(active)
        yield
    finally:
        if active.exists():
            active.rename(own)
        parked.rename(active)


class Comparison:
    def __init__(self, root, out, args, queries):
        self.root, self.out = root, out
        if not (root/"synthetic-only").is_file():
            raise ValueError("expected synthetic corpus")
        (root/".synthetic").write_text("findhound-study")
        self.env = dict(os.environ, HOME=str(root), FINDHOUND_HOME=str(root))
        self.blocks, self.repeats = map(int, args[:2])
        self.verified = args[2:3] == ["--verified"]
        self.warm = args[3:4] == ["--warm-pages"] and self.verified
        (out/"page_policy.txt").write_text("read through\n" if self.warm else "eviction requested\n")
        self.bins = {}
        for arg in args[4 if self.warm else 3 if self.verified else 2:]:
            name, path = arg.split("=", 1)
            if not name.isalnum() or name in self.bins:
                raise ValueError(name)
            self.bins[name] = Path(path).resolve(strict=True)
        if len(self.bins) < 2 or self.blocks < 1 or self.blocks % len(self.bins) or self.repeats < 1:
            raise ValueError("need positive repeats and complete position-balanced blocks")
        self.queries = list(queries)
        with (out/"binaries.csv").open("x") as f:
            w = csv.writer(f)
            w.writerow(["variant", "binary_bytes", "sha256"])
            for label, path in self.bins.items():
                with path.open("rb") as binary:
                    w.writerow([label, path.stat().st_size, hashlib.file_digest(binary, "sha256").hexdigest()])

    def build(self):
        with (self.out/"build.csv").open("x") as f:
            writer = csv.writer(f)
            writer.writerow(["variant", "wall_ns", "cpu_s", "index_bytes"])
            for name, binary in self.bins.items():
                with swap(self.root, name):
                    cpu = usage()
                    start = clock()
                    subprocess.run([binary, "engine-study", "build"], env=self.env, check=True)
                    writer.writerow([name, clock()-start, usage()-cpu, (self.root/"search.index").stat().st_size])

    def measure(self, phase):
        with (self.out/f"{phase}.csv").open() as f:
            reference = {r["query"]:r["ids"] for r in csv.DictReader(f) if r["round"] == "0"}
        self.expected = {}
        if self.verified:
            from response_check import fingerprint
            with (self.root/(phase+".responses")).open() as f:
                for line in f:
                    q, docs = json.loads(line)
                    self.expected[q] = fingerprint(q, docs)
            if list(self.expected) != self.queries:
                raise ValueError("missing full responses")
        names = list(self.bins)
        with (self.out/f"{phase}-pairs.csv").open("x", buffering=1) as raw, \
             (self.out/f"{phase}-process.csv").open("x", buffering=1) as sessions:
            times, starts = csv.writer(raw), csv.writer(sessions)
            times.writerow("block position variant state round query wall_ns rank_ns hydrate_ns total_ns count rchar read_bytes write_bytes verified_sha256".split())
            starts.writerow("block position variant data_bytes resident_bytes launch_ns open_ns launch_rchar launch_read_bytes launch_write_bytes cpu_s peak_kib other_busy_cores".split()+host_load.fields)
            for block in range(self.blocks):
                offset = block % len(names)
                for position, name in enumerate(names[offset:]+names[:offset]):
                    with swap(self.root, name):
                        self.session((block, position, name), reference, times, starts)

        # Fresh replay after the timed blocks, including for ID-only trials.
        from response_check import compare
        compare(self, phase, swap)

    def session(self, key, reference, times, starts):
        block, _, name = key
        size, resident = evict(self.root, self.warm)
        host = host_load.snapshot()
        cpu, ticks = usage(), busy()
        start = clock()
        mode = "verified" if self.verified else "saved"
        with subprocess.Popen([self.bins[name], "engine-study", mode], env=self.env,
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
            opened = int(proc.stdout.readline())
            launch = clock()-start
            launch_io = counters(proc.pid)
            # One fresh-process first query per block, balanced across engines.
            cold = ["calendar", "tracequartz", "orichalcum"][block//len(self.bins)%3]
            for r in range(-1, self.repeats+1):
                state = "first" if r < 0 else "prime" if not r else "warm"
                for q in ([cold] if r < 0 else self.queries):
                    before = counters(proc.pid)
                    t = clock()
                    print(q, file=proc.stdin, flush=True)
                    line = proc.stdout.readline()
                    wall = clock()-t
                    io = [x-y for x,y in zip(counters(proc.pid), before)]
                    rank, hydrate, total, rows = json.loads(line)
                    actual = "|".join(f"{s}:{u}" for s,u,_ in rows)
                    if actual != reference[q] or (q == "audit:claude" and any(rule != "omission" for _,_,rule in rows)):
                        (self.out/"failure.json").write_text(json.dumps([key,r,q,reference[q],rows]))
                        raise ValueError(f"answer mismatch {key} {r} {q}")
                    digest = ""
                    if self.verified:
                        from response_check import fingerprint
                        print("verify", file=proc.stdin, flush=True)
                        docs = json.loads(proc.stdout.readline())
                        try:
                            digest = fingerprint(q, docs)
                            if digest != self.expected[q]:
                                raise ValueError(f"timed document mismatch {key} {r} {q}")
                        except ValueError as error:
                            # Record no excerpts, paths or raw documents.
                            detail = dict(session=key, state=state, round=r, query=q,
                                          wall_ns=wall, engine_ns=total, launch_ns=launch,
                                          physical_reads=io[1], resident_bytes=resident,
                                          error=str(error), hits=len(rows),
                                          empty_text=[i for i,d in enumerate(docs) if not d.get("text")])
                            (self.out/"failure.json").write_text(json.dumps(detail))
                            raise
                    times.writerow([*key, state, r, q, wall, rank, hydrate, total, len(rows), *io, digest])
            status = Path(f"/proc/{proc.pid}/status").read_text()
            peak = next(int(s.split()[1]) for s in status.splitlines() if s.startswith("VmHWM:"))
            proc.stdin.close()
            if proc.wait():
                raise RuntimeError("engine failed")
        duration = (clock()-start)/1e9
        cpu = usage()-cpu
        other = ((busy()-ticks)/os.sysconf("SC_CLK_TCK")-cpu)/duration
        starts.writerow([*key, size, resident, launch, opened, *launch_io, cpu, peak, other, *host_load.delta(host)])
