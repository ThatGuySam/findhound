"""Print the Homebrew formula for the app and its command.

    python3 native/formula.py VERSION SHA256 [URL]

native/package.sh builds the download. The app brings the command
and Python. It needs Apple silicon, because Homebrew no longer has ready-made
programs for Intel Macs.
"""

from pathlib import Path
import re
import sys
import tomllib

# To rename the command, change this and the file name in the tap.
NAME = "findhound"
BUNDLE = "Findhound"
REPO = "ThatGuySam/findhound"

FORMULA = """\
class {name} < Formula
  desc "Search AI conversations from every app and jump back into them"
  homepage "https://github.com/{repo}"
  url "{url}"
  sha256 "{sha}"

  depends_on arch: :arm64
  depends_on macos: :sequoia

  def install
    prefix.install "{bundle}.app"
    bin.install_symlink prefix/"{bundle}.app/Contents/MacOS/finder" => "{command}"
    generate_completions_from_executable(bin/"{command}", "completions", shells: [:bash, :zsh])
  end

  def caveats
    <<~EOS
      Open the app and put it in Applications. Do this after an upgrade too:
        {command} app
      If that isn't found, or an older copy answers, this always runs the new one:
        #{{opt_bin}}/{command} app
      Or search from the terminal:
        {command} refresh
        {command} search calendar import
      After an upgrade, refresh once more to keep searches fast.
      The index stays on this Mac, in ~/Library/Application Support/Findhound.
      Uninstalling leaves the index and the copy in Applications.
    EOS
  end

  test do
    ENV["FINDHOUND_HOME"] = testpath/"store"
    ENV["FINDER_ROOTS"] = ""
    session = "11111111-1111-4111-8111-111111111111"
    (testpath/".claude/projects/x/#{{session}}.jsonl").write <<~JSON
      {{"type":"user","cwd":"/tmp","message":{{"content":"Plan the venue visit"}}}}
    JSON
    assert_match version.to_s, shell_output("#{{bin}}/{command} --version")
    system bin/"{command}", "refresh"
    assert_match "Plan the venue visit", shell_output("#{{bin}}/{command} search venue")
  end
end
"""


def formula(version, sha, url=None, name=NAME, bundle=BUNDLE):
    if not re.fullmatch(r"[0-9]+(\.[0-9]+){1,2}", version):
        raise ValueError("Unexpected version " + version)
    if not re.fullmatch("[0-9a-f]{64}", sha):
        raise ValueError("Unexpected checksum")
    file = f"{name}-{version}"
    return FORMULA.format(
        name="".join(part.capitalize() for part in name.split("-")),
        command=name,
        bundle=bundle,
        repo=REPO,
        url=url or f"https://github.com/{REPO}/releases/download/{file}/{file}.tar.gz",
        sha=sha,
    )


def current():
    file = Path(__file__).resolve().parents[1] / "Cargo.toml"
    return tomllib.loads(file.read_text())["package"]["version"]


if __name__ == "__main__":
    known = {"name": lambda: NAME, "version": current}
    print(known[sys.argv[1]]() if sys.argv[1] in known else formula(*sys.argv[1:]), end="")
