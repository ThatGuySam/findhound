#!/bin/bash
# Copy the helper scripts that an installed Findhound needs into a new folder.
# Tracked files only, without tests and development tools.
set -euo pipefail
to=$(mkdir -p "$1" && cd "$1" && pwd)
cd "$(dirname "$0")/.."
git ls-files -z -- '*.py' refresh peer index.html native/icons |
  grep -zvE '(^|/)(test_[^/]*|parity|record|cask|formula|traces|vectors)\.py$' |
  while IFS= read -r -d '' file; do
    mkdir -p "$to/$(dirname "$file")"
    cp -p "$file" "$to/$file"
  done
