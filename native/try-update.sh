#!/bin/bash
# Update from public 0.1.1 on a Mac whose network name changed, which saved every chat
# twice in that version. GitHub only: it renames the Mac and fills the home folder.
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true ]] || { echo "Run this on a throwaway Mac." >&2; exit 1; }
name=$(python3 native/formula.py name)
store="$HOME/Library/Application Support/Findhound/findhound.sqlite"
# The store also holds the full text of each chat, in a snapshot of its own.
saved() { sqlite3 "$store" "SELECT count(*), count(DISTINCT uid) FROM records WHERE snapshot='local:Claude Code'"; }
named() { sudo scutil --set HostName "$1"; echo "Named $(python3 -c 'import socket; print(socket.gethostname())')"; }
refresh() { "$name" refresh > /tmp/refresh 2>&1 || { cat /tmp/refresh; exit 1; }; echo "Saved and distinct after $1: $(saved)"; }

mkdir -p ~/.claude/projects/x
for n in $(seq 10 34); do
  echo "{\"type\":\"user\",\"cwd\":\"/tmp\",\"message\":{\"content\":\"Plan venue visit $n\"}}" > ~/.claude/projects/x/"111111$n-1111-4111-8111-111111111111.jsonl"
done
brew tap-new --no-git test/local
formula="$(brew --repository test/local)/Formula/$name.rb"
curl -fsSL -o "$formula" https://github.com/ThatGuySam/findhound/releases/download/findhound-0.1.1/findhound.rb
named desk.local
brew install "test/local/$name"
refresh "a first scan with 0.1.1"
[[ $(saved) == "25|25" ]]
named cafe-42.local
refresh "a new name with 0.1.1"
# Without this the rest proves nothing.
[[ $(saved) == "50|25" ]] || { echo "0.1.1 did not save them twice." >&2; exit 1; }

sed "s|https://github.com/.*/releases/download/[^/]*/|file://$PWD/dist/|" "dist/$name.rb" > "$formula"
brew upgrade "test/local/$name"
"$name" app 2>&1
[[ $("$name" --version) == "$name $(python3 native/formula.py version)" ]]
refresh "the update"
[[ $(saved) == "25|25" ]]
named hotel-7.local
refresh "another new name"
[[ $(saved) == "25|25" ]]
[[ $(sqlite3 "$store" "SELECT count(*) FROM lost") == 0 ]]
"$name" search "venue visit 17" > /tmp/found
grep -q "Plan venue visit 17" /tmp/found
pgrep -fl "^/Applications/Findhound.app/Contents/MacOS/Findhound"
echo "UPDATE WORKS"
