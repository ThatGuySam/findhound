import json
import os
import plistlib
import subprocess
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch
from native import actions, settings


class Settings(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.plist = self.root / "schedule.plist"
        for target, name, value in [
            (actions, "ROOT", self.root),
            (actions, "PREFS", self.root / "prefs"),
            (settings, "SCHEDULE", self.plist),
            (settings, "APP_DIRS", [self.root / "Applications"]),
            (settings, "FINDER", self.root / "missing"),
            (settings, "BIN", [str(self.root / "bin")]),
            (settings.os, "defpath", ""),
            (settings.Path, "home", lambda: self.root),
        ]:
            p = patch.object(target, name, value)
            p.start()
            self.addCleanup(p.stop)

    def rows(self, error=None, opened=""):
        return settings.rows(actions.prefs(), error, opened)

    def row(self, key, error=None):
        return next(r for r, _ in self.rows(error) if r[1] == key)

    def listed(self, opened=""):
        return [r[1] for r, _ in self.rows(opened=opened) if r[1] in settings.SOURCES]

    def finder(self, *found):
        """Stand in for findhound-apps with a fixed answer."""
        tool = self.root / "findhound-apps"
        tool.write_text("#!/bin/sh\ncat <<'END'\n" + json.dumps(found) + "\nEND\n")
        tool.chmod(0o700)
        self.enterContext(patch.object(settings, "FINDER", tool))

    def history(self, name, when):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.touch()
        os.utime(path, (when, when))

    def schedule(self, *sources):
        args = ["python3", "background.py", "run", *sources, "--batch", "12"]
        self.plist.write_bytes(plistlib.dumps({"ProgramArguments": args}))

    def test_offers_installed_apps_and_current_choice(self):
        (self.root / "Applications/Safari.app").mkdir(parents=True)
        actions.prefs(browser="Arc")
        self.assertEqual(
            self.row("browser")[4:],
            ("Arc", "System default", "Safari", "Arc", "Other app…"),
        )
        with self.assertRaises(ValueError):
            settings.change("browser", "Calculator")

    def test_look_is_shared_and_checked(self):
        self.assertEqual(self.row("kit")[4:], ("Swift", "Swift", "shadcn"))
        settings.change("kit", "shadcn")
        self.assertEqual(self.row("kit")[4], "shadcn")
        with self.assertRaises(ValueError):
            settings.change("kit", "Windows 98")
        actions.prefs(kit="gone")
        self.assertEqual(self.row("kit")[4], "Swift")

    def test_browsers_follow_recent_use(self):
        self.finder(
            dict(kind="browser", name="Safari", path="/s", icon="pick-s", used=5),
            dict(kind="browser", name="Dia", path="/d", icon="pick-d", used=9),
            dict(
                kind="browser",
                name="Zen",
                path="/z",
                icon="pick-z",
                used=1,
                running=True,
            ),
            dict(kind="terminal", name="Rex", path="/r", icon="pick-r", used=1),
        )
        row, icons = next(r for r in self.rows() if r[0][1] == "browser")
        self.assertEqual(
            row[5:], ("System default", "Zen", "Dia", "Safari", "Other app…")
        )
        self.assertEqual(icons, ["web-other", "pick-z", "pick-d", "pick-s", ""])
        settings.change("browser", "Dia")
        self.assertEqual(actions.prefs()["browser_app"], "/d")
        settings.change("browser", "System default")
        self.assertEqual(actions.prefs()["browser_app"], "")

    def test_other_app_adds_a_browser_by_hand(self):
        app = self.root / "elsewhere/New Browser.app"
        app.mkdir(parents=True)
        done = subprocess.CompletedProcess([], 0, f"{app}/\n", "")
        with patch.object(settings.subprocess, "run", return_value=done):
            self.assertIsNone(settings.change("browser", "Other app…"))
        cmd = actions.command(
            "ChatGPT", "Web", "https://chatgpt.com/c/x", actions.prefs()
        )
        self.assertEqual(cmd[1:3], ["-a", str(app)])
        settings.change("browser", "System default")
        self.assertIn("New Browser", self.row("browser"))

    def test_cancelling_other_app_changes_nothing(self):
        done = subprocess.CompletedProcess([], 1, "", "")
        with patch.object(settings.subprocess, "run", return_value=done):
            self.assertIsNone(settings.change("browser", "Other app…"))
        self.assertEqual(actions.prefs(), {})
        with patch.object(settings.subprocess, "run") as run:
            settings.change("browser", "Other app…")  # A click that was waiting.
        run.assert_not_called()

    def test_an_app_that_moved_asks_for_its_folder(self):
        with patch.object(settings.store, "ROOT", self.root):
            with settings.store.opened() as db, settings.store.change(db):
                problem = settings.locate.explain("t3")
                settings.store.note(db, "local:T3", error=problem)
                settings.store.note(db, "local:Codex", error="Busy.")
            keys = [r[1] for r, _ in self.rows()]
            self.assertEqual(keys[keys.index("t3") + 1], "folder-t3")
            self.assertNotIn("folder-codex", keys)
            self.assertEqual(self.row("folder-t3")[2], "T3 Code's folder was not found")
            # Without the Mac picker, say what else works.
            section, message = settings.change("folder-t3", "")
            self.assertEqual(section, "index")
            self.assertIn("findhound config locate t3", message)
            self.enterContext(patch.object(settings, "FINDER", self.root / "tool"))
            settings.FINDER.touch()
            with patch.object(settings, "pick", return_value=None):
                self.assertIsNone(settings.change("folder-t3", ""))
            self.assertIn("folder-t3", [r[1] for r, _ in self.rows()])
        with self.assertRaises(ValueError):
            settings.change("folder-safari", "")

    def test_the_packaged_app_offers_its_command(self):
        self.assertNotIn("command", [r[1] for r, _ in self.rows()])  # A checkout.
        contents = self.root / "Find That.app/Contents"
        program = contents / "MacOS/finder"
        program.parent.mkdir(parents=True)
        program.touch()
        info = plistlib.dumps({"CFBundleName": "Find That"})
        (contents / "Info.plist").write_bytes(info)
        brew, usual = self.root / "brew", self.root / "usual"
        brew.mkdir()
        self.enterContext(patch.object(settings, "CONTENTS", contents))
        self.enterContext(patch.object(settings, "PATHS", [brew, usual]))
        link = usual / "find-that"

        self.assertEqual(self.row("link")[-1], "Install")
        self.assertIsNone(settings.change("link", "Install"))
        self.assertEqual(link.resolve(), program.resolve())
        self.assertEqual(self.row("unlink")[-1], "Remove")
        settings.change("link", "Install")  # A second click.
        self.assertTrue(link.is_symlink())
        settings.change("unlink", "Remove")
        self.assertFalse(link.is_symlink())

        # A link to an app that is gone is replaced. Someone else's command is not.
        link.symlink_to(self.root / "gone")
        settings.change("link", "Install")
        self.assertEqual(link.resolve(), program.resolve())
        for folder in (usual, brew):
            other = folder / "find-that"
            other.unlink(missing_ok=True)
            other.write_text("other")
            self.assertIn("another copy", self.row("link")[2])
            self.assertIn("find-that-dev", self.row("command")[3])
            self.assertEqual(len(self.row("link")), 5)  # No button.
            for key in ("link", "unlink"):
                settings.change(key, "")
            self.assertEqual(other.read_text(), "other")
            other.unlink()
        kept = self.root / "Cellar/find-that/1/finder"
        kept.parent.mkdir(parents=True)
        kept.write_text("")
        (brew / "find-that").symlink_to(kept)
        self.assertIn(f"works in a terminal, from {brew}", self.row("link")[2])
        (brew / "find-that").unlink()
        (brew / "find-that").symlink_to(program)
        self.assertIn(f"works in a terminal, from {brew}", self.row("link")[2])
        settings.change("unlink", "")
        self.assertTrue((brew / "find-that").exists())
        (brew / "find-that").unlink()
        # An older command elsewhere may win over a link that is ours.
        settings.change("link", "Install")
        (brew / "find-that").write_text("older")
        self.assertIn(f"{brew} belongs to another copy", self.row("link")[2])
        (brew / "find-that").unlink()
        settings.change("unlink", "Remove")

        # The folder needs a password. Cancel says nothing, a failure does.
        def run(cmd, **_):
            stderr = answer if cmd[0] == "osascript" else ""
            return subprocess.CompletedProcess(cmd, 1, "", stderr)

        with patch.object(settings.subprocess, "run", run):
            answer = "User canceled. (-128)"
            self.assertIsNone(settings.change("link", ""))
            (self.root / ".picked").unlink()
            answer = "No."
            section, message = settings.change("link", "")
        self.assertEqual(section, "command")
        self.assertIn(str(link), message)
        moved = Path("/Volumes/Find That/Find That.app/Contents")
        with (
            patch.object(settings, "CONTENTS", moved),
            patch.object(settings.Path, "read_bytes", lambda _: info),
            patch.object(settings.Path, "is_file", lambda _: True),
        ):
            self.assertEqual(settings.command()[2], "away")

    def test_ai_apps_are_found_and_sorted_by_use(self):
        self.assertEqual(self.listed(), [])
        self.history(".codex/state_5.sqlite", 100)
        self.history(".t3/userdata/state.sqlite", 200)
        self.history(".codex/state_5.sqlite-shm", 900)
        self.assertEqual(self.listed(), ["t3", "codex"])
        self.history(".codex/state_5.sqlite-wal", 300)
        self.assertEqual(self.listed(), ["codex", "t3"])
        self.finder(dict(kind="ai", name="t3", used=400))
        self.assertEqual(self.listed(), ["t3", "codex"])
        self.history("bin/claude", 1)
        (self.root / "bin/claude").chmod(0o700)
        self.assertEqual(self.listed(), ["t3", "codex", "claude-code"])

    def test_an_app_that_was_not_found_can_be_turned_on(self):
        self.history(".codex/state_5.sqlite", 100)
        self.assertEqual(self.row("more")[2], "4 more apps not found on this Mac")
        self.assertEqual(self.listed("a"), list(settings.SOURCES))
        self.assertEqual(self.row("codex")[4], "on")
        settings.change("antigravity", "on")
        self.assertEqual(self.listed(), ["codex", "antigravity"])
        self.assertEqual(self.row("more")[2], "3 more apps not found on this Mac")

    def test_turning_history_off_keeps_saved_searches(self):
        actions.prefs(query="alpha")
        settings.change("remember", "off")
        self.assertEqual(self.row("clear")[2], "1 saved search")
        settings.change("clear", "")
        self.assertEqual(self.row("clear")[2:], ("No saved searches", "", ""))

    def test_more_shows_less_likely_browsers(self):
        self.finder(
            dict(kind="browser", name="Safari", path="/s", icon="pick-s", used=5),
            dict(
                kind="maybe",
                name="Polypane",
                path=str(self.root),
                icon="pick-p",
                used=9,
            ),
        )
        self.assertEqual(self.row("browser")[5:], ("System default", "Safari", "More…"))
        wide = next(r for r, _ in self.rows(opened="b") if r[1] == "browser")
        self.assertEqual(wide[6:], ("Safari", "Polypane", "Other app…"))
        settings.change("browser", "Polypane")
        self.assertEqual(actions.prefs()["added_browsers"], [str(self.root)])

    def test_turning_an_app_off_also_leaves_the_schedule(self):
        self.schedule("codex", "opencode")
        with patch.object(settings.subprocess, "run") as run:
            settings.change("codex", "off")
            settings.change("t3", "off")
        self.assertEqual(
            [c.args[0][2:] for c in run.call_args_list],
            [["stop"], ["enable", "opencode"]],
        )
        self.assertEqual(actions.prefs()["index"], {"codex": False, "t3": False})

    def test_failed_indexing_change_is_reported(self):
        self.schedule("codex")
        self.history(".codex/state_5.sqlite", 100)
        failed = subprocess.CalledProcessError(1, "launchctl")
        with patch.object(settings.subprocess, "run", side_effect=failed):
            error = settings.change("codex", "off")
        self.assertEqual(
            error, ("index", "Codex did not change. The schedule covers Codex.")
        )
        self.assertEqual(self.row("codex")[4], "on")
        self.assertEqual(self.row("index", error)[::2], ("error", "AI apps", ""))
        self.assertEqual(self.row("index", error)[3], error[1])


if __name__ == "__main__":
    unittest.main()
