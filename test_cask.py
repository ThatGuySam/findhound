import unittest

from native.cask import cask, token
from native.formula import formula


class Cask(unittest.TestCase):
    def test_points_at_the_public_download(self):
        out = cask("me/homebrew-tap", "That App", "org.example.app", "0.2.0", "a" * 64)
        for part in (
            'cask "that-app" do',
            'version "0.2.0"',
            'sha256 "' + "a" * 64,
            "me/homebrew-tap/releases/download/that-app-#{version}/that-app-#{version}-arm64.dmg",
            '#{appdir}/That App.app/Contents/MacOS/finder", target: "that-app"',
        ):
            self.assertIn(part, out)

    def test_token(self):
        self.assertEqual(token("Sam's Thread Search"), "sams-thread-search")

    def test_refuses_odd_input(self):
        for version, sha in (("1", "a" * 64), ('1.0"', "a" * 64), ("1.0", "none")):
            with self.assertRaises(ValueError):
                cask("me/tap", "App", "org.example.app", version, sha)


class Formula(unittest.TestCase):
    def test_builds_one_commit(self):
        out = formula("0.1.0", "a" * 40, "find-again")
        for part in (
            "class FindAgain < Formula",
            'revision: "' + "a" * 40,
            'version "0.1.0"',
            'libexec/"bin/finder" => "find-again"',
        ):
            self.assertIn(part, out)

    def test_refuses_odd_input(self):
        for version, commit in (("1", "a" * 40), ("0.1.0", "main")):
            with self.assertRaises(ValueError):
                formula(version, commit)


if __name__ == "__main__":
    unittest.main()
