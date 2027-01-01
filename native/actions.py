"""Mac launch adapter. Only an explicit native action reaches this process."""

from contextlib import closing
import fcntl
import json
import os
from pathlib import Path
import re
import shlex
import sqlite3
import subprocess
import sys
import tempfile
from urllib.parse import unquote, urlsplit

APP = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(APP))
import locate

try:
    from native import live
except ImportError:  # Run as a script, the folder on the path is this one.
    import live

# The finder binary passes the shared data folder. See home() in store.py.
ROOT = Path(os.environ.get("RECALL_HOME") or APP / "local")
PREFS = ROOT / "preferences.json"
# Terminals that can run a command when asked from outside, with their bundle IDs.
# Keep in step with icons.swift.
TERMINALS = {
    "Rex": "com.superlogical.rex",
    "Ghostty": "com.mitchellh.ghostty",
    "iTerm": "com.googlecode.iterm2",
    "Warp": "dev.warp.Warp-Stable",
    "WezTerm": "com.github.wez.wezterm",
    "kitty": "net.kovidgoyal.kitty",
    "Alacritty": "org.alacritty",
    "Rio": "com.raphaelamorim.rio",
    "Terminal": "com.apple.Terminal",
}
# What goes before the command. All of them take the command as separate words.
ARGUMENTS = {
    "Ghostty": ["-e"],
    "WezTerm": ["start", "--"],
    "kitty": [],
    "Alacritty": ["-e"],
    "Rio": ["-e"],
}
# Every Mac has Terminal.
TERMINAL_DEFAULT = "Terminal"
if any(
    (d / "Rex.app").exists()
    for d in (Path("/Applications"), Path.home() / "Applications")
):
    TERMINAL_DEFAULT = "Rex"
DEFAULT = "System default"
RESUME = {
    "Codex": ["codex", "resume"],
    "Claude Code": ["claude", "--resume"],
    "Antigravity": ["agy", "--conversation"],
    "OpenCode": ["opencode", "--session"],
}
# Rex's CLI needs a session named, and a GUI launch has none, so `rex run` exits
# with "session target is ambiguous". AppleScript knows the session on screen.
# A remote session's tab would look for the conversation on the other machine.
REX = """on run argv
    tell application id "com.superlogical.rex"
        activate
        set target to current session
        if target is not missing value then
            if remote of target then
                set nearby to (sessions whose remote is false)
                set target to missing value
                if nearby is not {} then set target to item 1 of nearby
            end if
        end if
        if target is missing value then
            set target to new session at (item 2 of argv) running (item 1 of argv)
        else
            set target to run command (item 1 of argv) in target at (item 2 of argv)
        end if
        show target
    end tell
end run"""
TERMINAL = """on run argv
    tell application id "com.apple.Terminal"
        activate
        do script (item 1 of argv)
    end tell
end run"""
# Typed into the login shell, so its PATH and aliases apply and the tab stays open.
ITERM = """on run argv
    tell application id "com.googlecode.iterm2"
        activate
        if (count of windows) is 0 then
            create window with default profile
        else
            tell current window to create tab with default profile
        end if
        tell current session of current window to write text (item 1 of argv)
    end tell
end run"""
ALERT = """on run argv
    display alert (item 1 of argv) message (item 2 of argv)
end run"""
# Makes the Claude app take over a session it does not list. See claude_links in sources.py.
ADOPT = "claude://resume?session="
DETAILS = "This conversation can't be opened"
APPS = {
    "ChatGPT": "ChatGPT",
    "Claude Cloud": "Claude",
    "T3": "T3 Code (Nightly)",
    "OpenCode": "OpenCode",
    "Antigravity": "Antigravity",
}


def prefs(**changes):
    with (ROOT / ".preferences-lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        data = json.loads(PREFS.read_text()) if PREFS.exists() else {}
        if changes:
            query = changes.pop("query", "").strip()
            data.update(changes)
            if query and data.get("remember", True):
                data["recent"] = [query[:300]] + [
                    q for q in data.get("recent", []) if q != query
                ][:19]
            with tempfile.NamedTemporaryFile("w", dir=ROOT, delete=False) as f:
                json.dump(data, f)
            os.replace(f.name, PREFS)
        return data


def dialog(prompt, options):
    code = """on run argv
    set answer to choose from list (items 2 thru -1 of argv) with title "Findhound" with prompt (item 1 of argv)
    if answer is false then return ""
    return item 1 of answer
end run"""
    return subprocess.check_output(
        ["/usr/bin/osascript", "-e", code, "--", prompt, *options], text=True
    ).strip()


def lookup(kind, sql, value):
    """Return the first match for a conversation ID in local app databases."""
    try:
        paths = locate.databases(kind, Path.home())
    except OSError:  # Moved, and to more than one place.
        paths = []
    for path in sorted(paths, key=locate.number, reverse=True):
        try:
            with closing(locate.connect(path)) as db:
                if row := db.execute(sql, (value,)).fetchone():
                    return row[0] or ""
        except sqlite3.Error:
            continue
    return ""


def claude_session(value):
    """Return a resumable session ID and its starting folder."""
    folders = locate.claude_folders(Path.home())
    path, projects = next(
        ((p, f) for f in folders for p in f.rglob(f"*{value}.jsonl")), (None, None)
    )
    if not path:
        raise ValueError(
            "Claude Code has no saved transcript for this conversation on this Mac."
        )
    parts = path.relative_to(projects).parts
    if "subagents" in parts:  # Only the parent conversation can be reopened.
        value = parts[parts.index("subagents") - 1]
    with path.open(errors="replace") as lines:
        for line in lines:
            try:
                if cwd := json.loads(line).get("cwd"):
                    return value, cwd
            except (ValueError, AttributeError):
                continue
    return value, ""


def check_codex(value):
    """Raise when Codex lists a thread whose session file has left this Mac.

    Codex keeps the thread in its database after a cleanup removes the file,
    then fails to open it. It also compresses older files by itself.
    """
    path = lookup("codex", "SELECT rollout_path FROM threads WHERE id=?", value)
    if path and not locate.rollout(path, locate.codex_home(Path.home())):
        raise ValueError(
            "Codex still lists this conversation, but its saved file is no longer on "
            "this computer. It was moved or deleted. Codex expects it at:\n" + path
        )


def session(source, value):
    """Return the session ID to reopen and an existing folder to start in."""
    folder = ""
    if source == "Claude Code":
        value, folder = claude_session(value)
    elif source == "Codex":
        check_codex(value)
        folder = lookup("codex", "SELECT cwd FROM threads WHERE id=?", value)
    elif source == "OpenCode":
        folder = lookup(
            "opencode", "SELECT directory FROM session_v2 WHERE id=?", value
        ) or lookup("opencode", "SELECT directory FROM session WHERE id=?", value)
    elif source == "Antigravity":
        uris = lookup(
            "antigravity",
            "SELECT workspace_uris FROM conversation_summaries WHERE conversation_id=?",
            value,
        )
        try:
            folder = unquote(urlsplit(json.loads(uris)[0]).path)
        except (ValueError, IndexError, KeyError, TypeError, AttributeError):
            pass
    # Worktrees and temporary folders are often gone. IDs resolve from anywhere.
    if not (os.path.isabs(folder) and os.path.isdir(folder)):
        folder = str(Path.home())
    return value, folder


def warp(line):
    """Save the command where Warp looks for tabs, and return the link that opens it.

    Warp has no other way to run a command from outside. The file is replaced each time.
    """
    path = Path.home() / ".warp/tab_configs/recall.toml"
    path.parent.mkdir(parents=True, exist_ok=True)
    # Warp fills in {{names}}, and a folder can hold those characters too.
    if "{{" in line:
        raise ValueError("Warp cannot open a folder with {{ in its name.")
    text = json.dumps(line, ensure_ascii=False)
    path.write_text(
        'name = "Findhound"\n\n[[panes]]\nid = "main"\ntype = "terminal"\n'
        f"commands = [{text}]\n"
    )
    return "warp://tab_config/recall"


def installed(name):
    """The app, or another edition of it, such as T3 Code (Beta) for (Nightly)."""
    folders = [Path("/Applications"), Path.home() / "Applications"]
    if any((f / f"{name}.app").exists() for f in folders):
        return name
    base = name.split(" (")[0]
    others = [p for f in folders for p in f.glob(f"{base} (*).app")]
    others += [p for f in folders for p in f.glob(f"{base}.app")]
    if not others:
        return name
    return max(others, key=lambda p: p.stat().st_mtime).stem


def terminal(run, folder, p):
    """Run one command line in the chosen terminal."""
    # Apps start with a bare PATH. An interactive login shell finds the CLIs.
    shell = ["/bin/zsh", "-lic", f"cd {shlex.quote(folder)} && {run}"]
    name = p.get("terminal", TERMINAL_DEFAULT)
    if name == "Rex":
        return ["/usr/bin/osascript", "-e", REX, "--", shlex.join(shell), folder]
    if name in ARGUMENTS:
        app = ["/usr/bin/open", "-n", "-b", TERMINALS[name], "--args"]
        return [*app, *ARGUMENTS[name], *shell]
    if name == "iTerm":
        return ["/usr/bin/osascript", "-e", ITERM, "--", shell[-1]]
    if name == "Warp":
        return ["/usr/bin/open", warp(shell[-1])]
    return ["/usr/bin/osascript", "-e", TERMINAL, "--", shell[-1]]


def check_claude(link):
    """Raise unless the Claude app still lists this session. The link never fails."""
    uid = link.removeprefix(live.CLAUDE)
    if not re.fullmatch(rf"local_{live.UUID}", uid):
        raise ValueError("Invalid session link")
    folder = Path.home() / "Library/Application Support/Claude/claude-code-sessions"
    for path in folder.glob("*/*/local_*.json"):
        record = live.read(path)
        if record.get("sessionId") == uid:
            if record.get("isArchived"):
                raise ValueError(
                    "This session is archived in the Claude app. Unarchive it there, "
                    "or use Terminal."
                )
            return
    raise ValueError("The Claude app no longer lists this session. Use Terminal.")


def go(target):
    """Show an open Rex tab. Its own process keeps Rex errors readable in reason()."""
    if not re.fullmatch(r"rex:[\w:-]+/[\w:-]+", target):
        raise ValueError("Invalid Rex tab")
    return [sys.executable, str(APP / "native/live.py"), "go", target]


def open_tab(source, uid):
    """Return the Rex tab that shows this conversation now, if there is one."""
    try:
        for item in live.rex_items():
            if (item["source"], item["uid"]) == (source, uid):
                return item["open"]
    except (OSError, ValueError, KeyError, subprocess.SubprocessError):
        pass  # Not knowing what is open must not stop anything from opening.
    return ""


def destination(source, label, value, uid, p):
    """Prefer a tab that is already open. The list on screen can be out of date."""
    if label == "Go to" and value.startswith(live.CLAUDE):
        return command(source, "App", value, p)
    if label == "Go to" and source not in RESUME:
        return go(value)
    if label in ("Terminal", "Resume", "Go to") and source in RESUME:
        uid = uid or value
        if tab := open_tab(source, uid):
            return go(tab)
        label, value = "Terminal", uid
    return command(source, label, value, p)


def command(source, label, value, p):
    if (source, label) == ("Devices", "Terminal"):
        if not re.fullmatch(r"[a-z0-9][a-z0-9-]{0,62}", value):
            raise ValueError("Invalid device name")
        return terminal("ssh " + value, str(Path.home()), p)
    # Apps built before December 31 still send the old Resume label.
    if label in ("Terminal", "Resume"):
        if source not in RESUME or not re.fullmatch(
            r"[a-zA-Z0-9][a-zA-Z0-9_-]{5,119}", value
        ):
            raise ValueError("Invalid session ID")
        value, folder = session(source, value)
        run = shlex.join([*RESUME[source], value])
        return terminal(run, folder, p)
    if label in ("Copy ID", "Copy IP"):
        return ["/usr/bin/pbcopy"]
    if label == "Details":
        title = "Findhound needs your help" if source == "Findhound" else DETAILS
        return ["/usr/bin/osascript", "-e", ALERT, "--", title, value]
    if (source, label) == ("Findhound", "Choose folder"):
        return [sys.executable, str(APP / "native/settings.py"), "choose", value]
    if label == "Launch":
        return ["/usr/bin/open", "-a", installed(APPS[source])]
    parsed = urlsplit(value)
    if label == "Web" and parsed.scheme == "https":
        browser = p.get("browser", DEFAULT)
        # Older preferences hold only a name. An app that moved is found by name too.
        app = p.get("browser_app") or ""
        if not (Path(app).stem == browser and os.path.isdir(app)):
            app = browser
        return ["/usr/bin/open", *(["-a", app] if browser != DEFAULT else []), value]
    if label == "App" and value.startswith(live.CLAUDE):
        check_claude(value)
        return ["/usr/bin/open", value]
    if label == "App" and value.startswith(ADOPT):
        uid = value.removeprefix(ADOPT)
        if not re.fullmatch(live.UUID, uid):
            raise ValueError("Invalid session link")
        claude_session(uid)  # Raises when the transcript is gone.
        return ["/usr/bin/open", value]
    if (
        label == "App"
        and source == "Claude Cloud"
        and re.fullmatch(r"https://claude\.ai/chat/[a-zA-Z0-9_-]+", value)
    ):
        return ["/usr/bin/open", value.replace("https://", "claude://", 1)]
    if (
        label == "App"
        and parsed.scheme == "https"
        and parsed.hostname in ("chatgpt.com", "claude.ai")
    ):
        return ["/usr/bin/open", "-a", APPS[source], value]
    if (label, parsed.scheme) == ("App", "codex"):
        check_codex(parsed.path.strip("/"))
    if (label, parsed.scheme) in {
        ("App", "codex"),
        ("File", "file"),
        ("Folder", "file"),
        ("Editor", "vscode"),
    }:
        return ["/usr/bin/open", value]
    raise ValueError("Unsupported destination")


def main():
    os.umask(0o077)
    if sys.argv[1] == "recent":
        # The palette sends the labels, because it knows the conversation names.
        labels = json.loads(sys.argv[2])
        print(dialog("Recent searches", labels) if labels else "")
    else:
        # Finders built before December 31 do not send the ID.
        source, label, value, query, *more = json.load(sys.stdin)
        uid, line = [*more, "", 0][:2]
        if label == "File" and line:
            # The app asks for a line only when VS Code opens this kind of file.
            label, value = "Editor", f"vscode://file{urlsplit(value).path}:{line}"
        cmd = destination(source, label, value, uid, prefs())
        if not os.getenv("RECALL_DRY_RUN"):
            subprocess.run(
                cmd,
                input=value.encode() if label.startswith("Copy ") else b"",
                stderr=subprocess.PIPE,
                check=True,
            )
            prefs(query=query)


def reason(err):
    """Say what went wrong, using the failed tool's own words when it has any."""
    detail = ""
    if isinstance(err, subprocess.CalledProcessError):
        detail = (err.stderr or b"").decode(errors="replace").strip()
        if "-1743" in detail:
            return (
                "macOS blocked Findhound from controlling the terminal. Allow it in "
                "System Settings > Privacy & Security > Automation."
            )
    elif isinstance(err, (ValueError, OSError)):
        detail = str(err)
    return detail[-400:] or (
        "Check your installed apps and Findhound settings, or choose a different action."
    )


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError, KeyError) as err:
        print(reason(err), file=sys.stderr)
        if not os.getenv("RECALL_DRY_RUN"):
            subprocess.run(
                [
                    "/usr/bin/osascript",
                    "-e",
                    ALERT,
                    "--",
                    "Findhound could not open that destination",
                    reason(err),
                ]
            )
        sys.exit(1)
