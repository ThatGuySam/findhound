"""Settings for the native apps, as tab-separated rows.

Each row is kind, id, label, detail, value, then any options, then an empty
column, then icon names. Icons are separated by commas, one per option or one
for the row. The apps draw whatever rows arrive, so a new setting belongs here.
"""

import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys

if __package__:
    from . import actions
else:
    import actions

SOURCES = {
    "codex": "Codex",
    "claude-code": "Claude Code",
    "opencode": "OpenCode",
    "t3": "T3 Code",
    "antigravity": "Antigravity",
}
ICONS = {"claude-code": "claude"}
# Where each app keeps its history, and its command. The write-ahead files change
# with every message. Skip the -shm files, because reading touches those too.
HISTORY = {
    "codex": [".codex/state_*.sqlite", ".codex/state_*.sqlite-wal"],
    "claude-code": [".claude/history.jsonl", ".claude/projects/*"],
    "opencode": [
        ".local/share/opencode/opencode.db",
        ".local/share/opencode/opencode.db-wal",
    ],
    "t3": [".t3*/userdata/state*.sqlite", ".t3*/userdata/state*.sqlite-wal"],
    "antigravity": [
        ".gemini/antigravity*/conversation_summaries.db",
        ".gemini/antigravity*/conversation_summaries.db-wal",
    ],
}
COMMANDS = {
    "codex": "codex",
    "claude-code": "claude",
    "opencode": "opencode",
    "antigravity": "agy",
}
# Apps started from Finder have a short PATH.
BIN = [
    ".local/bin",
    ".opencode/bin",
    ".bun/bin",
    ".npm-global/bin",
    "/opt/homebrew/bin",
    "/usr/local/bin",
]
APP_DIRS = [
    Path("/Applications"),
    Path("/System/Applications"),
    Path("/System/Applications/Utilities"),
    Path.home() / "Applications",
]
FINDER = next(
    p
    for p in (
        actions.APP.parents[1] / "MacOS/recall-apps",  # Inside the packaged app.
        actions.APP / "target/release/recall-apps",
    )
    if p.is_file() or p.parent.name == "release"
)
SCHEDULE = Path.home() / "Library/LaunchAgents/lc.sam.recall.index.plist"
DEMO = os.getenv("RECALL_DEMO") == "1"
MORE = "More…"
PICK = """on run
    activate
    set picked to choose file of type {"com.apple.application-bundle"} with prompt "Choose a browser" default location (path to applications folder)
    return POSIX path of picked
end run"""


def app(kind, name, icon="", path="", used=0, running=False):
    return dict(kind=kind, name=name, icon=icon, path=path, used=used, running=running)


def apps(p):
    """List the browsers, terminals and AI apps on this Mac, last opened first."""
    if DEMO:
        return [
            app("browser", "Safari", "pick-com.apple.Safari"),
            app("browser", "Arc", "pick-company.thebrowser.Browser"),
            app("terminal", "Rex", "app-rex"),
            app("terminal", "Terminal", "pick-com.apple.Terminal"),
        ]
    added = [a for a in p.get("added_browsers", []) if os.path.isdir(a)]
    try:
        run = [str(FINDER), "list", str(actions.ROOT / "icons"), *added]
        out = subprocess.run(run, check=True, capture_output=True, timeout=20).stdout
        found = [app(**a) for a in json.loads(out)]
    except (OSError, ValueError, TypeError, subprocess.SubprocessError):
        # Not built yet. Look for the usual names and show them without icons.
        names = [("browser", n) for n in ("Safari", "Google Chrome", "Firefox", "Arc")]
        names += [("terminal", n) for n in actions.TERMINALS]
        found = [app("browser", Path(a).stem, path=a) for a in added]
        for kind, name in names:
            for path in (d / f"{name}.app" for d in APP_DIRS):
                if path.exists() and name not in [a["name"] for a in found]:
                    found.append(app(kind, name, path=str(path)))
    return sorted(found, key=lambda a: (a["running"], a["used"]), reverse=True)


def choice(key, label, value, first, found):
    """One choice row. The current choice stays listed when its app is not found."""
    names = {a["name"]: a["icon"] for a in found}
    options = {**first, **names}
    options.setdefault(value, "")
    if key == "browser":
        options[MORE] = ""
    return ("choice", key, label, "", value, *options), [*options.values()]


def used(key, found):
    """When someone last used an AI app here. None when there is no sign of it."""
    if DEMO:
        return None if key in ("t3", "antigravity") else 0
    opened = [a["used"] for a in found if a["kind"] == "ai" and a["name"] == key]
    # These two write their history in the background, so go by the app itself.
    if key in ("t3", "antigravity") and any(opened):
        return opened[0]
    times = []
    for pattern in HISTORY[key]:
        for path in Path.home().glob(pattern):
            try:
                times.append(path.stat().st_mtime)
            except OSError:
                pass  # Removed during the check.
    if times:
        return max(times)
    if opened:
        return opened[0]
    path = os.pathsep.join([*(str(Path.home() / d) for d in BIN), os.defpath])
    if key in COMMANDS and shutil.which(COMMANDS[key], path=path):
        return 0


def scheduled():
    if DEMO or not SCHEDULE.exists():
        return ["codex"] if DEMO else []
    args = plistlib.loads(SCHEDULE.read_bytes())["ProgramArguments"]
    return [a for a in args if a in SOURCES]


def rows(p, indexed, error=None, more=False):
    """Return (row, icons) pairs. With more, AI apps that were not found follow."""
    found = apps(p)
    count = len(p.get("recent", []))
    saved = f"{count} saved search{'' if count == 1 else 'es'}"
    when = {key: used(key, found) for key in SOURCES}
    here = sorted((k for k in SOURCES if when[k] is not None), key=lambda k: -when[k])
    # Turning on an app that was not found keeps it in the short list.
    rest = [k for k in SOURCES if k not in here]
    shown = here + [k for k in rest if more or k in indexed]
    out = [
        (("section", "open", "Opening", "", ""), []),
        choice(
            "browser",
            "Open links in",
            p.get("browser", actions.DEFAULT),
            {actions.DEFAULT: "web-other"},
            [a for a in found if a["kind"] == "browser"],
        ),
        choice(
            "terminal",
            "Open sessions in",
            p.get("terminal", actions.TERMINALS[0]),
            {},
            [a for a in found if a["kind"] == "terminal"],
        ),
        (("section", "history", "Search history", "", ""), []),
        (
            (
                "switch",
                "remember",
                "Remember searches",
                "",
                "on" if p.get("remember", True) else "off",
            ),
            [],
        ),
        (
            ("button", "clear", saved if count else "No saved searches", "", "")
            + (("Clear",) if count else ()),
            [],
        ),
        (
            (
                "section",
                "index",
                "AI apps",
                "Adds new prompts from the apps you turn on every 15 minutes. Nothing is uploaded.",
                "",
            ),
            [],
        ),
        *(
            (
                ("switch", key, SOURCES[key], "", "on" if key in indexed else "off"),
                ["app-" + ICONS.get(key, key)],
            )
            for key in shown
        ),
    ]
    if more and rest:
        out.append(
            (("button", "less", "Apps not found on this Mac", "", "", "Hide"), [])
        )
    elif left := len(rest) - len([k for k in rest if k in indexed]):
        label = f"{left} more app{'' if left == 1 else 's'} not found on this Mac"
        out.append((("button", "more", label, "", "", "Show"), []))
    if error:
        # The section a change failed in says so, close to what was clicked.
        section, message = error
        for i, (row, _) in enumerate(out):
            if row[:2] == ("section", section):
                out[i] = (("error", section, row[2], message, ""), [])
    return out


def pick_browser():
    """Let someone choose a browser that was not found. Cancel changes nothing."""
    run = ["/usr/bin/osascript", "-e", PICK]
    done = subprocess.run(run, capture_output=True, text=True)
    if done.returncode:
        return None if "-128" in done.stderr else "Recall could not show your apps."
    path = done.stdout.strip().rstrip("/")
    name = Path(path).stem
    if not (path.endswith(".app") and os.path.isdir(path) and name.isprintable()):
        return "That is not an app Recall can open links in."
    added = [a for a in actions.prefs().get("added_browsers", []) if a != path]
    actions.prefs(browser=name, browser_app=path, added_browsers=[*added, path])


def change(key, value):
    """Apply one change. Returns its section and a message when it did not take effect."""
    if (key, value) == ("browser", MORE):
        message = pick_browser()
        return ("open", message) if message else None
    if key == "browser":
        p = actions.prefs()
        paths = {actions.DEFAULT: "", p.get("browser"): p.get("browser_app", "")}
        paths |= {a["name"]: a["path"] for a in apps(p) if a["kind"] == key}
        if value not in paths:
            raise ValueError("Unknown browser")
        actions.prefs(browser=value, browser_app=paths[value])
    elif key == "terminal" and value in actions.TERMINALS:
        actions.prefs(terminal=value)
    elif key == "remember" and value in ("on", "off"):
        actions.prefs(remember=value == "on")
    elif key == "clear":
        actions.prefs(recent=[])
    elif key in SOURCES and value in ("on", "off"):
        before = scheduled()
        after = [k for k in SOURCES if (value == "on" if k == key else k in before)]
        if after == before:
            return
        if value == "on" and "/AppTranslocation/" in str(actions.APP):
            # macOS runs a download from a temporary copy until it is moved.
            return "index", "Move the app to your Applications folder, then open it again."
        run = [sys.executable, str(actions.APP / "background.py")]
        try:
            if SCHEDULE.exists():
                subprocess.run([*run, "stop"], check=True, capture_output=True)
            if after:
                subprocess.run(
                    [*run, "enable", *after], check=True, capture_output=True
                )
        except (OSError, subprocess.CalledProcessError):
            left = [SOURCES[k] for k in scheduled()]
            state = "on for " + ", ".join(left) + "." if left else "off."
            return "index", f"{SOURCES[key]} did not change. Indexing is {state}"
    else:
        raise ValueError("Unknown setting")


def demo(key, value, more):
    p, indexed = {"recent": ["query"] * 12}, scheduled()
    if key in ("browser", "terminal") and value != MORE:
        p[key] = value
    elif key == "remember":
        p[key] = value == "on"
    elif key == "clear":
        p["recent"] = []
    elif key in SOURCES:
        indexed = [k for k in SOURCES if (value == "on" if k == key else k in indexed)]
    return rows(p, indexed, more=more)


def main(args):
    os.umask(0o077)
    key, value = args or ("", "")
    # The page has no memory between changes, so an open list marks its own IDs.
    more = key.startswith("more")
    key = key.removeprefix("more").removeprefix(":")
    if key == "less" or not key:
        key, more = "", more and not key
    if DEMO:
        out = demo(key, value, more)
    else:
        error = change(key, value) if key else None
        out = rows(actions.prefs(), scheduled(), error, more)
    for row, icons in out:
        if more and row[1] != "less":
            row = (row[0], "more:" + row[1], *row[2:])
        print("\t".join(row) + "\t\t" + ",".join(icons) + "\t")


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except (ValueError, TypeError, OSError, json.JSONDecodeError) as e:
        print(e, file=sys.stderr)
        sys.exit(1)
