#!/bin/bash
# Build the command line version as a small download for Homebrew:
#   native/cli.sh
# The version comes from Cargo.toml, which `recall --version` prints too.
# It runs on Apple silicon and Intel. It needs no Apple signing, because Homebrew
# doesn't mark a formula's files as downloads that macOS must check.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(python3 native/formula.py version)
umask 022
export MACOSX_DEPLOYMENT_TARGET=14.0
# Error messages hold build paths. Keep this computer's user name out of them.
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"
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
if grep -aqF "$HOME/" "$folder/bin/finder"; then
  echo "The program holds your home folder's path. Build in a checkout outside it, such as /tmp." >&2
  exit 1
fi
# The same folders as the packaged app, so the program finds its scripts.
native/scripts.sh "$folder/Resources/app"
# An archive lists the owner of each file, so leave this computer's user out of it.
tar --no-xattrs --no-mac-metadata --uid 0 --gid 0 --uname root --gname wheel \
  -czf "$folder.tar.gz" -C dist "$name"
rm -r "$folder"
shasum -a 256 "$folder.tar.gz"
