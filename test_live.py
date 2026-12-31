from contextlib import closing
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import patch
from native import actions, live

IDS = [f"0000000{n}-5fed-49c2-bd7e-00000000000{n}" for n in range(9)]


class Live(unittest.TestCase):
    def setUp(self):
        self.home = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.enterContext(patch.object(live.Path, "home", return_value=self.home))
        (self.home / ".claude/sessions").mkdir(parents=True)
        (self.home / ".codex").mkdir()

    def record(self, pid, **values):
        path = self.home / f".claude/sessions/{pid}.json"
        path.write_text(json.dumps({"pid": pid, **values}))

    def threads(self, *rows):
        with closing(sqlite3.connect(self.home / ".codex/state_5.sqlite")) as db:
            db.execute("CREATE TABLE threads (id, cwd, originator, source, created_at)")
            db.executemany("INSERT INTO threads VALUES (?,?,?,?,?)", rows)
            db.commit()

    def items(self, programs, running):
        """List tabs for a fake Rex with one session and one program per tab."""

        def api(method, **args):
            if method == "session.list":
                return {"sessions": [{"session_id": "session:s"}, {"session_id": "e"}]}
            if method == "session.view":
                if args["session_id"] == "e":  # A session without tabs has no key.
                    return {"session_id": "e", "label": "Empty"}
                return {
                    "session_id": "session:s",
                    "label": "Today",
                    "windows": [
                        {
                            "window_id": f"window:{i}",
                            "label": label,
                            "layers": [{"blocks": [{"block_id": str(i)}]}],
                        }
                        for i, (label, _) in enumerate(programs)
                    ],
                }
            return {"foreground": programs[int(args["block_id"])][1]}

        with (
            patch.object(live, "api", api),
            patch.object(live, "processes", return_value=running),
        ):
            return live.rex_items()

    def test_tabs_become_their_conversations(self):
        self.record(1, sessionId=IDS[1])
        self.threads(
            (IDS[3], "/w/app", "codex-tui", "cli", 1001),
            (IDS[4], "/w/app", "codex-tui", '{"subagent":1}', 1001),
            (IDS[5], "/w/two", "codex-tui", "cli", 1001),
            (IDS[6], "/w/two", "codex-tui", "cli", 1002),
        )
        found = self.items(
            [
                ("Plan", {"pid": 1, "name": "claude.exe", "argv0": "claude"}),
                ("Fix", {"pid": 2, "argv0": "codex"}),
                ("New", {"pid": 3, "argv0": "codex", "cwd": "/w/app"}),
                ("Unsure", {"pid": 4, "argv0": "codex", "cwd": "/w/two"}),
                ("Window d59057d7", {"pid": 5, "argv0": "-zsh", "cwd": "/w/site"}),
                ("Window d59057d8", {"pid": 6, "argv0": "node", "cwd": "/w/site"}),
                ("Done", {}),
            ],
            {
                1: (1000, f"claude --resume {IDS[0]}"),
                2: (1000, f"codex resume {IDS[2]}"),
                3: (1000, "codex"),
                4: (1000, "codex"),
            },
        )
        self.assertEqual(
            [(i["source"], i["uid"], i["title"]) for i in found],
            [
                ("Claude Code", IDS[1], "Plan"),
                ("Codex", IDS[2], "Fix"),
                ("Codex", IDS[3], "New"),
                ("Rex", "window:3", "Unsure"),
                ("Rex", "window:4", "site"),
                ("Rex", "window:5", "node · site"),
                ("Rex", "window:6", "Done"),
            ],
        )
        self.assertEqual(found[0]["open"], "rex:session:s/window:0")

    def test_desktop_apps(self):
        self.record(
            1,
            sessionId=IDS[1],
            hostSessionId="local_" + IDS[7],
            entrypoint="claude-desktop",
        )
        host = "local_" + IDS[8]
        self.record(
            2, sessionId=IDS[2], hostSessionId=host, entrypoint="claude-desktop"
        )
        self.record(3, sessionId=IDS[3], entrypoint="sdk-cli")
        with patch.object(live, "processes", return_value={1: (0, "/x/claude")}):
            found = live.app_items()
        link = f"claude://claude.ai/epitaxy/local_{IDS[7]}"
        self.assertEqual([(i["uid"], i["open"]) for i in found], [(IDS[1], link)])

    def test_claude_sessions_open_by_link(self):
        support = self.home / "Library/Application Support/Claude"
        folder = support / "claude-code-sessions/a/b"
        folder.mkdir(parents=True)
        for n, archived in ((1, False), (2, True)):
            name = "local_" + IDS[n]
            record = {"sessionId": name, "isArchived": archived}
            (folder / f"{name}.json").write_text(json.dumps(record))

        def press(label, name):
            return actions.destination(
                "Claude Code", label, live.CLAUDE + name, IDS[5], {}
            )

        for label in ("App", "Go to"):
            link = f"claude://claude.ai/epitaxy/local_{IDS[1]}"
            self.assertEqual(press(label, "local_" + IDS[1]), ["/usr/bin/open", link])
        for name, words in (
            ("local_" + IDS[2], "archived"),
            ("local_" + IDS[3], "no longer lists"),
            ("local_x?q=1", "Invalid"),
        ):
            with self.assertRaisesRegex(ValueError, words):
                press("App", name)

    def test_without_rex_nothing_is_open(self):
        self.assertEqual(live.items(), [])

    def test_already_open_wins(self):
        tab = {"source": "Codex", "uid": IDS[1], "open": "rex:session:s/window:0"}
        with patch.object(live, "rex_items", return_value=[tab]):
            for label, value in (("Terminal", IDS[1]), ("Go to", "rex:old/old")):
                cmd = actions.destination("Codex", label, value, IDS[1], {})
                self.assertEqual(cmd[-2:], ["go", tab["open"]])
            # The tab has closed since the list was drawn, so open it again.
            cmd = actions.destination(
                "Codex", "Go to", "rex:old/old", IDS[2], {"terminal": "Rex"}
            )
            self.assertIn(f"codex resume {IDS[2]}", cmd[-2])
        with self.assertRaises(ValueError):
            actions.destination("Rex", "Go to", "rex:--help", "w", {})

    def test_go_needs_the_tab(self):
        with patch.object(live, "api", return_value={}):
            with self.assertRaises(LookupError):
                live.go("rex:session:s/window:0")


if __name__ == "__main__":
    unittest.main()
