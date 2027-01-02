#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="$PWD/target/study-profile"
export RUSTFLAGS="-C force-frame-pointers=yes -C debuginfo=1"
cargo build --release --locked --offline --features engine-study -j2
python3 -B study/residency.py "$1" "$2" --profile
python3 -B study/flame.py local/study/cpu-"$1"/*.prof
