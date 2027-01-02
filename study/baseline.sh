#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
mkdir -p local/study
label=$2
[[ $label =~ ^[a-zA-Z0-9]+$ ]]
exec >"local/study/$label.log" 2>&1
git rev-parse HEAD
rustc --version
cat /proc/loadavg
time cargo test --locked --release -j2 --no-run --message-format=json >"local/study/$label.jsonl"
bin=$(python3 -c 'import sys,json
items=[i["executable"] for i in map(json.loads,sys.stdin) if i.get("executable") and i["target"]["name"]=="finder"]
assert len(items)==1
print(items[0])' <"local/study/$label.jsonl")
if [[ -n ${STUDY_SEED:-} ]]; then
    python3 -B study/checkpoint.py "$1" "$STUDY_SEED" search "$label" "$bin" "$3" "${@:4}"
else
    python3 -B study/run.py "$1" "$label" "$bin" "$3" "${@:4}"
fi
cat /proc/loadavg
