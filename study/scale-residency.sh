#!/usr/bin/env bash
set -euo pipefail
export STUDY_BINARY="${STUDY_BINARY:-$PWD/local/study/pilot-build/finder}"
digest="${STUDY_SHA256:-4dcd6b4550d7c1fc28bd20e8fb6d7d55fdde30f1dbb0cbab0c27fb5ca70460ce}"
printf "%s  %s\n" "$digest" "$STUDY_BINARY" | sha256sum -c -
python3 -B study/residency.py "$1" "$2" --combined
python3 -B study/check_residency.py "local/study/combined-$1" "$1" "$2"
