#!/usr/bin/env bash
set -euo pipefail
label=$1
[[ "$label" =~ ^[a-zA-Z0-9]+$ ]]
for phase in prepare trace audit; do
    python3 -B study/checkpoint.py 1000 "$label" "$phase"
done
for trial in "${label}a" "${label}b"; do
    STUDY_SEED="$label" bash study/baseline.sh 1000 "$trial" 2
    python3 -B study/check_results.py "local/study/$trial" 1000 2 study/evidence/smoke1
done
python3 -B study/checkpoint.py 1000 "$label" finish "${label}a" "${label}b"
