"""Find and safely read data that belongs to other apps.

Apps move folders, rename databases and change tables without notice. This module
answers three questions: where is the data now, is it safe to read, and what should
a person do when Findhound can't work that out. It never writes to another app's files.
"""

from contextlib import contextmanager
import errno
import json
import os
from pathlib import Path
import re
import sqlite3
import tomllib

import store

# What a reader can raise when an app changes its format. One odd source, file or
# record must not stop the others.
FAILURES = (
    OSError,
    sqlite3.Error,
    ValueError,
    KeyError,
    TypeError,
    AttributeError,
    IndexError,
)
NAMES = {
    "codex": "Codex",
    "claude-code": "Claude Code",
    "t3": "T3 Code",
    "opencode": "OpenCode",
    "antigravity": "Antigravity",
}


class Changed(sqlite3.OperationalError):
    """The app wrote to its database during the read. Reading again is enough."""


class NewFormat(ValueError):
    """The data is there, but not in a shape this version of Findhound knows."""


class Moved(FileNotFoundError):
    """The data is in none of the places Findhound knows."""


def sidecars(path):
    return [Path(f"{path}{end}") for end in ("-wal", "-journal")]


def stamp(path):
    info = path.stat()
    return info.st_ino, info.st_size, info.st_mtime_ns


def connect(path):
    """Open another app's database without leaving anything behind.

    A plain read-only open of a database that no app has open creates -shm and -wal
    files next to it. Immutable mode does not, but misses new writes while the app
    is running. An app that is running has a -wal or -journal file.
    """
    live = any(p.exists() for p in sidecars(path))
    mode = "?mode=ro" if live else "?mode=ro&immutable=1"
    return sqlite3.connect(path.absolute().as_uri() + mode, uri=True, timeout=5)


@contextmanager
def reading(path):
    """Like connect(), and raises Changed if an immutable read was not safe."""
    before = stamp(path)
    live = any(p.exists() for p in sidecars(path))
    db = connect(path)
    try:
        yield db
        if not live and (
            stamp(path) != before or any(p.exists() for p in sidecars(path))
        ):
            raise Changed("database changed during the read")
    finally:
        db.close()


def columns(db, table):
    """Column names, or an empty set when there is no such table."""
    return {row[1] for row in db.execute(f'PRAGMA table_info("{table}")')}


def text(value):
    """Words from a message, whether it is a string, a part or a list of parts."""
    if isinstance(value, str):
        return value
    if isinstance(value, dict):
        return text(value.get("text"))
    if isinstance(value, list):
        return " ".join(filter(None, map(text, value)))
    return ""


def items(value):
    """The list of records in an export, also when a newer export wraps it."""
    if isinstance(value, dict):
        lists = [v for v in value.values() if isinstance(v, list)]
        if len(lists) != 1:
            raise NewFormat("no list of conversations")
        value = lists[0]
    if not isinstance(value, list):
        raise NewFormat("no list of conversations")
    return value


# Where the data is now ------------------------------------------------------------


def setting(kind):
    """A folder someone chose with `findhound config locate`."""
    chosen = (store.overrides().get("places") or {}).get(kind)
    return [Path(chosen).expanduser()] if isinstance(chosen, str) else []


def variable(name):
    value = os.environ.get(name)
    return [Path(value).expanduser()] if value else []


def codex_home(home):
    """The Codex folder. Later choices are only used when the earlier are not set."""
    return [*setting("codex"), *variable("CODEX_HOME"), home / ".codex"][0]


def codex_folders(codex):
    """Folders that can hold Codex's databases."""
    found = [*variable("CODEX_SQLITE_HOME"), codex, codex / "sqlite"]
    try:
        chosen = tomllib.loads((codex / "config.toml").read_text()).get("sqlite_home")
        if isinstance(chosen, str):
            found.insert(0, codex / Path(chosen).expanduser())
    except (OSError, ValueError):
        pass
    return found


def claude_folders(home):
    """Every folder where Claude Code has kept its transcripts by default."""
    named = [*setting("claude-code"), *variable("CLAUDE_CONFIG_DIR")]
    return [f / "projects" for f in [*named, home / ".claude", home / ".config/claude"]]


def data_folder(home):
    return (*variable("XDG_DATA_HOME"), home / ".local/share")[0]


# A place and the pattern of its database files, best first.
def patterns(kind, home, codex=None):
    if kind == "codex":
        folders = codex_folders(codex or codex_home(home))
        return [(f, "state_*.sqlite") for f in folders]
    if kind == "t3":
        named = [*setting(kind), *variable("T3CODE_HOME")]
        return [
            *((f, "userdata/state*.sqlite") for f in named),
            (home, ".t3*/userdata/state*.sqlite"),
        ]
    if kind == "opencode":
        chosen = os.environ.get("OPENCODE_DB")
        found = [(data_folder(home) / "opencode", "opencode*.db")]
        found = [(f, "opencode*.db") for f in setting(kind)] + found
        if chosen:
            path = data_folder(home) / "opencode" / Path(chosen).expanduser()
            found.insert(0, (path.parent, path.name))
        return found
    return [
        *((f, "conversation_summaries.db") for f in setting(kind)),
        *((f, "*/conversation_summaries.db") for f in setting(kind)),
        (home, ".gemini/antigravity*/conversation_summaries.db"),
    ]


# What to look for elsewhere: a file pattern, then the table and ID column that
# prove it holds the same conversations.
SIGNATURES = {
    "codex": (
        ("state_*.sqlite", "sqlite/state_*.sqlite"),
        (("threads", "id"),),
    ),
    "t3": (
        ("userdata/state*.sqlite",),
        (
            ("orchestration_v2_projection_threads", "thread_id"),
            ("projection_threads", "thread_id"),
        ),
    ),
    "opencode": (("opencode*.db",), (("session_v2", "id"), ("session", "id"))),
    "antigravity": (
        ("conversation_summaries.db", "*/conversation_summaries.db"),
        (("conversation_summaries", "conversation_id"),),
    ),
}
SOURCES = {"t3": "T3"}


def nearby(home):
    """Folders where apps keep settings. Documents and Desktop are left alone,
    because looking there makes macOS ask for permission."""
    for base, pattern in (
        (home, ".*"),
        (home / ".config", "*"),
        (home / ".local/share", "*"),
        (home / "Library/Application Support", "*"),
    ):
        try:
            yield from sorted(p for p in base.glob(pattern) if p.is_dir())
        except OSError:
            continue


def same(path, tables, known):
    """How many conversations Findhound already knows are in this database."""
    try:
        with reading(path) as db:
            for table, column in tables:
                if column in columns(db, table):
                    ids = {r[0] for r in db.execute(f"SELECT {column} FROM {table}")}
                    return len(ids & known)
    except FAILURES:
        pass
    return 0


def moved(kind, home):
    """Look for data that left its usual place, and prove that it is the same data.

    Two folders with the same conversations are copies, and Findhound can't tell which
    one the app uses. Then nothing is chosen and the person is asked.
    """
    known = store.known(SOURCES.get(kind, NAMES[kind]))
    if not known:
        return []
    files, tables = SIGNATURES[kind]
    found = {}
    for folder in nearby(home):
        paths = [p for f in files for p in folder.glob(f) if p.is_file()]
        if paths and max(same(p, tables, known) for p in paths) >= min(3, len(known)):
            found[folder] = paths
    if len(found) > 1:
        raise Moved("several", *map(str, found))
    return [p for paths in found.values() for p in paths]


def number(path):
    """state_10 is newer than state_9, which sorting names gets wrong."""
    return [int(n) for n in re.findall(r"\d+", path.name)]


def databases(kind, home, codex=None):
    """Databases of an app, once each. Looks elsewhere only if none is in place."""
    found = {}
    for folder, pattern in patterns(kind, home, codex):
        for path in folder.glob(pattern):
            if path.is_file():
                found.setdefault(path.resolve(), path)
    return list(found.values()) or moved(kind, home)


def current(paths, table, updated):
    """The database in use: it has the table, and the newest activity in it.

    An app can leave an older version, a backup or a new and still empty one beside
    it, so neither the name nor the file date is enough. Problems with a file only
    count when no other file works.
    """
    best, trouble = None, None
    for path in paths:
        try:
            with reading(path) as db:
                if updated not in columns(db, table):
                    raise NewFormat(f"no {table}.{updated} in {path.name}")
                newest = db.execute(f"SELECT max({updated}) FROM {table}").fetchone()
        except (OSError, sqlite3.Error, NewFormat) as err:
            trouble = trouble or err
            continue
        rank = (seconds(newest[0]), number(path))
        if best is None or rank > best[0]:
            best = rank, path
    if best:
        return best[1]
    if trouble:
        raise trouble


def seconds(value):
    """Unix seconds from seconds, or from milliseconds and finer units."""
    try:
        value = float(value)
    except (TypeError, ValueError):
        return 0
    while value > 1e11:
        value /= 1000
    return int(value)


# One file --------------------------------------------------------------------------


def rollout(path, codex):
    """A Codex session file, also after Codex compressed or archived it."""
    if not path:
        return None
    path = Path(path)
    for place in (path, codex / "archived_sessions" / path.name):
        plain = place.with_name(place.name.removesuffix(".zst"))
        for option in (place, plain, plain.with_name(plain.name + ".zst")):
            if option.is_file():
                return option
    return None


# What to tell a person --------------------------------------------------------------

KEPT = "Findhound kept what it had."
CHANGED = "changed how it saves conversations"


# Settings and a "Needs you" result offer a folder picker for a problem that says this.
CHOOSE = "Choose folder here or in Settings."


def explain(kind, err=None):
    """What happened, then on a second line what to do. One line means just wait."""
    name = NAMES.get(kind, kind)
    said = str(err or "").lower()
    if isinstance(err, Moved) and err.args[:1] == ("several",):
        places = " and ".join(err.args[1:])
        return (
            f"{name}'s data is in more than one place: {places}. {KEPT}\n"
            f"Pick the one you use. Click {CHOOSE}"
        )
    if isinstance(err, Changed) or "locked" in said or "busy" in said:
        return (
            f"{name} was busy during the last check. {KEPT} It tries again next time."
        )
    if isinstance(err, PermissionError) or getattr(err, "errno", 0) == errno.EPERM:
        return (
            f"Findhound is not allowed to read {err.filename or name}. {KEPT}\n"
            "Allow access to that folder, then refresh Findhound."
        )
    if "malformed" in said or "not a database" in said or "disk i/o" in said:
        return (
            f"{name}'s database is damaged. {KEPT}\n"
            f"Open {name} so it can repair its database, then refresh Findhound."
        )
    if err is None or isinstance(err, FileNotFoundError):
        fix = f" If you moved its folder, click {CHOOSE}"
        return (
            f"{name}'s conversations are not where Findhound last found them. {KEPT}\n"
            f"Open {name} once, then refresh Findhound." + (fix if kind in NAMES else "")
        )
    return (
        f"{name} {CHANGED}, so new ones are missing here. "
        f"{KEPT}\nUpdate Findhound. If it is up to date, report this: "
        f"{type(err).__name__}: {str(err)[:120]}"
    )


def holds(kind, folder):
    """Whether an app's data is directly in this folder."""
    try:
        if kind == "claude-code":
            for path in list(folder.glob("projects/*/*.jsonl"))[:20]:
                with path.open("rb") as f:
                    if b'"sessionId"' in f.read(65536):
                        return True
            return False
        files = SIGNATURES[kind][0]
        if kind == "codex":
            files = (*files, "sessions/*/*/*/rollout-*", "archived_sessions/rollout-*")
        return any(p.is_file() for f in files for p in folder.glob(f))
    except OSError:
        return False


def fit(kind, folder):
    """The app's own folder, when a person picked it, one inside it or one around it."""
    home = Path.home().resolve()
    for option in (folder, *folder.parents[:2]):
        if option == home or option in home.parents:
            break
        if holds(kind, option):
            return option
    inside = []
    if folder != Path(folder.anchor):
        # Looking in Documents or Desktop makes macOS ask for permission.
        inside = [
            p
            for p in sorted(folder.glob(".*" if folder == home else "*"))
            if p.is_dir() and holds(kind, p)
        ]
    if len(inside) > 1:
        names = " and ".join(p.name for p in inside[:3])
        raise ValueError(f"{NAMES[kind]} is in {names} there. Choose one of them.")
    if not inside:
        raise ValueError(f"No {NAMES[kind]} conversations in {folder}")
    return inside[0]


def locate(kind, folder):
    """Save a folder that a person chose, after checking that the data is in it."""
    folder = fit(kind, Path(folder).expanduser().resolve())
    path = store.ROOT / "overrides.json"
    try:
        data = json.loads(path.read_bytes())
    except FileNotFoundError:
        data = {}
    if not isinstance(data, dict):
        raise ValueError(f"Fix {path} first")
    places = data.get("places")
    data["places"] = {**(places if isinstance(places, dict) else {}), kind: str(folder)}
    store.ROOT.mkdir(parents=True, exist_ok=True, mode=0o700)
    new = path.with_name(".overrides.new")
    new.write_text(json.dumps(data, indent=2) + "\n")
    os.replace(new, path)
    return folder
