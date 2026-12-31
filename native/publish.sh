#!/bin/bash
# Publish a tested disk image and its Homebrew cask. It takes the one package.sh
# left in dist/, or else the draft release that the workflow made:
#   native/publish.sh 0.1.0          publish the disk image and the Homebrew cask
#   native/publish.sh --check 0.1.0  only check the draft and print the cask
# Uses your GitHub CLI sign-in, so no extra secret is stored anywhere.
set -euo pipefail
SOURCE=ThatGuySam/findhound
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

draft=
if [[ -e dist/$file ]]; then
  cp "dist/$file" "$work"
else
  draft=1
  gh release download "v$version" --repo "$SOURCE" --pattern "$file" --dir "$work"
fi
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
gh repo clone "$TAP" "$work/tap" -- --quiet --depth 1
cp "$work/cask.rb" "$work/tap/Casks/$token.rb"
(
  cd "$work/tap"
  git add Casks
  # The app brings the command, so it replaces the command line version. Homebrew
  # switches people over at their next update. In one commit, so that no update
  # finds the formula gone and nothing to move to.
  if [[ -e Formula/$token.rb ]]; then
    git rm --quiet "Formula/$token.rb"
    python3 - "$token" <<'PY'
import json, pathlib, sys
file = pathlib.Path("tap_migrations.json")
moved = json.loads(file.read_text()) if file.exists() else {}
moved[sys.argv[1]] = sys.argv[1]
file.write_text(json.dumps(moved, indent=2) + "\n")
PY
    git add tap_migrations.json
  fi
  git commit --quiet -m "chore(cask): update $NAME to $version"
  git push --quiet
)
if [[ $draft ]]; then gh release edit "v$version" --repo "$SOURCE" --draft=false; fi
