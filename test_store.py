"""One store, every client. Synthetic records only."""

import contextlib
import http.client
import io
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

import store

HERE = Path(__file__).resolve().parent
FINDER = HERE / "target/release/finder"


def row(uid, title="Sample", updated=10, source="Codex", text="", host="mac", **extra):
    return dict(
        key=f"{source}-{uid}-{title}",
        host=host,
        source=source,
        uid=uid,
        title=title,
        updated=updated,
        links={},
        text=text,
        **extra,
    )


def scan(part, *rows, end=True):
    events = [{"begin": part}, *rows] + ([{"end": part}] if end else [])
    return [json.dumps(e) for e in events]


class Store(unittest.TestCase):
    def setUp(self):
        self.home = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.enterContext(patch.object(store, "ROOT", self.home / "store"))
        self.enterContext(patch.object(store, "CHECKOUT", self.home / "checkout"))
        self.enterContext(patch("sys.stderr"))

    def titles(self, db):
        return sorted(r["title"] for r in store.catalog(db))

    def test_file_scan_checks_content_and_metadata_even_when_dates_match(self):
        first = row("a", source="Files", text="before")
        second = row("b", source="Files", text="remove")
        with store.opened() as db:
            def publish(*items):
                self.assertEqual(store.ingest(db, "local", scan("Files", *items)), [])

            publish(first, second)
            with patch.object(store, "insert", wraps=store.insert) as insert:
                publish(first, dict(first, text="duplicate"))
                insert.assert_not_called()
            self.assertEqual([r["text"] for r in store.catalog(db)], ["before"])
            for update in [dict(text="edited"), dict(links={"File":"file:///new"}),
                           dict(tags={"repo":"new"}), dict(key="new"), dict(title="renamed")]:
                first.update(update)
                publish(first)
                saved, = store.catalog(db)
                for key, value in update.items():
                    self.assertEqual(saved[key], value)

    def test_failed_scan_keeps_last_good_part(self):
        with store.opened() as db:
            store.ingest(
                db,
                "local",
                scan("Codex", row("a", "A")) + scan("T3", row("b", "B", source="T3")),
            )
            bad = store.ingest(
                db,
                "local",
                scan("Codex", end=False) + scan("T3", row("c", "C", source="T3")),
            )
            self.assertEqual(bad, ["local:Codex"])
            self.assertEqual(self.titles(db), ["A", "C"])
            # An empty scan and a cut-off transfer do not delete either.
            self.assertEqual(store.ingest(db, "local", scan("Codex")), ["local:Codex"])
            store.ingest(
                db, "local", scan("Codex", row("z", "Z"))[:2] + ['{"key": "tr']
            )
            self.assertEqual(self.titles(db), ["A", "C"])

    def test_a_folder_from_before_the_new_name_is_kept(self):
        here = sys.platform
        mac = "Library/Application Support/"
        for system, old, new in (
            ("darwin", mac + "Recall/local", mac + "Findhound Dev"),
            ("linux", ".local/share/recall", ".local/share/findhound"),
        ):
            with tempfile.TemporaryDirectory() as tmp:
                env = {"HOME": tmp, "PATH": os.environ["PATH"]}
                with (
                    patch.dict(os.environ, env, clear=True),
                    patch.object(store.sys, "platform", system),
                ):
                    self.assertEqual(store.home(), Path(tmp) / new)
                    (Path(tmp) / old).mkdir(parents=True)
                    self.assertEqual(store.home(), Path(tmp) / old)
                    # The app from Homebrew leaves data of a build from a checkout alone.
                    if system == "darwin":
                        with patch.object(store, "packaged", lambda: True):
                            self.assertEqual(
                                store.home(), Path(tmp) / mac / "Findhound"
                            )
                    # An old schedule names the folder itself.
                    with patch.dict(os.environ, {"RECALL_HOME": tmp}):
                        self.assertEqual(store.home(), Path(tmp))
                    if here == system and FINDER.exists():
                        run = [FINDER, "store"]  # The finder agrees with store.py.
                        said = subprocess.run(run, capture_output=True, text=True)
                        self.assertIn(old, said.stdout)

    def test_a_store_from_before_the_new_name_is_kept(self):
        with store.opened() as db:
            store.ingest(db, "local", scan("Codex", row("a", "Kept")))
        new = store.ROOT / "findhound.sqlite"
        self.assertEqual(store.file(), new)
        new.rename(store.ROOT / "recall.sqlite")
        with store.opened() as db:
            self.assertEqual(self.titles(db), ["Kept"])
        self.assertFalse(new.exists())
        if FINDER.exists():  # The finder reads the same file.
            run = [FINDER, "search", "Kept"]
            env = {**os.environ, "FINDHOUND_HOME": str(store.ROOT)}
            said = subprocess.run(run, capture_output=True, text=True, env=env)
            self.assertIn("Kept", said.stdout)

    def test_a_schedule_from_before_the_new_name_counts_until_it_is_stopped(self):
        home = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.enterContext(patch.object(store.Path, "home", lambda: home))
        agents = home / "Library/LaunchAgents"
        agents.mkdir(parents=True)
        self.assertEqual(store.schedule().stem, "lc.sam.findhound.dev.index")
        old = agents / "lc.sam.recall.index.plist"
        old.touch()
        self.assertEqual(store.schedule(), old)
        with patch.object(store, "packaged", lambda: True):
            self.assertEqual(store.schedule().stem, "lc.sam.findhound.index")

    def test_unreadable_items_keep_old_copies(self):
        with store.opened() as db:
            store.ingest(
                db,
                "local",
                scan(
                    "Files",
                    row("/gone/x", "X"),
                    row("/here/y", "Y"),
                    row("u", "U"),
                    row("v", "V"),
                ),
            )
            store.ingest(
                db,
                "local",
                scan(
                    "Files", {"missing": "/gone"}, {"failed": "u"}, row("/here/z", "Z")
                ),
            )
            self.assertEqual(self.titles(db), ["U", "X", "Z"])
            store.ingest(db, "local", scan("Files", row("/a/b", "B"), {"keep": True}))
            self.assertEqual(self.titles(db), ["B", "U", "X", "Z"])

    def test_copies_merge_without_losing_text_or_tags(self):
        with store.opened() as db:
            with store.change(db):
                store.replace(
                    db,
                    "depth:codex",
                    [
                        row(
                            "a",
                            "Old",
                            10,
                            text="early words",
                            tags={"project": "p", "status": "open"},
                        )
                    ],
                )
                store.replace(
                    db, "local:Codex", [row("a", "New", 20, text="late words")]
                )
                store.replace(
                    db, "peer:x:Codex", [row("a", "Other host", 5, host="linux")]
                )
                store.replace(
                    db, "copy:x:Exports", [row("c", "Web", 1, "ChatGPT", host="linux")]
                )
                store.replace(db, "bucket:e", [row("c", "Web 2", 2, "ChatGPT")])
            found = {r["title"]: r for r in store.catalog(db)}
            self.assertEqual(sorted(found), ["New", "Other host", "Web 2"])
            self.assertEqual(found["New"]["text"], "late words early words")
            self.assertEqual(found["New"]["tags"], {"project": "p", "status": "open"})

    def named(self, name):
        return patch("socket.gethostname", return_value=name + ".local")

    def test_a_new_network_name_is_still_the_same_computer(self):
        with self.named("desk"), store.opened() as db:
            self.assertEqual(store.computer(), "desk")
            store.ingest(db, "local", scan("T3", row("a", source="T3", host="desk")))
        with self.named("cafe-42"):
            self.assertEqual(store.computer(), "desk")
            # A store from before the name was saved goes by its records.
            with store.opened() as db:
                db.execute("DROP TABLE computer")
            self.assertEqual(store.computer(), "desk")
            with store.opened() as db:
                self.assertEqual(store.named(db), "desk")
                # Starting over keeps it too.
                store.set_aside(db)
            self.assertEqual(store.computer(), "desk")

    def test_chats_saved_twice_under_two_names_are_joined(self):
        key = lambda host, uid: store.key_of(host, "Codex", uid)
        made = lambda uid, host, **extra: {
            **row(uid, uid, host=host, **extra),
            "key": key(host, uid),
        }
        with self.named("cafe"), store.opened() as db:
            db.execute("DROP TABLE computer")
            old = [made(f"c{n}", "desk", text="early") for n in range(20)]
            new = [made(f"c{n}", "cafe", updated=5, text="late") for n in range(12)]
            new[1]["text"] = ""
            new.append(made("new", "cafe", text="only here"))
            store.ingest(db, "local", scan("Codex", *old))
            store.ingest(db, "peer:thistle", scan("Codex", made("c1", "thistle")))
            store.ingest(db, "local", scan("Codex", *new))
            self.assertEqual(db.execute("SELECT count(*) FROM lost").fetchone()[0], 20)
        with self.named("cafe"), store.opened() as db:
            store.same_computer(db)
            mine = {
                uid: (host, saved, text, updated)
                for host, uid, saved, text, updated in db.execute(
                    "SELECT host,uid,key,text,updated FROM records WHERE snapshot='local:Codex'"
                )
            }
            self.assertEqual(len(mine), 21)
            # What the last scan read goes first, unless it is empty.
            self.assertEqual(mine["c0"], ("desk", key("desk", "c0"), "late", 5))
            self.assertEqual(mine["c1"][2], "early")
            self.assertEqual(mine["new"][:3], ("desk", key("desk", "new"), "only here"))
            marked = db.execute("SELECT uid FROM records JOIN lost USING(id)")
            self.assertEqual({u for (u,) in marked}, {f"c{n}" for n in range(12, 20)})
            others = db.execute("SELECT host FROM records WHERE snapshot LIKE 'peer:%'")
            self.assertEqual(others.fetchall(), [("thistle",)])
            generation = db.execute("SELECT generation FROM state").fetchone()
            store.same_computer(db)
            self.assertEqual(
                db.execute("SELECT generation FROM state").fetchone(), generation
            )

    def test_another_computer_can_change_its_name_too(self):
        with store.opened() as db:
            store.ingest(
                db, "peer:attic", scan("T3", row("a", host="old", source="T3"))
            )
            store.ingest(db, "peer:attic", scan("Codex", row("b", host="old")))
            store.ingest(
                db, "peer:attic", scan("T3", row("a", host="new", source="T3"))
            )
            store.same_computer(db)
            self.assertEqual(store.usual(db, ("peer:attic",)), "old")
            hosts = db.execute("SELECT DISTINCT host FROM records").fetchall()
            self.assertEqual(hosts, [("old",)])

    def test_an_old_copy_from_another_computer_stays_apart(self):
        """Its missing files and apps say nothing about this computer."""
        old = self.home / "checkout/index.rows"
        old.parent.mkdir()
        rows = [
            row("a", "Elsewhere", 1, "T3", host="desk"),
            row("b", "Here", 1, "T3", host=store.computer()),
        ]
        old.write_text("".join(json.dumps(r) + "\n" for r in rows))
        names = {"copy:desk:T3", "earlier:T3"}
        with store.opened() as db:
            found = {n for (n,) in db.execute("SELECT name FROM snapshots")}
            self.assertEqual(found, names)
            self.assertEqual(store.known("T3"), {"b"})
            # A refresh connects to every peer, which this copy never asked for.
            with contextlib.redirect_stdout(io.StringIO()) as out:
                store.peers(db)
            self.assertEqual(out.getvalue(), "")
            # A store that an earlier version filled is put right too.
            with store.change(db):
                for table, column in ("records", "snapshot"), ("snapshots", "name"):
                    db.execute(f"DELETE FROM {table} WHERE {column} LIKE 'earlier:%'")
                    db.execute(f"UPDATE {table} SET {column}='before:T3'")
                store.insert(db, "before:T3", rows[1])
        with store.opened() as db:
            found = {n for (n,) in db.execute("SELECT name FROM snapshots")}
            self.assertEqual(found, names)
            self.assertEqual(self.titles(db), ["Elsewhere", "Here"])
            self.assertEqual(store.known("T3"), {"b"})

    def test_chats_without_a_typed_message_are_not_unreadable(self):
        with store.opened() as db:
            store.ingest(db, "local", scan("Claude Code", row("u", "U"), row("v", "V")))
            with contextlib.redirect_stderr(io.StringIO()) as err:
                lines = scan("Claude Code", {"blank": "u"}, row("v", "V"))
                store.ingest(db, "local", lines)
            self.assertEqual(self.titles(db), ["U", "V"])
            self.assertIn("without a typed message", err.getvalue())
            self.assertNotIn("unreadable", err.getvalue())

    def test_a_new_way_to_date_chats_replaces_later_dates(self):
        with store.opened() as db:
            with patch.object(store, "DATES", store.DATES - 1):
                store.ingest(
                    db, "local", scan("Codex", row("u", updated=50, text="long"))
                )
            when = lambda: [(r["updated"], r["text"]) for r in store.catalog(db)]
            # The first scan with the new rule is believed, but it loses no text.
            store.ingest(db, "local", scan("Codex", row("u", updated=20, bare=True)))
            self.assertEqual(when(), [(20, "long")])
            # After that, an earlier date is a sign of an old database again.
            store.ingest(db, "local", scan("Codex", row("u", updated=10)))
            self.assertEqual(when(), [(20, "long")])

    def test_rollback(self):
        with store.opened() as db:
            with store.change(db):
                store.replace(db, "local:T3", [row("a", "A")])
            with self.assertRaises(KeyError), store.change(db):
                store.replace(db, "local:T3", [row("b", "B"), {"source": "T3"}])
            self.assertEqual(self.titles(db), ["A"])
            self.assertEqual(
                db.execute("SELECT generation FROM state").fetchone(), (1,)
            )

    def test_old_files_import_once_and_forget(self):
        old = store.CHECKOUT
        old.mkdir()
        store.ROOT.mkdir()
        lines = lambda *r: "".join(json.dumps(x) + "\n" for x in r)
        (old / "rows").write_text(
            lines(
                row("a", "A", 5),
                row("f", "F", source="Files"),
                row("bad\ud83d", "Emoji"),
            )
        )
        # The installed copy has a newer version of the same thread.
        (store.ROOT / "rows").write_text(lines(row("a", "A2", 9), row("b", "B")))
        (old / "demo.bucket").write_text(
            lines({"name": "demo", "kind": "trace"}, row("t", "T"))
        )
        (old / "depth-codex.rows").write_text(
            lines(row("d", "D", origin="d", version=3))
        )
        (old / "preferences.json").write_text("{}")
        with store.opened() as db:
            self.assertEqual(self.titles(db), ["A2", "B", "D", "Emoji", "F", "T"])
            self.assertEqual(next(store.rows(db, "depth:codex"))["version"], 3)
            with store.change(db):
                store.remove(db, "bucket:demo")
        self.assertFalse((old / "demo.bucket").exists())
        self.assertTrue((store.ROOT / "preferences.json").exists())
        with store.opened() as db:
            self.assertEqual(self.titles(db), ["A2", "B", "D", "Emoji", "F"])
            # The next complete scan replaces imported records.
            store.ingest(db, "local", scan("Codex", row("n", "N")))
            self.assertEqual(self.titles(db), ["D", "F", "N"])


@unittest.skipUnless(FINDER.exists(), "Build the release binary first")
class Clients(unittest.TestCase):
    """The command, the pipe used by Blood, Rune and GPUI, and the web server."""

    def setUp(self):
        self.home = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.env = {**os.environ, "FINDHOUND_HOME": str(self.home)}
        # An installed copy has real files beside the code. Mark them as already
        # imported, so only the synthetic records reach this store.
        old = store.CHECKOUT.resolve()
        with (
            patch.object(store, "ROOT", self.home),
            patch.object(store, "CHECKOUT", self.home / "none"),
            store.opened() as db,
        ):
            for path in store.old_files(old):
                info = path.stat()
                stamp = f"{info.st_size}:{info.st_mtime_ns}"
                db.execute("INSERT INTO imported VALUES (?,?)", (str(path), stamp))
        self.ingest(row("a", "Alpha skyline"))

    def ingest(self, *rows):
        subprocess.run(
            ["python3", HERE / "store.py", "ingest", "local"],
            input="\n".join(scan("Codex", *rows)),
            text=True,
            env=self.env,
            check=True,
        )

    def command(self, q, binary=FINDER):
        out = subprocess.run(
            [binary, "search", q], env=self.env, capture_output=True, check=True
        )
        return [h["key"] for h in json.loads(out.stdout)]

    def pipe(self, proc, q):
        proc.stdin.write((q + "\n").encode())
        proc.stdin.flush()
        reply = bytearray()
        while (b := proc.stdout.read(1)) != b"\0":
            self.assertTrue(b)
            reply.extend(b)
        return [line.split("\t")[5] for line in reply.decode().splitlines()]

    def web(self, port, q):
        c = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
        c.request("POST", "/search", json.dumps({"q": q}), {"X-Finder": "1"})
        hits = json.load(c.getresponse())["hits"]
        c.close()
        return [h["key"] for h in hits]

    def test_open_clients_follow_the_store(self):
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        run = dict(stdout=subprocess.PIPE, env=self.env)
        palettes = [
            subprocess.Popen([FINDER, "palette"], stdin=subprocess.PIPE, **run)
            for _ in range(3)
        ]
        server = subprocess.Popen([FINDER, "gui", str(port)], **run)
        try:
            server.stdout.readline()
            self.assertEqual(self.command("skyline"), ["Codex-a-Alpha skyline"])
            for p in palettes:
                self.assertEqual(self.pipe(p, "skyline"), ["Codex-a-Alpha skyline"])
            self.assertEqual(self.web(port, "skyline"), ["Codex-a-Alpha skyline"])

            self.ingest(row("a", "Alpha skyline"), row("b", "Beta skyline", 20))
            want = self.command("skyline")
            self.assertEqual(len(want), 2)
            deadline = time.monotonic() + 10
            while time.monotonic() < deadline:
                got = [self.pipe(p, "skyline") for p in palettes]
                got.append(self.web(port, "skyline"))
                if all(g == want for g in got):
                    break
                time.sleep(0.1)
            self.assertEqual(got, [want] * 4)
        finally:
            for p in palettes:
                p.stdin.close()
                p.wait(5)
                p.stdout.close()
            server.terminate()
            server.wait(5)
            server.stdout.close()


if __name__ == "__main__":
    unittest.main()
