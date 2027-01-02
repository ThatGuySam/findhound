#!/usr/bin/env bash
set -euo pipefail
[[ $2 =~ ^[a-zA-Z0-9]+$ ]]
export STUDY_PROFILE=1 RUSTFLAGS="-C force-frame-pointers=yes" CARGO_PROFILE_RELEASE_DEBUG=1
export CARGO_TARGET_DIR="$PWD/target/study-trace-profile"
bash study/baseline.sh "$1" "$2" "$3"
python3 -B study/flame.py local/study/"$2"/*.prof
