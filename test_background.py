from contextlib import closing
import json
import os
import sqlite3
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import patch
import assist
import background as bg
import sources
import store


class Background(unittest.TestCase):
    def test_schedule_survives_a_homebrew_upgrade(self):
        self.assertEqual(
            bg.lasting("/opt/homebrew/Cellar/findhound/0.1.0/libexec/x.py"),
            "/opt/homebrew/opt/findhound/libexec/x.py",
        )
        self.assertEqual(bg.lasting("/tmp/findhound/x.py"), "/tmp/findhound/x.py")

    def test_batch(self):
        home = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.enterContext(patch.object(store, "ROOT", home / "store"))
        self.enterContext(patch.object(sources, "HOME", home))
        self.enterContext(patch.object(sources, "body_limit", 32000))
        p = home / ".claude/projects/demo"
        p.mkdir(parents=True)
        for i in range(3):
            (p / f"session{i}.jsonl").write_text(
                json.dumps(dict(type="user", message=dict(content="first")))
                + "\n"
                + (
                    json.dumps(dict(type="user", message=dict(content="z" * 1100)))
                    + "\n"
                )
                * 8
            )
        bg.tick("claude-code", 1)

        def rows():
            with store.opened() as db:
                return list(store.rows(db, "depth:claude-code"))

        self.assertEqual(len(rows()), 1)
        self.assertIn("first", rows()[0]["text"][6000:])
        bg.tick("claude-code", 2)
        self.assertEqual(len(rows()), 3)
        (p / "session1.jsonl").unlink()
        bg.tick("claude-code", 2)
        self.assertEqual(len(rows()), 2)

    def test_t3_and_antigravity(self):
        home = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.enterContext(patch.object(store, "ROOT", home / "store"))
        self.enterContext(patch.object(sources, "HOME", home))
        for kind in ("t3", "antigravity"):
            with self.assertRaises(FileNotFoundError):
                bg.tick(kind, 5)
        path = home / ".t3/userdata/state.sqlite"
        path.parent.mkdir(parents=True)
        with closing(sqlite3.connect(path)) as db, db:
            db.execute(
                "CREATE TABLE projection_threads (thread_id,title,updated_at,deleted_at)"
            )
            db.execute(
                "CREATE TABLE projection_thread_messages (thread_id,role,text,created_at)"
            )
            for n in (1, 2, 3):
                row = (f"thread{n}", f"Plan {n}", f"2026-01-0{n}T00:00:00Z")
                db.execute("INSERT INTO projection_threads VALUES (?,?,?,NULL)", row)
                message = (f"thread{n}", "user", f"prompt {n}", 1)
                db.execute(
                    "INSERT INTO projection_thread_messages VALUES (?,?,?,?)", message
                )
        path = home / ".gemini/antigravity/conversation_summaries.db"
        path.parent.mkdir(parents=True)
        with closing(sqlite3.connect(path)) as db, db:
            db.execute(
                "CREATE TABLE conversation_summaries (conversation_id,title,preview,last_modified_time)"
            )
            db.execute(
                "INSERT INTO conversation_summaries VALUES ('chat1','Trip','a preview',1)"
            )

        def rows(kind):
            with store.opened() as db:
                return {r["uid"]: r["text"] for r in store.rows(db, "depth:" + kind)}

        bg.tick("t3", 2)
        self.assertEqual(rows("t3"), {"thread3": "prompt 3", "thread2": "prompt 2"})
        bg.tick("t3", 2)
        self.assertEqual(rows("t3")["thread1"], "prompt 1")
        bg.tick("antigravity", 2)
        self.assertEqual(rows("antigravity"), {"chat1": "a preview"})

    def test_chats_get_new_dates_in_batches(self):
        home = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.enterContext(patch.object(store, "ROOT", home / "store"))
        self.enterContext(patch.object(sources, "HOME", home))
        self.enterContext(patch.object(sources, "DB", home / ".codex"))
        folder = home / ".claude/projects/demo"
        folder.mkdir(parents=True)
        for n in (1, 2):
            line = dict(type="user", message=dict(content=f"chat {n}"))
            path = folder / f"chat{n}.jsonl"
            path.write_text(json.dumps(line))
            os.utime(path, (1_700_000_000 + n, 1_700_000_000 + n))
        with patch.object(bg, "READER", bg.READER - 1):
            with patch.object(store, "DATES", store.DATES - 1):
                bg.tick("claude-code", 5)

        def dates():
            with store.opened() as db:
                rows = store.rows(db, "depth:claude-code")
                return sorted(r["updated"] - 1_700_000_000 for r in rows)

        self.assertEqual(dates(), [1, 2])
        with patch.object(sources, "past", lambda when: (when or 1000) - 1000):
            bg.tick("claude-code", 1)
            self.assertEqual(dates(), [-998, 1])
            bg.tick("claude-code", 1)
            self.assertEqual(dates(), [-999, -998])

    def test_auto_adds_only_what_changed_since_the_last_refresh(self):
        home = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.enterContext(patch.object(store, "ROOT", home / "store"))
        self.enterContext(patch.object(sources, "HOME", home))
        self.enterContext(patch.object(sources, "DB", home / ".codex"))
        self.enterContext(patch.object(bg, "PLIST", home / "none"))
        folder = home / ".claude/projects/demo"
        folder.mkdir(parents=True)
        now = int(time.time())
        for name, age in [("new", 60), ("old", 9 * 3600)]:
            line = dict(type="user", message=dict(content=name))
            path = folder / f"{name}.jsonl"
            path.write_text(json.dumps(line) + "\n")
            os.utime(path, (now - age, now - age))
        with store.opened() as db, store.change(db):
            store.note(db, "local:Claude Code", synced=now - 2 * 3600)

        def added():
            with store.opened() as db:
                return [r["uid"] for r in store.rows(db, "depth:claude-code")]

        settings = store.ROOT / "preferences.json"
        settings.write_text(json.dumps({"index": {"claude-code": False}}))
        bg.auto()
        self.assertEqual(added(), [])
        settings.unlink()
        bg.auto()  # Too soon after the last run.
        self.assertEqual(added(), [])
        (store.ROOT / ".auto").unlink()
        bg.auto()
        self.assertEqual(added(), ["new"])
        # A later full refresh covers it. That is not a loss, or an app problem.
        with store.opened() as db, store.change(db):
            store.note(db, "local:Claude Code", synced=now + 9 * 3600)
        (store.ROOT / ".auto").unlink()
        bg.auto()
        self.assertEqual(added(), ["new"])
        with store.opened() as db:
            self.assertEqual(db.execute("SELECT count(*) FROM lost").fetchone()[0], 0)
            errors = db.execute(
                "SELECT name,error FROM snapshots WHERE error IS NOT NULL"
            )
            self.assertEqual(errors.fetchall(), [])

    def test_a_refresh_reads_every_opencode_session(self):
        home = Path(self.enterContext(tempfile.TemporaryDirectory()))
        root = home / "store"
        root.mkdir()
        self.enterContext(patch.object(store, "ROOT", root))
        self.enterContext(patch.object(sources, "HOME", home))
        self.enterContext(patch.object(sources, "body_limit", 6000))
        self.enterContext(patch.object(sources, "configured", False))
        self.enterContext(patch.dict("os.environ", XDG_DATA_HOME=str(home / "data")))
        bg.main(["refresh"])  # Without OpenCode there is nothing to say.
        path = home / "data/opencode/opencode.db"
        path.parent.mkdir(parents=True)
        with closing(sqlite3.connect(path)) as db, db:
            db.execute(
                "CREATE TABLE session (id,title,time_updated,directory,time_archived)"
            )
            db.execute("CREATE TABLE message (id,data)")
            db.execute("CREATE TABLE part (session_id,message_id,data,time_created)")
            db.executemany(
                "INSERT INTO session VALUES (?,?,?,'/x',NULL)",
                [(f"ses_{i:08}", f"Chat {i}", 1_790_000_000_000 + i) for i in range(70)],
            )

        def count():
            with store.opened() as db:
                return len(list(store.rows(db, "depth:opencode")))

        (root / "preferences.json").write_text('{"index": {"opencode": false}}')
        bg.main(["refresh"])
        self.assertEqual(count(), 0)
        (root / "preferences.json").unlink()
        bg.main(["refresh"])
        self.assertEqual(count(), 70)

    def test_one_failed_source_does_not_stop_the_rest(self):
        home = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.enterContext(patch.object(store, "ROOT", home / "store"))
        ran = []

        def tick(kind, _):
            if kind == "codex":
                raise ValueError
            ran.append(kind)

        self.enterContext(patch.object(bg, "tick", tick))
        with self.assertRaises(SystemExit):
            bg.main(["run", "codex", "opencode"])
        self.assertEqual(ran, ["opencode"])

    def test_consent(self):
        with (
            tempfile.TemporaryDirectory() as d,
            patch.object(assist, "extract") as extract,
        ):
            p = Path(d) / "export.txt"
            p.write_text("synthetic")
            assist.main(["demo", str(p), "--send-digest", "stale"])
            extract.assert_not_called()

    def test_unverified(self):
        with (
            patch.object(assist, "claude", return_value="claude"),
            patch.object(assist.subprocess, "run") as run,
        ):
            run.return_value.stdout = '[{"title":"a","text":"invented"}]'
            with self.assertRaises(ValueError):
                assist.extract("a")
