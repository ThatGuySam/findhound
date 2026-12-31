"""Replay searches followed by a thread read. No raw calls or queries in reports."""

from locate import connect
from sources import DB
import store
import json
import re
import shlex
import collections

db = connect(max(DB.glob("thread_history_*.sqlite")))
last = {}
pairs = set()
counts = collections.Counter()
for thread, raw in db.execute("""SELECT thread_id, item_json FROM thread_items
        WHERE item_type='commandExecution' AND instr(item_json, 'threads.ts') > 0
        ORDER BY rowid"""):
    command = json.loads(raw).get("command") or ""
    if not isinstance(command, str) or len(command) > 2200:
        continue
    for m in re.finditer(r'threads\.ts["\x27]?\s+(search|read)\s+([^;|&\n]+)', command):
        try:
            args = shlex.split(m[2].strip("'"))
        except ValueError:
            args = m[2].split()
        counts[m[1]] += 1
        if m[1] == "search":
            words = []
            for arg in args:
                if arg.startswith("-"):
                    break
                words.append(arg)
            last[thread] = " ".join(words)
        elif last.get(thread):
            uid = re.search(r"(?:codex|claude):([0-9a-f-]{36})", m[2])
            if uid and uid[1] != thread and len(last[thread]) < 160:
                pairs.add((last[thread], uid[1]))
with (store.ROOT / "pairs").open("w") as f:
    for query, uid in sorted(pairs):
        print(json.dumps([query, uid]), file=f)
print(dict(counts), "paired", len(pairs))
