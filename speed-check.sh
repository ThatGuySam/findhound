#!/bin/bash
# Compare the prototype index with today's search on a private temporary copy of the store.
# Prints timings and counts only. Never changes the installed app or its store.
set -euo pipefail
cd "$(dirname "$0")"
umask 077
real=${1:?Give the folder that holds recall.sqlite}
temp=$(mktemp -d)
trap 'rm -r "$temp"' EXIT
python3 - "$real/recall.sqlite" "$temp/recall.sqlite" <<'P'
import pathlib, sqlite3, sys
a = sqlite3.connect(pathlib.Path(sys.argv[1]).as_uri() + "?mode=ro", uri=True)
b = sqlite3.connect(sys.argv[2])
a.backup(b)
print("records", b.execute("SELECT count(*), sum(length(text)) FROM catalog").fetchone())
P
[ ! -f "$real/overrides.json" ] || cp "$real/overrides.json" "$temp/"
export RECALL_HOME=$temp RECALL_LIVE=0
finder=$PWD/target/release/finder
cores=$(getconf _NPROCESSORS_ONLN)
echo "== build with 1, 4 and all $cores threads"
for t in 1 4 "$cores" "$cores"; do "$finder" build "$t"; done
echo "== today's launch, then the prototype's"
python3 - "$finder" <<'P'
import subprocess, sys, time
def ms(*a):
    t = time.perf_counter(); r = subprocess.run([sys.argv[1], *a], capture_output=True, text=True)
    return (time.perf_counter() - t) * 1000, r.stdout.strip()
print("today ms", [round(ms("search", "recall")[0]) for _ in range(3)])
for q in ["", "recall", "research", "how do i make search faster on my mac"]:
    r = [ms("quick", *q.split()) for _ in range(40)]
    w = sorted(x[0] for x in r)
    print(f"prototype process start to answer ms p50 {w[20]:.2f} max {w[-1]:.2f} | {q!r} {r[-1][1]}")
P
echo "== fixed searches"; "$finder" fbench
echo "== next letters"; "$finder" ahead
echo "== same results as today"; N=1500 "$finder" same
echo "== changing 500 records"; "$finder" live
