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
        ]:
            p = patch.object(target, name, value)
            p.start()
            self.addCleanup(p.stop)

    def row(self, key, error=None):
        rows = settings.rows(actions.prefs(), settings.scheduled(), error)
        return next(r for r in rows if r[1] == key)

    def schedule(self, *sources):
        args = ["python3", "background.py", "run", *sources, "--batch", "12"]
        self.plist.write_bytes(plistlib.dumps({"ProgramArguments": args}))

    def test_offers_installed_apps_and_current_choice(self):
        (self.root / "Applications/Safari.app").mkdir(parents=True)
        settings.change("browser", "Arc")
        self.assertEqual(self.row("browser")[4:], ("Arc", "System default", "Safari", "Arc"))
        with self.assertRaises(ValueError):
            settings.change("browser", "Calculator")

    def test_turning_history_off_keeps_saved_searches(self):
        actions.prefs(query="alpha")
        settings.change("remember", "off")
        self.assertEqual(self.row("clear")[2], "1 saved search")
        settings.change("clear", "")
        self.assertEqual(self.row("clear")[2:], ("No saved searches", "", ""))

    def test_indexing_needs_a_lasting_place(self):
        moved = Path("/private/var/folders/x/AppTranslocation/y/d/Recall.app")
        with (
            patch.object(actions, "APP", moved),
            patch.object(settings.subprocess, "run") as run,
        ):
            self.assertIn("Applications", settings.change("codex", "on"))
        run.assert_not_called()

    def test_indexing_keeps_other_sources(self):
        self.schedule("codex")
        with patch.object(settings.subprocess, "run") as run:
            settings.change("opencode", "on")
        self.assertEqual(
            [c.args[0][2:] for c in run.call_args_list],
            [["stop"], ["enable", "codex", "opencode"]],
        )
        with patch.object(settings.subprocess, "run") as run:
            settings.change("codex", "off")
            settings.change("opencode", "off")
        self.assertEqual([c.args[0][2:] for c in run.call_args_list], [["stop"]])

    def test_failed_indexing_change_is_reported(self):
        self.schedule("codex")
        failed = subprocess.CalledProcessError(1, "launchctl")
        with patch.object(settings.subprocess, "run", side_effect=failed):
            error = settings.change("codex", "off")
        self.assertEqual(error, "Codex did not change. Indexing is on for Codex.")
        self.assertEqual(self.row("codex")[4], "on")
        self.assertEqual(self.row("error", error)[0], "error")


if __name__ == "__main__":
    unittest.main()
