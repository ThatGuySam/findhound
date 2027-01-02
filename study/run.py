"""Run from repo root. Give each run a new output directory under local/study."""
import csv
import host_load
import json
import os
from pathlib import Path
import resource
import sqlite3
import subprocess
import sys
import time
import uuid
from contextlib import contextmanager

repo = Path(__file__).resolve().parents[1]
queries = ["c", "ca", "cal", "cale", "calen", "calendar", "calendar import",
           "calnedar", "move appointments between accounts", "orichalcum",
           "東京", "réunion", "tracequartz", "calendar -status:archived",
           'project:"Orchard 2" -source:files', "audit:claude", "zznomatch",
           "amended", "helperagate", "hiddenopal", "promptberyl", "overlapping",
           "calltanzanite", "resultjasper", "calltanzanite -source:codex", "ignoredzircon"]
topics = ["calendar import", "repair broken build", "plan a trip to 東京",
          "réunion à Paris", "migrate database", "search transcripts", "مواعيد العمل"]


def row(i, delta=False):
    title = topics[i % len(topics)]
    uid = str(uuid.UUID(int=i+1))
    text = title + " from workspace " + str(i % 32)
    if i == 5:
        text += " promptberyl"
    if i == 42:
        text += " orichalcum"
    if i % 100 == 0:
        text += " long transcript with repeated lines of documentation. " * 1200
    return dict(key=uid, uid=uid, host="fixture", title=title,
                source="Files" if i % 4 == 3 else "Codex" if i % 8 == 4 else "Claude Code",
                updated=1700000000+i+delta, text=text + (" amended" if delta else ""),
                tags=dict(project=f"Orchard {i % 32}", repo=f"team/tree{i % 8}",
                          status="archived" if i % 5 == 0 else "active"))


def transcript(i):
    r = row(i)
    reply = "I skipped the last page." if i % 101 == 0 else "Reviewed the document."
    if i == 6:
        reply += " promptberyl"
    if i == 8:
        reply += " hiddenopal password=synthetic_private_marker"
    if i % 997 == 0:
        reply += " tracequartz"
    if r["source"] == "Codex":
        def event(kind, **payload):
            return json.dumps(dict(type=kind, timestamp="2025-02-01T00:00:00Z",
                                   payload=payload), ensure_ascii=False)+"\n"
        yield event("session_meta", id=r["uid"], cwd=f"/work/tree{i%32}")
        yield event("event_msg", type="user_message", message=r["text"])
        yield event("event_msg", type="agent_message", message=reply)
        # Exercise the byte-marker rejection path as well as actual tool steps.
        yield event("event_msg", type="progress", message="ignoredzircon")
        if i == 4:
            for call in range(2):
                yield event("response_item", type="function_call", name="fixture",
                            call_id=str(call), arguments="calltanzanite")
                yield event("response_item", type="function_call_output",
                            call_id=str(call), output="resultjasper")
        return
    for kind, text in [("user", r["text"]), ("assistant", reply)]:
        yield json.dumps(dict(type=kind, sessionId=r["uid"], cwd=f"/work/tree{i%32}",
                              timestamp="2025-02-01T00:00:00Z",
                              message=dict(role=kind, content=text)), ensure_ascii=False)+"\n"


def io_counts():
    return {k: int(v) for k, v in (line.split(":") for line in Path("/proc/self/io").read_text().splitlines())}


@contextmanager
def measure(label):
    def usage():
        a,b = [resource.getrusage(x) for x in (resource.RUSAGE_SELF,resource.RUSAGE_CHILDREN)]
        return a.ru_utime+b.ru_utime+a.ru_stime+b.ru_stime, a.ru_maxrss, b.ru_maxrss
    host = host_load.snapshot()
    before = io_counts()
    cpu,_,_ = usage()
    start = time.perf_counter_ns()
    yield
    ns = time.perf_counter_ns()-start
    end,rss,child = usage()
    after = io_counts()
    stats.writerow([label, ns, end-cpu, rss, child,
                    *(after[k]-before[k] for k in ("rchar","read_bytes","write_bytes")), *host_load.delta(host)])
    print(label, round(ns/1e6,2), "ms", flush=True)


def plan(db, sql):
    with (out/"plans.txt").open("a") as log:
        print(sql, *map(tuple, db.execute("EXPLAIN QUERY PLAN "+sql)), sep="\n", file=log)


def configure():
    import store, steps, review
    store.CHECKOUT = root
    assert store.ROOT == root
    if profile:
        # Audit starts a separate Python process. Keep its CPU out of Rust profiles.
        queries.remove("audit:claude")
    files = home/"sessions"
    codex = home/"codex-fixtures"
    claude_paths = lambda: sorted(files.rglob("*.jsonl"))
    codex_paths = lambda: sorted(codex.glob("*.jsonl"))
    steps.PATHS = {"Claude Code": claude_paths, "Codex": codex_paths}
    review.sources.claude_paths = claude_paths

def prepare(n):
    import store, steps, review
    (root/"synthetic-only").touch()
    (root/"queries").write_text("\n".join(queries))
    files = home/"sessions"
    codex = home/"codex-fixtures"
    claude_paths = steps.PATHS["Claude Code"]
    codex_paths = steps.PATHS["Codex"]
    files.mkdir()
    codex.mkdir()
    with measure("generate"):
        for i in range(n):
            if i%4 != 3:
                folder = codex if i%8 == 4 else files
                (folder/(row(i)["uid"]+".jsonl")).write_text("".join(transcript(i)))
        # Two helpers, each with two matching steps, lead to one parent.
        helpers = files/row(5)["uid"]/"subagents"
        helpers.mkdir(parents=True)
        event = json.dumps(dict(type="assistant", message=dict(content="helperagate"))) + "\n"
        for i in (n, n+1):
            (helpers/(row(i)["uid"]+".jsonl")).write_text(event*2)
    with store.opened() as db:
        with measure("catalog"), store.change(db):
            store.replace(db,"local:fixture",(row(i) for i in range(n)))
            store.replace(db,"cloud:fixture",({**row(i),"updated":1600000000,
                          "text":"overlapping older conversation"} for i in range(0,n,10)))
        plan(db,"SELECT * FROM catalog ORDER BY updated DESC")
        with measure("merge"):
            assert sum(1 for _ in db.execute("SELECT * FROM catalog")) == n
    if profile:
        from python_cost import attribution
        sample = claude_paths()[:750]
        codex_sample = codex_paths()[:250]
        with attribution(out, "jsonl"):
            for path in sample:
                steps.read(path, "Claude Code")
            for path in codex_sample:
                steps.read(path, "Codex")
        with attribution(out, "audit"):
            for path in sample:
                list(review.inspect_file(path))
    with measure("parse"):
        for source, discover in steps.PATHS.items():
            for path in discover():
                steps.read(path, source)


def trace():
    import steps
    traces = sqlite3.connect(root/"traces.sqlite")
    traces.row_factory = sqlite3.Row
    traces.execute("PRAGMA journal_mode=WAL")
    traces.executescript(steps.SCHEMA)
    with measure("trace_full"):
        if steps.scan(traces,workers=2):
            raise RuntimeError("trace scan")
    plan(traces,"SELECT id,last,source,uid,parent,prompts>0,ended FROM runs WHERE last>0 ORDER BY last")
    plan(traces,"SELECT rowid FROM words WHERE words MATCH 'tracequartz' ORDER BY rowid DESC")
    traces.close()


def audit():
    import review
    with measure("audit_full"):
        sys.argv = ["review.py","--scan"]
        if review.main():
            raise RuntimeError("audit scan")


def search(n, binary, rounds, paired):
    import steps, store
    files = home/"sessions"
    def probe(mode, count):
        env = dict(os.environ, MODE=mode, ROUNDS=str(count))
        if paired:
            env["STUDY_RESPONSES"] = "1"
        if profile:
            env.update(LD_PRELOAD="/usr/lib/libprofiler.so", CPUPROFILE_FREQUENCY="500",
                       CPUPROFILE=str(out/(mode+".prof")))
        with measure(mode):
            subprocess.run([binary,"--ignored","--exact","probe::engine_study","--nocapture"],
                           env=env,check=True)
        csvfile = root/(mode+".csv")
        if mode != "build":
            assert len(csvfile.read_text().splitlines()) == count*len(queries)+1
            csvfile.rename(out/csvfile.name)

    probe("build",0)
    probe("initial",rounds)
    if paired:
        from paired import Comparison
        comparison = Comparison(root, out, paired, queries)
        comparison.build()
        comparison.measure("initial")
    traces = sqlite3.connect(root/"traces.sqlite")
    traces.row_factory = sqlite3.Row
    for i in range(3):
        with (files/(row(i)["uid"]+".jsonl")).open("a") as f:
            f.write(json.dumps(dict(type="user",message=dict(content="amended")))+"\n")
    with measure("trace_delta"):
        if steps.scan(traces,workers=2):
            raise RuntimeError("trace delta")
    traces.close()
    with store.opened() as db, measure("catalog_delta"), store.change(db):
        for i in range(3):
            store.insert(db,"local:fixture",row(i,True))
    probe("delta",rounds)
    from check_results import verify
    verify(out, n, rounds, queries)
    if paired:
        comparison.measure("delta")
    (out/"sizes.json").write_text(json.dumps({p.name:p.stat().st_size for p in root.iterdir()}))


def run(n, binary, rounds, paired):
    configure()
    prepare(n)
    trace()
    audit()
    search(n, binary, rounds, paired)


if __name__ == "__main__":
    import tempfile
    profile = os.environ.get("STUDY_PROFILE") == "1"
    n, label, binary, rounds, *paired = sys.argv[1:]
    if not label.isalnum():
        raise ValueError(label)
    out = repo/"local"/"study"/label
    out.mkdir(parents=True)
    sys.path.insert(0,str(repo))
    with tempfile.TemporaryDirectory(prefix="findhound-",dir=os.environ["TMPDIR"]) as tmp:
        home = Path(tmp)
        root = home/"benchmark"
        root.mkdir()
        os.environ.clear()
        os.environ.update(HOME=tmp, TMPDIR=str(home.parent), FINDHOUND_HOME=str(root),
                          FINDHOUND_HOST="fixture", PATH="/usr/bin:/bin")
        with (out/"stages.csv").open("w",buffering=1) as f:
            stats = csv.writer(f)
            stats.writerow("stage,wall_ns,cpu_s,self_peak_kib,children_peak_kib,rchar,read_bytes,write_bytes".split(",")+host_load.fields)
            run(int(n),binary,int(rounds),paired)
