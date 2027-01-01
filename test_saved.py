"""The saved search index: the same results as without it, whatever happened to it."""

import fcntl
import json
import os
import random
import subprocess
import time
import unittest

import store
from test_start import FINDER, Start, record

WORDS = (
    "calendar venue budget agenda speaker hotel lunch mailbox badge printer map".split()
)
SEARCHES = [
    "",
    "cal",
    "calendar venue",
    "badge",
    "my map",
    "device:this",
    "project:shop hotel",
]


@unittest.skipUnless(FINDER.exists(), "Build the release first")
class Saved(Start):
    def setUp(self):
        super().setUp()
        self.random = random.Random(7)
        self.path = self.home / "search.index"
        # Open windows scan for conversations after 3 seconds. Holding the lock of that
        # scan keeps the store as each test left it.
        lock = (self.home / ".depth-lock").open("a")
        self.addCleanup(lock.close)
        fcntl.flock(lock, fcntl.LOCK_EX)

    def rows(self, count, source="Codex", first=0, **extra):
        pick = self.random
        return [
            record(
                n,
                source,
                **{
                    "title": " ".join(pick.choices(WORDS, k=3)),
                    "text": " ".join(pick.choices(WORDS, k=pick.randrange(1, 60))),
                    "updated": 1_790_000_000 + pick.randrange(40) * 86400,
                    "tags": pick.choice(
                        [{}, {"project": "Shop"}, {"status": "settled"}]
                    ),
                    **extra,
                },
            )
            for n in range(first, first + count)
        ]

    def catalog(self):
        self.fill(
            local_Codex=self.rows(300),
            depth_codex=self.rows(80, first=250),
            local_Files=self.rows(50, "Files"),
            local_Devices=[record(1, "Devices", uid="server", title="server")],
            peer_server_Files=self.rows(60, "Files", host="server"),
        )

    def finder(self, *args, **env):
        env = {
            **os.environ,
            "FINDHOUND_HOME": str(self.home),
            "HOME": str(self.home),
            **env,
        }
        run = subprocess.run([FINDER, *args], env=env, capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        return run.stdout

    def same(self, changed):
        """Compare every field of the results of many searches."""
        for seed in range(2):
            said = self.finder("same", "300", FINDHOUND_SEED=str(seed))
            self.assertIn(f"changed {changed}\n", said)
            self.assertIn("counts agree Some(true)", said)

    def replies(self, **env):
        child = self.palette(**env)
        return [self.loaded(child, q) for q in SEARCHES]

    def wait_for(self, check):
        for _ in range(200):
            if check():
                return
            time.sleep(0.05)
        self.fail("nothing happened")

    def test_results_stay_the_same_after_changes(self):
        self.catalog()
        self.finder("index")
        self.assertEqual(self.path.stat().st_mode & 0o777, 0o600)
        self.same(0)
        with store.opened() as db:
            ids = lambda: [
                i for (i,) in db.execute("SELECT id FROM records ORDER BY id")
            ]
            with store.change(db):  # New, edited and deleted records.
                store.insert(db, "local:Codex", self.rows(1, first=900)[0])
                store.insert(db, "local:Codex", self.rows(1, first=5)[0])
                store.insert(
                    db, "peer:other:Files", self.rows(1, "Files", host="other")[0]
                )
                store.insert(db, "aaa:Codex", self.rows(1, first=901)[0])
                db.execute("DELETE FROM records WHERE id=?", (ids()[7],))
            self.same(5)
            with store.change(db):  # One copy of a conversation goes, another stays.
                db.execute(
                    "DELETE FROM records WHERE snapshot='depth:codex' AND uid LIKE '%-00026_'"
                )
            self.same(15)
            with store.change(db):  # The last number is given to another record.
                last = ids()[-1]
                db.execute("DELETE FROM records WHERE id=?", (last,))
                store.insert(db, "local:Codex", self.rows(1, first=950)[0])
                self.assertEqual(ids()[-1], last)
            self.same(16)
            with store.change(
                db
            ):  # Kept after the app lost them, and a message about it.
                db.execute(
                    "INSERT INTO lost SELECT id,5 FROM records WHERE uid LIKE '%-00010_'"
                )
                store.note(db, "local:codex", error="It moved.\nOpen it once.")
            self.same(26)
            with store.change(db):
                db.execute("DELETE FROM lost")
                db.execute("DELETE FROM records WHERE snapshot='peer:server:Files'")
            self.same(26 + 60)

    def test_unchanged_records_are_not_noted(self):
        rows = self.rows(20)
        self.fill(local_Codex=rows)
        self.finder("index")
        self.fill(local_Codex=[{**row, "version": 9} for row in rows])
        self.same(0)

    def test_an_open_window_follows_the_store(self):
        self.catalog()
        self.finder("index")
        child = self.palette()
        self.loaded(child, "")
        with store.opened() as db, store.change(db):
            store.insert(
                db, "local:Codex", self.rows(1, first=900, title="Fresh zebra")[0]
            )
        self.wait_for(lambda: self.ask(child, "zebra"))
        self.assertEqual(self.replies(), self.replies(FINDHOUND_SAVED="0"))

    def test_the_search_command_uses_the_file(self):
        self.catalog()
        search = lambda *a, **env: self.finder("search", *a, **env)
        both = lambda q: (search(q), search(q, FINDHOUND_SAVED="0"))
        search("cal")
        self.assertFalse(self.path.exists())  # A single search leaves nothing behind.
        self.finder("index")
        with store.opened() as db, store.change(db):
            new = self.rows(1, first=900, title="Fresh zebra")[0]
            store.insert(db, "local:Codex", new)
        for q in (*SEARCHES, "zebra", "xyzzy"):
            self.assertEqual(*both(q))
        short = search("--limit", "3", "--fields", "title,uid", "venue").splitlines()
        full = json.loads(search("venue"))[:3]
        self.assertEqual(
            [json.loads(line) for line in short],
            [{"title": h["title"], "uid": h["uid"]} for h in full],
        )
        good = self.path.read_bytes()
        self.path.write_bytes(good[:4096] + bytes(len(good) - 4096))
        self.assertEqual(*both("venue"))

    @unittest.skipIf(os.geteuid() == 0, "Root can write anywhere")
    def test_search_works_where_nothing_can_be_written(self):
        self.catalog()
        self.finder("index")
        want = self.finder("search", "venue")
        self.home.chmod(0o500)  # As in an agent's sandbox.
        self.addCleanup(self.home.chmod, 0o700)
        self.assertEqual(self.finder("search", "venue"), want)

    def test_the_first_window_writes_the_file(self):
        self.catalog()
        child = self.palette()
        before = [self.loaded(child, q) for q in SEARCHES]
        self.wait_for(self.path.exists)
        self.same(0)
        time.sleep(0.3)
        self.assertEqual([self.ask(child, q) for q in SEARCHES], before)
        self.assertEqual(self.replies(), before)

    def test_many_changes_make_a_new_file(self):
        self.catalog()
        self.finder("index")
        old = self.path.stat().st_ino
        self.finder("index")
        self.assertEqual(self.path.stat().st_ino, old)
        self.fill(local_More=self.rows(1100, first=2000))
        self.finder("index")
        self.assertNotEqual(self.path.stat().st_ino, old)
        self.same(0)

    def test_an_empty_store_can_fill_up(self):
        self.fill(local_Codex=self.rows(1))
        with store.opened() as db, store.change(db):
            db.execute("DELETE FROM records")
        self.finder("index")
        self.fill(local_Codex=self.rows(1))
        child = self.palette()
        self.assertEqual(len(self.loaded(child, "")), 1)
        self.fill(local_More=self.rows(1500, first=100, title="Fresh zebra"))
        self.wait_for(lambda: len(self.ask(child, "zebra")) == 80)
        self.assertEqual(self.replies(), self.replies(FINDHOUND_SAVED="0"))

    def test_damaged_files_are_not_used(self):
        self.catalog()
        want = self.replies(FINDHOUND_SAVED="0")
        self.finder("index")
        self.assertEqual(self.replies(), want)
        good = self.path.read_bytes()
        end = len(good)
        damaged = {
            "empty": b"",
            "cut": good[: end // 2],
            "cut by one page": good[:-4096],
            "no header": bytes(4096) + good[4096:],
            "noise": self.random.randbytes(end),
            "only a header": good[:4096] + bytes(end - 4096),
            "counts": good[:4096] + b"\xff" * 8 + good[4104:],
        }
        # Numbers that point outside their lists, in one section after the other.
        for n in (2, 4, 6, 9, 11, 15, 16, 18, 21, 25):
            at = int.from_bytes(good[16 + 16 * n : 24 + 16 * n], "little")
            size = int.from_bytes(good[24 + 16 * n : 32 + 16 * n], "little")
            damaged[f"section {n}"] = good[:at] + b"\xfe" * size + good[at + size :]
        for name, data in damaged.items():
            with self.subTest(name):
                self.path.write_bytes(data)
                self.assertEqual(self.replies(), want)

    def test_searching_while_damage_is_noticed(self):
        """The first search and the check in the background can both find it."""
        self.catalog()
        self.finder("index")
        want = self.replies(FINDHOUND_SAVED="0")
        good = self.path.read_bytes()
        other = self.home / "damaged"
        for turn in range(20):
            n = (9, 15)[turn % 2]
            at = int.from_bytes(good[16 + 16 * n : 24 + 16 * n], "little")
            size = int.from_bytes(good[24 + 16 * n : 32 + 16 * n], "little")
            other.write_bytes(good[:at] + b"\xfe" * size + good[at + size :])
            other.replace(self.path)
            child = self.palette()
            self.assertEqual([self.ask(child, q) for q in SEARCHES], want)
            child.stdin.close()
            self.assertEqual(child.wait(), 0)

    def test_wrong_contents_are_noticed_soon(self):
        self.catalog()
        self.finder("index")
        with store.opened() as db, store.change(db):  # So that opening uses the lists.
            db.execute("UPDATE records SET version=1")
            db.execute("UPDATE records SET key=key||'x' WHERE id=3")
        want = self.replies(FINDHOUND_SAVED="0")
        good = self.path.read_bytes()
        cases = {"one bit": None}
        for n in range(29):
            at = int.from_bytes(good[16 + 16 * n : 24 + 16 * n], "little")
            size = int.from_bytes(good[24 + 16 * n : 32 + 16 * n], "little")
            self.assertTrue(size)
            for name, bad in (
                ("zeros", bytes(size)),
                ("noise", self.random.randbytes(size)),
            ):
                cases[f"{name} in section {n}"] = good[:at] + bad + good[at + size :]
            if n == 7:
                middle = at + size // 2
                flipped = bytes([good[middle] ^ 1])
                cases["one bit"] = good[:middle] + flipped + good[middle + 1 :]
        other = self.home / "damaged"
        for name, data in cases.items():
            if data == good:
                continue
            with self.subTest(name):
                other.write_bytes(data)
                other.replace(self.path)
                child = self.palette()
                self.loaded(child, "")
                # The window notices by itself, uses the right results and repairs the file.
                self.wait_for(lambda: self.replaced(data))
                self.assertEqual([self.loaded(child, q) for q in SEARCHES], want)
                child.stdin.close()
                child.wait()
        self.same(0)

    def replaced(self, data):
        try:
            return self.path.read_bytes() != data
        except (
            FileNotFoundError
        ):  # A wrong file is removed before the new one is written.
            return False

    def test_files_that_no_longer_fit_are_not_used(self):
        self.catalog()
        self.finder("index")
        file = self.path.read_bytes()
        (self.home / "overrides.json").write_text(
            json.dumps({"aliases": {"badge": "zebra"}})
        )
        self.assertEqual(len(self.loaded(self.palette(), "zebra")), 80)
        (self.home / "overrides.json").unlink()
        # An older copy of the store takes the place of this one.
        other = self.home / "findhound.copy"
        with store.opened() as db:
            db.execute("DELETE FROM changed WHERE n>5")
            db.execute("DELETE FROM records WHERE title LIKE '%badge%'")
            db.execute("VACUUM INTO ?", (str(other),))
        for end in ("-wal", "-shm"):
            (self.home / ("findhound.sqlite" + end)).unlink(missing_ok=True)
        other.replace(self.home / "findhound.sqlite")
        self.path.write_bytes(file)
        self.assertEqual(
            self.loaded(self.palette(), "badge"),
            self.loaded(self.palette(FINDHOUND_SAVED="0"), "badge"),
        )

    def test_older_stores_start_taking_notes(self):
        self.catalog()
        with store.opened() as db:
            for name in ("insert", "update", "lost", "found", "delete"):
                db.execute(f"DROP TRIGGER note_{name}")
            db.execute("DROP TABLE changed")
        self.finder("index")
        self.same(0)


# The tests of Start run in their own file.
for name in [n for n in dir(Start) if n.startswith("test_")]:
    setattr(Saved, name, None)
del Start

if __name__ == "__main__":
    unittest.main()
