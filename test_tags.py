import contextlib
import io
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import patch

import background
import sources
import store
import tags


class Tags(unittest.TestCase):
    def setUp(self):
        sources.seen.clear()
        tags.checkout.cache_clear()
        self.enterContext(patch.object(tags, "SCRATCH", ("/scratch/",)))
        self.out = io.StringIO()
        self.enterContext(contextlib.redirect_stdout(self.out))
        self.home = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        for name in ("HOME", "DB", "ART"):
            self.enterContext(patch.object(sources, name, self.home))
        self.repo = self.home / "work/app"
        (self.repo / ".git/worktrees/fix").mkdir(parents=True)
        (self.repo / ".git/config").write_text(
            '[core]\n\tbare = false\n[remote "origin"]\n\turl = git@github.com:Demo/app.git\n'
        )
        (self.repo / ".git/worktrees/fix/commondir").write_text("../..\n")
        self.tree = self.home / "trees/fix"
        self.tree.mkdir(parents=True)
        (self.tree / ".git").write_text(f"gitdir: {self.repo}/.git/worktrees/fix\n")

    def tags(self):
        rows = [json.loads(line) for line in self.out.getvalue().splitlines()]
        return {r["uid"]: r.get("tags") for r in rows if "uid" in r}

    def db(self, path, script, rows=()):
        path.parent.mkdir(parents=True, exist_ok=True)
        with contextlib.closing(sqlite3.connect(path)) as db, db:
            db.executescript(script)
            for sql, args in rows:
                db.execute(sql, args)

    def test_repository_names(self):
        for url in (
            "https://user:hidden@github.com/Demo/app.git",
            "git@github.com:Demo/app.git",
            "ssh://git@github.com/Demo/app",
        ):
            self.assertEqual(tags.slug(url), "Demo/app")
        for url in ("/Users/demo/app", "file:///Users/demo/app", "", None):
            self.assertEqual(tags.slug(url), "")
        for path in (self.repo, self.repo / "deleted/folder", self.tree):
            self.assertEqual(tags.repo(str(path)), "Demo/app")
            self.assertEqual(tags.folder(str(path)), "app")
        self.assertEqual(tags.repo(""), "")

    def test_t3_reads_current_and_older_threads(self):
        old = "INSERT INTO projection_threads VALUES (?,?,'p',15,NULL,NULL,NULL)"
        new = "INSERT INTO orchestration_v2_projection_threads VALUES (?,?,'p',20,NULL,NULL,?)"
        later = "2999-01-01T00:00:00.000Z"
        self.db(
            self.home / ".t3/userdata/statev2.sqlite",
            """
            CREATE TABLE projection_projects(project_id,title,workspace_root);
            CREATE TABLE projection_threads(thread_id,title,project_id,updated_at,archived_at,deleted_at,settled_at);
            CREATE TABLE projection_thread_messages(thread_id,text,role,created_at);
            CREATE TABLE orchestration_v2_projection_threads(thread_id,title,project_id,updated_at,archived_at,deleted_at,payload_json);
            CREATE TABLE orchestration_v2_projection_messages(thread_id,role,created_at,payload_json);
            INSERT INTO orchestration_v2_projection_messages VALUES ('both','user',1,'{"text":"skyline"}');
            """,
            [
                (
                    "INSERT INTO projection_projects VALUES ('p','Tower',?)",
                    (str(self.repo),),
                ),
                (old, ("both", "old copy")),
                (old, ("only-old", "old")),
                (
                    new,
                    (
                        "both",
                        "new copy",
                        json.dumps({"settledAt": later, "settledOverride": "settled"}),
                    ),
                ),
                (
                    new,
                    (
                        "later",
                        "x",
                        json.dumps(
                            {
                                "snoozedUntil": later,
                                "pinnedAt": later,
                                "tags": ["ui"],
                                "group": {"id": "g", "name": "Launch"},
                                "worktreePath": str(self.tree),
                                "pullRequests": [{"repository": "Demo/other"}],
                            }
                        ),
                    ),
                ),
            ],
        )
        sources.t3()
        found = self.tags()
        base = {"project": "Tower", "repo": "Demo/app"}
        self.assertEqual(found["both"], {**base, "status": "settled"})
        self.assertEqual(found["only-old"], {**base, "status": "active"})
        self.assertEqual(
            found["later"],
            {
                "project": "Tower",
                "repo": ["Demo/app", "Demo/other"],
                "section": "Launch",
                "status": ["snoozed", "pinned"],
                "label": "ui",
            },
        )
        self.assertEqual(self.out.getvalue().count('"both"'), 1)
        self.assertIn("skyline", self.out.getvalue())

    def test_codex_projects_and_sections(self):
        self.db(
            self.home / "state_5.sqlite",
            """
            CREATE TABLE threads(id,title,name,updated_at,rollout_path,cwd,source,archived,is_pinned,git_origin_url,thread_section_id,project_id);
            CREATE TABLE projects(id,name); INSERT INTO projects VALUES ('n','Native');
            CREATE TABLE thread_sections(id,name); INSERT INTO thread_sections VALUES ('s','Later'),('x','Pinned');
            INSERT INTO threads VALUES
                ('thread-1','a',NULL,9,'','/gone','cli',1,0,'https://github.com/Demo/site.git','s',NULL),
                ('thread-2','b',NULL,8,'','/gone','cli',0,0,NULL,'x','n');
            """,
        )
        self.db(
            self.home / "thread_history_1.sqlite",
            "CREATE TABLE thread_items(thread_id,item_type,rollout_ordinal,item_json)",
        )
        (self.home / ".codex-global-state.json").write_text(
            json.dumps(
                {
                    "local-projects": {"l": {"name": "Site"}},
                    "thread-project-assignments": {"thread-1": {"projectId": "l"}},
                }
            )
        )
        sources.codex()
        self.assertEqual(
            self.tags(),
            {
                "thread-1": {
                    "project": "Site",
                    "repo": "Demo/site",
                    "section": "Later",
                    "status": "archived",
                },
                "thread-2": {"project": "Native", "status": ["active", "pinned"]},
            },
        )

    def test_claude_code(self):
        uid = "11111111-1111-1111-1111-111111111111"
        path = self.home / (uid + ".jsonl")
        path.write_text(
            json.dumps(
                {"type": "user", "cwd": str(self.tree), "message": {"content": "hi"}}
            )
            + "\n"
            + json.dumps({"type": "pr-link", "prRepository": "Demo/other"})
        )
        folder = (
            self.home / "Library/Application Support/Claude/claude-code-sessions/a/b"
        )
        folder.mkdir(parents=True)
        (folder / "local_1.json").write_text(
            json.dumps(
                {
                    "sessionId": "local_" + uid,
                    "cliSessionId": uid,
                    "isArchived": False,
                    "isStarred": True,
                }
            )
        )
        sources.transcript(path, "Claude Code")
        self.assertIn(
            f'"Claude app": "claude://claude.ai/epitaxy/local_{uid}"',
            self.out.getvalue(),
        )
        self.assertEqual(
            self.tags()[uid],
            {
                "project": "app",
                "repo": ["Demo/app", "Demo/other"],
                "status": ["active", "pinned"],
            },
        )

    def test_background_follows_a_status_change(self):
        self.enterContext(patch.object(store, "ROOT", self.home / "store"))
        self.enterContext(patch.object(store, "CHECKOUT", self.home / "checkout"))
        uid = "22222222-2222-2222-2222-222222222222"
        project = self.home / ".claude/projects/demo"
        project.mkdir(parents=True)
        (project / (uid + ".jsonl")).write_text(
            json.dumps({"type": "user", "cwd": "/gone", "message": {"content": "hi"}})
        )
        record = (
            self.home
            / "Library/Application Support/Claude/claude-code-sessions/a/b/local_1.json"
        )
        record.parent.mkdir(parents=True)
        for archived, expected in ((False, "active"), (True, "archived")):
            record.write_text(json.dumps({"cliSessionId": uid, "isArchived": archived}))
            sources.claude_desktop.root = None
            background.tick("claude-code", 1)
            with store.opened() as db:
                (row,) = store.catalog(db)
            self.assertEqual(row["tags"], {"project": "gone", "status": expected})

    def test_chatgpt_project_names(self):
        (self.home / "chats-projects.json").write_text(
            json.dumps(
                {
                    "projects": [
                        {"name": "Trips", "sources": [{"projectId": "g-p-1a2b"}]}
                    ]
                }
            )
        )
        chat = {"conversation_template_id": "g-p-1a2b", "is_archived": True}
        self.assertEqual(
            sources.chatgpt_tags(chat), {"project": "Trips", "status": "archived"}
        )
        self.assertEqual(sources.chatgpt_tags({"gizmo_id": "g-other"}), {})

    def test_import(self):
        row = {
            "source": "Muse",
            "id": "m",
            "title": "t",
            "tags": {"project": "P", "bad": "x"},
        }
        with (
            patch("sys.argv", ["sources.py", "--import"]),
            patch("sys.stdin", [json.dumps(row)]),
        ):
            sources.run()
        self.assertEqual(self.tags(), {"m": {"project": "P"}})
