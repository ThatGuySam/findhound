"""Starting the palette: what it shows before the whole index is ready."""

import os
from pathlib import Path
import subprocess
import tempfile
import time
import unittest
from unittest import mock

import store

FINDER = Path(__file__).resolve().parent / "target/release/finder"


def record(n, source="Codex", **extra):
    row = {
        "key": f"{source}{n}{extra.get('host', '')}",
        "host": "desk",
        "source": source,
        "uid": f"{source}-{n:06}",
        "title": f"Calendar {n}",
        "updated": 1_000_000 + n // 3,
        "links": {},
        "tags": {},
        "text": "venue",
    }
    return {**row, **extra}


@unittest.skipUnless(FINDER.exists(), "Build the release first")
class Start(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.home = Path(folder.name)
        for name in ("ROOT", "CHECKOUT"):
            patch = mock.patch.object(store, name, self.home)
            patch.start()
            self.addCleanup(patch.stop)

    def fill(self, **snapshots):
        with store.opened() as db, store.change(db):
            for name, rows in snapshots.items():
                store.replace(db, name.replace("_", ":"), rows)

    def palette(self, *flags, **env):
        child = subprocess.Popen(
            [FINDER, "palette", *flags],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            env={
                **os.environ,
                "RECALL_HOME": str(self.home),
                "HOME": str(self.home),
                "RECALL_LIVE": "0",
                **env,
            },
        )
        self.addCleanup(child.stdout.close)
        self.addCleanup(child.wait)
        self.addCleanup(child.stdin.close)
        return child

    def ask(self, child, line):
        child.stdin.write((line + "\n").encode())
        child.stdin.flush()
        reply = bytearray()
        while not reply.endswith(b"\0"):
            byte = child.stdout.read(1)
            self.assertTrue(byte, "the palette stopped")
            reply += byte
        return reply[:-1].decode().splitlines()

    def loaded(self, child, line):
        for _ in range(200):
            rows = self.ask(child, line)
            if not rows or not rows[0].startswith("\tloading"):
                return rows
            time.sleep(0.02)
        self.fail("still loading")

    def test_opening_rows_match_the_full_index(self):
        tagged = {"tags": {"project": "Shop", "status": ["settled"]}}
        self.fill(
            local_Codex=[record(n, **(tagged if n % 4 else {})) for n in range(300)],
            # Copies of the same conversations, some newer and some with other tags.
            background_codex=[
                record(n, title=f"Copy {n}", updated=1_000_000 + n // 3 + n % 2)
                for n in range(150, 300)
            ],
            local_Projects=[record(n, "Projects", updated=9_000_000) for n in range(5)],
            peer_server_Files=[
                record(n, "Files", host="server", updated=1_000_000 + n)
                for n in range(100)
            ],
        )
        # The first reply can come from either, so compare it with a run that waits.
        first = self.ask(self.palette(), "")
        self.assertEqual(len(first), 80)
        self.assertEqual(first, self.ask(self.palette(RECALL_WAIT="1"), ""))

    def test_older_stores_get_the_index_they_need(self):
        self.fill(local_Codex=[record(1)])
        with store.opened() as db:
            db.execute("DROP INDEX by_updated")
        self.assertEqual(len(self.loaded(self.palette(), "")), 1)
        with store.opened() as db:
            found = db.execute("SELECT 1 FROM sqlite_master WHERE name='by_updated'")
            self.assertTrue(found.fetchone())

    def test_this_device_leaves_out_copies(self):
        self.fill(
            local_Files=[record(1, "Files")],
            peer_server_Files=[record(2, "Files", host="server")],
        )
        child = self.palette()
        titles = lambda q: [r.split("\t")[0] for r in self.loaded(child, q)]
        self.assertEqual(titles("calendar device:this"), ["Calendar 1"])
        self.assertEqual(len(titles("calendar")), 2)
        self.assertEqual(titles("calendar -device:this"), ["Calendar 2"])

    def test_only_chats_of_this_computer_can_miss_a_file(self):
        """An older copy sorts between this computer's own snapshots."""
        (self.home / ".claude/projects").mkdir(parents=True)
        self.fill(
            local_Codex=[record(1)],
            copy_server_Claude=[record(2, "Claude Code", host="server")],
            earlier_Claude=[record(3, "Claude Code")],
        )
        # The first list and the whole index, which marks files in another step.
        for query in ("", "calendar"):
            rows = self.loaded(self.palette(RECALL_WAIT="1"), query)
            found = {r.split("\t")[0]: "File missing" in r for r in rows}
            wanted = {"Calendar 1": False, "Calendar 2": False, "Calendar 3": True}
            self.assertEqual(found, wanted)

    def test_loading_says_when_other_computers_are_the_reason(self):
        child = self.palette("--retry", RECALL_DEMO="1", RECALL_SLOW="600")
        self.assertEqual(self.ask(child, "conference"), ["\tloading\t1"])
        self.assertEqual(self.ask(child, "conference device:this"), ["\tloading\t0"])
        self.assertTrue(self.loaded(child, "conference device:this"))
        self.assertEqual(self.ask(child, "conference"), ["\tloading\t1"])
        self.assertTrue(self.loaded(child, "conference"))

    def test_clients_without_placeholders_get_whole_replies(self):
        child = self.palette(RECALL_DEMO="1", RECALL_SLOW="200")
        rows = self.ask(child, "conference")
        self.assertTrue(rows and len(rows[0].split("\t")) == 9)

    def test_settings_do_not_wait(self):
        child = self.palette(RECALL_DEMO="1", RECALL_SLOW="60000")
        self.assertTrue(self.ask(child, "\tsettings"))


if __name__ == "__main__":
    unittest.main()
