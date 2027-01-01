import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from test_store import row, scan

APP = Path(__file__).parent


class Resume(unittest.TestCase):
    def test_runs_the_app_in_the_starting_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp).resolve()
            work, tools = home / "my project", home / "bin"
            work.mkdir()
            tools.mkdir()
            chat = home / ".claude/projects/-x/session1.jsonl"
            chat.parent.mkdir(parents=True)
            chat.write_text(f'{{"cwd": "{work}"}}\n')
            fake = tools / "claude"
            fake.write_text('#!/bin/sh\necho "$PWD: $*"\n')
            fake.chmod(0o755)
            env = {
                **os.environ,
                "HOME": tmp,
                "FINDHOUND_HOME": str(home / "store"),
                "PATH": f"{tools}:/usr/bin:/bin",
            }

            def run(script, *args, **more):
                return subprocess.run(
                    [sys.executable, script, *args],
                    cwd=APP,
                    env=env,
                    capture_output=True,
                    text=True,
                    **more,
                )

            rows = scan("Claude Code", row("session1", "A", source="Claude Code"))
            rows += scan("ChatGPT", row("webchat1", "B", source="ChatGPT"))
            run("store.py", "ingest", "local", input="\n".join(rows), check=True)
            done = run("resume.py", "session1", check=True)
            self.assertEqual(done.stdout, f"{work}: --resume session1\n")
            for unknown in ("webchat1", "session1; ls", "--help"):
                self.assertNotEqual(run("resume.py", unknown).returncode, 0)
            fake.unlink()
            self.assertIn("not installed", run("resume.py", "session1").stderr)


if __name__ == "__main__":
    unittest.main()
