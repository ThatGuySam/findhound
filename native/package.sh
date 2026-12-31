#!/bin/bash
# Build one app that needs nothing else installed, as a disk image for a release:
#   native/package.sh 0.1.0
# It includes the Rune interface, the finder, the helper scripts and Python.
#
# SIGN_IDENTITY  A "Developer ID Application" identity. Without one the app is
#                signed for local use only and macOS warns people who download it.
# NOTARY_KEY, NOTARY_KEY_ID, NOTARY_ISSUER
#                App Store Connect API key (path to the .p8 file, ID, issuer).
#                With all three, Apple notarizes the disk image.
set -euo pipefail

# To rename the app, change these three.
NAME=Recall
ID=lc.sam.recall
MIN_MACOS=14.0
PYTHON=3.13

version=${1:?Give a version, such as 0.1.0}
[[ $version =~ ^[0-9]+(\.[0-9]+){1,2}$ ]] || { echo "Versions look like 0.1.0" >&2; exit 2; }
[[ $(uname -sm) == "Darwin arm64" ]] || { echo "Build on an Apple silicon Mac" >&2; exit 1; }
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
umask 022
export MACOSX_DEPLOYMENT_TARGET=$MIN_MACOS RECALL_NAME=$NAME
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"

dist=$root/dist
rm -rf "$dist"
app=$dist/image/$NAME.app
contents=$app/Contents
mkdir -p "$contents/MacOS" "$contents/Resources/app/native/icons"

cargo build --locked --release
cargo build --locked --release --manifest-path native/rune/Cargo.toml
install -m 755 target/release/finder "$contents/MacOS/finder"
install -m 755 native/rune/target/release/recall-rune "$contents/MacOS/$NAME"
# Icons come from each person's own apps, so the packaged app draws them itself.
xcrun swiftc -O -target "arm64-apple-macosx$MIN_MACOS" native/icons.swift -o "$contents/MacOS/recall-apps"

resources=$contents/Resources
# Tracked files only, without tests and development tools.
git ls-files -z -- '*.py' refresh peer index.html native/icons |
  grep -zvE '(^|/)(test_[^/]*|parity|record|cask|formula|traces|vectors)\.py$' |
  while IFS= read -r -d '' file; do
    mkdir -p "$resources/app/$(dirname "$file")"
    cp -p "$file" "$resources/app/$file"
  done

uv python install --install-dir "$dist/python" --no-bin "$PYTHON"
cp -R "$(echo "$dist"/python/cpython-"$PYTHON".*)" "$resources/python"
(
  cd "$resources/python"
  rm -rf include share lib/pkgconfig lib/tcl* lib/tk* lib/itcl* lib/thread* lib/libtcl* lib/libtk*
  # Python is linked into bin/python3, so nothing here loads the shared copy.
  rm -f lib/libpython*.dylib
  cd "lib/python$PYTHON"
  rm -rf test idlelib tkinter turtledemo ensurepip lib2to3 site-packages config-* lib-dynload/_tkinter*
  # Only python3 is used. The rest are scripts with fixed paths.
  cd ../../bin
  find . -type f ! -name "python$PYTHON" -delete
  find . -type l ! -name python3 -delete
)
python=$resources/python/bin/python3
# Compile now, because nothing may be written into the app once it is signed.
find "$resources" -name __pycache__ -prune -exec rm -rf {} +
# Set first, or the modules compileall itself imports would be cached with the
# build folder's path and then skipped.
export PYTHONDONTWRITEBYTECODE=1
"$python" -m compileall -q --invalidation-mode unchecked-hash \
  -s "$resources" "$resources/python/lib/python$PYTHON" "$resources/app"
"$python" -c 'import sqlite3, ssl, plistlib, zipfile, fcntl, hashlib'

cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>$NAME</string>
<key>CFBundleDisplayName</key><string>$NAME</string>
<key>CFBundleIdentifier</key><string>$ID</string>
<key>CFBundleExecutable</key><string>$NAME</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>$MIN_MACOS</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSAppleEventsUsageDescription</key><string>$NAME opens conversations in your terminal.</string>
</dict></plist>
PLIST
plutil -lint "$contents/Info.plist"

identity=${SIGN_IDENTITY:--}
options=(--force --sign "$identity")
if [[ $identity != - ]]; then
  options+=(--timestamp --options runtime)
fi
# Sign from the inside out. Apple checks every binary, wherever it is.
find "$resources" -type f \( -name '*.so' -o -name '*.dylib' -o -path '*/bin/python*' \) -print0 |
  xargs -0 codesign "${options[@]}" --entitlements native/entitlements.plist
for tool in finder recall-apps; do
  codesign "${options[@]}" --identifier "$ID.${tool#recall-}" --entitlements native/entitlements.plist "$contents/MacOS/$tool"
done
codesign "${options[@]}" --entitlements native/entitlements.plist "$app"
codesign --verify --deep --strict "$app"

image=$dist/$(python3 native/cask.py token "$NAME")-$version-arm64.dmg
ln -s /Applications "$dist/image/Applications"
hdiutil create -quiet -volname "$NAME" -srcfolder "$dist/image" -format UDZO -fs HFS+ "$image"
if [[ $identity != - ]]; then
  codesign --force --timestamp --sign "$identity" "$image"
fi
if [[ $identity != - && -n ${NOTARY_KEY:-} && -n ${NOTARY_KEY_ID:-} && -n ${NOTARY_ISSUER:-} ]]; then
  xcrun notarytool submit "$image" --wait --timeout 1h \
    --key "$NOTARY_KEY" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER"
  xcrun stapler staple "$image"
  spctl --assess --type open --context context:primary-signature --verbose "$image"
else
  echo "Not notarized. macOS will block it on other Macs until the person allows it."
fi
(cd "$dist" && shasum -a 256 "$(basename "$image")")
