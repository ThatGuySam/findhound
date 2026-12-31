#!/bin/bash
# Build the command line version as a small download for Homebrew:
#   native/cli.sh 0.1.0
# It runs on Apple silicon and Intel. It needs no Apple signing, because Homebrew
# doesn't mark a formula's files as downloads that macOS must check.
set -euo pipefail
version=${1:?Give a version, such as 0.1.0}
[[ $version =~ ^[0-9]+(\.[0-9]+){1,2}$ ]] || { echo "Versions look like 0.1.0" >&2; exit 2; }
cd "$(dirname "$0")/.."
umask 022
export MACOSX_DEPLOYMENT_TARGET=14.0
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"

name=$(python3 native/formula.py name)-cli-$version
folder=dist/$name
rm -rf "$folder" "$folder.tar.gz"
mkdir -p "$folder/bin"
built=()
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --locked --release --target "$target"
  built+=("target/$target/release/finder")
done
lipo -create "${built[@]}" -output "$folder/bin/finder"
codesign --force --sign - "$folder/bin/finder"
# The same folders as the packaged app, so the program finds its scripts.
native/scripts.sh "$folder/Resources/app"
tar -czf "$folder.tar.gz" -C dist "$name"
rm -r "$folder"
shasum -a 256 "$folder.tar.gz"
