import json
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import configure as cfg
import sources
import store


class Config(unittest.TestCase):
    def setUp(self):
        home = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.path = home / "data.jsonl"
        self.enterContext(patch.object(store, "ROOT", home / "store"))
        self.enterContext(patch.object(sources, "configured", False))

    def run_cli(self, *args):
        with patch("sys.argv", ["configure.py", *map(str, args)]):
            cfg.main()

    def rows(self):
        with store.opened() as db:
            return list(store.rows(db, "bucket:demo"))

    def test_nested_trace_and_refresh(self):
        self.path.write_text(
            '{"id":"a","msg":{"body":"one"},"private":"skip"}\n{"id":"a","msg":{"body":"two"}}'
        )
        self.run_cli("add", "trace", "demo", self.path, "--text", "msg.body")
        rows = self.rows()
        self.assertEqual([r["text"] for r in rows], ["one", "two"])
        self.assertNotIn("skip", str(rows))
        self.path.write_text("{")
        with self.assertRaises(ValueError):
            self.run_cli("sync")
        self.assertEqual(rows, self.rows())
        self.run_cli("remove", "demo")
        self.assertFalse(self.rows())

    def test_r2(self):
        span = dict(
            name="ask",
            traceId="a",
            spanId="b",
            startTimeUnixNano="12000000000",
            attributes=[
                dict(key=k, value=dict(stringValue=k)) for k in ("prompt", "private")
            ],
        )
        data = dict(resourceSpans=[dict(scopeSpans=[dict(spans=[span])])])
        self.path.touch()
        with patch.object(
            cfg,
            "wrangler",
            side_effect=['[{"results":[{"object_key":"o"}]}]', json.dumps(data)],
        ) as read:
            self.run_cli(
                "add",
                "r2",
                "demo",
                self.path,
                "--database",
                "db",
                "--bucket",
                "archive",
                "--attribute",
                "prompt",
            )
            self.run_cli("sync")
            self.assertEqual(read.call_count, 2)
            self.assertIn("archive/o", read.call_args.args)
        self.assertEqual(self.rows()[0]["text"], "prompt")
        self.assertEqual(self.rows()[0]["updated"], 12)

    def test_zip_and_json(self):
        path = self.path.with_suffix(".zip")
        message = dict(author=dict(role="assistant"), content=dict(parts=["mailbox"]))
        with zipfile.ZipFile(path, "w") as z:
            z.writestr(
                "nested/conversations-001.json",
                json.dumps(
                    [dict(id="thread1", mapping=dict(node=dict(message=message)))]
                ),
            )
            z.writestr("user.json", "ignored")
        self.run_cli("add", "chatgpt", "demo", path)
        self.assertEqual(self.rows()[0]["text"], "mailbox")
        self.assertIn("ChatGPT web", self.rows()[0]["links"])
        self.path.write_text(
            json.dumps(
                [
                    dict(
                        uuid="thread2",
                        chat_messages=[
                            dict(
                                sender="human", content=[dict(type="text", text="Anna")]
                            )
                        ],
                    )
                ]
            )
        )
        self.run_cli("add", "claude", "demo", self.path)
        self.assertEqual(self.rows()[0]["text"], "Anna")
        self.assertIn("Claude web", self.rows()[0]["links"])

    def test_local_transcripts(self):
        for kind, row in [
            ("codex", dict(payload=dict(type="user_message", message="mailbox"))),
            ("claude-code", dict(type="user", message=dict(content="mailbox"))),
        ]:
            self.path.write_text(json.dumps(row))
            self.run_cli("add", kind, "demo", self.path)
            self.assertEqual(self.rows()[0]["text"], "mailbox")
