"""List what is open on this Mac right now, or go to an open Rex tab.

    live.py               print open items as JSON
    live.py go TARGET     show that Rex tab

Read-only apart from `go`. It uses Rex's own API and local files, so listing never
makes macOS ask for permission. Each item has the source and uid of its record in
the store, or source "Rex" for a tab that is not a known conversation.
"""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import json
import os
from pathlib import Path
import re
import sqlite3
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import locate
import sources

REX = Path(
    "Library/Application Support/com.superlogical.rex/RexServer/Versions/Current"
    "/Rex Server.app/Contents/MacOS/rex"
)
APP = "com.superlogical.rex"
UUID = r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}"
# The route the Claude app uses for its own sessions. Anthropic does not document it.
CLAUDE = "claude://claude.ai/epitaxy/"
# How each agent names its conversation on the command line.
ARGUMENT = {
    "claude": ("Claude Code", rf"(?:--resume|-r|--session-id)[ =]({UUID})"),
    "codex": ("Codex", rf"\bresume\b.*?({UUID})"),
    "agy": ("Antigravity", r"--conversation[ =]([\w-]{6,120})"),
    "opencode": ("OpenCode", r"(?:--session|-s)[ =]([\w-]{6,120})"),
}
SHELLS = {"", "zsh", "bash", "fish", "sh", "login"}


def rex(*args):
    done = subprocess.run(
        [str(Path.home() / REX), "--autostart=false", *args],
        capture_output=True,
        text=True,
        timeout=5,
    )
    if done.returncode:
        raise ValueError(done.stderr.strip() or "Rex did not answer.")
    return done.stdout


def api(method, **args):
    """Call a read-only Rex method. Nothing is open when Rex does not answer."""
    try:
        return json.loads(rex("api", "call", method, json.dumps(args)))
    except (OSError, ValueError, subprocess.SubprocessError):
        return {}


def read(path):
    try:
        value = json.loads(path.read_text())
        return value if isinstance(value, dict) else {}
    except (OSError, ValueError):
        return {}


def processes(pids):
    """Map each running process to its start time and command line."""
    if not pids:
        return {}
    text = subprocess.run(
        ["/bin/ps", "-ww", "-o", "pid=,lstart=,args=", "-p", ",".join(map(str, pids))],
        capture_output=True,
        text=True,
        env={**os.environ, "LC_ALL": "C"},
    ).stdout
    found = {}
    for line in text.splitlines():
        pid, *when, args = line.split(None, 6)
        found[int(pid)] = (time.mktime(time.strptime(" ".join(when))), args)
    return found


def rows(path, sql, values=()):
    try:
        with closing(locate.connect(path)) as db:
            return db.execute(sql, values).fetchall()
    except (OSError, sqlite3.Error):
        return []


def codex_started(when, cwd):
    """Find the conversation a Codex tab began, by its folder and start time.

    Codex does not say which conversation a process shows. Two candidates mean
    there is no safe answer, and then the tab stays a result of its own.
    """
    for path in sorted(
        locate.codex_home(Path.home()).glob("state_*.sqlite"),
        key=locate.number,
        reverse=True,
    ):
        found = rows(
            path,
            "SELECT id FROM threads WHERE cwd=? AND originator='codex-tui'"
            " AND source NOT LIKE '{%' AND created_at BETWEEN ? AND ?",
            (cwd, int(when) - 2, int(when) + 30),
        )
        if found:
            return found[0][0] if len(found) == 1 else ""
    return ""


def tabs():
    """Every tab on this Mac's Rex server, with the program in front."""
    with ThreadPoolExecutor(8) as pool:
        sessions = [s["session_id"] for s in api("session.list").get("sessions", [])]
        views = pool.map(lambda s: api("session.view", session_id=s), sessions)
        found = []
        for view in views:
            for window in view.get("windows", []):
                blocks = [b for x in window.get("layers", []) for b in x["blocks"]]
                first = window.get("focused_block_id")
                blocks.sort(key=lambda b: b["block_id"] != first)
                found += [(view, window, block) for block in blocks]
        ask = "com.superlogical.terminal.process"
        shown = pool.map(
            lambda t: (
                api(
                    ask,
                    session_id=t[0]["session_id"],
                    block_id=t[2]["block_id"],
                    args={},
                ).get("foreground")
                or {}
            ),
            found,
        )
        return [(*tab, front) for tab, front in zip(found, shown)]


def conversation(front, running):
    """Return the source and ID of the conversation a program is showing."""
    program = os.path.basename(front.get("argv0") or front.get("name") or "").lower()
    program = program.lstrip("-").removesuffix(".exe")
    if program not in ARGUMENT:
        return program, "", ""
    source, pattern = ARGUMENT[program]
    pid = front.get("pid")
    if program == "claude":
        # This record follows the tab when it moves on to another conversation.
        record = read(Path.home() / f".claude/sessions/{pid}.json")
        if record.get("sessionId"):
            return program, source, record["sessionId"]
    when, args = running.get(pid, (0, ""))
    if match := re.search(pattern, args):
        return program, source, match[1]
    if program == "codex" and when:
        return program, source, codex_started(when, front.get("cwd") or "")
    return program, source, ""


def rex_items():
    found = tabs()
    running = processes({t[3]["pid"] for t in found if t[3].get("pid")})
    items, windows = [], set()
    for view, window, block, front in found:
        program, source, uid = conversation(front, running)
        if not uid:
            # Split panes share a tab, so list such a tab once.
            if window["window_id"] in windows:
                continue
            source, uid = "Rex", window["window_id"]
        windows.add(window["window_id"])
        folder = os.path.basename((front.get("cwd") or "").rstrip("/"))
        label = window.get("label") or ""
        if re.fullmatch(r"(Window [0-9a-f]{8})?", label.strip()):
            label = " · ".join(
                x for x in ("" if program in SHELLS else program, folder) if x
            )
        items.append(
            {
                "source": source,
                "uid": uid,
                "title": label or "Rex tab",
                "text": " ".join(
                    x for x in ("Rex tab", program, front.get("cwd")) if x
                ),
                "tags": {"section": view.get("label") or "", "project": folder},
                "updated": int(time.time()),
                "links": {},
                "open": f"rex:{view['session_id']}/{window['window_id']}",
            }
        )
    return items


def app_items():
    """Conversations open in the Claude and Codex desktop apps."""
    home = Path.home()
    records = [read(p) for p in (home / ".claude/sessions").glob("*.json")]
    records = [
        r
        for r in records
        if r.get("entrypoint") == "claude-desktop" and r.get("sessionId")
    ]
    running = processes({r["pid"] for r in records})
    # The app's own ID for a session leads to it. The transcript's ID does not.
    found = [
        ("Claude Code", r["sessionId"], r.get("name"), CLAUDE + r["hostSessionId"])
        for r in records
        if "claude" in running.get(r["pid"], (0, ""))[1].lower()
        and re.fullmatch(rf"local_{UUID}", r.get("hostSessionId") or "")
    ]
    route = rows(
        locate.codex_home(home) / ".codex-global-state.sqlite",
        "SELECT value FROM settings WHERE key='desktop-last-route-v1'",
    )
    # Another account adds a second route, and then neither is certain.
    if len(route) == 1 and (match := re.search(rf"/local/({UUID})", str(route[0][0]))):
        # The route outlives the app, so check that the app is running.
        listing = subprocess.run(
            ["/bin/ps", "-axo", "comm="], capture_output=True, text=True
        ).stdout
        if re.search(r"/(ChatGPT|Codex)\.app/Contents/MacOS/", listing):
            found.append(("Codex", match[1], "", "codex-app"))
    return [
        {
            "source": source,
            "uid": uid,
            "title": title or "",
            "text": "",
            "updated": int(time.time()),
            "links": {},
            "open": target,
        }
        for source, uid, title, target in found
    ]


def last_words(items):
    """Note when the user last wrote in each open chat.

    The store is a few minutes behind, and the chats open now are the ones in use.
    """
    home = Path.home()
    logs = {}
    for folder in locate.claude_folders(home):
        for item in items:
            if item["source"] == "Claude Code" and re.fullmatch(UUID, item["uid"]):
                for path in folder.glob(f"*/{item['uid']}.jsonl"):
                    logs[item["uid"]] = path
    found = locate.codex_folders(locate.codex_home(home))
    databases = sorted(
        (p for f in found for p in f.glob("thread_history_*.sqlite")),
        key=locate.number,
        reverse=True,
    )
    for item in items:
        when = 0
        if path := logs.get(item["uid"]):
            when = sources.last_said(path)
        elif item["source"] == "Codex" and databases:
            found = rows(
                databases[0],
                "SELECT max(created_at_ms) FROM thread_items"
                " WHERE thread_id=? AND item_type='userMessage'",
                (item["uid"],),
            )
            when = locate.seconds(found[0][0]) if found else 0
        if when:
            item["said"] = when
    return items


def items():
    """Rex tabs come first, because Findhound can go straight to them."""
    return last_words(rex_items() + app_items())


def go(target):
    session, _, window = target.removeprefix("rex:").partition("/")
    view = api("session.view", session_id=session)
    if window not in {w["window_id"] for w in view.get("windows", [])}:
        raise LookupError("That Rex tab has closed.")
    subprocess.run(["/usr/bin/open", "-b", APP], check=True)
    # An iPhone or another Mac can be connected too. Move only the app on this one.
    clients = [
        c
        for c in api("client.list").get("clients", [])
        if c.get("info", {}).get("kind") == "app"
        and c["info"].get("platform") == "macos"
        and c.get("principal", {}).get("transport") == "unix"
        and c.get("connection_state") != "lost"
    ]
    if not clients:
        raise ValueError("Open the Rex app, then try again.")
    rex(
        *("-C", clients[0]["client_id"], "do", "session.select"),
        *(f"session_id={session}", f"window_id={window}"),
    )


if __name__ == "__main__":
    if sys.argv[1:2] == ["go"]:
        try:
            go(sys.argv[2])
        except (LookupError, ValueError, OSError, subprocess.SubprocessError) as err:
            sys.exit(str(err))
    else:
        print(json.dumps(items()))
