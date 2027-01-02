"""Synthetic tests for searching the steps inside agent sessions."""

import contextlib
import io
import json
import os
import shutil
import sqlite3
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import steps

MAIN = "11111111-1111-4111-8111-111111111111"
CODEX = "22222222-2222-4222-8222-222222222222"


def claude(kind, content, minute, usage=None, mid="m", **extra):
    message = {"content": content, "id": mid, "model": "claude-test"}
    if usage:
        keys = (
            "input_tokens",
            "cache_creation_input_tokens",
            "cache_read_input_tokens",
            "output_tokens",
        )
        message["usage"] = dict(zip(keys, usage))
    when = f"2026-01-02T10:{minute:02}:00Z"
    return {
        "type": kind,
        "timestamp": when,
        "message": message,
        "cwd": "/x/garden",
        **extra,
    }


def call(name, data):
    return [{"type": "tool_use", "name": name, "input": data}]


CHAT = [
    claude("user", "Which pears ripen late?", 0),
    claude(
        "assistant", [{"type": "text", "text": "Looking."}], 1, (5, 10, 100, 20), "a"
    ),
    # The same response again, with its usage repeated.
    claude(
        "assistant",
        call("WebSearch", {"query": "late pears"}),
        1,
        (5, 10, 100, 20),
        "a",
    ),
    claude(
        "user", [{"type": "tool_result", "content": "Winter Nelis, password=hunter"}], 2
    ),
    claude("assistant", "Conference pears.", 3, (1, 2, 200, 3), "b"),
    claude("user", "<system-reminder>Water the beds</system-reminder>", 4),
    claude("user", "What about quinces instead?", 30),
    claude("assistant", "Quinces store for months.", 31, (1, 1, 300, 4), "c"),
    {"type": "ai-title", "aiTitle": "Late fruit"},
]
HELPER = [
    claude("user", "Compare medlars", 1, isSidechain=True),
    claude("assistant", "Medlars need frost.", 2, (7, 0, 0, 3), "h"),
]


def codex(kind, body):
    return {"type": kind, "timestamp": "2026-01-03T10:00:00Z", "payload": body}


def usage(total, cached, out):
    counts = {
        "input_tokens": total,
        "cached_input_tokens": cached,
        "output_tokens": out,
    }
    return {"type": "token_count", "info": {"total_token_usage": counts}}


THREAD = [
    codex("session_meta", {"id": CODEX, "cwd": "/x/shed", "source": "cli"}),
    codex("event_msg", {"type": "user_message", "message": "Label the seed tins"}),
    codex(
        "response_item",
        {"type": "function_call", "name": "shell", "arguments": '{"c":"ls tins"}'},
    ),
    codex("response_item", {"type": "function_call_output", "output": "radish"}),
    codex("event_msg", usage(100, 60, 10)),
    codex(
        "event_msg",
        {
            "type": "item_completed",
            "item": {"type": "AgentMessage", "content": [{"text": "Labelled."}]},
        },
    ),
]


class Steps(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.main = self.write(f"p/{MAIN}.jsonl", CHAT)
        self.helper = self.write(f"p/{MAIN}/subagents/agent-a1.jsonl", HELPER)
        self.codex = self.write(f"c/rollout-{CODEX}.jsonl", THREAD)
        self.claude_files = [self.main, self.helper]
        for where, value in (
            (
                "PATHS",
                {
                    "Claude Code": lambda: self.claude_files,
                    "Codex": lambda: [self.codex],
                },
            ),
        ):
            p = patch.object(steps, where, value)
            p.start()
            self.addCleanup(p.stop)
        env = patch.dict(os.environ, FINDHOUND_HOME=str(self.root / "home"))
        env.start()
        self.addCleanup(env.stop)
        self.run_("--scan", "--workers", "1")

    def write(self, name, rows):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("".join(json.dumps(r) + "\n" for r in rows))
        return path

    def run_(self, *args):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            self.code = steps.main(list(args))
        return out.getvalue()

    def find(self, *args):
        return json.loads(self.run_("--json", *args))

    def test_finds_each_kind_of_step(self):
        for word, kind, tool in (
            ("ripen", "prompt", ""),
            ("conference", "reply", ""),
            ("pears", "call", "WebSearch"),
            ("nelis", "result", ""),
            ("medlars", "brief", ""),
            ("beds", "brief", ""),
            ("tins", "call", "shell"),
            ("radish", "result", ""),
            ("labelled", "reply", ""),
        ):
            hits = self.find("--kind", kind, word)
            self.assertEqual(
                [(h["kind"], h["tool"]) for h in hits], [(kind, tool)], word
            )
        self.assertEqual(self.find("--tool", "websearch")[0]["title"], "Late fruit")
        self.assertFalse(self.find("--source", "codex", "pears"))
        self.assertFalse(self.find("--since", "2026-01-03", "pears"))

    def test_counts_tokens_once(self):
        main = self.find("--sessions", "pears", "quinces")
        self.assertEqual(len(main), 1)
        self.assertEqual((main[0]["fresh"], main[0]["cached"]), (35 + 6 + 6, 600))
        self.assertEqual((main[0]["agents"], main[0]["agent_fresh"]), (1, 10))
        thread = self.find("--sessions", "--source", "codex")[0]
        self.assertEqual((thread["fresh"], thread["cached"]), (50, 60))

    def test_follow_ups_count_people_only(self):
        self.assertEqual(
            [r["uid"] for r in self.find("--sessions", "--follow-ups", "1")], [MAIN]
        )
        self.assertFalse(self.find("--sessions", "--follow-ups", "2"))

    def test_outline(self):
        turns = self.find("--show", MAIN[:8])["turns"]
        self.assertEqual(
            [t["asked"] for t in turns],
            ["Which pears ripen late?", "What about quinces instead?"],
        )
        self.assertEqual(
            [t["answered"] for t in turns],
            ["Conference pears.", "Quinces store for months."],
        )
        self.assertEqual([t["fresh"] for t in turns], [41, 6])
        self.assertEqual([t["agents"] for t in turns], [1, 0])
        self.assertIn("Used: WebSearch 1", self.run_("--show", MAIN))

    def test_hides_passwords_and_keeps_bodies_out(self):
        self.assertIn("hidden", self.find("nelis")[0]["excerpt"])
        db = sqlite3.connect(self.root / "home/traces.sqlite")
        self.addCleanup(db.close)
        self.assertNotIn("Conference pears", "\n".join(db.iterdump()))

    def test_step_ranges_for_searches(self):
        db = sqlite3.connect(self.root / "home/traces.sqlite")
        self.addCleanup(db.close)
        both = "SELECT id,last FROM runs ORDER BY id"
        real = "SELECT run,max(id) FROM steps GROUP BY run ORDER BY run"
        before = db.execute(both).fetchall()
        self.assertEqual(before, db.execute(real).fetchall())
        # An index from before the column gets it at the next start.
        db.execute("ALTER TABLE runs DROP COLUMN last")
        db.commit()
        self.assertNotIn("last", self.find("--sessions", "pears")[0])
        self.assertEqual(db.execute(both).fetchall(), before)

    def test_reads_only_what_changed(self):
        self.assertIn("0 refreshed", self.run_("--scan"))
        with self.main.open("a") as f:
            f.write(json.dumps(claude("user", "And figs?", 50)) + "\n")
        # An open session keeps growing. Earlier steps can still be read.
        self.assertEqual(self.find("conference")[0]["excerpt"], "Conference pears.")
        self.assertIn("1 refreshed", self.run_("--scan"))
        self.assertEqual(len(self.find("figs")), 1)
        self.assertEqual(len(self.find("conference")), 1)

    def test_forgets_deleted_files_and_keeps_a_vanished_source(self):
        self.claude_files.pop()
        self.run_("--scan")
        self.assertFalse(self.find("medlars"))
        self.claude_files.clear()
        self.run_("--scan")
        self.assertTrue(self.find("conference"))

    def test_odd_lines_are_skipped(self):
        self.main.write_text(
            '{"type":"user"\n[1]\n"assistant"\n'
            + json.dumps(claude("user", None, 0))
            + "\n"
            + json.dumps(claude("assistant", "Sloes.", 1))
            + "\n"
        )
        self.run_("--scan")
        self.assertEqual(self.code, False)
        self.assertEqual(len(self.find("sloes")), 1)

    def test_odd_searches(self):
        for words in ('"', "AND", "pears*", "a:b", "(", "-x", "'"):
            self.find("--", words)
        self.assertEqual(len(self.find('"late pears"')), 1)
        self.assertFalse(self.find('"pears late"'))
        with self.assertRaises(SystemExit):
            self.run_("--show", "%")

    @unittest.skipUnless(shutil.which("zstd"), "needs zstd")
    def test_compressed_sessions(self):
        subprocess.run(["zstd", "-q", "--rm", str(self.codex)], check=True)
        self.codex = self.codex.with_name(self.codex.name + ".zst")
        self.run_("--scan")
        self.assertEqual(self.find("labelled")[0]["excerpt"], "Labelled.")

    def test_codex_helpers_and_scripts_are_not_people(self):
        nested = {"subagent": {"thread_spawn": {"parent_thread_id": "p1"}}}
        for source, parent in (("exec", ""), (nested, "p1")):
            meta = codex("session_meta", {"id": CODEX, "cwd": "/x", "source": source})
            self.write(f"c/rollout-{CODEX}.jsonl", [meta, *THREAD[1:]])
            self.run_("--scan")
            run = self.find("--sessions", "--source", "codex")[0]
            self.assertEqual((run["prompts"], run["parent"]), (0, parent))


if __name__ == "__main__":
    unittest.main()
