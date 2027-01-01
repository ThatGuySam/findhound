#!/bin/bash
# Install beside older copies, as on a Mac that built Findhound before. GitHub only:
# it fills the home folder. The older copy is built from 0.1.0 as its README said.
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
mkdir -p ~/.local/bin "$data/Recall/local"
git clone -q --depth 1 --branch findhound-0.1.0 https://github.com/ThatGuySam/findhound.git ~/findhound
(cd ~/findhound && cargo build -q --locked --release)
ln -s ~/findhound/target/release/finder ~/.local/bin/"$name"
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
"$new" app 2>&1 | tee /tmp/app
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
# It names the copy that the shell runs instead, and its advice works.
old=~/.local/bin/"$name"
grep -F "your terminal runs another copy: $old" /tmp/app
grep -F "mv '$old' '$old-dev'" /tmp/app
mv "$old" "$old-dev"
"$new" app 2>&1 | grep "brew link $name"
# Homebrew says itself that the file by hand needs this.
brew link "$name" 2>&1 | tee /tmp/link || true
grep -q -- "--overwrite" /tmp/link
brew link --overwrite "$name"
hash -r
[[ $(command -v "$name") == "$here/bin/$name" ]]
"$name" --version
"$name" app 2>&1 | tee /tmp/app
if grep "another copy\|can't find" /tmp/app; then exit 1; fi
