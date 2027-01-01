"""Print the Homebrew cask for a published version. publish.sh runs this."""

import re
import sys

CASK = """\
cask "{token}" do
  version "{version}"
  sha256 "{sha}"

  url "https://github.com/{tap}/releases/download/{token}-#{{version}}/{file}-#{{version}}-arm64.dmg"
  name "{name}"
  desc "Search AI conversations from every app and jump back into them"
  homepage "{home}"

  depends_on arch: :arm64
  depends_on macos: :sequoia

  app "{name}.app"
  binary "#{{appdir}}/{name}.app/Contents/MacOS/finder", target: "{token}"

  uninstall quit: "{id}"

  # Only the index and its schedule. The conversations belong to other apps.
  # The schedule is not under uninstall, because upgrades run that too.
  zap launchctl: "lc.sam.findhound.index",
      trash:     "~/Library/Application Support/Findhound"
end
"""


def token(name):
    """The name people type, such as findhound or find-that-thread."""
    return re.sub(r"[^a-z0-9]+", "-", name.lower().replace("'", "")).strip("-")


def cask(tap, name, bundle, version, sha):
    if not re.fullmatch(r"[0-9]+(\.[0-9]+){1,2}", version):
        raise ValueError("Unexpected version " + version)
    if not re.fullmatch("[0-9a-f]{64}", sha):
        raise ValueError("Unexpected checksum")
    return CASK.format(
        token=token(name),
        file=token(name),
        version=version,
        sha=sha,
        tap=tap,
        name=name,
        home=f"https://github.com/{tap}",
        id=bundle,
    )


if __name__ == "__main__":
    if sys.argv[1] == "token":
        print(token(sys.argv[2]))
    else:
        print(cask(*sys.argv[1:]), end="")
