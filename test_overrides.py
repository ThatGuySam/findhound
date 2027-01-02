import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import sources
import store


class Overrides(unittest.TestCase):
    def setUp(self):
        self.home = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.enterContext(patch.object(store, "ROOT", self.home))

    def test_missing_or_broken_file_changes_nothing(self):
        self.assertEqual(store.overrides(), {})
        (self.home / "overrides.json").write_text("{")
        self.assertEqual(store.overrides(), {})

    def test_extra_folders_are_optional(self):
        with patch.object(sources, "OVERRIDES", {}):
            self.assertFalse(sources.place("archive").exists())
            self.assertEqual(list(sources.place("queue").glob("*")), [])
        (self.home / "overrides.json").write_text(json.dumps({"archive": "~/old"}))
        with patch.object(sources, "OVERRIDES", store.overrides()):
            self.assertEqual(sources.place("archive"), Path(os.path.expanduser("~/old")))

    def test_private_folders_stay_out_unless_allowed(self):
        path = self.home / "work-private/notes"
        with patch.object(sources, "OVERRIDES", {}):
            self.assertTrue(sources.private(path))
            self.assertFalse(sources.private(self.home / "private-notes"))
        with patch.object(sources, "OVERRIDES", {"allow_private": ["work-private"]}):
            self.assertFalse(sources.private(path))
        both = {"allow_private": ["work-private"], "leave_out": ["work-private", "drafts"]}
        with patch.object(sources, "OVERRIDES", both):
            self.assertTrue(sources.private(path))
            self.assertTrue(sources.private(self.home / "drafts/brief"))
            self.assertFalse(sources.private(self.home / "overdrafts"))


if __name__ == "__main__":
    unittest.main()
