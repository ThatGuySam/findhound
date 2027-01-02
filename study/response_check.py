"""Compare synthetic response content out of band. Do not persist raw documents."""
import csv
import hashlib
import json
import subprocess


def fingerprint(query, docs):
    payload = json.dumps(docs, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    if "synthetic_private_marker" in payload:
        raise ValueError("sensitive trace text escaped suppression")
    if query == "hiddenopal" and (len(docs) != 1 or docs[0].get("text") != ""):
        raise ValueError("expected one hit with a suppressed excerpt")
    kinds = {"calltanzanite": "In a tool call", "resultjasper": "In a tool result",
             "helperagate": "In a helper agent's reply"}
    if query in kinds and (len(docs) != 1 or docs[0].get("found") != kinds[query]):
        raise ValueError(f"wrong trace attribution for {query}")
    # A deadline can truncate excerpts without changing any result IDs.
    # Reject that outcome even when the reference also ran out of time.
    if query == "promptberyl":
        if len(docs) != 2 or "found" in docs[0] or docs[1].get("found") != "In a reply":
            raise ValueError("prompt must precede the trace-only reply")
    if query in kinds or query in ("tracequartz", "promptberyl"):
        if not docs or any(query not in d.get("text", "") for d in docs):
            raise ValueError(f"incomplete evidence for {query}")
    if query == "tracequartz" and any(d.get("found") != "In a reply" for d in docs):
        raise ValueError("expected trace reply")
    if query == "audit:claude" and any(d.get("rule") != "omission" or
                                        "skipped" not in d.get("excerpt", "") for d in docs):
        raise ValueError("wrong audit rule or missing excerpt")
    return hashlib.sha256(payload.encode()).hexdigest()


def compare(group, phase, swap):
    # The test process wrote full results only inside the synthetic home.
    # Delete the temporary reference by closing the fixture at the end of the run.
    expected = {}
    with (group.root / (phase+".responses")).open() as f:
        for line in f:
            q, docs = json.loads(line)
            expected[q] = fingerprint(q, docs)
    if list(expected) != group.queries:
        raise ValueError("incomplete reference response set")
    with (group.out/(phase+"-responses.csv")).open("x", newline="") as out:
        log = csv.writer(out)
        log.writerow(["variant", "query", "reference_sha256", "actual_sha256"])
        for name, binary in group.bins.items():
            with swap(group.root, name), subprocess.Popen(
                [binary, "engine-study", "saved"], env=dict(group.env, STUDY_RESPONSES="1"),
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
            ) as proc:
                int(proc.stdout.readline())
                for q in group.queries:
                    print(q, file=proc.stdin, flush=True)
                    docs = json.loads(proc.stdout.readline())
                    actual = fingerprint(q, docs)
                    log.writerow([name, q, expected[q], actual])
                    if actual != expected[q]:
                        raise ValueError(f"response mismatch in {phase} {name} {q!r}")
                proc.stdin.close()
                if proc.wait():
                    raise RuntimeError("response verifier process failed")
