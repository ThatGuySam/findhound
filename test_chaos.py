"""Break fake copies of every app's data, the way app updates and cleanups do.

Each case starts from five healthy apps that Findhound has already read. It breaks one
of them, adds a chat, and reads everything again. Afterwards:

- every chat that nobody deleted is still found by its words
- chats added to the other apps are found
- Findhound either finds the new chat of the broken app too, or says what is wrong
- nothing in the apps' own folders has changed

Run `python3 test_chaos.py --report` for a table. CHAOS_APP tests another checkout.
"""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest

APP = Path(os.environ.get("CHAOS_APP") or Path(__file__).resolve().parent)
COUNT = 12
WHEN = 1790000000
SUPPORT = "Library/Application Support"


def uid(app, n):
    return f"{app:08d}-0000-4000-8000-{n:012d}"


def sql(path, *lines):
    path.parent.mkdir(parents=True, exist_ok=True)
    with closing(sqlite3.connect(path)) as db, db:
        db.execute("PRAGMA journal_mode=WAL")  # As all of these apps do.
        for line in lines:
            db.execute(*line) if isinstance(line, tuple) else db.execute(line)


class World:
    """A home folder with five apps. Words in chat n of an app are app-word-n."""

    def __init__(self, home):
        self.home = home
        self.env = {
            "PATH": os.environ["PATH"],
            "HOME": str(home),
            "RECALL_HOME": str(home / "recall"),
            "FINDER_ROOTS": "",
            "PYTHONDONTWRITEBYTECODE": "1",
        }
        self.codex_db = home / ".codex/state_5.sqlite"
        self.codex_text = home / ".codex/thread_history_1.sqlite"
        self.t3_db = home / ".t3/userdata/statev2.sqlite"
        self.open_db = home / ".local/share/opencode/opencode.db"
        self.anti_db = home / ".gemini/antigravity/conversation_summaries.db"
        sql(
            self.codex_db,
            "CREATE TABLE threads(id,title,name,updated_at,rollout_path,cwd,source,archived)",
        )
        sql(
            self.codex_text,
            "CREATE TABLE thread_items(thread_id,item_type,item_json,rollout_ordinal)",
        )
        sql(
            self.t3_db,
            "CREATE TABLE orchestration_v2_projection_threads(thread_id,title,updated_at,project_id,archived_at,deleted_at,payload_json)",
            "CREATE TABLE orchestration_v2_projection_messages(thread_id,role,payload_json,created_at)",
        )
        sql(
            self.open_db,
            "CREATE TABLE session(id,title,time_updated,directory,time_archived)",
            "CREATE TABLE message(id,session_id,data)",
            "CREATE TABLE part(message_id,session_id,time_created,data)",
        )
        sql(
            self.anti_db,
            "CREATE TABLE conversation_summaries(conversation_id,title,preview,last_modified_time)",
        )
        self.chats = {a: set() for a in ADD}
        for app in ADD:
            for n in range(COUNT):
                self.add(app, n)

    def add(self, app, n, **where):
        ADD[app](self, n, **where)
        self.chats[app].add(n)

    def rollout(self, n):
        return self.home / f".codex/sessions/2026/rollout-{uid(1, n)}.jsonl"

    def claude_file(self, n, root=".claude"):
        return self.home / root / f"projects/-work/{uid(5, n)}.jsonl"

    def python(self, *args, **extra):
        return subprocess.run(
            [sys.executable, *args],
            cwd=APP,
            env=self.env,
            capture_output=True,
            text=True,
            timeout=60,
            **extra,
        )

    def read(self):
        """Everything Findhound runs: a full refresh, then the schedule."""
        scan = self.python("sources.py")
        saved = self.python("store.py", "ingest", "local", input=scan.stdout)
        kinds = ["codex", "claude-code", "opencode", "t3", "antigravity"]
        more = self.python("background.py", "run", *kinds, "--batch", "50")
        self.log = scan.stderr + saved.stderr + more.stderr

    def found(self):
        with closing(sqlite3.connect(self.home / "recall/findhound.sqlite")) as db:
            text = {
                word
                for (title, body) in db.execute("SELECT title,text FROM catalog")
                for word in f"{title} {body}".split()
            }
            errors = [
                e
                for (e,) in db.execute(
                    "SELECT error FROM snapshots WHERE error IS NOT NULL"
                )
            ]
        return text, errors

    def apps(self):
        """Every file of the apps, with its content."""
        return {
            str(p.relative_to(self.home)): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in self.home.rglob("*")
            if p.is_file() and "recall" not in p.relative_to(self.home).parts
        }


def word(app, n):
    return f"{app}-word-{n}"


def add_codex(w, n, db=None, text=None, file="events", indexed=True):
    id, path = uid(1, n), w.rollout(n)
    path.parent.mkdir(parents=True, exist_ok=True)
    said = word("codex", n)
    lines = [
        {"type": "session_meta", "payload": {"id": id, "cwd": "/work"}},
        {"payload": {"type": "user_message", "message": said}}
        if file == "events"
        else {
            "payload": {
                "type": "item_completed",
                "item": {"type": "UserMessage", "content": [{"text": said}]},
            }
        },
    ]
    path.write_text("".join(json.dumps(x) + "\n" for x in lines))
    row = (id, f"codex chat {n}", "", WHEN + n, str(path), "/work", "cli", 0)
    sql(db or w.codex_db, ("INSERT INTO threads VALUES (?,?,?,?,?,?,?,?)", row))
    if indexed:
        item = json.dumps({"content": [{"type": "text", "text": said}]})
        sql(
            text or w.codex_text,
            (
                "INSERT INTO thread_items VALUES (?,'userMessage',?,1)",
                (id, item),
            ),
        )


def add_t3(w, n, db=None):
    v2 = "orchestration_v2_projection_"
    said = json.dumps({"text": word("t3", n)})
    sql(
        db or w.t3_db,
        (
            f"INSERT INTO {v2}threads VALUES (?,?,?,NULL,NULL,NULL,'{{}}')",
            (uid(2, n), f"t3 chat {n}", WHEN + n),
        ),
        (f"INSERT INTO {v2}messages VALUES (?,'user',?,1)", (uid(2, n), said)),
    )


def add_opencode(w, n, db=None):
    id = f"ses_{n:08d}"
    said = json.dumps({"type": "text", "text": word("opencode", n)})
    sql(
        db or w.open_db,
        (
            "INSERT INTO session VALUES (?,?,?,'/work',NULL)",
            (id, f"opencode chat {n}", (WHEN + n) * 1000),
        ),
        ('INSERT INTO message VALUES (?,?,\'{"role":"user"}\')', (f"m{n}", id)),
        ("INSERT INTO part VALUES (?,?,1,?)", (f"m{n}", id, said)),
    )


def add_antigravity(w, n, db=None):
    db = db or w.anti_db
    row = (uid(4, n), f"antigravity chat {n}", word("antigravity", n), WHEN + n)
    sql(db, ("INSERT INTO conversation_summaries VALUES (?,?,?,?)", row))
    (db.parent / "conversations").mkdir(exist_ok=True)
    (db.parent / f"conversations/{uid(4, n)}.db").write_bytes(b"sample")


def add_claude(w, n, root=".claude", kind="user", content=None):
    path = w.claude_file(n, root)
    path.parent.mkdir(parents=True, exist_ok=True)
    said = word("claude", n)
    line = {
        "type": kind,
        "cwd": "/work",
        "sessionId": uid(5, n),
        "message": {"content": content(said) if content else said},
    }
    path.write_text(json.dumps(line) + "\n" + json.dumps({"pad": "x" * 3000}) + "\n")
    os.utime(path, (WHEN + n, WHEN + n))


ADD = {
    "codex": add_codex,
    "t3": add_t3,
    "opencode": add_opencode,
    "antigravity": add_antigravity,
    "claude": add_claude,
}
NEW = 90
THREADS = (
    "CREATE TABLE threads(id,title,name,updated_at,rollout_path,cwd,source,archived)"
)


# Every case breaks one app and adds chat NEW to it where the app would now save it.
# The last word is what Findhound must do about the new chat: find it or tell.
def codex_next_version(w):
    """The list continues in state_10, which sorts before state_5."""
    db = w.home / ".codex/state_10.sqlite"
    shutil.copy(w.codex_db, db)
    w.add("codex", NEW, db=db)


def codex_rebuilding(w):
    """After damage, Codex starts a new list and has restored one chat so far."""
    w.codex_db.unlink()
    sql(w.codex_db, THREADS)
    w.add("codex", NEW)


def codex_empty_upgrade(w):
    """A new and still empty list stands beside the one in use."""
    sql(w.home / ".codex/state_6.sqlite", THREADS)
    w.add("codex", NEW)


def codex_subfolder(w):
    """The desktop app keeps its databases one folder deeper."""
    folder = w.home / ".codex/sqlite"
    folder.mkdir()
    for path in (w.codex_db, w.codex_text):
        path.rename(folder / path.name)
    w.add("codex", NEW, db=folder / w.codex_db.name, text=folder / w.codex_text.name)


def codex_moved(w):
    """The whole folder has a new name."""
    (w.home / ".config").mkdir()
    (w.home / ".codex").rename(w.home / ".config/codex")
    db = w.home / ".config/codex/state_5.sqlite"
    w.add("codex", NEW, db=db, text=db.with_name("thread_history_1.sqlite"))


def codex_no_text_index(w):
    """An older or repaired Codex has no message index."""
    w.codex_text.unlink()
    w.add("codex", NEW, indexed=False)


def codex_text_renamed(w):
    """Messages get another type name, so the index seems to hold none."""
    w.add("codex", NEW)
    sql(w.codex_text, "UPDATE thread_items SET item_type='user_input'")


def codex_new_files(w):
    """Newer session files hold finished items. The index lags behind."""
    w.add("codex", NEW, file="items", indexed=False)


def codex_odd_message(w):
    """One message is a plain string, one has no text and one is cut off."""
    w.add("codex", NEW)
    for item in ('{"content":["hi"]}', '{"content":[{"text":null}]}', '{"conte'):
        row = (uid(1, 1), item)
        sql(
            w.codex_text,
            ("INSERT INTO thread_items VALUES (?,'userMessage',?,9)", row),
        )


def codex_no_name_column(w):
    """Codex drops a column that is only nice to have."""
    w.add("codex", NEW)
    sql(w.codex_db, "ALTER TABLE threads DROP COLUMN name")


def codex_new_table(w):
    """The thread list moves to a table Findhound has never seen."""
    w.add("codex", NEW)
    sql(w.codex_db, "ALTER TABLE threads RENAME TO conversations")


def codex_milliseconds(w):
    """Times change from seconds to milliseconds."""
    w.add("codex", NEW)
    sql(w.codex_db, "UPDATE threads SET updated_at=updated_at*1000")


def codex_damaged(w):
    """A crash leaves a file full of junk."""
    w.add("codex", NEW)
    w.codex_db.write_bytes(b"x" * 8192)


def codex_two_copies(w):
    """The folder is gone, and two others hold the same chats."""
    w.add("codex", NEW)
    shutil.copytree(w.home / ".codex", w.home / ".codex-old")
    (w.home / ".codex").rename(w.home / ".codex-new")


def t3_new_tables(w):
    """T3 moves to a third set of tables."""
    w.add("t3", NEW)
    for name in ("threads", "messages"):
        sql(
            w.t3_db,
            f"ALTER TABLE orchestration_v2_projection_{name} RENAME TO orchestration_v3_{name}",
        )


def t3_renamed(w):
    """T3 gets a new name and a new folder."""
    (w.home / ".t3").rename(w.home / ".t4code")
    w.add("t3", NEW, db=w.home / ".t4code/userdata/statev2.sqlite")


def t3_old_backup(w):
    """A backup folder sorts before the one in use."""
    shutil.copytree(w.home / ".t3", w.home / ".t3-backup")
    w.add("t3", NEW)


def t3_odd_row(w):
    """One thread has blank details."""
    w.add("t3", NEW)
    sql(
        w.t3_db,
        "UPDATE orchestration_v2_projection_threads SET payload_json='' WHERE rowid=1",
    )


def t3_restored(w):
    """A failed update puts an older database back."""
    v2 = "orchestration_v2_projection_"
    sql(w.t3_db, f"DELETE FROM {v2}threads WHERE rowid>3")
    w.add("t3", NEW)


def t3_second_file_damaged(w):
    """A leftover file is damaged. The one in use is fine."""
    w.t3_db.with_name("state.sqlite").write_bytes(b"x" * 8192)
    w.add("t3", NEW)


def opencode_two(w):
    """OpenCode 2 writes to new tables and never touches the old ones again."""
    id, said = "ses_new00090", json.dumps({"text": word("opencode", NEW)})
    sql(
        w.open_db,
        "CREATE TABLE session_v2(id,title,time_updated,directory,time_archived)",
        "CREATE TABLE session_message(id,session_id,type,seq,time_created,data)",
        ("INSERT INTO session_v2 VALUES (?,'New',?,'/work',NULL)", (id, WHEN * 1000)),
        ("INSERT INTO session_message VALUES ('m',?,'user',1,1,?)", (id, said)),
    )
    w.chats["opencode"].add(NEW)


def opencode_channel(w):
    """A preview edition uses another file name."""
    db = w.open_db.with_name("opencode-preview.db")
    w.open_db.rename(db)
    w.add("opencode", NEW, db=db)


def antigravity_index_wiped(w):
    """The app empties its list. The conversations are still there."""
    sql(w.anti_db, "DELETE FROM conversation_summaries")
    w.add("antigravity", NEW)


def antigravity_folder(w):
    """The app gets a new folder name."""
    (w.home / ".gemini/antigravity").rename(w.home / ".gemini/gravity")
    db = w.home / ".gemini/gravity/conversation_summaries.db"
    w.add("antigravity", NEW, db=db)


def claude_cleanup(w):
    """Claude Code deletes sessions after 30 days."""
    for n in range(1, COUNT):
        w.claude_file(n).unlink()
    w.add("claude", NEW)


def claude_moved(w):
    """Claude Code moves its folder, as version 1.0.28 did."""
    (w.home / ".config").mkdir()
    (w.home / ".claude").rename(w.home / ".config/claude")
    w.add("claude", NEW, root=".config/claude")


def claude_types_renamed(w):
    """Every session is rewritten with another name for the person's messages."""
    for n in [*range(COUNT), NEW]:
        w.add("claude", n, kind="human")
        os.utime(w.claude_file(n), (WHEN + 500, WHEN + 500))


def claude_parts(w):
    """Messages become a list of plain strings."""
    w.add("claude", NEW, content=lambda said: [said])


def claude_set_aside(w):
    """Claude Code keeps an older copy of a session beside the current one."""
    now = w.claude_file(3)
    old = now.with_name(now.stem + ".orphaned-20261201-ab.jsonl")
    old.write_text(now.read_text().replace(word("claude", 3), "undone"))
    w.add("claude", NEW)


CASES = {
    codex_next_version: "find",
    codex_rebuilding: "find",
    codex_empty_upgrade: "find",
    codex_subfolder: "find",
    codex_moved: "find",
    codex_no_text_index: "find",
    codex_text_renamed: "find",
    codex_new_files: "find",
    codex_odd_message: "find",
    codex_no_name_column: "find",
    codex_new_table: "tell",
    codex_milliseconds: "find",
    codex_damaged: "tell",
    codex_two_copies: "tell",
    t3_new_tables: "tell",
    t3_renamed: "find",
    t3_old_backup: "find",
    t3_odd_row: "find",
    t3_restored: "find",
    t3_second_file_damaged: "find",
    opencode_two: "find",
    opencode_channel: "find",
    antigravity_index_wiped: "find",
    antigravity_folder: "tell",
    claude_cleanup: "find",
    claude_moved: "find",
    claude_types_renamed: "tell",
    claude_parts: "find",
    claude_set_aside: "find",
}


def play(case):
    """Return what went wrong. An empty list means that Findhound coped."""
    broken = case.__name__.split("_")[0]
    with tempfile.TemporaryDirectory() as folder:
        w = World(Path(folder).resolve())
        w.read()
        text, errors = w.found()
        healthy = {word(a, n) for a in ADD for n in w.chats[a]}
        if errors or healthy - text:
            return ["not healthy at the start"]
        case(w)
        for app in ADD:
            if app != broken:
                w.add(app, NEW)
        before = w.apps()
        w.read()
        text, errors = w.found()
        wrong = []
        old = {word(broken, n) for n in w.chats[broken] if n != NEW} - text
        if old:
            wrong.append(f"{len(old)} of {COUNT} old chats lost")
        others = {word(a, NEW) for a in ADD if a != broken} - text
        if others:
            wrong.append(f"new chats of {len(others)} other apps missing")
        new = word(broken, NEW) in text
        told = any("\n" in e for e in errors)
        if CASES[case] == "find" and not new:
            wrong.append("new chat " + ("not found" if told else "silently missing"))
        if CASES[case] == "tell" and not new and not told:
            wrong.append("says nothing useful")
        if "undone" in text:
            wrong.append("shows undone text")
        after = w.apps()
        if after != before:
            wrong.append(
                f"touched {len(set(after.items()) ^ set(before.items()))} app files"
            )
        if "Traceback" in w.log:
            wrong.append("crashed")
        return wrong


# Where add() finds the database or folder of an app that moved.
MOVED = {
    "codex": lambda new: {
        "db": new / "state_5.sqlite",
        "text": new / "thread_history_1.sqlite",
    },
    "claude-code": lambda new: {"root": new},
    "t3": lambda new: {"db": new / "userdata/statev2.sqlite"},
    "opencode": lambda new: {"db": new / "opencode.db"},
    "antigravity": lambda new: {"db": new / "conversation_summaries.db"},
}


class Chaos(unittest.TestCase):
    def test_every_way_an_app_can_break(self):
        with ThreadPoolExecutor(os.cpu_count()) as pool:
            for case, wrong in zip(CASES, pool.map(play, CASES)):
                with self.subTest(case.__name__):
                    self.assertEqual(wrong, [], case.__doc__)

    def test_reads_an_app_that_is_running(self):
        """New rows sit in a separate -wal file while the app is open."""
        with tempfile.TemporaryDirectory() as folder:
            w = World(Path(folder).resolve())
            with closing(sqlite3.connect(w.codex_db)) as app:
                app.execute("PRAGMA wal_autocheckpoint=0")
                app.execute("UPDATE threads SET title='renamed-live' WHERE rowid=1")
                app.commit()
                w.read()
                self.assertIn("renamed-live", w.found()[0])
                self.assertEqual(w.found()[1], [])

    def test_deleted_chats_leave(self):
        """One deliberate deletion is respected, also when T3 keeps an old copy."""
        with tempfile.TemporaryDirectory() as folder:
            w = World(Path(folder).resolve())
            sql(
                w.t3_db.with_name("state.sqlite"),
                "CREATE TABLE projection_threads(thread_id,title,updated_at,deleted_at)",
                "CREATE TABLE projection_thread_messages(thread_id,role,text,created_at)",
                (
                    "INSERT INTO projection_threads VALUES (?,'Old copy',?,NULL)",
                    (uid(2, 4), WHEN),
                ),
            )
            w.read()
            w.claude_file(4).unlink()
            sql(
                w.t3_db,
                "UPDATE orchestration_v2_projection_threads SET deleted_at=1,title='Deleted thread' WHERE rowid=5",
            )
            w.read()
            text, errors = w.found()
            self.assertEqual(errors, [])
            for gone in (word("claude", 4), word("t3", 4), "Deleted", "copy"):
                self.assertNotIn(gone, text)
            self.assertIn(word("claude", 5), text)

    def test_kept_copies_can_be_removed_and_return(self):
        with tempfile.TemporaryDirectory() as folder:
            w = World(Path(folder).resolve())
            w.read()
            saved = {n: w.claude_file(n).read_text() for n in range(1, COUNT)}
            for n in saved:
                w.claude_file(n).unlink()
            w.read()
            self.assertIn(word("claude", 5), w.found()[0])
            # They come back, so nothing is lost any more.
            for n, body in saved.items():
                w.claude_file(n).write_text(body)
            w.read()
            self.assertIn("Removed 0", w.python("store.py", "forget").stdout)
            for n in saved:
                w.claude_file(n).unlink()
            w.read()
            w.python("store.py", "forget")
            text, _ = w.found()
            self.assertNotIn(word("claude", 5), text)
            self.assertIn(word("claude", 0), text)

    def test_choosing_a_folder_brings_every_app_back(self):
        """Documents is never searched, so only a person can say it moved there."""
        places = {
            "codex": (".codex", ""),
            "claude-code": (".claude", "projects"),
            "t3": (".t3", "userdata"),
            "opencode": (".local/share/opencode", ""),
            "antigravity": (".gemini/antigravity", ""),
        }
        ask = """
import sys
sys.path.insert(0, "native")
import settings
settings.FINDER = settings.Path(sys.executable)
settings.pick = lambda *_: sys.argv[2]
wait = settings.subprocess.Popen
settings.subprocess.Popen = lambda *a, **k: wait(*a, **k).wait()
print(settings.change("folder-" + sys.argv[1], ""), settings.lost_folders())
"""
        for kind, (old, inside) in places.items():
            with self.subTest(kind), tempfile.TemporaryDirectory() as folder:
                w = World(Path(folder).resolve())
                w.read()
                w.read()
                new = w.home / "Documents/moved" / kind
                new.parent.mkdir(parents=True)
                (w.home / old).rename(new)
                w.read()
                self.assertIn("Choose folder", " ".join(w.found()[1]))
                wrong = w.home / "Documents/other"
                wrong.mkdir()
                said = w.python("-c", ask, kind, str(wrong)).stdout
                self.assertIn("conversations in", said)
                self.assertIn("was not found", said)
                app = kind.split("-")[0]
                w.add(app, 77, **MOVED[kind](new))
                before = w.apps()
                done = w.python("-c", ask, kind, str(new / inside))
                self.assertEqual(done.stdout, "None {}\n", done.stderr)
                text, errors = w.found()
                self.assertEqual([e for e in errors if "\n" in e], [])
                self.assertEqual({word(app, n) for n in w.chats[app]} - text, set())
                self.assertEqual(w.apps(), before)

    def test_every_database_error_loses_nothing(self):
        """Fail each database call of a scan once, as a full disk or a lock would."""
        script = """
import sqlite3, sys, time
import locate, sources, background
n, real, count = int(sys.argv.pop(1)), locate.connect, 0
time.sleep = lambda _: None
class Fails(sqlite3.Connection):
    def execute(self, *a):
        global count
        count += 1
        if count == n:
            raise sqlite3.OperationalError("disk I/O error")
        return super().execute(*a)
def connect(path):
    return sqlite3.connect(path.as_uri() + "?mode=ro", uri=True, factory=Fails)
locate.connect = connect
sources.run()
print(count, file=sys.stderr)
"""
        with tempfile.TemporaryDirectory() as folder:
            w = World(Path(folder).resolve())
            w.read()
            want = {word(a, n) for a in ADD for n in w.chats[a]}
            total = int(w.python("-c", script, "0").stderr.split()[-1])
            self.assertGreater(total, 20)
            step = max(1, total // 40)
            calls = range(1, total + 1, step)
            with ThreadPoolExecutor(os.cpu_count()) as pool:
                scans = pool.map(lambda n: w.python("-c", script, str(n)), calls)
                for n, scan in zip(calls, scans):
                    self.assertNotIn("Traceback", scan.stderr)
                    w.python("store.py", "ingest", "local", input=scan.stdout)
                    self.assertEqual(want - w.found()[0], set(), f"call {n}")


def report():
    with ThreadPoolExecutor(os.cpu_count()) as pool:
        results = list(zip(CASES, pool.map(play, CASES)))
    for case, wrong in results:
        print(f"{'ok  ' if not wrong else 'FAIL'} {case.__name__}: {'; '.join(wrong)}")
    print(sum(not wrong for _, wrong in results), "of", len(results), "cases coped")


if __name__ == "__main__":
    report() if "--report" in sys.argv else unittest.main()
