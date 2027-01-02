"""Measure required literals and an escape guard in full synthetic transcript reads."""
import csv
import hashlib
import itertools
import json
import os
from pathlib import Path
import sys
import tempfile
import time

from python_cost import attribution, resources
from run import repo


def fixture(i, every):
    artifact = "https://claude.ai/artifacts/00000000-0000-0000-0000-000000000001"
    urls = ["Production: https://demo.vercel.app", "Deployment complete! https://tree.pages.dev",
            artifact, "Deployed demo triggers https://sample.test",
            "Aliased: https://site.netlify.app", "Website URL: https://demo.workers.dev",
            "Production URL: https://vercel.com", "Deployment complete!\\nhttps://demo.pages.dev"]
    if i%every == 0:
        text = urls[(i//every)%len(urls)]
    elif i%37 == 0:
        text = "docs.dev and claude.ai/ have no absolute URL"
    elif i%7 == 0:
        text = "question about https://other.test"
    else:
        text = "réunion 東京 debug calendar imports " * (200 if i%101 == 0 else 2)
    kind = "user" if i%9 == 0 else "assistant"
    if i%41 == 0:
        text = [dict(type="text", text=text), dict(type="tool_use", name="Write",
                input={"file_path":f"synthetic/{i%32}.txt"})]
    return json.dumps(dict(type=kind, timestamp="2025-02-01T00:00:00Z",
                           message=dict(role=kind, content=text)), ensure_ascii=False)+"\n"


def experiment(home, out, n, repeats):
    sys.path.insert(0, str(repo))
    import store
    store.CHECKOUT = store.ROOT
    import sources
    import places
    import re
    from urllib.parse import urlsplit

    def candidate(literal, guard):
        def scan(line, updated=0):
            if isinstance(line, bytes):
                if literal and b"https://" not in line:
                    return []
                if not any(hint in line for hint in places.HINTS):
                    return []
                line = line.decode(errors="replace")
            if not guard or "\\" in line:
                line = re.sub(r"\\+[nrt]", "\n", line)
            for m in places.HOSTED.finditer(line):
                places.mentions[m[0]] = max(updated, places.mentions.get(m[0], 0))
            urls = [m[0] for m in places.ARTIFACT.finditer(line)]
            for m in places.DEPLOYED.finditer(line):
                for u in places.URL.finditer(line, m.end(), m.end()+600):
                    if urlsplit(u[0]).hostname not in places.CONSOLES:
                        urls.append(u[0].rstrip("."))
            return urls
        return scan

    original = places.scan
    variants = dict(original=original, control=candidate(False,False), literal=candidate(True,False), both=candidate(True,True))
    path = home/"sample.jsonl"

    def collect(name):
        places.reset()
        sources.created.clear()
        places.scan = variants[name]
        try:
            found = sources.read_transcript(path, "Claude Code")
        finally:
            places.scan = original
        found["deployed"] = sorted(found["deployed"])
        return found, places.mentions.copy(), sources.created.copy()

    with resources(out) as stage, (out/"times.csv").open("x", buffering=1) as f:
        writer = csv.writer(f)
        writer.writerow("workload lines bytes round position variant wall_ns records_sha256".split())
        for label, every in [("rare",199),("dense",1)]:
            with path.open("w") as stream:
                for i in range(n):
                    stream.write(fixture(i,every))
            size = path.stat().st_size
            with attribution(out, label):
                reference = collect("original")
            if not all([reference[0]["prompts"], reference[0]["deployed"], reference[1], reference[2]]):
                raise ValueError("missing fixture coverage")
            digest = hashlib.sha256(json.dumps(reference,sort_keys=True).encode()).hexdigest()
            # Per-line checks also catch losses hidden by repeated deployment URLs.
            with path.open("rb") as stream:
                for raw in itertools.chain(stream, [b"\xff https://demo.pages.dev", b"\\n", b"s.dev"]):
                    places.reset()
                    expected = original(raw, 7), places.mentions.copy()
                    for name, scan in variants.items():
                        places.reset()
                        if (scan(raw, 7), places.mentions.copy()) != expected:
                            raise ValueError(f"line mismatch in {name}")
            orders = list(itertools.permutations(variants))
            for trial in range(-1,repeats):
                for pos,name in enumerate(orders[trial%len(orders)]):
                    with stage(trial,name,label):
                        start = time.perf_counter_ns()
                        result = collect(name)
                        wall = time.perf_counter_ns()-start
                    if result != reference:
                        raise ValueError(f"transcript mismatch in {name}")
                    writer.writerow([label,n,size,trial,pos,name,wall,digest])


if __name__ == "__main__":
    n, repeats, label = sys.argv[1:]
    if int(n) < 2000 or int(repeats) <= 0 or int(repeats)%24 or not label.isalnum():
        raise ValueError("use at least 2000 lines, rounds divisible by 24, and a new label")
    out = repo/"local"/"study"/label
    out.mkdir()
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
        os.environ.clear()
        os.environ.update(HOME=tmp, TMPDIR=tmp, FINDHOUND_HOME=tmp, FINDHOUND_HOST="fixture",
                          PATH="/usr/bin:/bin")
        experiment(Path(tmp), out, int(n), int(repeats))
