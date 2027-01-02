#!/usr/bin/env bash
# Compile committed engines with identical, study-only instrumentation.
set -euo pipefail
[[ $1 =~ ^[[:alnum:]]+$ ]]
out="$PWD/local/study/$1"
mkdir "$out"
export PATH="$HOME/.cargo/bin:/usr/bin:/bin"
export FINDHOUND_CHECKOUT="$PWD"
scratch=$(mktemp -d "$TMPDIR/verified.XXXXXXXX")
export CARGO_TARGET_DIR="$scratch/target"
printf 'variant,commit,binary_sha256\n' >"$out/builds.csv"
sha256sum study/verified.patch >"$out/patch.sha256"
rustc -Vv >"$out/compiler.txt"
shift
for pair; do
    name=${pair%%=*}
    [[ $name =~ ^[[:alnum:]]+$ ]]
    rev=$(git rev-parse --verify --end-of-options "${pair#*=}^{commit}")
    work="$scratch/$name"
    mkdir "$work"
    git archive "$rev" -- Cargo.toml Cargo.lock src completions native/icons.swift | tar -xf - -C "$work"
    patch -d "$work" -p1 --batch --fuzz=0 <study/verified.patch
    cargo build --manifest-path "$work/Cargo.toml" --locked --offline --release --features engine-study -j2
    cp "$CARGO_TARGET_DIR/release/finder" "$out/$name"
    printf '%s,%s,%s\n' "$name" "$rev" "$(sha256sum "$out/$name" | cut -d' ' -f1)" >>"$out/builds.csv"
done
