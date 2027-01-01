"""Settings for the native apps, as tab-separated rows.

Each row is kind, id, label, detail, value, then any options, then an empty
column, then icon names. Icons are separated by commas, one per option or one
for the row. The apps draw whatever rows arrive, so a new setting belongs here.
"""

from contextlib import closing
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import sqlite3
import subprocess
import sys
import time

if __package__:
    from . import actions
else:
    import actions
import configure  # From the checkout, which actions puts on the path.
import locate
import store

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
        actions.APP.parents[1] / "MacOS/findhound-apps",  # Inside the packaged app.
        actions.APP / "target/release/findhound-apps",
    )
    if p.is_file() or p.parent.name == "release"
)
SCHEDULE = store.schedule()
DEMO = os.getenv("FINDHOUND_DEMO") == "1"
# The packaged app holds the command too. It works in a terminal once it is linked in
# the last of these folders. The others can hold a link made by hand or by Homebrew,
# or another command that a terminal may find first.
CONTENTS = actions.APP.parents[1]
PATHS = [
    Path.home() / ".local/bin",
    Path("/opt/homebrew/bin"),
    Path("/usr/local/bin"),
]
# The folder usually belongs to macOS, so these run with the person's password.
LINK = """
[ -L "$1" ] && [ ! -e "$1" ] && rm "$1"
[ ! -e "$1" ] && mkdir -p "${1%/*}" && ln -s "$2" "$1"
"""
UNLINK = '[ "$(readlink "$1")" = "$2" ] && rm "$1"'
ASK = """
on run argv
    set cmd to "/bin/sh -c " & quoted form of item 1 of argv & " sh"
    repeat with i from 3 to (count of argv)
        set cmd to cmd & " " & quoted form of item i of argv
    end repeat
    do shell script cmd with prompt (item 2 of argv) with administrator privileges
end run
"""
# The first look is the default. docs/looks.md describes both.
LOOKS = ("Swift", "shadcn")
MORE = "More…"
OTHER = "Other app…"
FOLDER = "Choose folder"


def app(kind, name, icon="", path="", used=0, running=False):
    return dict(kind=kind, name=name, icon=icon, path=path, used=used, running=running)


def apps(p):
    """List the browsers, terminals and AI apps on this Mac, last opened first."""
    if DEMO:
        return [
            app("browser", "Safari", "pick-com.apple.Safari"),
            app("browser", "Arc", "pick-company.thebrowser.Browser"),
            app("maybe", "Chromium", "pick-org.chromium.Chromium"),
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


def choice(key, label, value, first, found, last=None):
    """One choice row. The current choice stays listed when its app is not found."""
    options = {**first, **{a["name"]: a["icon"] for a in found}}
    options.setdefault(value, "")
    if last:
        options[last] = ""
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
    if locate.setting(key):  # Someone chose its folder.
        return 0


def look(p):
    """The look all native apps share. src/palette.rs reads the same choice."""
    chosen = os.getenv("FINDHOUND_KIT") or p.get("kit")
    return chosen if chosen in LOOKS else LOOKS[0]


def lost_folders():
    """Apps whose data Findhound can't find, with a short text for each."""
    path = store.file()
    if DEMO or not path.is_file():
        return {}
    out = {}
    try:
        with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
            errors = dict(
                db.execute("SELECT name,error FROM snapshots WHERE error IS NOT NULL")
            )
    except sqlite3.Error:
        return {}
    for key, name in SOURCES.items():
        for error in filter(None, map(errors.get, configure.snapshots(key))):
            if locate.CHOOSE in error:
                several = "more than one place" in error
                out[key] = (
                    f"{name} is in more than one place"
                    if several
                    else f"{name}'s folder was not found"
                )
    return out


def scheduled():
    if DEMO or not SCHEDULE.exists():
        return []
    args = plistlib.loads(SCHEDULE.read_bytes())["ProgramArguments"]
    return [a for a in args if a in SOURCES]


def command():
    """The command's link, the program it should open, and its state.

    None outside the packaged app, where there is no command to link.
    """
    program = CONTENTS / "MacOS/finder"
    try:
        info = plistlib.loads((CONTENTS / "Info.plist").read_bytes())
    except (OSError, ValueError):
        return None
    if DEMO or not program.is_file():
        return None
    # The same as token() in cask.py, so Homebrew and this page agree on the name.
    name = info["CFBundleName"].lower().replace("'", "")
    name = re.sub("[^a-z0-9]+", "-", name).strip("-")
    links = [link for folder in PATHS if (link := folder / name).exists()]
    for link in links:
        # Homebrew's own copy, which `findhound app` copied this one from.
        if "/Cellar/" in str(link.resolve()):
            continue
        if link.resolve() != program.resolve():
            return link, program, "other"
    for link in links:
        return link, program, "ours" if link.parent == PATHS[-1] else "elsewhere"
    # A link from here would break when the disk image or the app's temporary copy goes.
    if str(CONTENTS).startswith("/Volumes/") or "/AppTranslocation/" in str(CONTENTS):
        return PATHS[-1] / name, program, "away"
    return PATHS[-1] / name, program, "none"


def index_rows(asked):
    """Start over as a new user would, and go back. The index is set aside, not deleted."""
    section = ("section", "rebuild", "Search index")
    if old := None if DEMO else store.before():
        day, count = old
        detail = (
            f"The index from {day:%B} {day.day} is set aside, with {count:,} results. "
            "Bringing it back replaces the new one."
        )
        label = "Go back to the index you had"
        return [
            ((*section, detail, ""), []),
            (("button", "bring-back", label, "", "", "Bring Back"), []),
        ]
    if not asked:
        label = "Build it again from nothing"
        return [
            ((*section, "", ""), []),
            (("button", "start-over", label, "", "", "Start Over…"), []),
        ]
    detail = (
        "You will see what a new user sees while Findhound reads the apps on this Mac "
        "again, which takes a few minutes. Your conversations and settings stay as they "
        "are. The index you have now is set aside, so you can bring it back."
    )
    if count := 0 if DEMO else store.elsewhere():
        detail += (
            f" Until then, {count:,} results are missing that this Mac's apps don't have, "
            "such as those from exports and other computers."
        )
    return [
        ((*section, detail, ""), []),
        # Cancel takes the place of the first button, where a double-click ends.
        (("button", "keep", "Keep the index you have", "", "", "Cancel"), []),
        (
            (
                "button",
                "start-now",
                "Set it aside and start over",
                "",
                "",
                "Start Over",
            ),
            [],
        ),
    ]


def rebuild(key):
    """Returns a message if that failed."""
    if late():
        return None
    try:
        with store.opened() as db:
            (store.set_aside if key == "start-now" else store.bring_back)(db)
    except (OSError, ValueError) as err:
        return str(err)
    except sqlite3.Error:
        return "The index is in use. Try again in a moment."


def command_rows():
    if not (found := command()):
        return []
    link, _, state = found
    key, label, *button = {
        "none": ("link", f"Use {link.name} in a terminal", "Install"),
        "ours": ("unlink", f"{link.name} works in a terminal", "Remove"),
        "elsewhere": ("link", f"{link.name} works in a terminal, from {link.parent}"),
        "other": ("link", f"{link.name} in {link.parent} belongs to another copy"),
        "away": ("link", "Move this app to Applications to use it in a terminal"),
    }[state]
    detail = ""
    if state == "other":
        detail = (
            "A terminal may run that copy instead of this app's. To use this app's, "
            f"rename the other one, such as to {link.name}-dev, and open a new terminal."
        )
    return [
        (("section", "command", "Terminal command", detail, ""), []),
        (("button", key, label, "", "", *button), []),
    ]


def change_command(key):
    """Add or remove the command. Returns a message if that failed."""
    found = command()
    if not found or found[2] != {"link": "none", "unlink": "ours"}[key] or late():
        return None  # Already done, or a click from before it was.
    link, program, _ = found
    script = LINK if key == "link" else UNLINK
    paths = [str(link), str(program)]
    # Output of the script would end up in the reply to the app.
    quiet = dict(stdin=subprocess.DEVNULL, capture_output=True, text=True)
    done = subprocess.run(["/bin/sh", "-c", script, "sh", *paths], **quiet)
    if done.returncode:
        verb = "add" if key == "link" else "remove"
        run = ["osascript", "-e", ASK, script, f"This will {verb} {link}."]
        done = subprocess.run([*run, *paths], **quiet)
        (actions.ROOT / ".picked").touch()
        if done.returncode and "(-128)" not in done.stderr:  # That is Cancel.
            return f"Findhound could not {verb} {link}."


def rows(p, error=None, opened=""):
    """Return (row, icons) pairs.

    Opened holds b for all browsers, a for all AI apps, and r to confirm starting over.
    """
    more = "a" in opened
    found = apps(p)
    count = len(p.get("recent", []))
    saved = f"{count} saved search{'' if count == 1 else 'es'}"
    when = {key: used(key, found) for key in SOURCES}
    here = sorted((k for k in SOURCES if when[k] is not None), key=lambda k: -when[k])
    # Findhound adds conversations from any app it finds, until someone turns one off.
    lost = lost_folders()
    chosen = p.get("index", {})
    on = {k: chosen.get(k, k in here or k in lost) for k in SOURCES}
    # Turning on an app that was not found keeps it in the short list.
    rest = [k for k in SOURCES if k not in here]
    shown = here + [k for k in rest if more or on[k] or k in lost]
    maybe = [a for a in found if a["kind"] == "maybe"]
    wide = "b" in opened or not maybe
    out = [
        (("section", "open", "Opening", "", ""), []),
        choice(
            "browser",
            "Open links in",
            p.get("browser", actions.DEFAULT),
            {actions.DEFAULT: "web-other"},
            [a for a in found if a["kind"] == "browser"] + (maybe if wide else []),
            OTHER if wide else MORE,
        ),
        choice(
            "terminal",
            "Open sessions in",
            p.get("terminal", actions.TERMINAL_DEFAULT),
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
        (("section", "look", "Appearance", "", ""), []),
        (("choice", "kit", "Look", "", look(p), *LOOKS), []),
        (
            (
                "section",
                "index",
                "AI apps",
                "Findhound adds new conversations from these apps while it is open. "
                "Turn one off to stop. Nothing leaves this Mac.",
                "",
            ),
            [],
        ),
    ]
    for key in shown:
        row = ("switch", key, SOURCES[key], "", "on" if on[key] else "off")
        out.append((row, ["app-" + ICONS.get(key, key)]))
        if key in lost:
            out.append((("button", "folder-" + key, lost[key], "", "", FOLDER), []))
    if more and rest:
        out.append(
            (("button", "less", "Apps not found on this Mac", "", "", "Hide"), [])
        )
    elif left := len([k for k in rest if k not in shown]):
        label = f"{left} more app{'' if left == 1 else 's'} not found on this Mac"
        out.append((("button", "more", label, "", "", "Show"), []))
    out += index_rows("r" in opened)
    out += command_rows()
    if error:
        # The section a change failed in says so, close to what was clicked.
        section, message = error
        for i, (row, _) in enumerate(out):
            if row[:2] == ("section", section):
                out[i] = (("error", section, row[2], message, ""), [])
    return out


def late():
    """A second click made while a dialog was open arrives once it has closed."""
    closed = actions.ROOT / ".picked"
    return closed.exists() and 0 <= time.time() - closed.stat().st_mtime < 1


def pick(*what):
    """Show a macOS picker. Returns a path, or None after Cancel."""
    if late():
        return None
    # AppleScript's picker waits two seconds before it opens. This one does not.
    done = subprocess.run([str(FINDER), "pick", *what], capture_output=True, text=True)
    (actions.ROOT / ".picked").touch()
    if done.returncode == 1:
        return None
    done.check_returncode()
    return done.stdout.rstrip("\n").rstrip("/") or "/"


def pick_folder(key):
    """Let someone show where an app keeps its data. Returns a message if that failed."""
    if not FINDER.is_file():  # Only the Mac app has a picker.
        return f"Run this in a terminal: findhound config locate {key} FOLDER"
    try:
        path = pick("folder", f"Choose the folder where {SOURCES[key]} keeps its data")
        if path is None:
            return None
        locate.locate(key, path)
        configure.solved(key)
    except subprocess.CalledProcessError:
        return "Findhound could not show your folders."
    except (OSError, ValueError, sqlite3.Error) as err:
        return str(err)
    # Reading everything can take a while, so the page does not wait for it.
    subprocess.Popen(
        [sys.executable, str(actions.APP / "configure.py"), "rescan", key],
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        start_new_session=True,
    )


def pick_browser():
    """Let someone choose a browser that was not found. Cancel changes nothing."""
    try:
        path = pick()
    except subprocess.CalledProcessError:
        return "Findhound could not show your apps."
    if path is None:
        return None
    name = Path(path).stem
    if not (path.endswith(".app") and os.path.isdir(path) and name.isprintable()):
        return "That is not an app Findhound can open links in."
    added = [a for a in actions.prefs().get("added_browsers", []) if a != path]
    actions.prefs(browser=name, browser_app=path, added_browsers=[*added, path])


def unschedule(key, before):
    """Take one app out of the schedule that `findhound config background` sets up."""
    after = [k for k in before if k != key]
    run = [sys.executable, str(actions.APP / "background.py")]
    try:
        subprocess.run([*run, "stop"], check=True, capture_output=True)
        if after:
            subprocess.run([*run, "enable", *after], check=True, capture_output=True)
    except (OSError, subprocess.CalledProcessError):
        left = [SOURCES[k] for k in scheduled()]
        state = "covers " + ", ".join(left) + "." if left else "is off."
        return "index", f"{SOURCES[key]} did not change. The schedule {state}"


def change(key, value):
    """Apply one change. Returns its section and a message when it did not take effect."""
    if (key, value) == ("browser", OTHER):
        message = pick_browser()
        return ("open", message) if message else None
    kind = key.removeprefix("folder-")
    if kind != key and kind in SOURCES:
        message = pick_folder(kind)
        return ("index", message) if message else None
    if key in ("start-now", "bring-back"):
        message = rebuild(key)
        return ("rebuild", message) if message else None
    if key in ("link", "unlink"):
        message = change_command(key)
        return ("command", message) if message else None
    if key == "browser":
        p = actions.prefs()
        paths = {actions.DEFAULT: "", p.get("browser"): p.get("browser_app", "")}
        found = apps(p)
        maybe = {a["name"]: a["path"] for a in found if a["kind"] == "maybe"}
        paths |= {a["name"]: a["path"] for a in found if a["kind"] == key} | maybe
        if value not in paths:
            raise ValueError("Unknown browser")
        added = p.get("added_browsers", [])
        if value in maybe:  # Choosing one keeps it in the short list.
            added = [*added, maybe[value]]
        actions.prefs(browser=value, browser_app=paths[value], added_browsers=added)
    elif key == "terminal" and value in actions.TERMINALS:
        actions.prefs(terminal=value)
    elif key == "kit" and value in LOOKS:
        actions.prefs(kit=value)
    elif key == "remember" and value in ("on", "off"):
        actions.prefs(remember=value == "on")
    elif key == "clear":
        actions.prefs(recent=[])
    elif key in SOURCES and value in ("on", "off"):
        before = scheduled()
        if value == "off" and key in before:
            if error := unschedule(key, before):
                return error
        index = actions.prefs().get("index", {})
        actions.prefs(index={**index, key: value == "on"})
    else:
        raise ValueError("Unknown setting")


def demo(key, value, opened):
    p = {"recent": ["query"] * 12, "index": {"opencode": False}}
    if key in ("browser", "terminal", "kit"):
        p[key] = value
        os.environ.pop("FINDHOUND_KIT", None)  # A choice in the page wins from here.
    elif key == "remember":
        p[key] = value == "on"
    elif key == "clear":
        p["recent"] = []
    elif key in SOURCES:
        p["index"][key] = value == "on"
    return rows(p, opened=opened)


def main(args):
    os.umask(0o077)
    key, value = args or ("", "")
    if key == "choose":  # From a "Needs you" result, which names the app.
        kind = next(k for k, name in SOURCES.items() if name == value)
        if message := pick_folder(kind):
            raise ValueError(message)
        return
    # The page has no memory between changes, so IDs carry which lists are open.
    opened, _, key = key.rpartition(":")
    if key == "more":
        key, opened = "", opened + "a"
    elif key == "less":
        key, opened = "", opened.replace("a", "")
    elif key == "start-over":
        key, opened = "", opened + "r"
    elif key == "keep":
        key, opened = "", opened.replace("r", "")
    elif (key, value) == ("browser", MORE):
        key, opened = "", opened + "b"
    if DEMO:
        out = demo("" if value == OTHER else key, value, opened)
    else:
        error = change(key, value) if key else None
        if key == "start-now":
            opened = opened.replace("r", "")
        out = rows(actions.prefs(), error, opened)
    for row, icons in out:
        if opened:
            row = (row[0], f"{opened}:{row[1]}", *row[2:])
        print("\t".join(row) + "\t\t" + ",".join(icons) + "\t")


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except (ValueError, TypeError, OSError, json.JSONDecodeError) as e:
        print(e, file=sys.stderr)
        sys.exit(1)
