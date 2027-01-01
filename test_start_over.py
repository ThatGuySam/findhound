"""Starting over from settings, and going back to the index that was there before."""

import os
from pathlib import Path
import sqlite3
import time
import unittest
from unittest import mock

import store
import test_start
from test_start import FINDER, record
from native import actions, settings


class StartOver(unittest.TestCase):
    setUp, fill = test_start.Start.setUp, test_start.Start.fill

    def everything(self, db):
        return {
            table: sorted(
                db.execute(f"SELECT * FROM {table}").fetchall()
                if table != "records"
                else db.execute(f"SELECT {store.SHOWN.replace(' ', ',')} FROM records")
            )
            for table in store.INDEX
        }

    def index(self):
        self.fill(
            local_Codex=[record(n) for n in range(5)],
            bucket_mine=[record(n, "ChatGPT") for n in range(3)],
            peer_laptop=[record(n, host="laptop") for n in range(2)],
        )
        with store.opened() as db, store.change(db):
            db.execute(
                "INSERT INTO lost SELECT id, 7 FROM records WHERE uid='Codex-000004'"
            )
            db.execute("INSERT INTO skipped VALUES ('depth:codex', 'x', 1)")

    def test_goes_back_to_exactly_what_there_was(self):
        self.index()
        with store.opened() as db:
            had = self.everything(db)
            self.assertEqual(store.elsewhere(), 6)
            store.set_aside(db)
            self.assertFalse(any(self.everything(db).values()))
            self.assertEqual(db.execute("SELECT count(*) FROM lost").fetchone(), (0,))
            self.assertEqual(store.before()[1], 10)
            self.assertEqual(store.aside().stat().st_mode & 0o77, 0)
            with self.assertRaises(ValueError):  # Never replaces the one set aside.
                store.set_aside(db)
            self.assertEqual(store.before()[1], 10)
        # What is read in between gives way, unless only the new index has it.
        self.fill(
            local_Codex=[record(n, title="New") for n in range(9)],
            bucket_later=[record(50, "ChatGPT")],
        )
        with store.opened() as db:
            store.bring_back(db)
            now = self.everything(db)
            later = [r for r in now["records"] if r[0] == "bucket:later"]
            self.assertEqual(len(later), 1)
            self.assertEqual(
                [r for r in now["records"] if r not in later], had["records"]
            )
            self.assertEqual(
                [r for r in now["snapshots"] if r[0] != "bucket:later"],
                had["snapshots"],
            )
            kept = "SELECT uid, since FROM lost JOIN records USING (id)"
            self.assertEqual(db.execute(kept).fetchall(), [("Codex-000004", 7)])
        self.assertFalse(store.aside().exists())
        self.assertIsNone(store.before())

    def test_a_copy_that_failed_changes_nothing(self):
        self.index()
        with store.opened() as db:
            had = self.everything(db)
            with mock.patch.object(store.os, "replace", side_effect=OSError("full")):
                with self.assertRaises(OSError):
                    store.set_aside(db)
            space = mock.Mock(free=10)
            with mock.patch.object(store.shutil, "disk_usage", return_value=space):
                with self.assertRaises(ValueError):
                    store.set_aside(db)
            self.assertEqual(self.everything(db), had)
        self.assertEqual([p.name for p in self.home.glob("before*")], [])

    def test_a_damaged_copy_stays_aside(self):
        self.index()
        with store.opened() as db:
            store.set_aside(db)
            store.aside().write_bytes(b"not a database" * 100)
            with self.assertRaises(sqlite3.Error):
                store.bring_back(db)
        self.assertTrue(store.aside().exists())

    def test_settings_explain_and_ask_first(self):
        self.index()
        self.enterContext(mock.patch.object(actions, "ROOT", self.home))
        ids = lambda asked="": [r[1] for r, _ in settings.index_rows(asked)]
        self.assertEqual(ids(), ["rebuild", "start-over"])
        self.assertEqual(ids("r"), ["rebuild", "keep", "start-now"])
        self.assertIn("6 results are missing", settings.index_rows("r")[0][0][3])
        self.assertIsNone(settings.change("start-now", ""))
        self.assertEqual(ids(), ["rebuild", "bring-back"])
        self.assertIn("10 results", settings.index_rows("")[0][0][3])
        self.assertEqual(settings.change("start-now", "")[0], "rebuild")
        self.assertIsNone(settings.change("bring-back", ""))
        self.assertEqual(ids(), ["rebuild", "start-over"])


@unittest.skipUnless(FINDER.exists(), "Build the release first")
class InAnOpenWindow(unittest.TestCase):
    setUp, fill = test_start.Start.setUp, test_start.Start.fill
    palette, ask = test_start.Start.palette, test_start.Start.ask

    def until(self, child, good):
        for _ in range(150):
            if good(rows := self.ask(child, "")):
                return rows
            time.sleep(0.1)
        self.fail(rows)

    def test_reads_everything_again_and_goes_back(self):
        chats = self.home / ".claude/projects/demo"
        chats.mkdir(parents=True)
        (chats / "11111111-1111-4111-8111-111111111111.jsonl").write_text(
            '{"type":"user","timestamp":"2026-01-02T03:04:05Z","origin":{"kind":"human"},'
            '"message":{"role":"user","content":"Plan the garden"}}\n'
        )
        self.fill(local_Codex=[record(n) for n in range(5)])
        child = self.palette("--retry", "--excerpts", PATH=os.defpath)
        self.until(child, lambda rows: sum("Calendar" in r for r in rows) == 5)
        rows = self.ask(child, "\tset\tr:start-now\t")
        self.assertTrue(any("\tbring-back\t" in r for r in rows), rows)
        # The scan of one chat can be done before the window notices the empty index.
        reading = lambda rows: rows and rows[0].startswith("Reading your")
        self.until(
            child,
            lambda rows: len(rows) == 1 and (reading(rows) or "garden" in rows[0]),
        )
        self.until(child, lambda rows: len(rows) == 1 and "garden" in rows[0])
        self.ask(child, "\tset\tbring-back\t")
        self.until(child, lambda rows: sum("Calendar" in r for r in rows) == 5)


if __name__ == "__main__":
    unittest.main()
