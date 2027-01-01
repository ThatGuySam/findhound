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

    def claude(
        self, *entries, uid="11111111-1111-4111-8111-111111111111", folder="demo"
    ):
        path = self.home / ".claude/projects" / folder / f"{uid}.jsonl"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("\n".join(map(json.dumps, entries)))
        sources.transcript(path, "Claude Code")
        return self.rows()[-1]

    def said(self, text, minute, kind=None, **extra):
        return {
            "type": "user",
            "timestamp": f"2026-01-02T03:{minute:02}:00.000Z",
            "message": {"content": text},
            **({"origin": {"kind": kind}} if kind else {}),
            **extra,
        }

    def test_claude_chat_is_as_recent_as_the_users_last_message(self):
        start = sources.stamp("2026-01-02T03:00:00Z")
        queued = {"type": "queued_command", "commandMode": "prompt", "prompt": "And b"}
        cases = [
            # An agent reports back, a task ends and a tool answers after the last words.
            (5, self.said("Done", 9, "task-notification")),
            (5, self.said("Hello", 9, "peer")),
            (5, self.said("<scheduled-task>Check</scheduled-task>", 9, "human")),
            (5, self.said([{"type": "tool_result", "content": "ok"}], 9)),
            (5, self.said("Notes", 9, isMeta=True)),
            (5, self.said("Run", 9, entrypoint="sdk-cli", promptSource="sdk")),
            (5, self.said("This session is being continued", 9, isCompactSummary=True)),
            (9, self.said("Go on", 9, entrypoint="claude-desktop")),
            (9, self.said("Go on", 9, "human")),
            (9, self.said("<command-name>/clear</command-name>", 9)),
            (9, {**self.said("", 9), "type": "attachment", "attachment": queued}),
        ]
        for n, (minute, entry) in enumerate(cases):
            uid = f"{n}1111111-1111-4111-8111-111111111111"
            row = self.claude(self.said("Fix it", 5, "human"), entry, uid=uid)
            self.assertEqual(row["updated"], start + minute * 60, entry)
            self.assertNotIn("label", row.get("tags", {}))
            path = self.home / f".claude/projects/demo/{uid}.jsonl"
            self.assertEqual(sources.last_said(path), start + minute * 60)

    def test_chats_nobody_wrote_in_have_no_date(self):
        row = self.claude(
            self.said("Look around", 5, isSidechain=True),
            uid="agent-a1b2c3",
            folder="demo/22222222-2222-4222-8222-222222222222/subagents",
        )
        self.assertEqual((row["updated"], row["tags"]["label"]), (0, "automatic"))
        row = self.claude(self.said("<scheduled-task>x", 1), self.said("Ok", 2, "peer"))
        self.assertEqual((row["updated"], row["tags"]["label"]), (0, "automatic"))

    def test_claude_titles_and_links(self):
        uid = "11111111-1111-4111-8111-111111111111"
        ask = self.said("Fix the header please", 5, "human")
        self.assertEqual(self.claude(ask)["title"], "Fix the header please")
        self.assertEqual(set(self.rows()[-1]["links"]), {"File"})
        sources.seen.clear()
        made = {"type": "ai-title", "aiTitle": "Header fix"}
        remote = {"type": "bridge-session", "bridgeSessionId": "cse_01Demo"}
        row = self.claude(ask, made, remote)
        self.assertEqual(row["title"], "Header fix")
        self.assertEqual(
            row["links"]["Claude web"], "https://claude.ai/code/session_01Demo"
        )
        # The app can take over a session it does not list yet.
        (self.home / "Library/Application Support/Claude").mkdir(parents=True)
        sources.claude_desktop.root = None
        sources.seen.clear()
        chosen = {"type": "custom-title", "customTitle": "Site header"}
        row = self.claude(ask, chosen, made)
        self.assertEqual(row["title"], "Site header")
        self.assertEqual(row["links"]["Claude app"], f"claude://resume?session={uid}")

    def test_antigravity_goes_by_the_users_last_message(self):
        path = self.home / ".gemini/antigravity/conversation_summaries.db"
        path.parent.mkdir(parents=True)
        with contextlib.closing(sqlite3.connect(path)) as db, db:
            db.execute("""CREATE TABLE conversation_summaries (conversation_id,title,
                last_modified_time,last_user_input_time,workspace_uris)""")
            db.executemany(
                "INSERT INTO conversation_summaries VALUES (?,?,?,?,?)",
                [
                    ("chat-1", "Trip", 900, 300, '["file:///home/demo/trip"]'),
                    ("chat-2", "Older", 800, None, None),
                    (
                        "chat-3",
                        "Script",
                        950,
                        940,
                        '["file:///private/var/folders/x/T/run"]',
                    ),
                ],
            )
        sources.antigravity()
        rows = {r["uid"]: r for r in self.rows()}
        self.assertEqual([r["updated"] for r in rows.values()], [300, 800, 0])
        self.assertEqual(rows["chat-3"]["tags"]["label"], "automatic")
        self.assertNotIn("tags", rows["chat-1"])
        # The command's own list has the same chat, and no time for it.
        other = self.home / ".gemini/antigravity-cli/conversation_summaries.db"
        other.parent.mkdir()
        with contextlib.closing(sqlite3.connect(other)) as db, db:
            db.execute("""CREATE TABLE conversation_summaries (conversation_id,title,
                last_modified_time,last_user_input_time,workspace_uris)""")
            db.execute(
                "INSERT INTO conversation_summaries VALUES ('chat-1','Trip',950,NULL,NULL)"
            )
        said = [r[5] for r in sources.antigravity_rows() if r[0] == "chat-1"]
        self.assertEqual(said, [300, 300])

    def test_codex_automations_have_no_date(self):
        with (
            contextlib.closing(sqlite3.connect(self.home / "state_5.sqlite")) as db,
            db,
        ):
            db.executescript("""
                CREATE TABLE threads(id,title,name,updated_at,rollout_path,cwd,source,thread_source);
                INSERT INTO threads VALUES ('thread-1','Mine',NULL,99,'','','vscode','user'),
                    ('thread-2','Nightly',NULL,98,'','','vscode','automation'),
                    ('thread-3','Helper',NULL,97,'','','{"subagent":{}}',NULL),
                    ('thread-4','Older',NULL,96,'','','cli',NULL),
                    ('thread-5','Script',NULL,95,'','','exec','user');
            """)
        with (
            contextlib.closing(
                sqlite3.connect(self.home / "thread_history_1.sqlite")
            ) as db,
            db,
        ):
            db.execute(
                "CREATE TABLE thread_items(thread_id,item_type,rollout_ordinal,item_json,created_at_ms)"
            )
            for n, when in [(1, 50_000), (1, 60_000), (2, 70_000), (3, 80_000)]:
                item = json.dumps({"content": [{"text": "hello"}]})
                db.execute(
                    "INSERT INTO thread_items VALUES (?,'userMessage',?,?,?)",
                    (f"thread-{n}", when, item, when + 1_700_000_000_000),
                )
        with patch.object(sources, "DB", self.home):
            sources.codex()
        found = {
            r["title"]: (r["updated"], r.get("tags", {}).get("label"))
            for r in self.rows()
            if r["source"] == "Codex"
        }
        self.assertEqual(
            found,
            {
                "Script": (0, "automatic"),
                "Mine": (1_700_000_060, None),
                "Nightly": (0, "automatic"),
                "Helper": (0, "automatic"),
                "Older": (96, None),
            },
        )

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
