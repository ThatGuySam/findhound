"""Synthetic tests for the Claude Code review preset."""

import json
import sqlite3
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import review


class ClaudeReview(unittest.TestCase):
    def test_authorship_and_visible_text(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "sample.jsonl"

            def message(model, text):
                return {
                    "type": "assistant",
                    "message": {"model": model, "content": text},
                }

            rows = [
                message("other", "I omitted Claude Code."),
                message(
                    "anthropic/claude-example",
                    [
                        {"type": "thinking", "text": "I omitted the notes."},
                        {"type": "text", "text": "I held off on the upload."},
                        {
                            "type": "tool_use",
                            "name": "Agent",
                            "input": {"prompt": "Avoid downloading assets."},
                        },
                    ],
                ),
                {"type": "user", "message": {"content": "Please soften the intro."}},
                message("claude-example", "I softened the intro."),
                message("unknown", "I skipped attachments."),
            ]
            path.write_text("\n".join(map(json.dumps, rows)))
            matches = list(review.inspect_file(path))
            self.assertEqual(
                [item[5] for item in matches], ["withheld", "delegation", "omission"]
            )
            self.assertNotIn("upload", json.dumps(matches))

    def test_all_pages_and_stale_rows(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "sample.jsonl"
            record = {
                "type": "assistant",
                "message": {
                    "model": "claude-test",
                    "content": "I skipped attachments.",
                },
            }
            path.write_text((json.dumps(record) + "\n") * 81)
            db = sqlite3.connect(":memory:")
            self.addCleanup(db.close)
            db.execute(
                "CREATE TABLE reviews(path TEXT PRIMARY KEY,stamp TEXT,hits TEXT)"
            )
            with patch.object(review.sources, "claude_paths", return_value=[path]):
                review.scan(db)
            first = list(review.results(db, "", 80))
            second = list(review.results(db, "page:2", 80))
            self.assertEqual((len(first), len(second)), (80, 1))
            self.assertEqual(len({r["key"] for r in first + second}), 81)
            self.assertEqual(len(list(review.results(db, "omission", -1))), 81)
            path.write_text("{}")
            self.assertFalse(list(review.results(db, "", 80)))
