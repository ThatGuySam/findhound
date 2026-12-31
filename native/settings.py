"""Settings for the native apps, as tab-separated rows.

Each row is kind, id, label, detail, value, then any options, then an empty
column. The apps draw whatever rows arrive, so a new setting belongs here.
"""

import json
import os
from pathlib import Path
import plistlib
import subprocess
import sys

if __package__:
    from . import actions
else:
    import actions

SOURCES = {"codex": "Codex", "claude-code": "Claude Code", "opencode": "OpenCode"}
APP_DIRS = [
    Path("/Applications"),
    Path("/System/Applications"),
    Path("/System/Applications/Utilities"),
    Path.home() / "Applications",
]
SCHEDULE = Path.home() / "Library/LaunchAgents/lc.sam.recall.index.plist"
DEMO = os.getenv("RECALL_DEMO") == "1"


def installed(names, current):
    """Offer the default, the current choice and apps found on this Mac."""
    if DEMO:
        return [n for n in names if n in (names[0], "Safari", "Arc", "Terminal")]
    return [
        n
        for n in names
        if n in (names[0], current) or any((d / f"{n}.app").exists() for d in APP_DIRS)
    ]


def scheduled():
    if DEMO or not SCHEDULE.exists():
        return ["codex"] if DEMO else []
    args = plistlib.loads(SCHEDULE.read_bytes())["ProgramArguments"]
    return [a for a in args if a in SOURCES]


def rows(p, indexed, error=None):
    browser = p.get("browser", actions.BROWSERS[0])
    terminal = p.get("terminal", actions.TERMINALS[0])
    count = len(p.get("recent", []))
    saved = f"{count} saved search{'' if count == 1 else 'es'}"
    out = [
        ("section", "open", "Opening", "", ""),
        (
            "choice",
            "browser",
            "Open links in",
            "",
            browser,
            *installed(actions.BROWSERS, browser),
        ),
        (
            "choice",
            "terminal",
            "Open sessions in",
            "",
            terminal,
            *installed(actions.TERMINALS, terminal),
        ),
        ("section", "history", "Search history", "", ""),
        (
            "switch",
            "remember",
            "Remember searches",
            "",
            "on" if p.get("remember", True) else "off",
        ),
        ("button", "clear", saved if count else "No saved searches", "", "")
        + (("Clear",) if count else ()),
        (
            "section",
            "index",
            "Background indexing",
            "Adds new prompts from this Mac every 15 minutes. Nothing is uploaded.",
            "",
        ),
        *(
            ("switch", key, name, "", "on" if key in indexed else "off")
            for key, name in SOURCES.items()
        ),
    ]
    if error:
        out.append(("error", "error", error, "", ""))
    return out


def change(key, value):
    """Apply one change. Returns a message when it did not take effect."""
    choices = {"browser": actions.BROWSERS, "terminal": actions.TERMINALS}
    if key in choices and value in choices[key]:
        actions.prefs(**{key: value})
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
            return "Move the app to your Applications folder, then open it again."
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
            return f"{SOURCES[key]} did not change. Indexing is " + (
                "on for " + ", ".join(left) + "." if left else "off."
            )
    else:
        raise ValueError("Unknown setting")


def demo(key, value):
    p, indexed = {"recent": ["query"] * 12}, scheduled()
    if key in ("browser", "terminal"):
        p[key] = value
    elif key == "remember":
        p[key] = value == "on"
    elif key == "clear":
        p["recent"] = []
    elif key in SOURCES:
        indexed = [k for k in SOURCES if (value == "on" if k == key else k in indexed)]
    return rows(p, indexed)


def main(args):
    os.umask(0o077)
    if DEMO:
        out = demo(*args) if args else demo("", "")
    else:
        error = change(*args) if args else None
        out = rows(actions.prefs(), scheduled(), error)
    for row in out:
        print("\t".join(row) + "\t\t")


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except (ValueError, TypeError, OSError, json.JSONDecodeError) as e:
        print(e, file=sys.stderr)
        sys.exit(1)
