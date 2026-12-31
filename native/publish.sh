#!/bin/bash
# Make a tested draft release public, for people without access to this repository:
#   native/publish.sh 0.1.0          publish the disk image and the Homebrew cask
#   native/publish.sh --check 0.1.0  only check the draft and print the cask
# Uses your GitHub CLI sign-in, so no extra secret is stored anywhere.
set -euo pipefail
SOURCE=ThatGuySam/sams-thread-search
TAP=ThatGuySam/homebrew-tap

check=
if [[ ${1:-} == --check ]]; then check=1; shift; fi
version=${1:?Give a version, such as 0.1.0}
cd "$(dirname "$0")/.."
eval "$(grep -E '^(NAME|ID)=' native/package.sh)"
token=$(python3 native/cask.py token "$NAME")
file=$token-$version-arm64.dmg
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

gh release download "v$version" --repo "$SOURCE" --pattern "$file" --dir "$work"
xcrun stapler validate "$work/$file"
spctl --assess --type open --context context:primary-signature --verbose "$work/$file"
sha=$(shasum -a 256 "$work/$file" | cut -d ' ' -f 1)
python3 native/cask.py "$TAP" "$NAME" "$ID" "$version" "$sha" > "$work/cask.rb"
if [[ $check ]]; then
  cat "$work/cask.rb"
  exit 0
fi

# Fixed notes, because generated ones would list this repository's changes.
gh release create "$token-$version" "$work/$file" --repo "$TAP" --title "$NAME $version" \
  --notes "Install with: brew install --cask $(echo "${TAP/homebrew-/}" | tr '[:upper:]' '[:lower:]')/$token"
path=repos/$TAP/contents/Casks/$token.rb
old=$(gh api "$path" --jq .sha 2>/dev/null) || old=
gh api -X PUT "$path" -f message="chore(cask): update $NAME to $version" \
  -f content="$(base64 < "$work/cask.rb" | tr -d '\n')" ${old:+-f sha="$old"} --jq .commit.html_url
gh release edit "v$version" --repo "$SOURCE" --draft=false
