#!/bin/bash
set -euo pipefail
# Name the apps to build, such as `./build-macos.sh Rune`. The default is all four.
wanted=" $(echo "${*:-Rune GPUI Blood Swift}" | tr '[:upper:]' '[:lower:]') "
cd "$(dirname "$0")"
umask 077
export CARGO_PROFILE_DEV_DEBUG=0
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
cargo build --locked --release --manifest-path ../Cargo.toml
# The settings page runs findhound-apps again later to list the apps on this Mac.
icons="$(cd .. && python3 -c "import store; print(store.ROOT)")/icons"
{ xcrun swiftc -O icons.swift -o ../target/release/findhound-apps && ../target/release/findhound-apps icons "$icons"; } > icons.log 2>&1 || { tail icons.log; exit 1; }
if [[ $wanted == *" blood "* && ! -x toolchain/toolchains/v0.0.28/blood ]]; then
 curl -fsSL https://blood-lang.org/install.sh | sh -s -- --root "$PWD/toolchain" --no-default --version 0.0.28 > blood.log 2>&1 || { tail blood.log; exit 1; }
fi
if [[ $wanted == *" blood "* && -x toolchain/toolchains/v0.0.28/blood ]]; then
 (cd blood && ../toolchain/toolchains/v0.0.28/blood pkg lock && ../toolchain/toolchains/v0.0.28/blood build findhound.main -o ../findhound-blood) > blood-build.log 2>&1 || { head -40 blood-build.log; exit 1; }
fi
for variant in rune gpui; do
 [[ $wanted == *" $variant "* ]] || continue
 cargo build --locked -j3 --manifest-path "$variant/Cargo.toml" > "$variant.log" 2>&1 || { tail -30 "$variant.log"; exit 1; }
done
if [[ $wanted == *" swift "* ]]; then
 swift build -c release --package-path swift > swift.log 2>&1 || { tail -30 swift.log; exit 1; }
fi
