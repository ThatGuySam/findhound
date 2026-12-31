#!/bin/bash
# Does a permission survive an update? Compare three ways of signing without Apple.
set -uo pipefail
cd "$(dirname "$0")"
work=$(mktemp -d); db="$HOME/Library/Application Support/com.apple.TCC/TCC.db"
xcrun swiftc probe.swift -o "$work/probe"
csrutil status; ls -la "$(dirname "$db")"; sudo ls -la "$(dirname "$db")"
sqlite3 "$db" "select count(*) from access" || echo "cannot read the permission database"

keychain=$work/trial.keychain-db
openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -subj "/CN=Findhound trial" \
  -addext "keyUsage=critical,digitalSignature" -addext "extendedKeyUsage=critical,codeSigning" \
  -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
openssl pkcs12 -export -legacy -inkey "$work/key.pem" -in "$work/cert.pem" -out "$work/id.p12" -passout pass:trial 2>/dev/null ||
  openssl pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" -out "$work/id.p12" -passout pass:trial
security create-keychain -p trial "$keychain"; security unlock-keychain -p trial "$keychain"
security import "$work/id.p12" -k "$keychain" -P trial -T /usr/bin/codesign
security set-key-partition-list -S apple-tool:,apple: -s -k trial "$keychain" >/dev/null
security list-keychains -d user -s "$keychain" "$HOME/Library/Keychains/login.keychain-db"
hash=$(openssl x509 -in "$work/cert.pem" -noout -fingerprint -sha1 | cut -d= -f2 | tr -d :)

make() { # kind version folder
  local id=lc.sam.trial.$1 app=$3/Trial.app
  mkdir -p "$app/Contents/MacOS"; cp "$work/probe" "$app/Contents/MacOS/probe"
  cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>$id</string><key>CFBundleExecutable</key><string>probe</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>$2</string><key>NSAppleEventsUsageDescription</key><string>Trial</string></dict></plist>
P
  case $1 in
    adhoc) codesign -f -s - "$app";;
    fixed) codesign -f -s - --requirements "=designated => identifier \"$id\"" "$app";;
    own) codesign -f -s "$hash" --keychain "$keychain" "$app";;
  esac
}
ask() { rm -f "$work/answer"; open -W -n "$1/Trial.app" --args "$work/answer"; cat "$work/answer" 2>/dev/null || echo "no answer"; }
for kind in adhoc fixed own; do
  echo "== $kind"; a=$work/$kind/1; b=$work/$kind/2
  make $kind 1 "$a"; make $kind 2 "$b"
  requirement=$(codesign -d -r- "$a/Trial.app" 2>/dev/null | sed 's/^# //; s/^designated => //')
  echo "requirement: $requirement"
  codesign --verify -R="$requirement" "$b/Trial.app" && echo "update matches" || echo "update does not match"
  echo "before: $(ask "$a")"
  csreq -r="$requirement" -b "$work/req.bin"
  hex=$(xxd -p "$work/req.bin" | tr -d '\n')
  sqlite3 "$db" "insert or replace into access (service,client,client_type,auth_value,auth_reason,auth_version,csreq,indirect_object_identifier_type,indirect_object_identifier,flags) values ('kTCCServiceAppleEvents','lc.sam.trial.$kind',0,2,3,1,X'$hex',0,'com.apple.finder',0)"
  killall tccd 2>/dev/null; sleep 2
  echo "allowed, version 1: $(ask "$a")"
  killall tccd 2>/dev/null; sleep 2
  echo "after update, version 2: $(ask "$b")"
  # Control: a permission given to other code must not count for this app.
  csreq -r="identifier \"nobody.else\" and anchor apple" -b "$work/req.bin"
  hex=$(xxd -p "$work/req.bin" | tr -d '\n')
  sqlite3 "$db" "update access set csreq=X'$hex' where client='lc.sam.trial.$kind'"
  killall tccd 2>/dev/null; sleep 2
  echo "control, permission of other code: $(ask "$b")"
done
echo "0 is allowed, -1744 would ask again, -1743 is denied, -600 is Finder not running"
security delete-keychain "$keychain"
