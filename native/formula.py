"""Print the Homebrew formula that builds the command line version from source.

    python3 native/formula.py VERSION COMMIT

It needs no Apple signing, because each Mac builds its own copy. It has the same
folders as the packaged app, so the program finds its scripts and Python there.
"""

import re
import sys

# To rename the command, change these two and the file name in the tap.
NAME = "recall"
REPO = "https://github.com/ThatGuySam/sams-thread-search"

FORMULA = """\
class {name} < Formula
  desc "Search AI conversations from every app and jump back into them"
  homepage "{repo}"
  url "{repo}.git",
      revision: "{commit}"
  version "{version}"

  depends_on "rust" => :build
  depends_on :macos
  depends_on "python@{python}"

  def fetch
    system "cargo", "fetch", *std_cargo_fetch_args
  end

  def install
    system "cargo", "install", *std_cargo_args(root: libexec)
    skip = %w[cask formula parity record traces vectors].map {{ |name| "#{{name}}.py" }}
    app = libexec/"Resources/app"
    app.install Dir["*.py"].reject {{ |f| f.start_with?("test_") || skip.include?(f) }}
    app.install "refresh", "peer", "index.html"
    (app/"native").install Dir["native/*.py"].reject {{ |f| skip.include?(File.basename(f)) }}
    (app/"native").install "native/icons"
    python = Formula["python@{python}"].opt_bin/"python{python}"
    (libexec/"Resources/python/bin").install_symlink python => "python3"
    bin.install_symlink libexec/"bin/finder" => "{command}"
  end

  def caveats
    <<~EOS
      Build the index first, then search it:
        {command} refresh
        {command} search calendar import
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
    system bin/"{command}", "refresh"
    assert_match "Plan the venue visit", shell_output("#{{bin}}/{command} search venue")
  end
end
"""


def formula(version, commit, name=NAME, python="3.14"):
    if not re.fullmatch(r"[0-9]+(\.[0-9]+){1,2}", version):
        raise ValueError("Unexpected version " + version)
    if not re.fullmatch("[0-9a-f]{40}", commit):
        raise ValueError("Give the full commit ID")
    return FORMULA.format(
        name="".join(part.capitalize() for part in name.split("-")),
        command=name,
        repo=REPO,
        commit=commit,
        version=version,
        python=python,
    )


if __name__ == "__main__":
    print(formula(*sys.argv[1:]), end="")
