#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
blood="${BLOOD:-$HOME/.blood/toolchains/v0.0.19/blood}"
llvm="${STUDY_LLVM:-$PWD/../findhound-blood/.toolchain/llvm/usr}"
if ! command -v clang >/dev/null && [[ -x "$llvm/bin/clang" ]]; then
    export PATH="$llvm/bin:$PATH" LD_LIBRARY_PATH="$llvm/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    export BLOOD_CC="$llvm/bin/clang"
fi
clang --version
root="$PWD"
out="$root/local/study/boundary"
mkdir -p "$out"
tmp=$(mktemp -d "$TMPDIR/findhound-abi.XXXXXXXX")
cp study/boundary/{probe.blood,host.rs} "$tmp/"
git rev-parse HEAD
cd "$tmp"
"$blood" --version
rustc --version
printf '%s\n' 'Package { name: "probe", ffi: Ffi { symbols: ["study_probe"] } }' > package.blood
"$blood" pkg lock
time "$blood" build probe --release --emit staticlib --emit-header probe.h -o libprobe.a
cp probe.h "$out/"
grep -E 'study_probe|blood_(thread_enter|thread_leave|last_trap_code)' probe.h
python3 - <<'PY'
import re
header = ' '.join(open('probe.h').read().split())
for name, ret, args in [
    ('study_probe', 'uint32_t', r'const uint8_t\s*\*\s*\w*\s*,\s*(?:size_t|uintptr_t|uint64_t)\s*\w*'),
    ('blood_thread_enter', '(?:int|int32_t)', '(?:void)?'),
    ('blood_thread_leave', 'void', '(?:void)?'),
    ('blood_last_trap_code', '(?:int|int32_t)', '(?:void)?'),
]:
    if not re.search(rf"\b{ret}\s+{name}\s*\(\s*{args}\s*\)", header):
        raise ValueError("Inspect generated declaration for " + name)
PY
time rustc --edition 2021 -C opt-level=3 host.rs -L . -l static=probe -o host
wc -c libprobe.a host
./host > "$out/calls.csv"
