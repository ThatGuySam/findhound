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
    def test_points_at_the_public_downloads(self):
        out = formula("0.1.0", "a" * 64, "b" * 64, name="find-again", bundle="Find Again")
        for part in (
            "class FindAgain < Formula",
            "/releases/download/find-again-0.1.0/find-again-app-0.1.0.tar.gz",
            "/releases/download/find-again-0.1.0/find-again-cli-0.1.0.tar.gz",
            'sha256 "' + "a" * 64,
            'sha256 "' + "b" * 64,
            '"Find Again.app/Contents/MacOS/finder" => "find-again"',
            'libexec/"bin/finder" => "find-again"',
        ):
            self.assertIn(part, out)

    def test_refuses_odd_input(self):
        good = "a" * 64
        for version, app, cli in (
            ("1", good, good),
            ("0.1.0", "none", good),
            ("0.1.0", good, "none"),
        ):
            with self.assertRaises(ValueError):
                formula(version, app, cli)


if __name__ == "__main__":
    unittest.main()
