"""Print the Homebrew formula for the app and its command.

    python3 native/formula.py VERSION APP_SHA256 CLI_SHA256 [FOLDER_URL]

native/package.sh builds the app for Apple silicon, which brings the command and
Python. native/cli.sh builds the command alone, for Intel Macs.
"""

from pathlib import Path
import re
import sys
import tomllib

# To rename the command, change this and the file name in the tap.
NAME = "findhound"
BUNDLE = "Findhound"
TAP = "ThatGuySam/homebrew-tap"

FORMULA = """\
class {name} < Formula
  desc "Search AI conversations from every app and jump back into them"
  homepage "https://github.com/{tap}"
  version "{version}"

  depends_on macos: :sonoma

  on_arm do
    url "{url}/{file}-app-{version}.tar.gz"
    sha256 "{app}"
  end
  on_intel do
    url "{url}/{file}-cli-{version}.tar.gz"
    sha256 "{cli}"
    depends_on "python@{python}"
  end

  def install
    if Hardware::CPU.arm?
      prefix.install "{bundle}.app"
      bin.install_symlink prefix/"{bundle}.app/Contents/MacOS/finder" => "{command}"
      return
    end
    libexec.install "bin", "Resources"
    python = formula_opt_bin("python@{python}")/"python{python}"
    # Not install_symlink, which would pin the link to today's Python version.
    (libexec/"Resources/python/bin").mkpath
    ln_s python, libexec/"Resources/python/bin/python3"
    bin.install_symlink libexec/"bin/finder" => "{command}"
  end

  def caveats
    start = <<~EOS
      Open the app and put it in Applications. Do this after an upgrade too:
        {command} app
    EOS
    rest = <<~EOS
      Or search from the terminal:
        {command} refresh
        {command} search calendar import
      After an upgrade, refresh once more to keep searches fast.
      The index stays on this Mac, in ~/Library/Application Support/Findhound.
      Uninstalling leaves the index and the copy in Applications.
    EOS
    Hardware::CPU.arm? ? start + rest : rest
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


def formula(version, app, cli, url=None, name=NAME, bundle=BUNDLE, python="3.14"):
    if not re.fullmatch(r"[0-9]+(\.[0-9]+){1,2}", version):
        raise ValueError("Unexpected version " + version)
    if not all(re.fullmatch("[0-9a-f]{64}", sha) for sha in (app, cli)):
        raise ValueError("Unexpected checksum")
    return FORMULA.format(
        name="".join(part.capitalize() for part in name.split("-")),
        command=name,
        file=name,
        bundle=bundle,
        version=version,
        tap=TAP,
        url=url or f"https://github.com/{TAP}/releases/download/{name}-{version}",
        app=app,
        cli=cli,
        python=python,
    )


def current():
    file = Path(__file__).resolve().parents[1] / "Cargo.toml"
    return tomllib.loads(file.read_text())["package"]["version"]


if __name__ == "__main__":
    known = {"name": lambda: NAME, "version": current}
    print(known[sys.argv[1]]() if sys.argv[1] in known else formula(*sys.argv[1:]), end="")
