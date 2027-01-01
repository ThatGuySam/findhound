import json
from pathlib import Path
import sqlite3
import tempfile
import unittest
from contextlib import closing
from unittest.mock import patch

from native import preview

UID = "11111111-1111-4111-8111-111111111111"


class Preview(unittest.TestCase):
    def setUp(self):
        self.home = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.enterContext(patch.object(Path, "home", lambda: self.home))

    def chat(self, *entries, name="chat.jsonl"):
        path = self.home / name
        path.write_text("\n".join(map(json.dumps, entries)))
        return path

    def show(self, source, words="", path=None, **doc):
        links = {"File": path.as_uri()} if path else {}
        doc = {"source": source, "uid": UID, "title": "T", "links": links, **doc}
        return preview.main({"doc": doc, "terms": words.split()})

    def turns(self, count):
        for n in range(count):
            yield {"type": "user", "message": {"content": f"ask {n}"}}
            part = {"type": "text", "text": f"answer {n}" + (" café venue" * (n == 5))}
            yield {"type": "assistant", "message": {"content": [part]}}

    def test_shows_the_answer_with_the_words_and_what_is_around_it(self):
        path = self.chat(*self.turns(9))
        found = self.show("Claude Code", "caf venue", path)
        texts = [m.get("text", m.get("skipped")) for m in found["messages"]]
        self.assertEqual(texts, [10, "ask 5", "answer 5 café venue", "ask 6", 5])
        best = found["messages"][found["best"]]
        self.assertEqual(
            (best["who"], best["line"], best["hit"]), ("assistant", 12, True)
        )
        self.assertEqual((found["hits"], found["note"]), (1, ""))

    def test_without_words_it_shows_the_end_and_for_a_title_the_start(self):
        path = self.chat(*self.turns(9))
        found = self.show("Claude Code", "", path)
        self.assertEqual(found["messages"][0], {"skipped": 12})
        self.assertEqual(found["messages"][found["best"]]["text"], "answer 8")
        found = self.show("Claude Code", "elsewhere", path)
        self.assertEqual(found["messages"][0]["text"], "ask 0")
        self.assertIn("title", found["note"])

    def test_the_newest_of_equal_matches_is_best_and_long_ones_are_cut(self):
        long = "word " * 900 + "the venue is free " + "word " * 900
        path = self.chat(
            {"type": "user", "message": {"content": "venue"}},
            {"type": "user", "message": {"content": long}},
        )
        found = self.show("Claude Code", "venue", path)
        text = found["messages"][found["best"]]["text"]
        self.assertEqual((found["best"], found["hits"]), (1, 2))
        self.assertIn("the venue is free", text)
        self.assertLess(len(text), preview.LONG + 10)
        self.assertTrue(text.startswith("… ") and text.endswith(" …"))

    def test_what_cannot_be_read_shows_the_saved_excerpt(self):
        gone = self.home / "gone.jsonl"
        for doc in [
            {"path": gone},
            {"away": True, "path": self.chat(*self.turns(2))},
            {"source": "ChatGPT"},
        ]:
            source = doc.pop("source", "Claude Code")
            found = self.show(source, "venue", text="The venue is free", **doc)
            self.assertEqual(found["messages"][0]["text"], "The venue is free")
            self.assertEqual(found["note"], preview.GONE)

    def test_codex_from_its_index_or_its_file(self):
        said = lambda kind, text: {
            "type": "event_msg",
            "payload": {"type": kind, "message": text},
        }
        path = self.chat(
            said("user_message", "Where?"), said("agent_message", "The venue")
        )
        found = self.show("Codex", "venue", path)
        self.assertEqual([m["who"] for m in found["messages"]], ["user", "assistant"])
        folder = self.home / ".codex"
        folder.mkdir()
        with closing(sqlite3.connect(folder / "thread_history_1.sqlite")) as db, db:
            db.execute(
                "CREATE TABLE thread_items(thread_id,item_type,rollout_ordinal,item_json,created_at_ms)"
            )
            for n, (kind, item) in enumerate(
                [
                    ("userMessage", {"content": [{"text": "Which hall?"}]}),
                    ("commandExecution", {"text": "venue"}),
                    ("agentMessage", {"text": "The venue hall"}),
                ]
            ):
                row = (UID, kind, n, json.dumps(item), 1_700_000_000_000)
                db.execute("INSERT INTO thread_items VALUES (?,?,?,?,?)", row)
        found = self.show("Codex", "venue")
        self.assertEqual(
            [(m["text"], m["when"]) for m in found["messages"]],
            [("Which hall?", 1_700_000_000), ("The venue hall", 1_700_000_000)],
        )

    def test_documents_show_paragraphs_with_their_line(self):
        path = self.home / "plan.md"
        path.write_text("# Plan\n\nFirst part\nof it\n\n\nThe venue\n")
        found = self.show("Files", "venue", path)
        best = found["messages"][found["best"]]
        self.assertEqual(
            (best["text"], best["line"], best["who"]), ("The venue", 7, "")
        )

    def test_reviews_show_their_passage(self):
        edit = {
            "type": "tool_use",
            "name": "Write",
            "input": {"content": "I used mock"},
        }
        path = self.chat(
            *self.turns(3), {"type": "assistant", "message": {"content": [edit]}}
        )
        doc = {
            "rule": "substitution",
            "line": 7,
            "excerpt": "I used mock",
            "path": path,
        }
        found = self.show("Claude Code", **doc)
        self.assertEqual(found["messages"][found["best"]]["text"], "I used mock")
        doc["excerpt"] = "[sensitive passage hidden]"
        self.assertEqual(self.show("Claude Code", **doc)["messages"], [])


if __name__ == "__main__":
    unittest.main()
