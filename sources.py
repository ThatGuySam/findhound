"""Read user-owned search sources without opening apps or changing history."""

from contextlib import closing
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import re
import socket
import sqlite3
import subprocess
import sys
import time
from urllib.parse import unquote, urlsplit

from store import overrides
import tags as t

HOME = Path.home()
HOST = socket.gethostname().split(".")[0]


def place(key):
    """An optional extra folder from overrides.json. Without one it matches nothing."""
    path = OVERRIDES.get(key)
    return Path(path).expanduser() if path else Path(os.devnull) / key


OVERRIDES = overrides()


def private(path):
    """Folders named like work-private stay out unless overrides.json allows them."""
    allowed = OVERRIDES.get("allow_private") or []
    return any(
        part.lower().endswith("-private") and part not in allowed
        for part in Path(path).resolve().parts
    )


ART = place("archive")
QUEUE = place("queue")
DB = HOME / ".codex"
SOURCES = [
    "Codex",
    "Codex Cloud",
    "ChatGPT",
    "Claude Code",
    "Claude Cloud",
    "Antigravity",
    "T3",
    "Muse",
    "OpenCode",
    "Files",
]
ID = re.compile(r"[a-zA-Z0-9_-]{6,120}")
seen = set()
configured = False
body_limit = 6000


def connect(p):
    return sqlite3.connect(p.as_uri() + "?mode=ro", uri=True)


def stamp(value):
    try:
        return int(float(value))
    except (TypeError, ValueError):
        try:
            return int(dt.datetime.fromisoformat(str(value)).timestamp())
        except ValueError:
            return 0


def clean(s):
    return " ".join(str(s or "").split())


def emit(source, uid, title, updated, body="", path=None, url="", tags=None):
    uid = clean(uid)
    if not uid or (source, uid) in seen:
        return
    seen.add((source, uid))
    title = clean(title)[:180] or uid
    links = {}
    if ID.fullmatch(uid):
        if source == "Codex":
            links["Codex"] = "codex://threads/" + uid
        if source == "Codex Cloud":
            links["Codex Cloud"] = (
                "https://chatgpt.com/codex/"
                + ("tasks/" if uid.startswith("task_") else "threads/")
                + uid
            )
        if source == "ChatGPT":
            links["ChatGPT web"] = "https://chatgpt.com/c/" + uid
            links["ChatGPT app"] = "chatgpt://c/" + uid
        if source == "Claude Cloud" and not url:
            links["Claude web"] = "https://claude.ai/chat/" + uid
    if re.fullmatch(
        r"https://(?:claude\.ai|chatgpt\.com|muse\.ai|t3\.chat)/[^\s]+", url
    ):
        links = {"Original": url, **links}
    if path:
        links["File"] = path.absolute().as_uri()
    key = hashlib.sha256(f"{HOST}/{source}/{uid}".encode()).hexdigest()
    if configured:
        key = hashlib.sha256(
            json.dumps([key, title, clean(body)[:body_limit]]).encode()
        ).hexdigest()
    print(
        json.dumps(
            dict(
                key=key,
                host=HOST,
                source=source,
                uid=uid,
                title=title,
                updated=stamp(updated),
                links=links,
                text=clean(body)[:body_limit],
                **({"tags": tags} if tags else {}),
            )
        )
    )


def columns(db, table):
    return {row[1] for row in db.execute(f"PRAGMA table_info({table})")}


def read_json(path):
    """Optional app metadata. A missing or changed file only means fewer tags."""
    try:
        data = json.loads(path.read_bytes())
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


def codex_tags(db):
    """Look up tags by thread ID. Older databases lack some columns and tables."""
    has = columns(db, "threads")

    def names(table):
        return (
            dict(db.execute(f"SELECT id,name FROM {table}"))
            if columns(db, table)
            else {}
        )

    projects, sections = names("projects"), names("thread_sections")
    # The desktop app keeps project membership here until the database column is used.
    state = read_json(DB / ".codex-global-state.json")
    local = state.get("local-projects") or {}
    assigned = state.get("thread-project-assignments") or {}

    def lookup(uid):
        wanted = (
            "cwd",
            "git_origin_url",
            "archived",
            "is_pinned",
            "project_id",
            "thread_section_id",
        )
        picked = ",".join(c if c in has else "NULL" for c in wanted)
        row = db.execute(f"SELECT {picked} FROM threads WHERE id=?", (uid,)).fetchone()
        cwd, remote, archived, pinned, project, section = row
        name = projects.get(project)
        if not name:
            entry = local.get((assigned.get(uid) or {}).get("projectId")) or {}
            name = entry.get("name")
        section = sections.get(section)
        if section == "Pinned":
            section, pinned = None, True
        return t.make(
            project=name,
            repo=t.slug(remote) or t.repo(cwd),
            section=section,
            status=t.status(archived=archived, pinned=pinned)
            if "archived" in has
            else None,
        )

    return lookup


def claude_desktop():
    """Desktop records by CLI session ID, read once per run."""
    if claude_desktop.root != HOME:
        claude_desktop.root = HOME
        folder = HOME / "Library/Application Support/Claude/claude-code-sessions"
        claude_desktop.rows = {}
        for path in folder.glob("*/*/local_*.json"):
            row = read_json(path)
            if row.get("cliSessionId"):
                claude_desktop.rows[row["cliSessionId"]] = row
    return claude_desktop.rows


claude_desktop.root = None


def session_id(path):
    return path.name.split(".")[0][-36:]


def claude_status(uid, tags):
    """Apply the desktop app's current state to tags read from a transcript."""
    row = claude_desktop().get(uid)
    if not row:
        return tags
    status = t.status(archived=row.get("isArchived"), pinned=row.get("isStarred"))
    return {**tags, **t.make(status=status)}


def claude_tags(uid, cwd, linked):
    row = claude_desktop().get(uid)
    repos = [t.repo(cwd), *linked]
    if row:
        repos.append(row.get("prRepository"))
        repos.extend(
            pr.get("repo") for pr in row.get("prs") or [] if isinstance(pr, dict)
        )
    # Terminal sessions have no archive state, so their status stays unknown.
    return claude_status(
        uid,
        t.make(project=t.folder(cwd), repo=[r for r in repos if isinstance(r, str)]),
    )


def project_id(value):
    m = re.match(r"g-p-[0-9a-zA-Z]+", str(value or ""))
    return m[0] if m else ""


def chatgpt_projects():
    """Names for ChatGPT project IDs, which exports leave out."""
    if chatgpt_projects.root != (ART, DB):
        chatgpt_projects.root = (ART, DB)
        found = chatgpt_projects.names = {}
        for item in read_json(ART / "chats-projects.json").get("projects") or []:
            for source in item.get("sources") or []:
                if uid := project_id(source.get("projectId")):
                    found[uid] = item.get("name")

        def walk(value):
            if isinstance(value, dict):
                if (uid := project_id(value.get("id"))) and value.get("name"):
                    found[uid] = value["name"]
                value = list(value.values())
            if isinstance(value, list):
                for child in value:
                    walk(child)

        for key, value in read_json(DB / ".codex-global-state.json").items():
            if key.startswith("electron-owner-atoms:") and isinstance(value, dict):
                walk(value.get("chatgpt-sidebar-state-v2"))
    return chatgpt_projects.names


chatgpt_projects.root = None


def chatgpt_tags(chat):
    uid = project_id(chat.get("conversation_template_id") or chat.get("gizmo_id"))
    return t.make(
        project=chatgpt_projects().get(uid),
        status=t.status(archived=chat["is_archived"], pinned=chat.get("is_starred"))
        if "is_archived" in chat
        else None,
    )


def codex():
    if not DB.is_dir():
        return
    with (
        closing(connect(max(DB.glob("state_*.sqlite")))) as state,
        closing(connect(max(DB.glob("thread_history_*.sqlite")))) as history,
    ):
        tags = codex_tags(state)
        for uid, title, name, when, path, cwd in state.execute(
            "SELECT id,title,name,updated_at,rollout_path,cwd FROM threads WHERE ? OR source NOT LIKE '%guardian%' ORDER BY updated_at DESC",
            ("--all-codex" in sys.argv,),
        ):
            prompts = []
            for (raw,) in history.execute(
                """SELECT item_json FROM thread_items WHERE thread_id=?
                    AND item_type='userMessage' ORDER BY rollout_ordinal DESC LIMIT 24""",
                (uid,),
            ):
                for item in json.loads(raw).get("content", []):
                    text = item.get("text", "")
                    if not text.startswith(("<", "# AGENTS.md")):
                        prompts.append(text[:1200])
            emit(
                "Codex",
                uid,
                name or title,
                when,
                f"{cwd} {title} " + " ".join(prompts),
                Path(path) if path and Path(path).is_file() else None,
                tags=tags(uid),
            )


def transcript(p, source):
    import contextlib

    with contextlib.ExitStack() as stack:
        if p.suffix == ".zst":
            proc = stack.enter_context(
                subprocess.Popen(["zstd", "-dc", str(p)], stdout=subprocess.PIPE)
            )
            stream = proc.stdout
        else:
            stream = stack.enter_context(p.open("rb"))
        prompts, linked = [], []
        cwd = remote = ""
        for line in stream:
            # This runs on every line of large logs, so test the common cases first.
            if b'"user"' not in line and b"user_message" not in line:
                if source == "Codex":
                    if b"session_meta" not in line:
                        continue
                elif b'"pr-link"' not in line[:200]:
                    continue
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            if source == "Codex":
                msg = entry.get("payload", {})
                if entry.get("type") == "session_meta" and isinstance(msg, dict):
                    cwd = cwd or msg.get("cwd") or ""
                    remote = remote or (msg.get("git") or {}).get("repository_url")
                if not isinstance(msg, dict) or msg.get("type") != "user_message":
                    continue
                value = msg.get("message")
            else:
                if entry.get("type") == "pr-link":
                    linked.append(entry.get("prRepository"))
                # Sessions can change folder. The first one is where the work started.
                cwd = cwd or entry.get("cwd") or ""
                if entry.get("type") != "user" or entry.get("isMeta"):
                    continue
                value = entry.get("message", {}).get("content")
                if isinstance(value, list):
                    value = " ".join(
                        x.get("text", "") for x in value if x.get("type") == "text"
                    )
            if (
                isinstance(value, str)
                and value
                and not value.startswith(("<", "# AGENTS.md"))
            ):
                prompts.append(value[:1200])
        if p.suffix == ".zst" and proc.wait():
            raise OSError("Invalid zstd stream")
        if prompts:
            uid = session_id(p)
            emit(
                source,
                uid,
                prompts[0],
                p.stat().st_mtime,
                " ".join(prompts[::-1]),
                p,
                tags=t.make(repo=t.slug(remote) or t.repo(cwd))
                if source == "Codex"
                else claude_tags(uid, cwd, linked),
            )


def rollouts():
    for folder in ["sessions", "archived_sessions"]:
        for path in (DB / folder).rglob("*.jsonl*"):
            if ("Codex", path.name.split(".")[0][-36:]) not in seen:
                transcript(path, "Codex")


def exports():
    for folder in sorted(ART.glob("chatgpt*"), reverse=True):
        for path in sorted(folder.glob("conversations*.json")):
            for chat in json.loads(path.read_bytes()):
                parts = []
                for node in chat.get("mapping", {}).values():
                    msg = node.get("message") or {}
                    if msg.get("author", {}).get("role") == "user":
                        parts.extend(
                            v[:800]
                            for v in msg["content"].get("parts", [])
                            if isinstance(v, str)
                        )
                emit(
                    "ChatGPT",
                    chat.get("conversation_id") or chat["id"],
                    chat["title"],
                    chat.get("update_time"),
                    " ".join(parts[::-1]),
                    tags=chatgpt_tags(chat),
                )
        for path in folder.glob("codex.json"):
            for task in json.loads(path.read_bytes()):
                emit("Codex Cloud", task["id"], task["title"], path.stat().st_mtime)
    for folder, source in [
        ("chatgpt", "ChatGPT"),
        ("claude", "Claude Cloud"),
        ("claude-code-desktop", "Claude Code"),
    ]:
        for path in (ART / folder).rglob("*.md"):
            text = path.read_text(errors="replace")
            uid = re.search(r"Conversation ID[^\n]*?([a-fA-F0-9-]{32,36})", text[:800])
            date = re.search(r"\d{4}-\d\d-\d\d", text[:800])
            project = re.search(r"^- \*\*Project:\*\* (.+)", text[:800], re.M)
            emit(
                source,
                uid[1] if uid else str(path),
                text.split("\n")[0].strip("# "),
                date[0] if date else path.stat().st_mtime,
                text,
                path,
                tags=t.make(project=project[1]) if project else None,
            )


def cloud():
    for path in (QUEUE / "cloud-tasks").glob("*.launch"):
        job = json.loads(path.read_bytes())
        if job.get("tool") == "claude":
            emit(
                "Claude Cloud",
                job["session"],
                "Claude Code " + path.stem,
                path.stat().st_mtime,
                url=job["url"],
            )
    for path in (QUEUE / "cloud").glob("*.json"):
        d = json.loads(path.read_bytes())
        if "thread" not in d:
            continue
        job = QUEUE / "jobs" / path.stem
        task = ""
        if (job / "argv").exists():
            argv = (job / "argv").read_bytes().decode(errors="ignore")
            if argv.startswith("./assign"):
                task = argv.split(chr(0))[1]
            match = re.search(r"cloud-tasks/([a-f0-9]+\.json)", argv)
            if match:
                task = json.loads((QUEUE / "cloud-tasks" / match[1]).read_bytes()).get(
                    "task", ""
                )
        emit(
            "Codex Cloud",
            d["thread"],
            task or f"{path.stem} · {d['state']}",
            path.stat().st_mtime,
            task,
        )


def antigravity_rows():
    """Yield (id, title, updated, preview, tags)."""
    projects = {}
    for path in (HOME / ".gemini/config/projects").glob("*.json"):
        row = read_json(path)
        projects[row.get("id")] = row.get("name")
    for root in (HOME / ".gemini").glob("antigravity*"):
        path = root / "conversation_summaries.db"
        if path.exists():
            with closing(connect(path)) as db:
                has = columns(db, "conversation_summaries")
                extra = ",".join(
                    c if c in has else "NULL" for c in ("project_id", "workspace_uris")
                )
                for uid, title, preview, when, project, uris in db.execute(
                    f"SELECT conversation_id,title,preview,last_modified_time,{extra} FROM conversation_summaries"
                ):
                    try:
                        folders = json.loads(uris or "[]")
                    except ValueError:
                        folders = []
                    folders = [
                        unquote(urlsplit(u).path)
                        for u in folders
                        if isinstance(u, str) and u.startswith("file://")
                    ]
                    tags = t.make(
                        project=projects.get(project), repo=map(t.repo, folders)
                    )
                    yield uid, title, when, preview, tags


def antigravity():
    for uid, title, when, preview, tags in antigravity_rows():
        emit("Antigravity", uid, title, when, preview, tags=tags)


def t3_rows(db):
    """Yield (id, title, updated, prompts, project, fields) from either layout.

    Calling prompts reads them, newest first.
    """
    v2 = "orchestration_v2_projection_"
    projects = {}
    if columns(db, "projection_projects"):
        projects = {
            uid: (name, root)
            for uid, name, root in db.execute(
                "SELECT project_id,title,workspace_root FROM projection_projects"
            )
        }
    # T3 imports older threads into the v2 tables and leaves the first copy unchanged.
    if columns(db, v2 + "threads"):
        for uid, title, when, project, archived, raw in db.execute(
            f"SELECT thread_id,title,updated_at,project_id,archived_at,payload_json FROM {v2}threads WHERE deleted_at IS NULL"
        ):
            prompts = lambda uid=uid: db.execute(
                f"SELECT json_extract(payload_json,'$.text') FROM {v2}messages WHERE thread_id=? AND role='user' ORDER BY created_at DESC LIMIT 20",
                (uid,),
            )
            fields = {**json.loads(raw), "archivedAt": archived}
            yield uid, title, when, prompts, projects.get(project), fields
    if columns(db, "projection_threads"):
        has = columns(db, "projection_threads")
        names = {
            "worktreePath": "worktree_path",
            "archivedAt": "archived_at",
            "settledOverride": "settled_override",
            "settledAt": "settled_at",
            "snoozedUntil": "snoozed_until",
            "pinnedAt": "pinned_at",
        }
        picked = ",".join(c if c in has else "NULL" for c in names.values())
        project = "project_id" if "project_id" in has else "NULL"
        for uid, title, when, project, *values in db.execute(
            f"SELECT thread_id,title,updated_at,{project},{picked} FROM projection_threads WHERE deleted_at IS NULL"
        ):
            prompts = lambda uid=uid: db.execute(
                "SELECT text FROM projection_thread_messages WHERE thread_id=? AND role='user' ORDER BY created_at DESC LIMIT 20",
                (uid,),
            )
            fields = dict(zip(names, values)) if "archived_at" in has else {}
            yield uid, title, when, prompts, projects.get(project), fields


def t3_tags(project, fields):
    name, root = project or ("", "")
    links = [
        fields.get("linkedPullRequest"),
        fields.get("branchPullRequest"),
        *(fields.get("pullRequests") or []),
    ]
    repos = [t.repo(fields.get("worktreePath")) or t.repo(root)]
    repos += [x.get("repository") for x in links if isinstance(x, dict)]
    group = fields.get("group")
    return t.make(
        project=name,
        repo=repos,
        section=group.get("name") if isinstance(group, dict) else None,
        # T3 itself treats either field as settled.
        status=t.status(
            archived=fields.get("archivedAt"),
            settled=fields.get("settledAt")
            or fields.get("settledOverride") == "settled",
            snoozed=stamp(fields.get("snoozedUntil")) > time.time(),
            pinned=fields.get("pinnedAt"),
        )
        if fields
        else None,
        label=fields.get("tags"),
    )


def t3():
    for path in sorted(HOME.glob(".t3*/userdata/state*.sqlite"), reverse=True):
        with closing(connect(path)) as db:
            for uid, title, when, prompts, project, fields in t3_rows(db):
                emit(
                    "T3",
                    uid,
                    title,
                    when,
                    " ".join((x[0] or "")[:800] for x in prompts()),
                    tags=t3_tags(project, fields),
                )


def files(roots=None):
    skip = {
        "node_modules",
        "target",
        "build",
        "dist",
        "vendor",
        "artifacts",
        "private",
        "secrets",
        "local",
        "coverage",
        "backups",
    }
    roots = roots or os.environ.get("FINDER_ROOTS", str(HOME / "Code")).split(
        os.pathsep
    )
    for root in roots:
        if not root or private(root):
            continue
        if not Path(root).is_dir():
            print("Missing folder", root, file=sys.stderr)
            mark(missing=str(root))
            continue
        for base, dirs, names in os.walk(root):
            dirs[:] = [
                d
                for d in dirs
                if not d.startswith(".")
                and d not in skip
                and not private(Path(base) / d)
            ]
            for name in names:
                p = Path(base) / name
                if (
                    name.startswith(".")
                    or p.is_symlink()
                    or p.suffix
                    not in {".md", ".txt", ".rs", ".py", ".tsx", ".ts", ".js", ".swift"}
                ):
                    continue
                if re.search(
                    "secret|credential|password|token|private.key", name, re.I
                ):
                    continue
                try:
                    stat = p.stat()
                    if stat.st_size > 500000:
                        continue
                    with p.open(errors="replace") as f:
                        body = f.read(2500) if p.suffix in (".txt", ".md") else ""
                except (FileNotFoundError, PermissionError):
                    continue  # Removed during the scan, or never readable.
                emit("Files", str(p), name, stat.st_mtime, str(p) + " " + body, p)


def mark(**event):
    """Tell the store where a part starts and that it finished. See store.ingest."""
    print(json.dumps(event))


def relay():
    for line in sys.stdin:
        m = re.search(r"https://chatgpt.com/c/([a-f0-9-]{36})", line)
        if m:
            emit("ChatGPT", m[1], line[: m.start()].strip(" -*|[]"), 0)


def imported():
    for line in sys.stdin:
        row = json.loads(line)
        if row["source"] not in SOURCES:
            raise ValueError("Invalid source")
        emit(
            row["source"],
            row["id"],
            row["title"],
            row.get("updated", 0),
            row.get("text", ""),
            url=row.get("url", ""),
            tags=t.make(
                **{k: v for k, v in (row.get("tags") or {}).items() if k in t.KEYS}
            ),
        )


def claude_code():
    for p in (HOME / ".claude/projects").rglob("*.jsonl"):
        try:
            transcript(p, "Claude Code")
        except (OSError, ValueError, AttributeError, TypeError):
            print("Claude file unavailable", file=sys.stderr)
            mark(failed=p.name.split(".")[0][-36:])


def run():
    for flag, fn in [
        ("--relay", relay),
        ("--cloud", cloud),
        ("--import", imported),
    ]:
        if flag in sys.argv:
            mark(begin="Rows")
            fn()
            mark(end="Rows")
            return
    for name, fn in [
        ("Codex", codex),
        ("Cloud", cloud),
        ("Antigravity", antigravity),
        ("T3", t3),
        ("Exports", exports),
        ("Files", files),
        ("Claude Code", claude_code),
        *([("Rollouts", rollouts)] if "--rollouts" in sys.argv else []),
    ]:
        mark(begin=name)
        try:
            fn()
            mark(end=name)
        except (OSError, sqlite3.Error, ValueError, KeyError, TypeError) as err:
            print(name, "partial:", type(err).__name__, file=sys.stderr)


if __name__ == "__main__":
    run()
