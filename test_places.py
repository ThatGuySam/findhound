import contextlib
import io
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import patch

import places
import sources
import tags


class Places(unittest.TestCase):
    def setUp(self):
        for known in (sources.seen, sources.created, sources.chats):
            known.clear()
        places.reset()
        tags.checkout.cache_clear()
        self.out = io.StringIO()
        self.enterContext(contextlib.redirect_stdout(self.out))
        self.home = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        for name in ("HOME", "DB", "ART", "QUEUE"):
            self.enterContext(patch.object(sources, name, self.home))
        self.enterContext(
            patch.dict("os.environ", FINDER_ROOTS=str(self.home / "Code"))
        )
        self.enterContext(patch.object(tags, "SCRATCH", ("/scratch/",)))
        self.enterContext(patch.object(sources, "OVERRIDES", {}))
        self.enterContext(patch.object(places, "tailscale", return_value=None))
        self.app = self.home / "Code/shop"
        (self.app / ".git").mkdir(parents=True)

    def run_all(self):
        with patch("sys.argv", ["sources.py"]):
            sources.run()
        rows = [json.loads(line) for line in self.out.getvalue().splitlines()]
        self.ended = {r["end"] for r in rows if "end" in r}
        return {(r["source"], r["uid"]): r for r in rows if "uid" in r}

    def session(self, *lines, name="0a1b2c3d-0000-4000-8000-000000000001"):
        path = self.home / f".claude/projects/x/{name}.jsonl"
        path.parent.mkdir(parents=True, exist_ok=True)
        prompt = {
            "type": "user",
            "cwd": str(self.app),
            "message": {"content": "Plan the launch"},
        }
        path.write_text("".join(json.dumps(x) + "\n" for x in (prompt, *lines)))

    def test_projects_merge_across_apps(self):
        self.session()
        folder = self.home / ".t3/userdata"
        folder.mkdir(parents=True)
        with contextlib.closing(sqlite3.connect(folder / "state.sqlite")) as db, db:
            db.executescript(
                "CREATE TABLE projection_projects(project_id,title,workspace_root,deleted_at);"
                "CREATE TABLE projection_threads(thread_id,title,updated_at,deleted_at);"
            )
            db.executemany(
                "INSERT INTO projection_projects VALUES (?,?,?,?)",
                [("a", "Shop", str(self.app), None), ("b", "Gone", "/gone", "2026")],
            )
        rows = self.run_all()
        row = rows["Projects", "shop"]
        self.assertEqual(row["links"]["Folder"], self.app.as_uri())
        self.assertEqual(row["links"]["Show"], "project:Shop")
        self.assertIn("T3", row["text"])
        self.assertIn("Claude Code", row["text"])
        self.assertGreater(row["updated"], 0)
        self.assertNotIn(("Projects", "gone"), rows)
        self.assertIn("Projects", self.ended)

    def test_claude_sections(self):
        self.session()
        support = self.home / "Library/Application Support/Claude"
        (support / "claude-code-sessions/a/b").mkdir(parents=True)
        (support / "claude-code-sessions/a/b/local_1.json").write_text(
            json.dumps(
                {
                    "sessionId": "local_1",
                    "cliSessionId": "0a1b2c3d-0000-4000-8000-000000000001",
                }
            )
        )
        scope = {
            "groups": [{"id": "g", "name": "This week"}],
            "assignments": {"code:local_1": "g"},
        }
        (support / "claude_desktop_config.json").write_text(
            json.dumps(
                {"preferences": {"epitaxyPrefs": {"dframe-group-scopes": {"s": scope}}}}
            )
        )
        rows = self.run_all()
        section = rows["Sections", "this week"]
        self.assertEqual(section["links"]["Show"], 'section:"This week"')
        self.assertEqual(section["tags"]["project"], "shop")

    def test_sites_from_config_and_mentions(self):
        (self.app / "wrangler.jsonc").write_text(
            """{ // "name": "old"
              "name": "shop", /* two */
              "routes": ["your-site.com", {"pattern": "shop.demo.dev/*"}, "www.shop.demo.dev",
                         "*.any.demo.dev/*"],
              "env": {"beta": {"route": "https://beta.demo.dev",}},
            }"""
        )
        self.session(
            {"type": "assistant", "text": "Up at https://shop.team.workers.dev/ now"},
            {"type": "assistant", "text": "See https://other.docs.workers.dev/"},
        )
        rows = self.run_all()
        sites = {uid for source, uid in rows if source == "Sites"}
        self.assertEqual(
            sites, {"shop.demo.dev", "beta.demo.dev", "shop.team.workers.dev"}
        )
        row = rows["Sites", "shop.demo.dev"]
        self.assertEqual(row["links"]["Original"], "https://shop.demo.dev/")
        self.assertTrue(row["links"]["File"].endswith("wrangler.jsonc"))
        self.assertEqual(row["tags"]["project"], "shop")

    def test_deployment_hints_and_json_escapes(self):
        site = "https://shop.pages.dev"
        for sep in (" ", "\n", r"\n", r"\\n", r"\t", r"\r"):
            with self.subTest(sep=sep):
                line = "Production:" + sep + site
                self.assertEqual(places.scan(line.encode(), 10), [site])
                self.assertEqual(places.scan(line, 9), [site])
        self.assertEqual(places.mentions, {site: 10})
        self.assertEqual(places.scan(b"Deployment complete! shop.pages.dev"), [])
        self.assertEqual(places.scan(b"Production: http://shop.pages.dev"), [])
        self.assertEqual(places.scan(b"Production: https://other.test"), [])
        self.assertEqual(places.scan("Production: https://other.test"), ["https://other.test"])
        self.assertEqual(places.scan(b"\xff https://next.vercel.app", 11), [])
        self.assertEqual(places.mentions["https://next.vercel.app"], 11)
        artifact = "https://claude.ai/artifacts/00000000-0000-0000-0000-000000000001"
        self.assertEqual(places.scan(artifact.encode()), [artifact])

    def test_sites_from_deploy_output(self):
        art = "https://claude.ai/code/artifact/0a1b2c3d-0000-4000-8000-00000000000a"
        output = (
            "Deployed demo triggers (1 sec)\n  https://up.demo.org\n"
            "Current Version ID: x https://dash.cloudflare.com/abc"
        )
        self.session(
            {"type": "user", "toolUseResult": output, "message": {}}, {"x": art}
        )
        rows = self.run_all()
        sites = {uid for source, uid in rows if source == "Sites"}
        self.assertEqual(sites, {"up.demo.org", art[8:]})
        self.assertIn("Plan the launch", rows["Sites", "up.demo.org"]["text"])
        self.assertEqual(
            places.scan(
                "Deployment complete! Take a peek over at https://0a1b2c3d.demo.pages.dev"
            ),
            ["https://0a1b2c3d.demo.pages.dev"],
        )
        places.site("https://0a1b2c3d.demo.pages.dev")
        self.assertIn(("Sites", "demo.pages.dev"), places.found)

    def test_files_made_in_chats(self):
        made = self.home / "Desktop/launch.json"
        made.parent.mkdir()
        made.write_text("{}")
        hidden = self.home / ".ssh/notes.md"
        hidden.parent.mkdir()
        hidden.write_text("x")

        def write(path):
            item = {"type": "tool_use", "name": "Write", "input": {"file_path": path}}
            return {"type": "assistant", "message": {"content": [item]}}

        self.session(*(write(str(p)) for p in (made, hidden, self.home / "missing.md")))
        rows = self.run_all()
        self.assertEqual([u for s, u in rows if s == "Files"], [str(made)])
        self.assertIn("Plan the launch", rows["Files", str(made)]["text"])
        self.out.truncate(0)
        self.out.seek(0)
        sources.seen.clear()
        with patch.dict("os.environ", FINDER_ROOTS=""):
            self.assertFalse([k for k in self.run_all() if k[0] == "Files"])

    def test_devices(self):
        peer = {"UserID": 1, "OS": "linux", "TailscaleIPs": ["100.64.0.2"]}
        status = {
            "Self": {"UserID": 1, "DNSName": "desk.demo.ts.net.", "OS": "macOS"},
            "Peer": {
                "a": {**peer, "DNSName": "Server.demo.ts.net.", "Online": True},
                "b": {**peer, "DNSName": "phone.demo.ts.net.", "OS": "iOS",
                      "LastSeen": "2026-01-02T03:04:05Z"},
                **{f"r{n}": {**peer, "DNSName": f"runner-{n}.demo.ts.net.", "Online": n == 1}
                   for n in range(6)},
                "c": {**peer, "DNSName": "guest.demo.ts.net.", "UserID": 2},
            },
        }  # fmt: skip
        places.devices(status, sources.stamp, 99)
        rows = {uid: row for (_, uid), row in places.found.items()}
        self.assertEqual(set(rows), {"desk", "server", "phone", "runner-1"})
        self.assertEqual(rows["server"]["links"], {"IP": "100.64.0.2", "SSH": "server"})
        self.assertEqual(rows["server"]["updated"], 99)
        self.assertEqual(rows["phone"]["links"], {"IP": "100.64.0.2"})
        self.assertEqual(
            rows["phone"]["updated"], sources.stamp("2026-01-02T03:04:05Z")
        )

    def test_skips_scratch_folders_and_worktrees(self):
        self.assertEqual(tags.folder("/scratch/abc"), "")
        self.assertEqual(tags.folder("/work/scratchpad/x"), "")
        self.assertEqual(tags.folder("/work/shop"), "shop")
        for name, link in (("copy", "/worktrees/copy"), ("part", "/modules/part")):
            folder = self.home / "Code" / name
            folder.mkdir()
            (folder / ".git").write_text(f"gitdir: {self.app}/.git{link}")
            (folder / "wrangler.toml").write_text(f'route = "{name}.demo.dev"')
            (folder / "notes.md").write_text("x")
        rows = self.run_all()
        self.assertIn(("Sites", "part.demo.dev"), rows)
        self.assertNotIn(("Sites", "copy.demo.dev"), rows)
        found = [Path(u).parent.name for s, u in rows if s == "Files"]
        self.assertEqual(found, ["part"])

    def test_a_missing_code_folder_is_only_reported_when_it_was_there(self):
        code = str(self.home / "Code")
        (self.home / "Code").rename(self.home / "Moved")
        for had, said in ((set(), ""), ({code + "/a.md"}, f"Missing folder {code}\n")):
            err = io.StringIO()
            with patch.object(sources.store, "known", return_value=had):
                with contextlib.redirect_stderr(err), contextlib.redirect_stdout(None):
                    list(sources.files([code]) or [])
            self.assertEqual(err.getvalue(), said)

    def test_folder_list(self):
        with patch.dict("os.environ"):
            del sources.os.environ["FINDER_ROOTS"]
            self.assertEqual(sources.folder_roots(), [str(self.home / "Code")])
            with patch.object(sources, "OVERRIDES", {"folders": ["~/Notes", "/x"]}):
                both = [str(self.home / "Notes"), "/x"]
                self.assertEqual(sources.folder_roots(), both)
                self.assertEqual(sources.folder_roots("site_folders"), both)

    def test_incomplete_scan_removes_no_gathered_places(self):
        self.session()
        with patch.object(sources, "t3", side_effect=OSError), patch("sys.stderr"):
            self.run_all()
        lines = [json.loads(line) for line in self.out.getvalue().splitlines()]
        part, keeps = None, set()
        for line in lines:
            part = line.get("begin", part)
            if line.get("keep"):
                keeps.add(part)
        self.assertIn("Projects", keeps & self.ended)
        self.assertNotIn("Devices", keeps)


if __name__ == "__main__":
    unittest.main()
