import contextlib
import io
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import patch

import sources


class Collection(unittest.TestCase):
    def setUp(self):
        sources.seen.clear()
        self.out = io.StringIO()
        self.enterContext(contextlib.redirect_stdout(self.out))
        self.home = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.enterContext(patch.object(sources, "HOME", self.home))

    def rows(self):
        return [json.loads(line) for line in self.out.getvalue().splitlines()]

    def test_t3_skips_deleted_and_reads_prompt(self):
        root = self.home / ".t3/userdata"
        root.mkdir(parents=True)
        with contextlib.closing(sqlite3.connect(root / "statev2.sqlite")) as db, db:
            db.executescript("""
                CREATE TABLE projection_threads(thread_id,title,updated_at,deleted_at);
                INSERT INTO projection_threads VALUES ('abc','first',15,NULL),('xyz','gone',17,18);
                CREATE TABLE projection_thread_messages(thread_id,text,role,created_at);
                INSERT INTO projection_thread_messages VALUES ('abc','skyline','user',15);
            """)
        sources.t3()
        self.assertEqual([r["text"] for r in self.rows()], ["skyline"])

    def test_codex_reads_user_text_and_skips_reviews(self):
        with (
            contextlib.closing(sqlite3.connect(self.home / "state_5.sqlite")) as db,
            db,
        ):
            db.executescript("""
                CREATE TABLE threads(id,title,name,updated_at,rollout_path,cwd,source);
                INSERT INTO threads VALUES ('session-1','Title',NULL,99,'','','cli'),
                    ('session-2','Review',NULL,90,'','','guardian');
            """)
        with (
            contextlib.closing(
                sqlite3.connect(self.home / "thread_history_1.sqlite")
            ) as db,
            db,
        ):
            db.execute(
                "CREATE TABLE thread_items(thread_id,item_type,rollout_ordinal,item_json)"
            )
            db.execute(
                "INSERT INTO thread_items VALUES ('session-1','userMessage',1,?)",
                (json.dumps({"content": [{"text": "search here"}]}),),
            )
        with patch.object(sources, "DB", self.home):
            sources.codex()
        self.assertEqual(len(self.rows()), 1)
        self.assertIn("search here", self.rows()[0]["text"])

    def test_import_ignores_untrusted_destination(self):
        sources.emit("Muse", "example", "Test", 12, url="javascript:alert(0)")
        self.assertEqual(self.rows()[0]["links"], {})

    def test_export_link_and_deduplication(self):
        for _ in range(2):
            sources.emit("ChatGPT", "chat-123", "Sample", 1)
        self.assertEqual(len(self.rows()), 1)
        self.assertEqual(
            self.rows()[0]["links"]["ChatGPT web"], "https://chatgpt.com/c/chat-123"
        )
