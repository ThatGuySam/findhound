#!/bin/bash
# Use the installed app as a person would, on a clean test Mac only: it deletes the
# index. It fails if the app quits. The log holds pictures, as IMAGE lines.
set -uo pipefail
[[ -n ${GITHUB_ACTIONS:-} ]] || { echo "Only for GitHub's Macs" >&2; exit 2; }
failed=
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
crash() {
  sleep 8
  for f in ~/Library/Logs/DiagnosticReports/Findhound*.ips; do
    [[ -e $f ]] || continue
    python3 - "$f" <<'P'
import json,sys
head,body=open(sys.argv[1]).read().split("\n",1); d=json.loads(body)
print("CRASH",d.get("exception"),d.get("termination"),d.get("asi"),d.get("ktriageinfo"))
im=d["usedImages"]
for t in d["threads"]:
    if t.get("triggered"):
        print("queue",t.get("queue"))
        for x in t["frames"][:40]: print("  ",im[x["imageIndex"]].get("name"),x.get("symbol"),x.get("symbolLocation"),x.get("sourceFile"),x.get("sourceLine"))
P
    rm "$f"
  done
  pgrep -fl "MacOS/Findhound" || { echo "NOT running after: $1"; failed=1; }
}
pkill -f Findhound.app; sleep 1
rm -rf "$HOME/Library/Application Support/Findhound"
APP=${APP:-/Applications/Findhound.app}
open "$APP"; sleep 15; crash "first launch"
osascript -e 'tell application "System Events" to name of first process whose frontmost is true'
open -a "$APP"; crash "open again"
pkill -f Findhound.app; sleep 1; open --stderr /tmp/err "$APP"; sleep 5
type 'keystroke "v"'; crash "one letter"; cat /tmp/err
open -a "$APP"; sleep 2
type 'keystroke "venue visit"'; sleep 3; shot search; crash "typing"
type 'key code 36'; sleep 6; shot opened; crash "return"
sleep 15; shot opened-later
osascript -e 'tell application "System Events" to tell process "UserNotificationCenter" to click button "Allow" of window 1' || true
sleep 6; shot allowed
cat /tmp/claude-ran
pkill -f Findhound.app; sleep 1; open "$APP"; sleep 5; shot second
type 'keystroke "," using command down'; sleep 5; shot settings
pgrep -fl Findhound
[[ -z $failed ]]
