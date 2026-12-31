#!/bin/bash
# Use the installed app as a person would, with pictures in the log. Temporary.
set -uo pipefail
shot() {
  screencapture -x "/tmp/$1.png"; sips -Z 1100 -s format jpeg -s formatOptions 55 "/tmp/$1.png" --out "/tmp/$1.jpg" >/dev/null
  echo "IMAGE $1 $(base64 -i "/tmp/$1.jpg" | tr -d '\n')"
}
type() { osascript -e "tell application \"System Events\" to $1"; }
printf '#!/bin/bash\necho "fake claude $*" | tee /tmp/claude-ran\nsleep 60\n' > /tmp/claude; chmod +x /tmp/claude
sudo cp /tmp/claude /usr/local/bin/claude || { sudo mkdir -p /usr/local/bin; sudo cp /tmp/claude /usr/local/bin/claude; }
mkdir -p ~/.claude/projects/y ~/Code/demo
echo '{"type":"user","cwd":"/tmp","message":{"content":"Compare calendar imports"}}' > ~/.claude/projects/y/22222222-2222-4222-8222-222222222222.jsonl
echo "# Venue notes" > ~/Code/demo/venue.md
pkill -f Findhound.app; sleep 1
# As new: nothing drawn or read yet.
rm -rf "$HOME/Library/Application Support/Findhound"
findhound app; sleep 4; shot first
sleep 20; shot first-later
osascript -e 'tell application "System Events" to name of first process whose frontmost is true'
open -a Findhound; sleep 1
type 'keystroke "venue visit"'; sleep 3; shot search
type 'key code 36'; sleep 6; shot opened
sleep 15; shot opened-later
osascript -e 'tell application "System Events" to tell process "UserNotificationCenter" to click button "Allow" of window 1' || true
sleep 6; shot allowed
cat /tmp/claude-ran
pkill -f Findhound.app; sleep 1; findhound app; sleep 5; shot second
type 'keystroke "," using command down'; sleep 5; shot settings
pgrep -fl Findhound
