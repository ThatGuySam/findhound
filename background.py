"""Bounded local catch-up. No network access, model invocations or uploads."""

import argparse
from contextlib import ExitStack, closing, redirect_stdout
import fcntl
import io
import json
import os
from pathlib import Path
import plistlib
import sqlite3
import subprocess
import sys
import time
import sources as s
import store

LABEL = "lc.sam.recall.index"
PLIST = Path.home() / "Library/LaunchAgents" / (LABEL + ".plist")
KINDS = ("codex", "claude-code", "opencode", "t3", "antigravity")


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
    with (
        closing(s.connect(max(s.DB.glob("state_*.sqlite")))) as db,
        closing(s.connect(max(s.DB.glob("thread_history_*.sqlite")))) as messages,
    ):
        tags = s.codex_tags(db)
        for uid, title, name, updated, path, cwd in db.execute(
            "SELECT id,title,name,updated_at,rollout_path,cwd FROM threads WHERE source NOT LIKE '%guardian%' ORDER BY updated_at DESC"
        ):

            def load():
                parts = [cwd or "", title or ""]
                for (raw,) in messages.execute(
                    "SELECT item_json FROM thread_items WHERE thread_id=? AND item_type='userMessage' ORDER BY rollout_ordinal DESC LIMIT 160",
                    (uid,),
                ):
                    for item in json.loads(raw).get("content", []):
                        text = item.get("text", "")
                        if not text.startswith(("<", "# AGENTS.md")):
                            parts.append(text[:2500])
                    if sum(map(len, parts)) >= 32000:
                        break
                return capture(
                    s.emit,
                    "Codex",
                    uid,
                    name or title,
                    updated,
                    " ".join(parts),
                    Path(path) if path and Path(path).is_file() else None,
                    tags=tags(uid),
                )

            yield uid, updated, load, lambda _: tags(uid)


def claude():
    paths = [
        (p.stat().st_mtime_ns, p)
        for p in (s.HOME / ".claude/projects").rglob("*.jsonl")
        if p.is_file() and not p.is_symlink()
    ]
    for when, path in sorted(paths, reverse=True):
        if path.stat().st_size < 32000000:
            yield (
                str(path),
                when,
                lambda: capture(s.transcript, path, "Claude Code"),
                lambda old: s.claude_status(s.session_id(path), old),
            )


def opencode():
    with closing(s.connect(s.HOME / ".local/share/opencode/opencode.db")) as db:
        for uid, title, when, cwd in db.execute(
            "SELECT id,title,time_updated,directory FROM session WHERE time_archived IS NULL ORDER BY time_updated DESC"
        ):

            def tags(_=None):
                return s.t.make(
                    project=s.t.folder(cwd), repo=s.t.repo(cwd), status=s.t.status()
                )

            def load():
                chunks = db.execute(
                    """SELECT json_extract(p.data,'$.text') FROM part p JOIN message m ON m.id=p.message_id
                WHERE p.session_id=? AND json_extract(m.data,'$.role')='user' AND json_extract(p.data,'$.type')='text'
                ORDER BY p.time_created DESC LIMIT 64""",
                    (uid,),
                )
                return capture(
                    s.emit,
                    "OpenCode",
                    uid,
                    title,
                    when // 1000,
                    " ".join((v or "")[:1500] for (v,) in chunks),
                    tags=tags(),
                )

            yield uid, when, load, tags


def newest(rows):
    """Newest first, with one row per ID. T3 keeps older copies of some threads."""
    done = set()
    for row in sorted(rows, key=lambda r: s.stamp(r[2]), reverse=True):
        if row[0] not in done:
            done.add(row[0])
            yield row


def t3():
    paths = sorted(s.HOME.glob(".t3*/userdata/state*.sqlite"), reverse=True)
    if not paths:
        raise FileNotFoundError("No T3 history on this computer")
    with ExitStack() as stack:
        rows = []
        for path in paths:
            rows += s.t3_rows(stack.enter_context(closing(s.connect(path))))
        for uid, title, when, prompts, project, fields in newest(rows):

            def tags(_=None):
                return s.t3_tags(project, fields)

            def load():
                body = " ".join((text or "")[:1500] for (text,) in prompts())
                return capture(s.emit, "T3", uid, title, when, body, tags=tags())

            yield uid, when, load, tags


def antigravity():
    if not any(s.HOME.glob(".gemini/antigravity*/conversation_summaries.db")):
        raise FileNotFoundError("No Antigravity history on this computer")
    for uid, title, when, preview, tags in newest(s.antigravity_rows()):

        def load():
            return capture(s.emit, "Antigravity", uid, title, when, preview, tags=tags)

        yield uid, when, load, lambda _: tags


# The part of a full refresh that covers each source, and how to read its versions.
# A full refresh does not read OpenCode.
PARTS = {
    "codex": "local:Codex",
    "claude-code": "local:Claude Code",
    "t3": "local:T3",
    "antigravity": "local:Antigravity",
}
SECONDS = {"claude-code": 1e9, "opencode": 1e3}
EVERY = 14 * 60


def tick(kind, batch, recent=False):
    with store.opened() as db:
        since = 0
        if recent and kind in PARTS:
            row = db.execute(
                "SELECT synced FROM snapshots WHERE name=?", (PARTS[kind],)
            ).fetchone()
            # Allow for conversations that changed while that scan was running.
            since = max(0, row[0] - 3600) if row else 0
        update(db, kind, batch, since)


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
            except (OSError, sqlite3.Error, ValueError, KeyError, TypeError) as err:
                print(kind, "unavailable:", type(err).__name__, file=sys.stderr)


def update(db, kind, batch, since=0):
    name = "depth:" + kind
    old = {r["origin"]: r for r in store.rows(db, name)}
    empty = dict(
        db.execute("SELECT origin,version FROM skipped WHERE snapshot=?", (name,))
    )
    known = len(empty)
    new = {}
    count = 0
    for origin, version, load, tags in {
        "codex": codex,
        "claude-code": claude,
        "opencode": opencode,
        "t3": t3,
        "antigravity": antigravity,
    }[kind]():
        if since and s.stamp(version) / SECONDS.get(kind, 1) < since:
            break  # Newest first, so a full refresh has the rest.
        if empty.get(origin) == version:
            continue
        row = old.get(origin)
        if count < batch and (not row or row["version"] != version):
            row = load()
            count += 1
            if not row:
                empty[origin] = version
            if row:
                row.update(origin=origin, version=version)
        elif row:
            row = {**row, "tags": tags(row["tags"])}
        if row:
            new[origin] = row
        if len(new) >= 2000:
            break
    if old != new or len(empty) != known:
        with store.change(db):
            db.executemany(
                "INSERT OR REPLACE INTO skipped VALUES (?,?,?)",
                [(name, origin, version) for origin, version in empty.items()],
            )
            store.replace(db, name, new.values())
    print(kind, "processed", count, "indexed", len(new))


def main(args):
    parser = argparse.ArgumentParser(prog="recall config background")
    parser.add_argument(
        "action", choices=["run", "auto", "enable", "stop", "status", "clear"]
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
        PLIST.parent.mkdir(parents=True, exist_ok=True)
        with PLIST.open("xb") as f:
            plistlib.dump(
                dict(
                    Label=LABEL,
                    ProgramArguments=[
                        sys.executable,
                        str(Path(__file__).resolve()),
                        "run",
                        *a.sources,
                        "--batch",
                        str(a.batch),
                    ],
                    EnvironmentVariables={"RECALL_HOME": str(store.ROOT)},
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
                except (OSError, sqlite3.Error, ValueError, KeyError, TypeError) as err:
                    # The other sources still run. An app can be on before its first use.
                    print(kind, "unavailable:", type(err).__name__, file=sys.stderr)
                    failed = True
            if failed:
                sys.exit(1)


if __name__ == "__main__":
    main(sys.argv[1:])
