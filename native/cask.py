"""Print the Homebrew cask for a published release, from `gh api` JSON on stdin.

The repository doubles as the Homebrew tap, so the result goes in Casks/.
"""

import json
import re
import sys

CASK = """\
# Written by native/cask.py when a release is published.
cask "{token}" do
  version "{version}"
  sha256 "{sha}"

  # The API address works while the repository is private. Homebrew finds the
  # sign-in that Git or the GitHub CLI already uses.
  url "{url}",
      header: [
        "Accept: application/octet-stream",
        *("Authorization: Bearer #{{GitHub::API.credentials}}" if GitHub::API.credentials.present?),
      ]
  name "{name}"
  desc "Search AI conversations from every app and jump back into them"
  homepage "{home}"

  depends_on arch: :arm64
  depends_on macos: :sonoma

  app "{name}.app"
  binary "#{{appdir}}/{name}.app/Contents/MacOS/finder", target: "{token}"

  uninstall quit: "{id}"

  # Only the index and its schedule. The conversations belong to other apps.
  # The schedule is not under uninstall, because upgrades run that too.
  zap launchctl: "lc.sam.recall.index",
      trash:     "~/Library/Application Support/Recall/local"
end
"""


def cask(release, repo, name, bundle):
    version = release["tag_name"].removeprefix("v")
    if not re.fullmatch(r"[0-9]+(\.[0-9]+){1,2}", version):
        raise ValueError("Unexpected version " + version)
    file = f"{name}-{version}-arm64.dmg"
    asset = next(a for a in release["assets"] if a["name"] == file)
    kind, _, sha = (asset.get("digest") or "").partition(":")
    if kind != "sha256" or not re.fullmatch("[0-9a-f]{64}", sha):
        raise ValueError("GitHub gave no checksum for " + file)
    return CASK.format(
        token=name.lower().replace(" ", "-"),
        version=version,
        sha=sha,
        url=f"https://api.github.com/repos/{repo}/releases/assets/{int(asset['id'])}",
        name=name,
        home=f"https://github.com/{repo}",
        id=bundle,
    )


if __name__ == "__main__":
    print(cask(json.load(sys.stdin), *sys.argv[1:]), end="")
