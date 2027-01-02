#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
label=$2
[[ $label =~ ^[a-zA-Z0-9]+$ ]]
out="local/study/$label"
[[ ! -e "$out" ]]
mkdir -p local/study
exec > "$out.log" 2>&1
git rev-parse HEAD
cargo test --release --locked --offline --features engine-study --no-run -j2 --message-format=json > "$out.jsonl"
bin=$(python3 -c 'import json,sys
binary, = [i["executable"] for i in map(json.loads,sys.stdin) if i.get("executable") and i["target"]["name"]=="finder"]
print(binary)' < "$out.jsonl")
python3 -B study/run.py "$1" "$label" "$bin" "$3"
{
    echo 'phase,round,query,open_ns,runs_ns,family_ns,gather_ns,match_ns,excerpts_ns,return_ns'
    sed -n 's/^trace-stage,//p' "$out.log"
} > "$out/trace-stages.csv"
python3 - "$out" <<'PY'
import csv,sys
from pathlib import Path
folder = Path(sys.argv[1])
with (folder/"trace-stages.csv").open() as f:
    rows = list(csv.DictReader(f))
if not rows or not any(int(r["match_ns"]) > 0 for r in rows):
    raise ValueError("no full-text searches captured")
expected = []
for phase in ["initial", "delta"]:
    with (folder/(phase+".csv")).open() as f:
        expected.extend((phase, r["round"], r["query"]) for r in csv.DictReader(f)
                        if r["query"] != "audit:claude")
if [(r["phase"],r["round"],r["query"]) for r in rows] != expected:
    raise ValueError("incomplete trace attribution")
PY
