from contextlib import closing
import json
import os
from pathlib import Path
import shlex
import sqlite3
import subprocess
import tempfile
import tomllib
import unittest
from unittest.mock import patch
from native import actions


class Actions(unittest.TestCase):
    def test_app_web(self):
        url = "https://chatgpt.com/c/123456"
        self.assertEqual(
            actions.command("ChatGPT", "App", url, {})[1:], ["-a", "ChatGPT", url]
        )
        self.assertEqual(actions.command("ChatGPT", "Web", url, {})[1:], [url])
        self.assertEqual(
            actions.command("ChatGPT", "Web", url, {"browser": "Safari"})[2], "Safari"
        )

    def open(self, home, source, value, terminal="Rex"):
        # This computer's own settings must not lead to its real data.
        env = {"PATH": os.environ["PATH"]}
        with (
            patch.object(actions.Path, "home", return_value=Path(home)),
            patch.dict("os.environ", env, clear=True),
        ):
            return actions.command(source, "Terminal", value, {"terminal": terminal})

    def test_terminals_get_the_command_as_separate_words(self):
        with tempfile.TemporaryDirectory() as home:
            self.transcript(home, "session1.jsonl", home)
            cmd = self.open(home, "Claude Code", "session1", "WezTerm")
            shell = ["/bin/zsh", "-lic", f"cd {home} && claude --resume session1"]
            app = ["/usr/bin/open", "-n", "-b", "com.github.wez.wezterm", "--args"]
            self.assertEqual(cmd, [*app, "start", "--", *shell])
            cmd = self.open(home, "Claude Code", "session1", "Warp")
            self.assertEqual(cmd, ["/usr/bin/open", "warp://tab_config/findhound"])
            saved = tomllib.loads(
                (Path(home) / ".warp/tab_configs/findhound.toml").read_text()
            )
            self.assertEqual(saved["panes"][0]["commands"], [shell[-1]])

    def transcript(self, home, name, cwd):
        path = Path(home) / ".claude/projects/-x" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text('{"type":"summary"}\n' + json.dumps({"cwd": cwd}) + "\n")

    def test_terminal_starts_in_the_conversation_folder(self):
        with tempfile.TemporaryDirectory() as home:
            folder = Path(home) / "my project"
            folder.mkdir()
            self.transcript(home, "session1.jsonl", str(folder))
            cmd = self.open(home, "Claude Code", "session1")
            self.assertEqual(cmd[-1], str(folder))
            self.assertEqual(
                shlex.split(cmd[-2]),
                ["/bin/zsh", "-lic", f"cd '{folder}' && claude --resume session1"],
            )
            self.assertNotIn("rex", cmd)
            for terminal in (
                "Ghostty",
                "iTerm",
                "WezTerm",
                "kitty",
                "Alacritty",
                "Rio",
                "Terminal",
            ):
                self.assertEqual(
                    self.open(home, "Claude Code", "session1", terminal)[-1],
                    f"cd '{folder}' && claude --resume session1",
                )

    def test_missing_folder_falls_back_to_home(self):
        with tempfile.TemporaryDirectory() as home:
            self.transcript(home, "session1.jsonl", "/gone/worktree")
            self.assertEqual(self.open(home, "Claude Code", "session1")[-1], home)
            for source in ("Codex", "OpenCode", "Antigravity"):
                self.assertEqual(self.open(home, source, "session1")[-1], home)

    def test_subagent_opens_its_parent(self):
        with tempfile.TemporaryDirectory() as home:
            self.transcript(home, "parent1/subagents/agent-abc123.jsonl", home)
            self.assertIn(
                "--resume parent1", self.open(home, "Claude Code", "agent-abc123")[-2]
            )

    def test_missing_transcript_is_explained(self):
        with tempfile.TemporaryDirectory() as home:
            with self.assertRaisesRegex(ValueError, "no saved transcript"):
                self.open(home, "Claude Code", "session1")

    def test_database_folders(self):
        cases = [
            ("Codex", ".codex/state_5.sqlite", "threads", "id", "cwd", str),
            (
                "OpenCode",
                ".local/share/opencode/opencode.db",
                "session",
                "id",
                "directory",
                str,
            ),
            (
                "Antigravity",
                ".gemini/antigravity-cli/conversation_summaries.db",
                "conversation_summaries",
                "conversation_id",
                "workspace_uris",
                lambda p: json.dumps([p.as_uri()]),
            ),
        ]
        for source, name, table, key, column, stored in cases:
            with self.subTest(source), tempfile.TemporaryDirectory() as home:
                folder = Path(home) / "my project"
                folder.mkdir()
                path = Path(home) / name
                path.parent.mkdir(parents=True)
                with closing(sqlite3.connect(path)) as db:
                    db.execute(f"CREATE TABLE {table} ({key}, {column})")
                    db.execute(
                        f"INSERT INTO {table} VALUES (?,?)",
                        ("session1", stored(folder)),
                    )
                    db.commit()
                self.assertEqual(self.open(home, source, "session1")[-1], str(folder))

    def test_codex_session_file(self):
        with tempfile.TemporaryDirectory() as home:
            rollout = Path(home) / ".codex/sessions/rollout-session1.jsonl"
            rollout.parent.mkdir(parents=True)
            with closing(sqlite3.connect(Path(home) / ".codex/state_5.sqlite")) as db:
                db.execute("CREATE TABLE threads (id, cwd, rollout_path)")
                db.execute(
                    "INSERT INTO threads VALUES ('session1',?,?)", (home, str(rollout))
                )
                db.commit()
            url = "codex://threads/session1"
            with patch.object(actions.Path, "home", return_value=Path(home)):
                for label, value in (("App", url), ("Terminal", "session1")):
                    with self.subTest(label):
                        with self.assertRaisesRegex(ValueError, "no longer on this"):
                            actions.command("Codex", label, value, {})
                # Codex opens its own compressed files.
                Path(f"{rollout}.zst").touch()
                self.assertEqual(actions.command("Codex", "App", url, {})[-1], url)
                self.assertIn(
                    "codex resume session1",
                    actions.command(
                        "Codex", "Terminal", "session1", {"terminal": "Rex"}
                    )[-2],
                )
                # Threads this Mac does not know are left to Codex.
                other = "codex://threads/session2"
                self.assertEqual(actions.command("Codex", "App", other, {})[-1], other)

    def test_places(self):
        def run(*args):
            return actions.command(*args, {"terminal": "Terminal"})

        self.assertIn("ssh server", run("Devices", "Terminal", "server")[-1])
        for name in ("a;b", "-oProxyCommand=x", ""):
            with self.assertRaises(ValueError):
                run("Devices", "Terminal", name)
        self.assertEqual(run("Devices", "Copy IP", "100.64.0.2"), ["/usr/bin/pbcopy"])
        self.assertEqual(run("Projects", "Folder", "file:///x")[-1], "file:///x")

    def test_details_explains_without_opening(self):
        cmd = actions.command("Codex", "Details", "It was moved.", {})
        self.assertEqual(cmd[-2:], [actions.DETAILS, "It was moved."])

    def test_rejects_unsafe_ids(self):
        for source in actions.RESUME:
            with self.assertRaises(ValueError):
                actions.command(source, "Terminal", "id;echo hello", {})

    def test_reason(self):
        def failed(text):
            return actions.reason(
                subprocess.CalledProcessError(1, "osascript", stderr=text)
            )

        self.assertIn("Automation", failed(b"Not authorized (-1743)"))
        self.assertEqual(failed(b"No such session\n"), "No such session")
        self.assertIn("different action", failed(None))

    def test_history(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(actions, "ROOT", Path(tmp)),
            patch.object(actions, "PREFS", Path(tmp) / "prefs"),
        ):
            for query in ("alpha", "beta", "alpha"):
                actions.prefs(query=query)
            self.assertEqual(actions.prefs()["recent"], ["alpha", "beta"])
            actions.prefs(remember=False, recent=[])
            self.assertFalse(actions.prefs(query="secret")["recent"])
