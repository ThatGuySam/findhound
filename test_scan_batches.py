"""Fault injection and reader visibility for the bounded scanner transactions."""
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import patch

import review
import steps


def message(text):
    return json.dumps({"type": "assistant", "message": {"content": text}}) + "\n"


class BatchTests(unittest.TestCase):
    def setUp(self):
        home = tempfile.TemporaryDirectory()
        self.addCleanup(home.cleanup)
        self.root = Path(home.name)
        self.paths = [self.root/f"file-{i:03}.jsonl" for i in range(66)]
        for path in self.paths:
            path.write_text(message("I skipped the last page."))
        self.db, self.reader = [sqlite3.connect(self.root/"test.sqlite", timeout=0) for _ in range(2)]
        self.addCleanup(self.db.close)
        self.addCleanup(self.reader.close)

    def fail_last(self, table):
        # A second connection reads after the first row of the new batch has
        # been written, before the fault rolls that batch back.
        seen = []
        def observe():
            seen.append(self.reader.execute(f"SELECT count(*) FROM {table}").fetchone()[0])
            return 0
        self.db.create_function("observe", 0, observe)
        self.db.execute(f"""CREATE TEMP TRIGGER fail_last BEFORE INSERT ON {table}
            WHEN NEW.path LIKE '%/file-065.jsonl'
            BEGIN SELECT observe(); SELECT RAISE(ABORT, 'fixture failure'); END""")
        return seen

    def test_review_retry_and_stale_exclusion(self):
        self.db.execute("CREATE TABLE reviews(path TEXT PRIMARY KEY,stamp TEXT,hits TEXT)")
        with patch.object(review.sources, "claude_paths", return_value=self.paths):
            seen = self.fail_last("reviews")
            with self.assertRaisesRegex(sqlite3.IntegrityError, "fixture failure"):
                review.scan(self.db)
            self.assertFalse(self.db.in_transaction)
            self.assertEqual(seen, [64])
            self.assertEqual(len(list(review.results(self.reader, "", 80))), 64)
            self.db.execute("DROP TRIGGER fail_last")
            self.assertFalse(review.scan(self.db))
            self.assertEqual(len(list(review.results(self.reader, "", 80))), 66)
            # An edit may leave old index rows after a rollback. Neither
            # changed file should be returned with an obsolete excerpt.
            for p in self.paths[-2:]:
                p.write_text(message("It is complete."))
            seen = self.fail_last("reviews")
            with self.assertRaisesRegex(sqlite3.IntegrityError, "fixture failure"):
                review.scan(self.db)
            self.assertEqual(seen, [66])
            self.assertEqual(len(list(review.results(self.reader, "", 80))), 64)
            self.db.execute("DROP TRIGGER fail_last")
            self.assertFalse(review.scan(self.db))
            self.assertEqual(len(list(review.results(self.reader, "", 80))), 64)
            for p in self.paths[-2:]:
                self.assertEqual(self.reader.execute(
                    "SELECT stamp,hits FROM reviews WHERE path=?", (str(p),)
                ).fetchone(), (review.stamp(p), "[]"))

    def trace(self):
        self.db.execute("PRAGMA journal_mode=WAL")
        self.db.executescript(steps.SCHEMA)
        sources = patch.dict(steps.PATHS, {"Claude Code": lambda: self.paths}, clear=True)
        sources.start()
        self.addCleanup(sources.stop)

    def counts(self):
        return tuple(self.reader.execute(f"SELECT count(*) FROM {table}").fetchone()[0]
                     for table in ("runs", "steps", "words WHERE words MATCH 'skipped'"))

    def test_trace_retry_restores_fts_and_offsets(self):
        self.trace()
        seen = self.fail_last("runs")
        with self.assertRaisesRegex(sqlite3.IntegrityError, "fixture failure"):
            steps.scan(self.db, workers=1)
        self.assertFalse(self.db.in_transaction)
        self.assertEqual(seen, [64])
        self.assertEqual(self.counts(), (64, 64, 64))
        self.db.execute("DROP TRIGGER fail_last")
        self.assertFalse(steps.scan(self.db, workers=1))
        self.assertEqual(self.counts(), (66, 66, 66))
        for p in self.paths[-2:]:
            p.write_text(message("newest")*2)
        self.fail_last("runs")
        with self.assertRaisesRegex(sqlite3.IntegrityError, "fixture failure"):
            steps.scan(self.db, workers=1)
        self.assertEqual(self.counts(), (66, 66, 66))
        self.db.execute("DROP TRIGGER fail_last")
        self.assertFalse(steps.scan(self.db, workers=1))
        self.assertEqual(self.counts(), (66, 68, 64))
        self.assertEqual(self.reader.execute(
            """SELECT s.at FROM words JOIN steps s ON s.id=words.rowid
               WHERE words MATCH 'newest' ORDER BY s.id"""
        ).fetchall(), [(0,), (len(message("newest")),)]*2)

    def test_one_long_session_is_not_split(self):
        self.paths = self.paths[:2]
        self.paths[0].write_text(message("skipped")*1025)
        self.trace()
        published = []
        publish = steps.publish
        def observe(db, pending):
            if pending:
                published.append(sum(len(row[-1]) for row in pending))
            publish(db, pending)
        with patch.object(steps, "publish", observe):
            self.assertFalse(steps.scan(self.db, workers=1))
        self.assertEqual(published, [1025, 1])
        self.assertEqual(self.counts(), (2, 1026, 1026))
