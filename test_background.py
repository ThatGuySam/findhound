import tempfile
import json
import unittest
from pathlib import Path
from unittest.mock import patch
import assist
import background as bg
import sources
import store


class Background(unittest.TestCase):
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
