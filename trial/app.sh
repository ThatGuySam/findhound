#!/bin/bash
# Install the app and its command from one formula, then open it as a person would.
set -uo pipefail
cd "$(dirname "$0")/.."
out=$PWD/trial/out; mkdir -p "$out" trial/web
sw_vers; brew --version; spctl --status; csrutil status; mdutil -s /
pack() { # version
  rm -rf trial/stage; mkdir -p "trial/stage/findhound-$1"
  ditto dist/image/Findhound.app "trial/stage/findhound-$1/Findhound.app"
  if [[ $1 != 0.1.0 ]]; then
    plutil -replace CFBundleShortVersionString -string "$1" "trial/stage/findhound-$1/Findhound.app/Contents/Info.plist"
    codesign -f -s - --entitlements native/entitlements.plist "trial/stage/findhound-$1/Findhound.app"
  fi
  tar --no-xattrs --no-mac-metadata -czf "trial/web/findhound-$1.tar.gz" -C trial/stage "findhound-$1"
}
pack 0.1.0; pack 0.1.1; ls -lh trial/web
python3 -m http.server 8123 -d trial/web >/dev/null 2>&1 & server=$!
trap 'kill $server' EXIT
brew tap-new --no-git test/local >/dev/null; tap=$(brew --repository test/local)
write() {
  cat > "$tap/Formula/findhound.rb" <<R
class Findhound < Formula
  desc "Search AI conversations from every app and jump back into them"
  homepage "https://github.com/ThatGuySam/homebrew-tap"
  url "http://localhost:8123/findhound-$1.tar.gz"
  sha256 "$(shasum -a 256 "trial/web/findhound-$1.tar.gz" | cut -d' ' -f1)"
  depends_on arch: :arm64
  depends_on :macos
  def install
    prefix.install "Findhound.app"
    bin.install_symlink prefix/"Findhound.app/Contents/MacOS/finder" => "findhound"
  end
  def post_install
    ln_sf opt_prefix/"Findhound.app", "/Applications/FromHomebrew.app"
  rescue => e
    opoo "Applications refused: #{e.class}"
  end
  test do
    system bin/"findhound", "--version"
  end
end
R
}
shot() { screencapture -x "$out/$1.png"; }
state() { sleep "${2:-8}"; if pgrep -fl "Findhound.app/Contents/MacOS/Findhound"; then echo "$1: running"; else echo "$1: NOT running"; fi; shot "$1"; }
quit() { pkill -f "Findhound.app/Contents/MacOS/Findhound"; sleep 2; }

echo "== install"; write 0.1.0
time brew install test/local/findhound; ls -l /Applications/FromHomebrew.app
app=$(brew --prefix)/opt/findhound/Findhound.app
echo "== marks and signature"
xattr -lr "$(realpath "$app")" | cut -d: -f1,2 | sort | uniq -c | sort -rn | head -5
xattr -r "$(realpath "$app")" | grep -c quarantine
codesign --verify --deep --strict -v "$app"; spctl --assess --type execute -vv "$app"
findhound --version
echo "== open from Homebrew's folder"; open "$app"; state opt; quit
echo "== link in Applications"; ln -s "$app" /Applications/Findhound.app
open -a Findhound; state link; quit
sleep 20; echo "search finds:"; mdfind "kMDItemFSName == 'Findhound.app'"; mdls -name kMDItemContentType /Applications/Findhound.app
rm /Applications/Findhound.app
echo "== copy in Applications"; ditto "$app" /Applications/Findhound.app
xattr -r /Applications/Findhound.app | sort | uniq -c | head -3
open /Applications/Findhound.app; state copy; quit
sleep 20; echo "search finds:"; mdfind "kMDItemFSName == 'Findhound.app'"
/Applications/Findhound.app/Contents/MacOS/finder --version
rm -rf /Applications/Findhound.app
echo "== control: the same app marked as a browser download"
ditto "$app" "$HOME/Downloads/Findhound.app"
xattr -rw com.apple.quarantine "0083;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$HOME/Downloads/Findhound.app"
open "$HOME/Downloads/Findhound.app" & sleep 1; state quarantined 10; quit; rm -rf "$HOME/Downloads/Findhound.app"
echo "== upgrade while open"; open "$app"; sleep 6; write 0.1.1
HOMEBREW_NO_AUTO_UPDATE=1 brew upgrade test/local/findhound
state upgraded-while-open; quit
defaults read "$app/Contents/Info" CFBundleShortVersionString
codesign --verify --deep --strict -v "$app"; open "$app"; state after-upgrade; quit
