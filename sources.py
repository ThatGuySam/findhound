"""Read user-owned search sources without opening apps or changing history."""

import datetime as dt
import hashlib
import json
import os
from contextlib import ExitStack, contextmanager
from pathlib import Path
import re
import sqlite3
import stat as filemode
import subprocess
import sys
import time
from urllib.parse import unquote, urlsplit

import locate
import places
import store
from store import overrides
import tags as t

HOME = Path.home()
HOST = store.computer()


def place(key):
    """An optional extra folder from overrides.json. Without one it matches nothing."""
    path = OVERRIDES.get(key)
    return Path(path).expanduser() if path else Path(os.devnull) / key


OVERRIDES = overrides()


def private(path):
    """Folders named like work-private stay out unless overrides.json allows them.

    Any other folder stays out if overrides.json names it, whatever else allows it.
    """
    allowed = OVERRIDES.get("allow_private") or []
    barred = OVERRIDES.get("leave_out") or []
    return any(
        part in barred or part.lower().endswith("-private") and part not in allowed
        for part in Path(path).resolve().parts
    )


ART = place("archive")
QUEUE = place("queue")
DB = locate.codex_home(HOME)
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
    *places.KINDS,
]
FAILURES = locate.FAILURES
ID = re.compile(r"[a-zA-Z0-9_-]{6,120}")
seen = set()
# Title and tags by conversation ID, for the files those conversations made.
chats = {}
configured = False
body_limit = 6000


def stamp(value):
    """Unix seconds from a number or an ISO date, or 0."""
    when = locate.seconds(value)
    if not when:
        try:
            when = int(dt.datetime.fromisoformat(str(value)).timestamp())
        except (ValueError, OverflowError):
            return 0
    return when


def past(value):
    """A chat dated after tomorrow was misread, and would stay on top for good."""
    when = stamp(value)
    return when if when <= time.time() + 86400 else 0


def clean(s):
    return " ".join(str(s or "").split())


def emit(
    source,
    uid,
    title,
    updated,
    body="",
    path=None,
    url="",
    tags=None,
    links=None,
    bare=False,
):
    """Print one record. Bare means that no messages were found, only a title."""
    uid = clean(uid)
    if not uid or (source, uid) in seen:
        return
    seen.add((source, uid))
    title = clean(title)[:180] or uid
    links = dict(links or {})
    if source not in ("Files", *places.KINDS):
        places.conversation(source, past(updated), tags)
        chats[uid] = title, tags or {}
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
    key = store.key_of(HOST, source, uid)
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
                updated=past(updated),
                links=links,
                text=clean(body)[:body_limit],
                **({"tags": tags} if tags else {}),
                **({"bare": True} if bare else {}),
            )
        )
    )


columns = locate.columns


def read_json(path):
    """Optional app metadata. A missing or changed file only means fewer tags."""
    try:
        data = json.loads(path.read_bytes())
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


# The label of chats that a schedule or another agent started. Nobody wrote in them, so
# they have no date: a search finds them, and they stay out of the newest chats.
AUTOMATIC = "automatic"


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
            "thread_source",
            "source",
        )
        picked = ",".join(c if c in has else "NULL" for c in wanted)
        row = db.execute(f"SELECT {picked} FROM threads WHERE id=?", (uid,)).fetchone()
        cwd, remote, archived, pinned, project, section, started, source = row
        # `codex exec` is the command that scripts use. Nobody can type there.
        machine = started in ("automation", "subagent", "guardian_review") or (
            source == "exec"
            or (not started and str(source or "").startswith('{"subagent"'))
        )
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
            label=AUTOMATIC if machine else None,
        )

    return lookup


def claude_sections():
    """Sidebar group name by desktop session ID."""
    path = HOME / "Library/Application Support/Claude/claude_desktop_config.json"
    prefs = (read_json(path).get("preferences") or {}).get("epitaxyPrefs") or {}
    found = {}
    for scope in (prefs.get("dframe-group-scopes") or {}).values():
        if not isinstance(scope, dict):
            continue
        groups = {g.get("id"): g.get("name") for g in scope.get("groups") or []}
        for session, group in (scope.get("assignments") or {}).items():
            if groups.get(group):
                found[session.removeprefix("code:")] = groups[group]
    return found


def claude_desktop():
    """Desktop records by CLI session ID, read once per run."""
    if claude_desktop.root != HOME:
        claude_desktop.root = HOME
        folder = HOME / "Library/Application Support/Claude"
        claude_desktop.rows = {}
        claude_desktop.used = folder.is_dir()
        # The app has renamed this folder before, so the records decide.
        for path in folder.glob("*sessions*/*/*/local_*.json"):
            row = read_json(path)
            if row.get("cliSessionId"):
                claude_desktop.rows[row["cliSessionId"]] = row
        claude_desktop.sections = claude_sections()
    return claude_desktop.rows


claude_desktop.root = None
claude_desktop.used = False


def session_id(path):
    return path.name.split(".")[0][-36:]


def claude_status(uid, tags):
    """Apply the desktop app's current state to tags read from a transcript."""
    row = claude_desktop().get(uid)
    if not row:
        return tags
    status = t.status(archived=row.get("isArchived"), pinned=row.get("isStarred"))
    return {**tags, **t.make(status=status)}


def claude_remote():
    """Website IDs of sessions running with Remote Control, by CLI session ID."""
    if claude_remote.root != HOME:
        claude_remote.root = HOME
        rows = map(read_json, (HOME / ".claude/sessions").glob("*.json"))
        claude_remote.rows = {
            row["sessionId"]: row["bridgeSessionId"]
            for row in rows
            if row.get("sessionId") and row.get("bridgeSessionId")
        }
    return claude_remote.rows


claude_remote.root = None
UUID = re.compile(r"[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}")


def claude_links(uid, remote=""):
    """Links to this session in the Claude app and on claude.ai.

    The website only knows sessions that were connected with Remote Control. Anthropic
    does not document the app's links.
    """
    row = claude_desktop().get(uid) or {}
    links = {}
    name = str(row.get("sessionId") or "")
    if not row.get("isArchived") and re.fullmatch(r"local_[0-9a-f-]{36}", name):
        links["Claude app"] = "claude://claude.ai/epitaxy/" + name
    elif claude_desktop.used and UUID.fullmatch(uid):
        # Adds a terminal session to the app's own list, or takes it out of the archive.
        links["Claude app"] = "claude://resume?session=" + uid
    known = [*(row.get("bridgeSessionIds") or []), claude_remote().get(uid), remote]
    for name in known:
        if match := re.fullmatch(r"(?:session|cse)_(\w+)", str(name or "")):
            links["Claude web"] = "https://claude.ai/code/session_" + match[1]
            break
    return links


def claude_tags(uid, cwd, linked):
    row = claude_desktop().get(uid)
    if name := t.folder(cwd):
        places.project(name, "Claude Code", t.checkout(cwd)[0] or cwd)
    repos = [t.repo(cwd), *linked]
    if row:
        repos.append(row.get("prRepository"))
        repos.extend(
            pr.get("repo") for pr in row.get("prs") or [] if isinstance(pr, dict)
        )
    # Terminal sessions have no archive state, so their status stays unknown.
    return claude_status(
        uid,
        t.make(
            project=t.folder(cwd),
            repo=[r for r in repos if isinstance(r, str)],
            section=claude_desktop.sections.get((row or {}).get("sessionId")),
        ),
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


def codex_projects(db):
    """Projects without chats count too. The app and its database both hold a list."""
    if columns(db, "projects"):
        roots = (
            dict(
                db.execute(
                    "SELECT project_id,path FROM project_roots ORDER BY position DESC"
                )
            )
            if columns(db, "project_roots")
            else {}
        )
        for uid, name in db.execute("SELECT id,name FROM projects"):
            places.project(name, "Codex", roots.get(uid, ""))
    state = read_json(DB / ".codex-global-state.json")
    for row in (state.get("local-projects") or {}).values():
        places.project(row.get("name"), "Codex", (row.get("rootPaths") or [""])[0])


# Files that conversations created, by path, with the conversation's ID.
created = {}


def written(line):
    """Paths that Claude Code's Write tool created in one transcript line."""
    if b'"Write"' not in line:
        return
    try:
        content = json.loads(line).get("message", {}).get("content")
    except (ValueError, AttributeError):
        return
    for item in content if isinstance(content, list) else []:
        if isinstance(item, dict) and item.get("name") == "Write":
            yield (item.get("input") or {}).get("file_path")


def chat_files():
    """Files made in chats, wherever they are and whatever their type."""
    if not any(folder_roots()):  # Someone asked to leave files out.
        return
    for path, uid in created.items():
        p = Path(path)
        if (
            HIDDEN & set(p.parts)
            or private(p)
            or SECRET.search(p.name)
            or not p.is_file()
        ):
            continue
        title, tags = chats.get(uid, ("", {}))
        emit(
            "Files",
            path,
            p.name,
            p.stat().st_mtime,
            f"{path} {title}",
            p,
            tags={k: v for k, v in tags.items() if k in ("project", "repo")},
        )


def codex_messages(db, uid, path, limit):
    """A thread's user messages with their times, newest first.

    After someone goes back to an earlier message, Codex saves the new version under
    the ID at the end of its file name. The old ID still holds the undone messages.
    """
    version = session_id(Path(path)) if path else uid
    has = columns(db, "thread_items")
    sent = "created_at_ms" if "created_at_ms" in has else "NULL"
    for key in dict.fromkeys((version, uid)):
        rows = db.execute(
            f"""SELECT item_json,{sent} FROM thread_items WHERE thread_id=?
                AND item_type='userMessage' ORDER BY rollout_ordinal DESC LIMIT ?""",
            (key, limit),
        ).fetchall()
        if rows:
            break
    for raw, when in rows:
        try:
            content = json.loads(raw).get("content")
        except (ValueError, TypeError, AttributeError):
            continue  # One odd message must not hide the others.
        for item in content if isinstance(content, list) else [content]:
            text = locate.text(item)
            if text and not text.startswith(("<", "# AGENTS.md")):
                yield text, when


def codex_threads(db):
    """Yield (id, title, name, updated, path, folder). Older versions lack some."""
    has = columns(db, "threads")
    if not {"id", "updated_at"} <= has:
        raise locate.NewFormat("threads table without id or updated_at")
    if not has & {"title", "name"}:
        raise locate.NewFormat("threads table without a title")
    picked = ",".join(
        c if c in has else "NULL" for c in ("title", "name", "rollout_path", "cwd")
    )
    hide = (
        " WHERE source NOT LIKE '%guardian%'"
        if "source" in has and "--all-codex" not in sys.argv
        else ""
    )
    for uid, when, title, name, path, cwd in db.execute(
        f"SELECT id,updated_at,{picked} FROM threads{hide} ORDER BY updated_at DESC"
    ):
        yield uid, title, name, when, path, cwd


@contextmanager
def codex_databases():
    """The thread list, the message index if there is one, and Codex's folder.

    The message index can be missing or damaged. Codex rebuilds it from the session
    files, and titles alone are better than nothing.
    """
    global DB
    found = locate.databases("codex", HOME, DB)
    path = locate.current(found, "threads", "updated_at")
    if not path:
        yield None, None
        return
    if path.parent not in locate.codex_folders(DB):  # Found somewhere else.
        DB = path.parent.parent if path.parent.name == "sqlite" else path.parent
    folders = [path.parent, *locate.codex_folders(DB)]
    histories = [
        p
        for f in dict.fromkeys(folders)
        for p in f.glob("thread_history_*.sqlite")
        if p.is_file()
    ]
    with ExitStack() as stack:
        state = stack.enter_context(locate.reading(path))
        history = None
        for option in sorted(histories, key=locate.number, reverse=True):
            try:
                db = stack.enter_context(locate.reading(option))
                if {"thread_id", "item_type", "item_json"} <= columns(
                    db, "thread_items"
                ):
                    history = db
                    break
            except (OSError, sqlite3.DatabaseError) as err:
                if "locked" in str(err):
                    raise
        yield state, history


def codex_made(state, history):
    """Files that chats created and sites they deployed. Extra, so never required."""
    for uid, path in history.execute(
        """SELECT thread_id, json_extract(c.value,'$.path') FROM thread_items,
            json_each(item_json,'$.changes') c WHERE item_type='fileChange'
            AND json_valid(item_json)
            AND json_extract(c.value,'$.kind.type')='add'"""
    ):
        created.setdefault(path or "", uid)
    for uid, body in history.execute(
        """SELECT thread_id, item_json FROM thread_items WHERE item_type='agentMessage'
            AND (item_json LIKE '%.workers.dev%' OR item_json LIKE '%.pages.dev%'
            OR item_json LIKE '%.vercel.app%' OR item_json LIKE '%.netlify.app%')"""
    ):
        when = state.execute("SELECT updated_at FROM threads WHERE id=?", (uid,))
        places.scan(body.encode(), stamp((when.fetchone() or [0])[0]))


def codex_prompts(history, uid, path, limit, file=None):
    """User messages, and when the last one was sent, or 0 if that is not known.

    They come from the index, or from the session file when it has none.
    """
    found = list(codex_messages(history, uid, path, limit)) if history else []
    if not found and file:
        try:
            read = read_transcript(file, "Codex")
            return read["prompts"][::-1][:limit], read["said"]
        except FAILURES:
            pass
    return [text for text, _ in found], max(
        (past(when) for _, when in found), default=0
    )


def codex_when(tags, said, updated):
    """When the user last wrote. Automations and subagents have no such time."""
    return 0 if tags.get("label") == AUTOMATIC else said or updated


# Reading many large session files takes long, so one refresh stops after this many
# seconds. The background schedule reads the rest in batches.
FILE_SECONDS = 20


def codex():
    with codex_databases() as (state, history):
        if not state:
            return
        tags = codex_tags(state)
        codex_projects(state)
        if history:
            codex_made(state, history)
        spent = 0
        blank = total = 0
        for uid, title, name, when, path, cwd in codex_threads(state):
            file = locate.rollout(path, DB)
            start = time.monotonic()
            prompts, said = codex_prompts(
                history, uid, path, 24, file if spent < FILE_SECONDS else None
            )
            if history is None or not prompts:
                spent += time.monotonic() - start
            # A thread whose file a cleanup deleted says nothing about the format.
            total += bool(prompts or file)
            blank += bool(file) and not prompts
            emit(
                "Codex",
                uid,
                name or title,
                codex_when(about := tags(uid), said, when),
                f"{cwd or ''} {title or ''} " + " ".join(p[:1200] for p in prompts),
                file,
                tags=about,
                bare=not prompts,
            )
        unreadable(blank, total, spent < FILE_SECONDS)


def unreadable(blank, total, complete=True):
    """Nearly no chat has text any more, so the way it is stored has changed."""
    if complete and blank >= 5 and blank > total * 0.8:
        raise Unreadable(f"{blank} of {total} chats without messages")


class Unreadable(locate.NewFormat):
    """Everything was scanned, but without the text. The records are still useful."""


def last_said(path):
    """When the user last wrote in a Claude Code chat, judging by the end of its file.

    Returns 0 when that part holds nothing from the user.
    """
    return said_at_end(path, 1_000_000) or said_at_end(path, 24_000_000)


def said_at_end(path, size):
    when = 0
    try:
        with path.open("rb") as stream:
            stream.seek(max(0, path.stat().st_size - size))
            for line in stream:
                if b'"user"' not in line and b'"queued_command"' not in line[:400]:
                    continue
                try:
                    entry = json.loads(line)
                    text = message(entry, "Claude Code", dict(linked=[], cwd=""))
                except (ValueError, TypeError, AttributeError):
                    continue
                if text and by_user(entry, text):
                    when = max(when, past(entry.get("timestamp")))
    except OSError:
        pass
    return when


def read_transcript(p, source):
    """What one session file holds, read line by line. Odd lines are skipped."""
    with ExitStack() as stack:
        if p.suffix == ".zst":
            proc = stack.enter_context(
                subprocess.Popen(["zstd", "-dc", str(p)], stdout=subprocess.PIPE)
            )
            stream = proc.stdout
        else:
            stream = stack.enter_context(p.open("rb"))
        found = dict(uid=session_id(p), prompts=[], linked=[], cwd="", remote="")
        found.update(web="", title="", named="", said=0, timed=False)
        when = int(p.stat().st_mtime)
        found["deployed"] = set()
        for line in stream:
            found["deployed"].update(places.scan(line, when))
            for path in written(line):
                created.setdefault(path or "", session_id(p))
            # This runs on every line of large logs, so test the common cases first.
            if not any(mark in line for mark in USER_LINES):
                if source == "Codex":
                    if b"session_meta" not in line:
                        continue
                elif not any(mark in line[:200] for mark in CLAUDE_LINES):
                    continue
            try:
                entry = json.loads(line)
                value = message(entry, source, found)
            except (ValueError, TypeError, AttributeError):
                continue
            if not value:
                continue
            if not value.startswith(("<", "# AGENTS.md")):
                found["prompts"].append(value)
            when = past(entry.get("timestamp"))
            found["timed"] = found["timed"] or bool(when)
            if by_user(entry, value):
                found["said"] = max(found["said"], when)
        if p.suffix == ".zst" and proc.wait():
            raise OSError("Invalid zstd stream")
    return found


USER_LINES = (b'"user"', b"user_message", b"UserMessage", b"userMessage")
CLAUDE_LINES = (
    b'"pr-link"',
    b'"bridge-session"',
    b'"queued_command"',
    b'"custom-title"',
    b'"ai-title"',
)
# Commands the user typed. They are not prompts, but they are something the user did.
TYPED = ("<command-name>", "<command-message>", "<bash-input>")


def by_user(entry, text):
    """Whether a person sent this message, and not a schedule, a task or an agent."""
    if entry.get("isSidechain") or entry.get("isCompactSummary"):
        return False
    if text.startswith("<scheduled-task"):
        return False
    origin = entry.get("origin")
    if origin:  # Newer versions of Claude Code say who wrote it.
        return (origin.get("kind") if isinstance(origin, dict) else origin) == "human"
    if str(entry.get("entrypoint")).startswith("sdk-"):
        return False  # A script started it, and nobody can type there.
    return not text.startswith(("<", "# AGENTS.md")) or text.startswith(TYPED)


def parent(path):
    """The session that started this subagent, or nothing for a session of its own."""
    parts = path.parts
    return parts[parts.index("subagents") - 1] if "subagents" in parts[1:] else ""


def message(entry, source, found):
    """The user's words in one entry. Notes the session's facts in found."""
    if source == "Codex":
        body = entry.get("payload")
        if not isinstance(body, dict):
            return ""
        if entry.get("type") == "session_meta" and not found["cwd"]:
            # A forked chat repeats its parent's header further down.
            found["uid"] = body.get("id") or found["uid"]
            found["cwd"] = body.get("cwd") or ""
            found["remote"] = (body.get("git") or {}).get("repository_url")
        if body.get("type") == "user_message":
            return locate.text(body.get("message"))
        # Newer Codex files hold finished items in place of events.
        item = body.get("item")
        if body.get("type") == "item_completed" and isinstance(item, dict):
            if item.get("type") in ("UserMessage", "userMessage"):
                return locate.text(item.get("content"))
        return ""
    if entry.get("type") == "pr-link":
        found["linked"].append(entry.get("prRepository"))
    # The last title counts, and one the user chose beats one Claude made up.
    if entry.get("type") == "custom-title":
        found["named"] = entry.get("customTitle") or ""
    if entry.get("type") == "ai-title":
        found["title"] = entry.get("aiTitle") or ""
    if entry.get("type") == "bridge-session":
        found["web"] = entry.get("bridgeSessionId") or found["web"]
    # What someone types while Claude works is kept apart until Claude gets to it.
    queued = entry.get("attachment")
    if isinstance(queued, dict) and queued.get("type") == "queued_command":
        if queued.get("commandMode") == "prompt":
            return locate.text(queued.get("prompt"))
        return ""
    # Sessions can change folder. The first one is where the work started.
    found["cwd"] = found["cwd"] or entry.get("cwd") or ""
    if entry.get("type") != "user" or entry.get("isMeta"):
        return ""
    value = entry.get("message", {}).get("content")
    if isinstance(value, list):
        value = [
            x for x in value if isinstance(x, str) or (x or {}).get("type") == "text"
        ]
    return locate.text(value)


def transcript(p, source):
    """Emit one session file. Returns whether it held any words from the user."""
    found = read_transcript(p, source)
    uid, prompts, cwd = found["uid"], [x[:1200] for x in found["prompts"]], found["cwd"]
    if (source, uid) in seen:
        return True
    tags = (
        t.make(repo=t.slug(found["remote"]) or t.repo(cwd))
        if source == "Codex"
        else claude_tags(uid, cwd, found["linked"])
    )
    changed = int(p.stat().st_mtime)
    for url in found["deployed"]:
        places.site(
            url,
            changed,
            text=prompts[:1],
            tags={k: v for k, v in tags.items() if k in ("project", "repo")},
        )
    if prompts:
        # A chat is as recent as the last thing its user did there. Agents and scheduled
        # work go on writing to the file.
        when, links, title = found["said"], {}, prompts[0]
        if not found["timed"]:
            when = changed
        if source == "Claude Code":
            main = parent(p)
            links = claude_links(main or uid, found["web"])
            if main:
                when = 0
            else:
                row = claude_desktop().get(uid) or {}
                title = found["named"] or row.get("title") or found["title"] or title
        if not when:
            tags = {**tags, "label": AUTOMATIC}
        text = " ".join(prompts[::-1])
        emit(source, uid, title, when, text, p, tags=tags, links=links)
    return bool(prompts)


def rollouts():
    for folder in ["sessions", "archived_sessions"]:
        for path in (DB / folder).rglob("*.jsonl*"):
            if ("Codex", session_id(path)) not in seen:
                one_file(path, "Codex")


def one_file(path, source):
    """Read a session file. An unreadable one keeps its previous copy."""
    try:
        return transcript(path, source)
    except FAILURES as err:
        print(source, "file unavailable:", type(err).__name__, file=sys.stderr)
        mark(failed=session_id(path))
        return True


def exports():
    for uid, name in chatgpt_projects().items():
        places.project(name, "ChatGPT", url=f"https://chatgpt.com/g/{uid}/project")
    for folder in sorted(ART.glob("chatgpt*"), reverse=True):
        for path in sorted(folder.glob("conversations*.json")):
            for chat in locate.items(json.loads(path.read_bytes())):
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
            for task in locate.items(json.loads(path.read_bytes())):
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


def temporary(folder):
    return folder.startswith(
        ("/tmp/", "/private/tmp/", "/var/folders/", "/private/var/folders/")
    )


def antigravity_rows():
    """Yield (id, title, changed, preview, tags, said). Said is when the user last wrote."""
    projects = {}
    for path in (HOME / ".gemini/config/projects").glob("*.json"):
        row = read_json(path)
        projects[row.get("id")] = row.get("name")
        held = (row.get("projectResources") or {}).get("resources") or []
        uris = [(r.get("gitFolder") or {}).get("folderUri") or "" for r in held]
        folder = next((u for u in uris if u.startswith("file://")), "")
        places.project(row.get("name"), "Antigravity", unquote(urlsplit(folder).path))
    trouble, worked = None, False
    # The app and its command each list the same chats, and one can lack the user's time.
    rows, spoke = [], {}
    for path in locate.databases("antigravity", HOME):
        try:
            with locate.reading(path) as db:
                has = columns(db, "conversation_summaries")
                if not {"conversation_id", "title", "last_modified_time"} <= has:
                    raise locate.NewFormat("no conversation_summaries table")
                extra = ",".join(
                    c if c in has else "NULL"
                    for c in (
                        "preview",
                        "project_id",
                        "workspace_uris",
                        "last_user_input_time",
                    )
                )
                for uid, title, when, preview, project, uris, said in db.execute(
                    f"SELECT conversation_id,title,last_modified_time,{extra} FROM conversation_summaries"
                ):
                    try:
                        folders = json.loads(uris or "[]")
                        folders = folders if isinstance(folders, list) else []
                    except ValueError:
                        folders = []
                    folders = [
                        unquote(urlsplit(u).path)
                        for u in folders
                        if isinstance(u, str) and u.startswith("file://")
                    ]
                    # Its command works in a folder that is thrown away when a script runs it.
                    script = bool(folders) and all(map(temporary, folders))
                    tags = t.make(
                        project=projects.get(project),
                        repo=map(t.repo, folders),
                        label=AUTOMATIC if script else None,
                    )
                    rows.append((uid, title, when, preview, tags, script))
                    spoke[uid] = max(spoke.get(uid, 0), past(said))
            worked = True
        except (OSError, sqlite3.Error, locate.NewFormat) as err:
            trouble = err
    if trouble and not worked:
        raise trouble
    for uid, title, when, preview, tags, script in rows:
        yield uid, title, when, preview, tags, 0 if script else spoke[uid] or when


def antigravity_files():
    """IDs of conversations whose own file exists.

    The app has emptied its list while the conversations stayed on disk.
    """
    for path in locate.databases("antigravity", HOME):
        for file in (path.parent / "conversations").glob("*.db"):
            yield file.stem


def antigravity():
    for uid, title, _, preview, tags, said in antigravity_rows():
        emit("Antigravity", uid, title, said, preview, tags=tags, bare=not preview)
    for uid in antigravity_files():
        if ("Antigravity", uid) not in seen:
            mark(failed=uid)


T3_V2 = "orchestration_v2_projection_"


def t3_replaced(db):
    """Threads the newer tables hold, including deleted ones.

    T3 copies older threads there and leaves the first copy unchanged. A thread
    deleted later is only marked in the new tables, so the first copy must not count.
    """
    if not columns(db, T3_V2 + "threads"):
        return set()
    return {uid for (uid,) in db.execute(f"SELECT thread_id FROM {T3_V2}threads")}


def t3_rows(db, replaced=frozenset()):
    """Yield (id, title, updated, prompts, project, fields) from either layout.

    Calling prompts reads them with their times, newest first.
    """
    v2 = T3_V2
    projects = {}
    has = columns(db, "projection_projects")
    if {"project_id", "title", "workspace_root"} <= has:
        rows = db.execute(
            "SELECT project_id,title,workspace_root,"
            + ("deleted_at" if "deleted_at" in has else "NULL")
            + " FROM projection_projects"
        ).fetchall()
        projects = {uid: (name, root) for uid, name, root, _ in rows}
        for _, name, root, deleted in rows:
            if deleted is None:
                places.project(name, "T3", root)
    new, old = columns(db, v2 + "threads"), columns(db, "projection_threads")
    if not new and not old:
        raise locate.NewFormat("no T3 threads table")
    if new:
        for uid, title, when, project, archived, raw in db.execute(
            f"SELECT thread_id,title,updated_at,project_id,archived_at,payload_json FROM {v2}threads WHERE deleted_at IS NULL"
        ):
            prompts = lambda uid=uid: db.execute(
                f"SELECT CASE WHEN json_valid(payload_json) THEN json_extract(payload_json,'$.text') END,created_at FROM {v2}messages WHERE thread_id=? AND role='user' ORDER BY created_at DESC LIMIT 20",
                (uid,),
            )
            try:
                fields = json.loads(raw)
            except (TypeError, ValueError):
                fields = {}
            fields = fields if isinstance(fields, dict) else {}
            fields["archivedAt"] = archived
            yield uid, title, when, prompts, projects.get(project), fields
    if old:
        names = {
            "worktreePath": "worktree_path",
            "archivedAt": "archived_at",
            "settledOverride": "settled_override",
            "settledAt": "settled_at",
            "snoozedUntil": "snoozed_until",
            "pinnedAt": "pinned_at",
        }
        picked = ",".join(c if c in old else "NULL" for c in names.values())
        project = "project_id" if "project_id" in old else "NULL"
        live = " WHERE deleted_at IS NULL" if "deleted_at" in old else ""
        for uid, title, when, project, *values in db.execute(
            f"SELECT thread_id,title,updated_at,{project},{picked} FROM projection_threads{live}"
        ):
            if uid in replaced:
                continue
            prompts = lambda uid=uid: db.execute(
                "SELECT text,created_at FROM projection_thread_messages WHERE thread_id=? AND role='user' ORDER BY created_at DESC LIMIT 20",
                (uid,),
            )
            fields = dict(zip(names, values)) if "archived_at" in old else {}
            yield uid, title, when, prompts, projects.get(project), fields


def spoken(prompts, updated):
    """When the user last wrote, from rows of text and time, or else the last change.

    An agent can work on for hours, which is not something the user did.
    """
    return max((past(row[1]) for row in prompts), default=0) or updated


def newest(rows):
    """Newest first, with one row per ID. Backups and older files repeat threads."""
    done = set()
    for row in sorted(rows, key=lambda r: past(r[2]), reverse=True):
        if row[0] not in done:
            done.add(row[0])
            yield row


@contextmanager
def t3_threads():
    """Every T3 thread, newest first. A damaged file only fails if no file works."""
    with ExitStack() as stack:
        dbs, trouble = [], None
        for path in locate.databases("t3", HOME):
            try:
                db = stack.enter_context(locate.reading(path))
                dbs.append((db, t3_replaced(db)))
            except (OSError, sqlite3.Error) as err:
                trouble = err
        replaced = set().union(*(ids for _, ids in dbs))
        rows, worked = [], False
        for db, _ in dbs:
            try:
                rows += list(t3_rows(db, replaced))
                worked = True
            except (sqlite3.Error, locate.NewFormat) as err:
                trouble = err
        if trouble and not worked:
            raise trouble
        yield newest(rows)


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
    with t3_threads() as threads:
        blank = total = 0
        for uid, title, when, prompts, project, fields in threads:
            try:
                found = prompts().fetchall()
            except sqlite3.Error:
                found = []  # The title still helps. Old text is kept.
            body = " ".join((x[0] or "")[:800] for x in found)
            total += 1
            blank += not body
            emit(
                "T3",
                uid,
                title,
                spoken(found, when),
                body,
                tags=t3_tags(project, fields),
                bare=not body,
            )
        unreadable(blank, total)


# Folders that hold settings and private material rather than results.
HIDDEN = {
    "node_modules",
    "secrets",
    ".git",
    ".claude",
    ".codex",
    ".ssh",
}
SECRET = re.compile("secret|credential|password|token|private.key|[.]env", re.I)
CODE = {".md", ".txt", ".rs", ".py", ".tsx", ".ts", ".js", ".swift"}
# Documents people open by name. Their text is not read.
DOCUMENTS = {
    ".html",
    ".pdf",
    ".csv",
    ".docx",
    ".pptx",
    ".xlsx",
    ".ipynb",
    ".key",
    ".pages",
}


def folder_roots(key="folders"):
    """Folders to index. FINDER_ROOTS wins over overrides.json, then ~/Code."""
    if "FINDER_ROOTS" in os.environ:
        return os.environ["FINDER_ROOTS"].split(os.pathsep)
    listed = OVERRIDES.get(key) or OVERRIDES.get("folders") or ["~/Code"]
    return [str(HOME / f[2:]) if f.startswith("~/") else f for f in listed]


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
    # Another computer's code mostly repeats repositories that are here too.
    wanted = {".md", ".txt", *DOCUMENTS} if "--files" in sys.argv else CODE | DOCUMENTS
    for root in roots or folder_roots():
        if not root or private(root):
            continue
        if not Path(root).is_dir():
            # Many people have no ~/Code. That only matters if its files were here before.
            if root == str(HOME / "Code") and not any(
                uid.startswith(root + "/") for uid in store.known("Files")
            ):
                continue
            print("Missing folder", root, file=sys.stderr)
            mark(missing=str(root))
            continue
        # A folder that can't be read is not an empty one.
        for base, dirs, names in os.walk(
            root, onerror=lambda err: mark(missing=str(err.filename))
        ):
            dirs[:] = [
                d
                for d in dirs
                if not d.startswith(".")
                and d not in skip
                and not private(Path(base) / d)
                and not t.worktree(Path(base) / d)
            ]
            folder = Path(base)
            for name in names:
                if name.startswith(".") or SECRET.search(name):
                    continue
                p = folder / name
                suffix = p.suffix
                if suffix.lower() not in wanted:
                    continue
                try:
                    stat = p.lstat()
                    if filemode.S_ISLNK(stat.st_mode):
                        continue
                    if stat.st_size > 500000 and suffix.lower() not in DOCUMENTS:
                        continue
                    if suffix in (".txt", ".md"):
                        with p.open(errors="replace") as f:
                            body = f.read(2500)
                    else:
                        # Still require read access, without a decoder or buffer.
                        with p.open("rb", buffering=0):
                            body = ""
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


def claude_paths():
    """Transcripts in every folder Claude Code uses, one per session.

    It sets older copies aside as ID.orphaned-TIME.jsonl. Those only count when the
    session has no file of its own.
    """
    found, folders = {}, set()
    for folder in locate.claude_folders(HOME):
        if not folder.is_dir() or folder.resolve() in folders:
            continue
        folders.add(folder.resolve())
        for path in folder.rglob("*.jsonl"):
            try:
                rank = path.name.count(".") == 1, path.stat().st_mtime_ns
            except OSError:
                continue  # Removed during the scan.
            uid = session_id(path)
            if uid not in found or rank > found[uid][0]:
                found[uid] = rank, path
    return [path for _, path in found.values()]


# Files this small can hold a session that ended before anyone wrote anything.
EMPTY = 2000


def claude_code():
    blank = total = 0
    for path in claude_paths():
        if one_file(path, "Claude Code"):
            total += 1
        elif path.stat().st_size > EMPTY:
            total += 1
            blank += 1
            mark(blank=session_id(path))
    unreadable(blank, total)


def sites():
    roots = [r for r in folder_roots("site_folders") if r and not private(r)]
    places.folders(roots, private)
    places.match()
    places.write(emit, ("Sites",))


def devices():
    if status := places.tailscale():
        places.devices(status, stamp, int(time.time()))
    places.write(emit, ("Devices",))


KINDS = {
    "Codex": "codex",
    "T3": "t3",
    "Antigravity": "antigravity",
    "Claude Code": "claude-code",
    "Exports": "A ChatGPT or Claude export",
    "Cloud": "The list of cloud tasks",
}


def part(name, fn):
    """Scan one source. Whatever goes wrong in it, the others still run."""
    before = set(seen)
    for last in (False, True):
        mark(begin=name)
        try:
            fn()
        except Unreadable as err:
            mark(problem=locate.explain(KINDS.get(name, name), err))
            mark(end=name)
            return False
        except FAILURES as err:
            # A busy or changing database is usually fine a moment later.
            if isinstance(err, sqlite3.OperationalError) and not last:
                seen.intersection_update(before)
                time.sleep(0.5)
                continue
            print(name, "partial:", type(err).__name__, file=sys.stderr)
            mark(problem=locate.explain(KINDS.get(name, name), err))
            return False
        break
    if name in KINDS and seen == before and store.known(name):
        mark(problem=locate.explain(KINDS[name]))
    mark(end=name)
    return True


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
    if "--files" in sys.argv:  # What another computer asks for. See peer.
        for name, fn in [("Files", files), ("Sites", sites)]:
            mark(begin=name)
            fn()
            mark(end=name)
        return
    whole = True
    only = sys.argv[sys.argv.index("--only") + 1] if "--only" in sys.argv else None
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
        if only in (None, name):
            whole = part(name, fn) and whole
    if only:
        return
    # These are gathered from everything above. After an incomplete scan the store
    # adds what was found and removes nothing.
    for name, fn in [
        ("Made in chats", chat_files),
        ("Projects", lambda: places.write(emit, ("Projects",))),
        ("Sections", lambda: places.write(emit, ("Sections",))),
        ("Sites", sites),
        ("Devices", devices),
    ]:
        mark(begin=name)
        try:
            fn()
            if not whole and name != "Devices":
                mark(keep=True)
            mark(end=name)
        except (*FAILURES, subprocess.SubprocessError) as err:
            print(name, "partial:", type(err).__name__, file=sys.stderr)


if __name__ == "__main__":
    run()
