#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="$PWD/target/study-profile"
export RUSTFLAGS="-C force-frame-pointers=yes -C debuginfo=1"
cargo build --release --locked --offline --features engine-study -j2
deps="$CARGO_TARGET_DIR/release/deps"
libs=("$deps"/librusqlite-*.rlib)
[[ ${#libs[@]} == 1 ]]
rustc --edition 2021 study/sql_counters.rs -L "dependency=$deps" --extern "rusqlite=${libs[0]}" -o "$CARGO_TARGET_DIR/sql_counters"
python3 -B study/residency.py "$1" "$2" --profile
python3 -B study/flame.py local/study/cpu-"$1"/*.prof
