"""Compare ordered IDs without logging catalog contents or user queries."""

import http.client
import json
import os
from pathlib import Path
import socket
import statistics
import subprocess
import time

root = Path(__file__).resolve().parent.parent
cli = root / "target/release/finder"
queries = ["", "a", "an", "calendar", "café", "zzzzzzabsent8438581"]
queries.extend(os.environ.get("FINDHOUND_CASES", "").splitlines())
target = os.environ.get("FINDHOUND_TARGET")
apps = {
    "Rune": "rune/target/debug/findhound-rune",
    "GPUI": "gpui/target/debug/findhound-gpui",
    "Blood": "findhound-blood",
    "Swift": "swift/.build/release/Findhound",
}
rounds = 10
# Open tabs are only in the palette and can change between runs.
os.environ["FINDHOUND_LIVE"] = "0"
# Compare full results, not the rows a window opens with.
os.environ["FINDHOUND_WAIT"] = "1"
payload = ("\n".join(queries) + "\n") * rounds
start = time.perf_counter()
with subprocess.Popen(
    [cli, "palette"], stdin=subprocess.PIPE, stdout=subprocess.PIPE
) as proc:
    expected = []
    samples = []
    for i, q in enumerate(queries * rounds):
        t = time.perf_counter()
        proc.stdin.write((q + "\n").encode())
        proc.stdin.flush()
        reply = bytearray()
        while True:
            b = proc.stdout.read(1)
            if not b:
                raise RuntimeError("incomplete response")
            if b == b"\0":
                break
            reply.extend(b)
        result = [line.split("\t")[5] for line in reply.decode().splitlines()]
        if i == 0:
            print("cold ms", round(1000 * (time.perf_counter() - start), 1))
        else:
            samples.append((time.perf_counter() - t) * 1000)
        if i < len(queries) and target:
            print(
                "case",
                i,
                "target position",
                result.index(target) + 1 if target in result else "absent",
            )
        expected.append(",".join(result))
    proc.stdin.close()
    proc.wait(timeout=10)
print("CLI warm p95 ms", round(statistics.quantiles(samples, n=100)[94], 2))
# Exercise the user-facing command separately from the persistent pipe.
for i, q in enumerate(queries):
    result = subprocess.run(
        [cli, "search", q], stdout=subprocess.PIPE, timeout=30
    )
    assert result.returncode == 0, ("search failed", i)
    hits = json.loads(result.stdout)
    # Shell suggestions are separate from the JSON search results.
    records = [k for k in expected[i].split(",") if not k.startswith("complete:")]
    assert ",".join(h["key"] for h in hits[:80]) == ",".join(records), ("search", i)
print("search matched", len(queries))
with socket.socket() as sock:
    sock.bind(("127.0.0.1", 0))
    port = sock.getsockname()[1]
with subprocess.Popen([cli, "gui", str(port)], stdout=subprocess.PIPE) as server:
    try:
        assert server.stdout.readline().decode().strip() == f"http://127.0.0.1:{port}/"
        web = http.client.HTTPConnection("127.0.0.1", port, timeout=8)
        for i, q in enumerate(queries):
            web.request("POST", "/search", json.dumps({"q": q}), {"X-Finder": "1"})
            data = json.load(web.getresponse())
            hits = data["suggestions"] + data["hits"]
            assert ",".join(h["key"] for h in hits) == expected[i], ("web", i)
        web.close()
        print("web matched", len(queries))
    finally:
        server.terminate()
for label, path in apps.items():
    app = root / "native" / path
    if os.getenv("FINDHOUND_INSTALLED"):
        app = Path.home() / f"Applications/Findhound Dev {label}.app/Contents/MacOS/Findhound"
    start = time.perf_counter()
    run = subprocess.run(
        [app],
        input=payload,
        text=True,
        env={**os.environ, "FINDHOUND_PROBE": payload},
        capture_output=True,
        timeout=40,
        check=True,
    )
    elapsed = time.perf_counter() - start
    actual = run.stdout.splitlines()
    assert len(actual) == len(expected), (label, len(actual), len(expected))
    for i, (left, right) in enumerate(zip(expected, actual)):
        assert left == right, (label, i)
    print(
        label,
        "matched",
        len(expected),
        "batch ms including startup",
        round(elapsed * 1000),
    )
