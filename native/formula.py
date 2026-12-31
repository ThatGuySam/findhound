"""Print the Homebrew formula for the command line version.

    python3 native/formula.py VERSION SHA256 [URL]

native/cli.sh builds the download. Homebrew supplies Python.
"""

from pathlib import Path
import re
import sys
import tomllib

# To rename the command, change this and the file name in the tap.
NAME = "recall"
TAP = "ThatGuySam/homebrew-tap"

FORMULA = """\
class {name} < Formula
  desc "Search AI conversations from every app and jump back into them"
  homepage "https://github.com/{tap}"
  url "{url}"
  sha256 "{sha}"

  depends_on :macos
  depends_on "python@{python}"

  def install
    libexec.install "bin", "Resources"
    python = formula_opt_bin("python@{python}")/"python{python}"
    # Not install_symlink, which would pin the link to today's Python version.
    (libexec/"Resources/python/bin").mkpath
    ln_s python, libexec/"Resources/python/bin/python3"
    bin.install_symlink libexec/"bin/finder" => "{command}"
  end

  def caveats
    <<~EOS
      Build the index first, then search it:
        {command} refresh
        {command} search calendar import
      After an upgrade, refresh once more to keep searches fast.
      The index stays on this Mac, in ~/Library/Application Support/Recall/local.
      Uninstalling leaves it there.
    EOS
  end

  test do
    ENV["RECALL_HOME"] = testpath/"store"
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


def formula(version, sha, url=None, name=NAME, python="3.14"):
    if not re.fullmatch(r"[0-9]+(\.[0-9]+){1,2}", version):
        raise ValueError("Unexpected version " + version)
    if not re.fullmatch("[0-9a-f]{64}", sha):
        raise ValueError("Unexpected checksum")
    file = f"{name}-cli-{version}"
    return FORMULA.format(
        name="".join(part.capitalize() for part in name.split("-")),
        command=name,
        tap=TAP,
        url=url or f"https://github.com/{TAP}/releases/download/{file}/{file}.tar.gz",
        sha=sha,
        python=python,
    )


def current():
    file = Path(__file__).resolve().parents[1] / "Cargo.toml"
    return tomllib.loads(file.read_text())["package"]["version"]


if __name__ == "__main__":
    known = {"name": lambda: NAME, "version": current}
    print(known[sys.argv[1]]() if sys.argv[1] in known else formula(*sys.argv[1:]), end="")
