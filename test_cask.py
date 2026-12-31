import unittest

from native.cask import cask


class Cask(unittest.TestCase):
    def release(self, **asset):
        base = {"id": 7, "name": "Recall-0.2.0-arm64.dmg", "digest": "sha256:" + "a" * 64}
        return {"tag_name": "v0.2.0", "assets": [{"id": 6, "name": "x"}, {**base, **asset}]}

    def test_points_at_the_release_file(self):
        out = cask(self.release(), "me/app", "Recall", "lc.sam.recall")
        for part in (
            'cask "recall" do',
            'version "0.2.0"',
            'sha256 "' + "a" * 64,
            "repos/me/app/releases/assets/7",
            '#{appdir}/Recall.app/Contents/MacOS/finder", target: "recall"',
            "Bearer #{GitHub::API.credentials}",
        ):
            self.assertIn(part, out)

    def test_needs_a_checksum(self):
        with self.assertRaises(ValueError):
            cask(self.release(digest=None), "me/app", "Recall", "lc.sam.recall")


if __name__ == "__main__":
    unittest.main()
