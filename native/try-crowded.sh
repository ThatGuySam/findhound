#!/bin/bash
# Install beside older copies, as on a Mac that built Findhound before. GitHub only:
# it fills the home folder. The public 0.1.0 plays the older copy.
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true ]] || { echo "Run this on a throwaway Mac." >&2; exit 1; }
name=$(python3 native/formula.py name)
data="$HOME/Library/Application Support"
here=$(brew --prefix)
talk() {
  mkdir -p ~/.claude/projects/x
  echo "{\"type\":\"user\",\"cwd\":\"/tmp\",\"message\":{\"content\":\"$2\"}}" > ~/.claude/projects/x/"$1$1$1$1$1$1$1$1-1111-4111-8111-111111111111.jsonl"
}
sums() { find "$data/Recall" -type f -exec shasum {} + | sort; }

# An older command that comes first in the shell, with its data under the old name.
mkdir -p /tmp/old ~/.local/bin "$data/Recall/local"
curl -fsSL "https://github.com/ThatGuySam/findhound/releases/download/findhound-0.1.0/findhound-0.1.0.tar.gz" | tar -xz -C /tmp/old
ln -s "$(echo /tmp/old/*/Findhound.app)/Contents/MacOS/finder" ~/.local/bin/"$name"
echo 'export PATH="$HOME/.local/bin:$PATH"' | tee -a ~/.zprofile ~/.zshrc ~/.bash_profile > /dev/null
export PATH="$HOME/.local/bin:$PATH"
talk 1 "Only the older copy knows this"
"$name" refresh
rm ~/.claude/projects/x/1*.jsonl
talk 2 "Plan the venue visit"
before=$(sums)
[[ -n $before ]] || { echo "The older copy did not use the old folder." >&2; exit 1; }

# A file that Homebrew didn't make stops it from linking the command.
mkdir -p "$here/share/zsh/site-functions"
echo "# made by hand" > "$here/share/zsh/site-functions/_$name"

brew tap-new --no-git test/local
tap=$(brew --repository test/local)
sed "s|https://github.com/.*/releases/download/[^/]*/|file://$PWD/dist/|" "dist/$name.rb" > "$tap/Formula/$name.rb"
code=0
brew install "test/local/$name" > /tmp/install 2>&1 || code=$?
cat /tmp/install
echo "INSTALL ended with $code"
# What the install says has to work anyway.
new="$here/opt/$name/bin/$name"
grep -qF "$new app" /tmp/install
"$new" app | tee /tmp/app
sleep 8
pgrep -fl "^/Applications/Findhound.app/Contents/MacOS/Findhound"
"$new" refresh
"$new" search venue | tee /tmp/found
grep -q "Plan the venue visit" /tmp/found
if "$new" search "older copy" | grep "Only the older copy"; then
  echo "It read the older copy's data." >&2; exit 1
fi
ls "$data/Findhound"
[[ $(sums) == "$before" ]] || { echo "It changed the older copy's data." >&2; exit 1; }
# It names the copy that the shell runs instead.
grep -F ".local/bin/$name" /tmp/app
# Homebrew's own way out, then the older copy goes.
brew link --overwrite "$name"
rm ~/.local/bin/"$name"
hash -r
[[ $(command -v "$name") == "$here/bin/$name" ]]
"$name" --version
"$name" app | tee /tmp/app
if grep -F ".local/bin" /tmp/app; then exit 1; fi
