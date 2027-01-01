"""Bounded local catch-up. No network access, model invocations or uploads."""

import argparse
from contextlib import redirect_stdout
import fcntl
import io
import json
import os
from pathlib import Path
import plistlib
import re
import subprocess
import sys
import time

import locate
import sources as s
import store

LABEL = "lc.sam.recall.index"
PLIST = Path.home() / "Library/LaunchAgents" / (LABEL + ".plist")
NO_CACHE = "PYTHONDONTWRITEBYTECODE"
KINDS = ("codex", "claude-code", "opencode", "t3", "antigravity")
# Raise this when a reader learns a new format, so files that seemed empty to the
# older reader are read again.
READER = 3
LIMIT = 2000
# Settings of the apps that move their data. A scheduled job doesn't get them from
# the shell, so they are saved when the schedule is turned on.
VARIABLES = (
    "CODEX_HOME",
    "CODEX_SQLITE_HOME",
    "CLAUDE_CONFIG_DIR",
    "T3CODE_HOME",
    "OPENCODE_DB",
    "XDG_DATA_HOME",
)


def lasting(path):
    """Homebrew deletes a version's own folder on upgrade. Use the link it keeps."""
    return re.sub(r"/Cellar/([^/]+)/[^/]+/", r"/opt/\1/", str(path))


# Each collector yields an origin, a version, a loader and a function that returns
# current tags. A status can change while the version stays the same.
def capture(fn, *args, **extra):
    output = io.StringIO()
    s.seen.clear()
    with redirect_stdout(output):
        fn(*args, **extra)
    if output.getvalue():
        return json.loads(output.getvalue())


def codex():
    with s.codex_databases() as (db, messages):
        if not db:
            raise locate.Moved("No Codex history on this computer")
        tags = s.codex_tags(db)
        for uid, title, name, updated, path, cwd in s.codex_threads(db):

            def load():
                parts = [cwd or "", title or ""]
                file = locate.rollout(path, s.DB)
                prompts, said = s.codex_prompts(messages, uid, path, 160, file)
                about = tags(uid)
                for text in prompts:
                    parts.append(text[:2500])
                    if sum(map(len, parts)) >= 32000:
                        break
                return capture(
                    s.emit,
                    "Codex",
                    uid,
                    name or title,
                    s.codex_when(about, said, updated),
                    " ".join(parts),
                    file,
                    tags=about,
                    bare=not prompts,
                )

            yield uid, updated, load, lambda _: tags(uid)


# Reading a larger transcript takes long, so it is read again once a day at most.
LARGE = 32000000


def claude():
    paths = []
    for path in s.claude_paths():
        if not path.is_symlink():
            info = path.stat()
            day = 86400 * 10**9
            when = info.st_mtime_ns
            paths.append(
                (when, path, when // day * day if info.st_size > LARGE else when)
            )
    if not paths:
        raise locate.Moved("No Claude Code history on this computer")
    for _, path, version in sorted(paths, reverse=True):
        yield (
            str(path),
            version,
            lambda: capture(s.transcript, path, "Claude Code"),
            lambda old: s.claude_status(s.session_id(path), old),
        )


def opencode_rows(db):
    """Yield (id, title, updated in ms, folder, parent, query for prompts) from either layout.

    OpenCode 2 writes to new tables and leaves the old ones as they were.
    """
    new, old = locate.columns(db, "session_v2"), locate.columns(db, "session")
    if not new and not old:
        raise locate.NewFormat("no OpenCode session table")
    main = lambda has: "parent_id" if "parent_id" in has else "NULL"
    done = set()
    if new:
        sent = locate.columns(db, "session_message")
        sent = "time_created" if "time_created" in sent else "NULL"
        done = {uid for (uid,) in db.execute("SELECT id FROM session_v2")}
        for uid, title, when, cwd, main_id in db.execute(
            f"SELECT id,title,time_updated,directory,{main(new)} FROM session_v2 WHERE time_archived IS NULL ORDER BY time_updated DESC"
        ):
            yield (
                uid,
                title,
                when,
                cwd,
                main_id,
                f"""SELECT CASE WHEN json_valid(data) THEN json_extract(data,'$.text') END,
                {sent} FROM session_message WHERE session_id=? AND type='user'
                ORDER BY seq DESC LIMIT 64""",
            )
    if old:
        for uid, title, when, cwd, main_id in db.execute(
            f"SELECT id,title,time_updated,directory,{main(old)} FROM session WHERE time_archived IS NULL ORDER BY time_updated DESC"
        ):
            if uid not in done:
                yield (
                    uid,
                    title,
                    when,
                    cwd,
                    main_id,
                    """SELECT json_extract(p.data,'$.text'),p.time_created FROM part p JOIN message m ON m.id=p.message_id
                    WHERE p.session_id=? AND json_valid(p.data) AND json_valid(m.data)
                    AND json_extract(m.data,'$.role')='user' AND json_extract(p.data,'$.type')='text'
                    ORDER BY p.time_created DESC LIMIT 64""",
                )


def opencode():
    paths = locate.databases("opencode", s.HOME)
    if not paths:
        raise locate.Moved("No OpenCode history on this computer")
    trouble, worked = None, False
    for path in sorted(paths, key=lambda p: p.stat().st_mtime, reverse=True):
        try:
            with locate.reading(path) as db:
                for uid, title, when, cwd, main_id, query in opencode_rows(db):

                    def tags(_=None):
                        return s.t.make(
                            project=s.t.folder(cwd),
                            repo=s.t.repo(cwd),
                            status=s.t.status(),
                            label=s.AUTOMATIC if main_id else None,
                        )

                    def load():
                        found = db.execute(query, (uid,)).fetchall()
                        body = " ".join((row[0] or "")[:1500] for row in found)
                        return capture(
                            s.emit,
                            "OpenCode",
                            uid,
                            title,
                            0 if main_id else s.spoken(found, when),
                            body,
                            tags=tags(),
                            bare=not body,
                        )

                    yield uid, when, load, tags
            worked = True
        except locate.FAILURES as err:
            trouble = err
    if trouble and not worked:
        raise trouble


def t3():
    with s.t3_threads() as threads:
        found = False
        for uid, title, when, prompts, project, fields in threads:
            found = True

            def tags(_=None):
                return s.t3_tags(project, fields)

            def load():
                found = prompts().fetchall()
                body = " ".join((row[0] or "")[:1500] for row in found)
                return capture(
                    s.emit,
                    "T3",
                    uid,
                    title,
                    s.spoken(found, when),
                    body,
                    tags=tags(),
                    bare=not body,
                )

            yield uid, when, load, tags
    if not found:
        raise locate.Moved("No T3 history on this computer")


def antigravity():
    if not locate.databases("antigravity", s.HOME):
        raise locate.Moved("No Antigravity history on this computer")
    for uid, title, when, preview, tags in s.newest(s.antigravity_rows()):

        def load():
            return capture(
                s.emit,
                "Antigravity",
                uid,
                title,
                when,
                preview,
                tags=tags,
                bare=not preview,
            )

        yield uid, when, load, lambda _: tags


# The part of a full refresh that covers each source.
# A full refresh does not read OpenCode.
PARTS = {
    "codex": "local:Codex",
    "claude-code": "local:Claude Code",
    "t3": "local:T3",
    "antigravity": "local:Antigravity",
}
EVERY = 14 * 60


def tick(kind, batch, recent=False):
    """Update one source. A problem is saved, so the apps can show it."""
    with store.opened() as db:
        since = 0
        if recent and kind in PARTS:
            row = db.execute(
                "SELECT synced FROM snapshots WHERE name=?", (PARTS[kind],)
            ).fetchone()
            # Allow for conversations that changed while that scan was running.
            since = max(0, row[0] - 3600) if row else 0
        try:
            update(db, kind, batch, since)
        except locate.FAILURES as err:
            name = "depth:" + kind
            used = db.execute(
                "SELECT 1 FROM records WHERE snapshot=?", (name,)
            ).fetchone()
            # An app that was never used here is not a problem to report.
            if used or not isinstance(err, FileNotFoundError):
                report(db, name, locate.explain(kind, err))
            raise


def report(db, name, problem):
    """Save a problem once. Saving it again would make every client reload."""
    row = db.execute("SELECT error FROM snapshots WHERE name=?", (name,)).fetchone()
    if (row[0] if row else None) != problem:
        with store.change(db):
            store.note(db, name, error=problem)


def silent(kind, origin, found):
    """The messages are there, and yet none could be read."""
    if not found:
        return kind == "claude-code" and Path(origin).stat().st_size > s.EMPTY
    # Codex can list a thread whose file a cleanup deleted. That is no new format.
    return bool(found.get("bare")) and (kind != "codex" or "File" in found["links"])


def auto():
    """Add conversations that changed since the last full refresh.

    The palette runs this while an app is open. Only the changed ones are kept
    here, so the index stays small. Failures stay quiet, because most computers
    have only some of these apps.
    """
    last = store.ROOT / ".auto"
    if last.exists() and 0 <= time.time() - last.stat().st_mtime < EVERY:
        return
    last.touch()
    chosen = s.read_json(store.ROOT / "preferences.json").get("index", {})
    scheduled = (
        plistlib.loads(PLIST.read_bytes())["ProgramArguments"] if PLIST.exists() else []
    )
    for kind in KINDS:
        if chosen.get(kind, True) and kind not in scheduled:
            try:
                tick(kind, 50, recent=True)
            except locate.FAILURES as err:
                print(kind, "unavailable:", type(err).__name__, file=sys.stderr)


def update(db, kind, batch, since=0):
    name = "depth:" + kind
    old = {r["origin"]: r for r in store.rows(db, name)}
    empty = dict(
        db.execute("SELECT origin,version FROM skipped WHERE snapshot=?", (name,))
    )
    fresh = empty.pop("", None) != READER
    if fresh:
        empty = {}
        # Read again in batches, like something new. Their dates follow an older rule.
        old = {origin: {**row, "version": None} for origin, row in old.items()}
    before = dict(empty)
    new = {}
    count = blank = failed = 0
    trouble = None
    for origin, version, load, tags in {
        "codex": codex,
        "claude-code": claude,
        "opencode": opencode,
        "t3": t3,
        "antigravity": antigravity,
    }[kind]():
        row = old.get(origin)
        if since and s.stamp(version) < since and not (row and row["version"] is None):
            # A full refresh has this one. Keep a copy made here before, because
            # leaving it out would look like the app lost it.
            if row:
                new[origin] = row
            continue
        if empty.get(origin) == version:
            if row := old.get(origin):
                new[origin] = row
            continue
        row = old.get(origin)
        if count < batch and (not row or row["version"] != version):
            count += 1
            try:
                found = load()
            except locate.FAILURES as err:
                # This one keeps its old copy. The next run tries it again.
                trouble, failed = err, failed + 1
                found = None
            else:
                blank += silent(kind, origin, found)
                if not found:
                    empty[origin] = version
            if found:
                trusted = row and row["version"] is not None
                have = row and (row["updated"] if trusted else 0, len(row["text"]))
                choice = store.prefer(have, found)
                if choice == "old":
                    found = {**row}
                elif choice == "text":
                    found.update(key=row["key"], text=row["text"])
                found.pop("bare", None)
                row = {**found, "origin": origin, "version": version}
        elif row:
            row = {**row, "tags": tags(row["tags"])}
        if row:
            new[origin] = row
        if len(new) >= LIMIT:
            break
    if failed and failed == count:
        raise trouble
    if kind == "antigravity":
        for uid in s.antigravity_files():
            if uid in old:
                new.setdefault(uid, old[uid])
    if old and not new:
        raise locate.Moved("Every conversation is gone")
    problem = None
    if blank >= 5 and blank > count * 0.8 and old:
        problem = locate.explain(
            kind, locate.NewFormat(f"{blank} of {count} chats without messages")
        )
    error = db.execute("SELECT error FROM snapshots WHERE name=?", (name,)).fetchone()
    error = error[0] if error else None
    # Nothing new was read, so an earlier format problem is still open.
    if not count and error and not problem and locate.CHANGED in error:
        problem = error
    lost = {
        origin
        for (origin,) in db.execute(
            "SELECT origin FROM records WHERE snapshot=? AND id IN (SELECT id FROM lost)",
            (name,),
        )
    }
    listed = {origin: row for origin, row in old.items() if origin not in lost}
    if listed != new or empty != before or fresh or error != problem or lost & {*new}:
        with store.change(db):
            db.execute("DELETE FROM skipped WHERE snapshot=?", (name,))
            db.executemany(
                "INSERT OR REPLACE INTO skipped VALUES (?,?,?)",
                [
                    (name, origin, version)
                    for origin, version in [*empty.items(), ("", READER)]
                ],
            )
            # At the limit, the oldest leave to make room. That is not a loss.
            store.replace(db, name, new.values(), guard=len(new) < LIMIT, error=problem)
    print(kind, "processed", count, "indexed", len(new))


def main(args):
    parser = argparse.ArgumentParser(prog="findhound config background")
    parser.add_argument(
        "action", choices=["run", "auto", "refresh", "enable", "stop", "status", "clear"]
    )
    parser.add_argument("sources", nargs="*", metavar="SOURCE", help=", ".join(KINDS))
    parser.add_argument("--batch", type=int, default=12)
    a = parser.parse_args(args)
    if not 1 <= a.batch <= 50 or any(k not in KINDS for k in a.sources):
        parser.error(f"Use {', '.join(KINDS)} and a batch from 1 to 50")
    if a.action in ("enable", "run", "clear") and not a.sources:
        parser.error("Choose local sources explicitly")
    os.umask(0o077)
    s.body_limit = 32000
    s.configured = True
    service = "gui/" + str(os.getuid())
    if a.action == "status":
        print(
            plistlib.loads(PLIST.read_bytes())["ProgramArguments"]
            if PLIST.exists()
            else "Off"
        )
    elif a.action == "enable":
        if sys.platform != "darwin" or PLIST.exists():
            parser.error("Requires macOS. Stop any existing schedule before enabling.")
        if "/AppTranslocation/" in __file__:
            # macOS runs a download from a temporary copy until it is moved.
            parser.error("Move the app to your Applications folder, then open it again.")
        PLIST.parent.mkdir(parents=True, exist_ok=True)
        with PLIST.open("xb") as f:
            plistlib.dump(
                dict(
                    Label=LABEL,
                    ProgramArguments=[
                        lasting(sys.executable),
                        lasting(Path(__file__).resolve()),
                        "run",
                        *a.sources,
                        "--batch",
                        str(a.batch),
                    ],
                    EnvironmentVariables={
                        "RECALL_HOME": str(store.ROOT),
                        # NO_CACHE is set by the packaged app, which must not change on disk.
                        **{
                            k: os.environ[k]
                            for k in (*VARIABLES, NO_CACHE)
                            if os.environ.get(k)
                        },
                    },
                    ProcessType="Background",
                    Nice=15,
                    StartInterval=900,
                    RunAtLoad=True,
                ),
                f,
            )
        try:
            subprocess.run(["launchctl", "bootstrap", service, str(PLIST)], check=True)
        except Exception:
            PLIST.unlink()
            raise
    elif a.action == "stop" and PLIST.exists():
        subprocess.run(["launchctl", "bootout", service + "/" + LABEL], check=True)
        PLIST.unlink()
    elif a.action == "auto":
        store.ROOT.mkdir(parents=True, exist_ok=True, mode=0o700)
        os.nice(15)
        with (store.ROOT / ".depth-lock").open("a") as f:
            try:
                fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                return  # Another open app is already on it.
            auto()
    elif a.action == "refresh":
        # What sources.py has no reader for. The refresh script runs this.
        chosen = s.read_json(store.ROOT / "preferences.json").get("index", {})
        with (store.ROOT / ".depth-lock").open("a") as f:
            fcntl.flock(f, fcntl.LOCK_EX)
            for kind in KINDS:
                if kind in PARTS or not chosen.get(kind, True):
                    continue
                try:
                    tick(kind, LIMIT)
                except FileNotFoundError:
                    pass  # Not used on this computer, or tick saved the problem.
    elif a.action in ("run", "clear"):
        store.ROOT.mkdir(parents=True, exist_ok=True, mode=0o700)
        with (store.ROOT / ".depth-lock").open("a") as f:
            fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
            failed = False
            for kind in dict.fromkeys(a.sources):
                if a.action == "clear":
                    with store.opened() as db, store.change(db):
                        store.remove(db, "depth:" + kind)
                    continue
                try:
                    tick(kind, a.batch)
                except locate.FAILURES as err:
                    # The other sources still run. An app can be on before its first use.
                    print(kind, "unavailable:", type(err).__name__, file=sys.stderr)
                    failed = True
            if failed:
                sys.exit(1)


if __name__ == "__main__":
    main(sys.argv[1:])
