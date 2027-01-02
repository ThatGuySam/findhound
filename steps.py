"""Search what agents did inside a session: prompts, replies, tool calls and results.

The index holds search terms, times, token counts and file positions. Excerpts are read
from the original transcript when they are shown, so message bodies are never copied.
"""

import argparse
import concurrent.futures
import datetime as dt
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
from pathlib import Path

import locate
import sources

KINDS = ("prompt", "brief", "reply", "call", "result")
# Enough to find a step by. Long files and command output would swamp everything else.
LIMITS = {"prompt": 20000, "brief": 20000, "reply": 20000, "call": 4000, "result": 1000}
VERSION = 1
SCHEMA = """
CREATE TABLE IF NOT EXISTS runs(id INTEGER PRIMARY KEY, path TEXT UNIQUE, stamp TEXT,
    source TEXT, uid TEXT, parent TEXT, folder TEXT, title TEXT, model TEXT,
    started INT, ended INT, prompts INT, calls INT, fresh INT, cached INT, last INT);
CREATE TABLE IF NOT EXISTS steps(id INTEGER PRIMARY KEY, run INT, at INT, line INT,
    part INT, kind TEXT, tool TEXT, time INT, turn INT, fresh INT, cached INT);
CREATE INDEX IF NOT EXISTS steps_run ON steps(run);
CREATE INDEX IF NOT EXISTS runs_parent ON runs(parent);
CREATE VIRTUAL TABLE IF NOT EXISTS words USING fts5(
    body, content='', contentless_delete=1, tokenize='porter unicode61');
"""
CLAUDE = (b'"assistant"', b'"user"', b'"queued_command"', b'-title"')
CODEX = (
    b'"session_meta"',
    b'"turn_context"',
    b'"token_count"',
    b'"user_message"',
    b'"agent_message"',
    b'Message"',
    b"_call",
)
HIDE = ("bearer ", "sk-", "token=", "private key", "password=", "api_key", "secret=")


def flat(value):
    return value if isinstance(value, str) else json.dumps(value, ensure_ascii=False)


def lines(path):
    """Each line of a transcript with its position, compressed or not."""
    at = 0
    if path.suffix == ".zst":
        with subprocess.Popen(["zstd", "-dc", str(path)], stdout=subprocess.PIPE) as p:
            for raw in p.stdout:
                yield at, raw
                at += len(raw)
        if p.returncode:
            raise OSError("Invalid zstd stream")
        return
    with path.open("rb") as stream:
        for raw in stream:
            yield at, raw
            at += len(raw)


def claude_parts(row):
    """Each (kind, tool, text) in one Claude Code record."""
    queued = row.get("attachment")
    if isinstance(queued, dict) and queued.get("type") == "queued_command":
        if queued.get("commandMode") == "prompt":
            yield "prompt", "", locate.text(queued.get("prompt"))
        return
    message = row.get("message")
    if row.get("type") not in ("assistant", "user") or not isinstance(message, dict):
        return
    if row.get("isMeta") or row.get("isApiErrorMessage"):
        return
    content = message.get("content")
    for block in content if isinstance(content, list) else [content]:
        if isinstance(block, str):
            block = {"type": "text", "text": block}
        if not isinstance(block, dict):
            continue
        kind = block.get("type")
        if kind == "text":
            text = block.get("text") or ""
            if row["type"] == "assistant":
                yield "reply", "", text
            elif sources.by_user(row, text):
                yield "prompt", "", text
            else:
                yield "brief", "", text
        elif kind == "tool_use":
            yield "call", str(block.get("name")), flat(block.get("input"))
        elif kind == "tool_result":
            yield "result", "", locate.text(block.get("content"))


def codex_parts(row):
    """Each (kind, tool, text) in one Codex record."""
    body = row.get("payload")
    if not isinstance(body, dict):
        return
    kind, item = body.get("type"), body.get("item")
    if kind == "user_message":
        yield "prompt", "", locate.text(body.get("message"))
    elif kind == "agent_message":
        yield "reply", "", locate.text(body.get("message"))
    elif kind == "item_completed" and isinstance(item, dict):
        name = str(item.get("type")).lower()
        if name in ("usermessage", "agentmessage"):
            text = locate.text(item.get("content"))
            yield ("prompt" if name[0] == "u" else "reply"), "", text
    elif row.get("type") == "response_item" and str(kind).endswith("_call"):
        data = body.get("arguments") or body.get("input") or body.get("action") or ""
        yield "call", str(body.get("name") or kind[:-5]), flat(data)
    elif row.get("type") == "response_item" and str(kind).endswith("_call_output"):
        yield "result", "", flat(body.get("output") or "")


def parts(source, row):
    found = codex_parts(row) if source == "Codex" else claude_parts(row)
    for i, (kind, tool, text) in enumerate(found):
        if text and text.strip():
            yield i, kind, tool, text


class Usage:
    """Running token totals. Fresh tokens were read for the first time or written."""

    def __init__(self):
        self.fresh = self.cached = 0
        self.messages = {}

    def claude(self, row):
        message = row.get("message")
        use = message.get("usage") if isinstance(message, dict) else None
        if row.get("type") != "assistant" or not isinstance(use, dict):
            return
        new = [
            sum(
                use.get(k) or 0
                for k in (
                    "input_tokens",
                    "cache_creation_input_tokens",
                    "output_tokens",
                )
            ),
            use.get("cache_read_input_tokens") or 0,
        ]
        # One response is saved as several records, and each repeats its usage.
        old = self.messages.get(message.get("id"), [0, 0])
        new = [max(a, b) for a, b in zip(new, old)]
        self.messages[message.get("id")] = new
        self.fresh += new[0] - old[0]
        self.cached += new[1] - old[1]

    def codex(self, row):
        body = row.get("payload")
        if not isinstance(body, dict) or body.get("type") != "token_count":
            return
        use = (body.get("info") or {}).get("total_token_usage") or {}
        cached = use.get("cached_input_tokens") or 0
        total = (use.get("input_tokens") or 0) + (use.get("output_tokens") or 0)
        self.fresh = max(self.fresh, total - cached)
        self.cached = max(self.cached, cached)


def spawned(source):
    """The Codex session that started this one, from its nested source field."""
    while isinstance(source, dict):
        if source.get("parent_thread_id"):
            return source["parent_thread_id"]
        source = next((v for v in source.values() if isinstance(v, dict)), None)
    return ""


def read(path, source):
    """One session file as a run and its steps."""
    run = dict(uid=sources.session_id(path), parent=sources.parent(path), folder="")
    run.update(title="", named="", model="", prompts=0, calls=0)
    steps, use, first, machine = [], Usage(), "", False
    wanted = CODEX if source == "Codex" else CLAUDE
    for n, (at, raw) in enumerate(lines(path), 1):
        if not any(mark in raw for mark in wanted) or b'"type":"api-request' in raw:
            continue
        try:
            row = json.loads(raw)
        except ValueError:
            continue
        if not isinstance(row, dict):
            continue
        body = row.get("payload") if isinstance(row.get("payload"), dict) else {}
        if source == "Codex":
            use.codex(row)
            if row.get("type") == "session_meta" and not run["folder"]:
                run["uid"] = body.get("id") or run["uid"]
                run["folder"] = body.get("cwd") or ""
                began = body.get("source")
                run["parent"] = body.get("parent_thread_id") or spawned(began)
                machine = began == "exec" or isinstance(began, dict)
            if row.get("type") == "turn_context":
                run["model"] = body.get("model") or run["model"]
        else:
            use.claude(row)
            run["folder"] = run["folder"] or row.get("cwd") or ""
            run["named"] = row.get("customTitle") or run["named"]
            run["title"] = row.get("aiTitle") or run["title"]
            message = row.get("message")
            if row.get("type") == "assistant" and isinstance(message, dict):
                model = message.get("model") or ""
                run["model"] = run["model"] if model[:1] in ("", "<") else model
        for i, kind, tool, text in parts(source, row):
            # Skills, reminders and instructions arrive as messages too.
            if kind == "prompt" and (
                machine or run["parent"] or text.startswith(("<", "# AGENTS.md"))
            ):
                kind = "brief"
            run["prompts"] += kind == "prompt"
            run["calls"] += kind == "call"
            first = first or (text if kind in ("prompt", "brief") else "")
            steps.append(
                [at, n, i, kind, tool, sources.past(row.get("timestamp"))]
                + [run["prompts"], use.fresh, use.cached, text[: LIMITS[kind]]]
            )
    run["title"] = sources.clean(run.pop("named") or run["title"] or first)[:180]
    times = [s[5] for s in steps if s[5]]
    run.update(started=min(times, default=0), ended=max(times, default=0))
    run.update(fresh=use.fresh, cached=use.cached)
    return run, steps


def codex_paths():
    found = {}
    for folder in ("sessions", "archived_sessions"):
        for path in (sources.DB / folder).rglob("*.jsonl*"):
            if path.suffix in (".jsonl", ".zst"):
                found.setdefault(path.name.removesuffix(".zst"), path)
    return list(found.values())


PATHS = {"Claude Code": sources.claude_paths, "Codex": codex_paths}


def stamp(path):
    st = path.stat()
    return f"{VERSION}:{st.st_ino}:{st.st_size}:{st.st_mtime_ns}"


def one(job):
    path, source = job
    try:
        version = stamp(path)
        return path, source, version, *read(path, source)
    except (OSError, ValueError, TypeError, AttributeError) as err:
        return path, source, None, type(err).__name__, None


def drop(db, run):
    db.execute(
        "DELETE FROM words WHERE rowid IN (SELECT id FROM steps WHERE run=?)", run
    )
    db.execute("DELETE FROM steps WHERE run=?", run)
    db.execute("DELETE FROM runs WHERE id=?", run)


def save(db, path, source, version, run, steps):
    with db:
        _save(db, path, source, version, run, steps)


def _save(db, path, source, version, run, steps):
    """Replace one session inside the caller's transaction."""
    for old in db.execute(
        "SELECT id FROM runs WHERE path=?", (str(path),)
    ).fetchall():
        drop(db, old)
    row = {**run, "path": str(path), "stamp": version, "source": source}
    rid = db.execute(
        f"INSERT INTO runs({','.join(row)}) VALUES({','.join('?' * len(row))})",
        list(row.values()),
    ).lastrowid
    for *step, text in steps:
        sid = db.execute(
            "INSERT INTO steps(run,at,line,part,kind,tool,time,turn,fresh,cached)"
            " VALUES(?,?,?,?,?,?,?,?,?,?)",
            [rid, *step],
        ).lastrowid
        db.execute("INSERT INTO words(rowid,body) VALUES(?,?)", (sid, text))
    # A session's steps are numbered without gaps. src/traces.rs tells them apart by this.
    db.execute(
        "UPDATE runs SET last=(SELECT max(id) FROM steps WHERE run=?) WHERE id=?",
        (rid, rid),
    )


def publish(db, pending):
    if not pending:
        return
    with db:
        for session in pending:
            _save(db, *session)
    pending.clear()


def scan(db, only=None, workers=4):
    """Read new and changed transcripts, and forget the ones that are gone."""
    known = {p: (i, s) for i, p, s in db.execute("SELECT id,path,stamp FROM runs")}
    jobs, failed, changed = [], 0, 0
    for source, find in PATHS.items():
        if only and source != only:
            continue
        paths = {str(p): p for p in find()}
        for name, path in paths.items():
            try:
                if known.get(name, (0, ""))[1] != stamp(path):
                    jobs.append((path, source))
            except OSError:
                failed += 1
        # An empty result means a moved folder far more often than a deleted history.
        for rid, name in db.execute(
            "SELECT id,path FROM runs WHERE source=?", (source,)
        ).fetchall():
            if paths and name not in paths:
                with db:
                    drop(db, (rid,))
    with concurrent.futures.ProcessPoolExecutor(workers) as pool:
        # A few at a time, so finished sessions don't pile up in memory.
        for start in range(0, len(jobs), 64):
            # Collect parsed results before taking the writer lock. Keep each
            # session intact and bound the number of steps held for a batch.
            pending, count = [], 0
            for path, source, version, run, steps in pool.map(
                one, jobs[start : start + 64]
            ):
                if version is None:
                    print(f"{source} file skipped: {run}", file=sys.stderr)
                    failed += 1
                else:
                    pending.append((path, source, version, run, steps))
                    count += len(steps)
                    changed += 1
                    if count >= 1024:
                        publish(db, pending)
                        count = 0
            publish(db, pending)
            if sys.stderr.isatty() or start % 1024 == 0:
                print(f"{min(start + 64, len(jobs))} of {len(jobs)}", file=sys.stderr)
    runs, steps = (
        db.execute(f"SELECT count(*) FROM {t}").fetchone()[0] for t in ("runs", "steps")
    )
    print(f"{changed} refreshed, {failed} unreadable. {runs} sessions, {steps} steps.")
    return bool(failed)


def match(words):
    """Every word must appear. Quoted words must appear together."""
    return [
        '"' + (a or b).replace('"', "") + '"'
        for a, b in re.findall(r'"([^"]+)"|(\S+)', words)
        if re.search(r"\w", a or b)
    ]


def narrowed(args):
    """The filters that both searches share, as SQL."""
    where, values = ["1"], []
    for column, value in (("r.source", args.source), ("s.kind", args.kind)):
        if value:
            where.append(f"{column}=?")
            values.append(value)
    for column, value in (("s.tool", args.tool), ("r.model", args.model)):
        if value:
            where.append(f"instr(lower({column}),?)")
            values.append(value.lower())
    if args.folder:
        where.append("instr(lower(r.folder),?)")
        values.append(args.folder.lower())
    if args.since:
        where.append("s.time>=?")
        values.append(args.since)
    if args.until:
        where.append("s.time<?")
        values.append(args.until)
    if args.follow_ups:
        where.append("r.prompts>?")
        values.append(args.follow_ups)
    return " AND ".join(where), values


def excerpt(row, terms, size):
    """Read one step back from its transcript. Nothing if the file has changed."""
    path = Path(row["path"])
    try:
        if stamp(path) != row["stamp"]:
            # Sessions grow at the end, so an earlier position still holds.
            if path.suffix == ".zst" or path.stat().st_size < row["at"]:
                return None
        if path.suffix == ".zst":
            raw = next(raw for at, raw in lines(path) if at == row["at"])
        else:
            with path.open("rb") as stream:
                stream.seek(row["at"])
                raw = stream.readline()
        found = {i: text for i, _, _, text in parts(row["source"], json.loads(raw))}
        text = " ".join(found[row["part"]].split())
    except (OSError, ValueError, KeyError, StopIteration, TypeError, AttributeError):
        return None
    low = text.lower()
    spots = [low.find(t.strip('"').lower()) for t in terms]
    start = max(0, min([s for s in spots if s >= 0], default=0) - size // 3)
    shown = text[start : start + size]
    if any(mark in shown.lower() for mark in HIDE):
        return "[hidden: this may hold a password or key]"
    return ("…" if start else "") + shown + ("…" if start + size < len(text) else "")


STEP = """s.at,s.part,s.line,s.kind,s.tool,s.time,s.turn,s.fresh,s.cached,
    r.path,r.stamp,r.source,r.uid,r.parent,r.title,r.folder,r.model"""


def search(db, args):
    """Single steps that hold every word, best first."""
    terms, (where, values) = match(args.words), narrowed(args)
    join, order = "", "s.time DESC"
    if terms:
        join = "JOIN words w ON w.rowid=s.id"
        where, order = "words MATCH ? AND " + where, "rank"
        values = [" ".join(terms), *values]
    for row in db.execute(
        f"SELECT {STEP} FROM steps s JOIN runs r ON r.id=s.run {join}"
        f" WHERE {where} ORDER BY {order} LIMIT ?",
        [*values, args.limit],
    ):
        hit = dict(row)
        hit["excerpt"] = excerpt(hit, terms, args.chars)
        for key in ("at", "part", "stamp"):
            del hit[key]
        yield hit


def sessions(db, args):
    """Sessions that hold every word somewhere, newest first."""
    where, values = narrowed(args)
    found = None
    for term in match(args.words) or [None]:
        extra, join = ([term], "JOIN words w ON w.rowid=s.id") if term else ([], "")
        ids = {
            r[0]
            for r in db.execute(
                f"SELECT DISTINCT s.run FROM steps s JOIN runs r ON r.id=s.run {join}"
                f" WHERE {'words MATCH ? AND ' if term else ''}{where}",
                [*extra, *values],
            )
        }
        found = ids if found is None else found & ids
    rows = []
    for rid in found:
        row = dict(db.execute("SELECT * FROM runs WHERE id=?", (rid,)).fetchone())
        rows.append(row)
    rows.sort(key=lambda r: -r["ended"])
    for row in rows[: args.limit]:
        agents = db.execute(
            "SELECT count(*),coalesce(sum(fresh),0),coalesce(sum(calls),0)"
            " FROM runs WHERE parent=? AND uid!=?",
            (row["uid"], row["uid"]),
        ).fetchone()
        row.update(zip(("agents", "agent_fresh", "agent_calls"), agents))
        del row["stamp"], row["id"], row["last"]
        yield row


def outline(db, uid, size):
    """One session as a list of what the person asked and what each request took."""
    rows = db.execute(
        "SELECT * FROM runs WHERE uid LIKE ? ESCAPE '\\'",
        (re.sub(r"([%_\\])", r"\\\1", uid) + "%",),
    ).fetchall()
    if len(rows) != 1:
        raise SystemExit(
            "No indexed session has that ID. Run findhound traces --scan."
            if not rows
            else "Several sessions start with that ID. Use more of it."
        )
    run = dict(rows[0])
    steps = [
        {**dict(s), "path": run["path"], "stamp": run["stamp"], "source": run["source"]}
        for s in db.execute("SELECT * FROM steps WHERE run=? ORDER BY id", (run["id"],))
    ]
    children = db.execute(
        "SELECT started,fresh,calls FROM runs WHERE parent=? AND uid!=? ORDER BY started",
        (run["uid"], run["uid"]),
    ).fetchall()
    turns, before = [], 0
    for number in sorted({s["turn"] for s in steps}):
        part = [s for s in steps if s["turn"] == number]
        later = [s["time"] for s in steps if s["turn"] > number and s["time"]]
        times = [s["time"] for s in part if s["time"]] or [0]
        tools, said = {}, [s for s in part if s["kind"] == "reply"]
        for s in part:
            if s["kind"] == "call":
                tools[s["tool"]] = tools.get(s["tool"], 0) + 1
        helpers = [
            c
            for c in children
            if times[0] <= c["started"] < min(later, default=float("inf"))
        ]
        asked = part[0] if part[0]["kind"] in ("prompt", "brief") else None
        turns.append(
            dict(
                turn=number,
                time=times[0],
                seconds=max(times) - times[0],
                line=part[0]["line"],
                asked=excerpt(asked, [], size) if asked else None,
                calls=sum(tools.values()),
                tools=dict(sorted(tools.items(), key=lambda x: -x[1])),
                fresh=part[-1]["fresh"] - before,
                agents=len(helpers),
                agent_calls=sum(c["calls"] for c in helpers),
                agent_fresh=sum(c["fresh"] for c in helpers),
                answered=excerpt(said[-1], [], size) if said else None,
            )
        )
        before = part[-1]["fresh"]
    del run["stamp"], run["id"], run["last"]
    return {**run, "turns": turns}


def when(seconds):
    return (
        dt.datetime.fromtimestamp(seconds).strftime("%Y-%m-%d %H:%M")
        if seconds
        else "no date"
    )


def many(n):
    for size, unit in ((1_000_000, "M"), (1000, "k")):
        if n >= size:
            return f"{n / size:.1f}{unit}"
    return str(n)


def day(text):
    try:
        return int(dt.datetime.fromisoformat(text).timestamp())
    except ValueError:
        raise argparse.ArgumentTypeError("use a date such as 2026-12-31")


def source_name(text):
    for name in PATHS:
        if name.lower().startswith(text.lower()):
            return name
    raise argparse.ArgumentTypeError("use claude or codex")


def show(args, found):
    if args.json:
        print(json.dumps(found, ensure_ascii=False))
    elif args.show:
        print(f"{found['title']}\n{found['source']} {found['uid']} · {found['folder']}")
        for t in found["turns"]:
            tools = ", ".join(f"{k} {v}" for k, v in list(t["tools"].items())[:4])
            print(
                f"\n{t['turn']}. {when(t['time'])} · {t['seconds'] // 60} min ·"
                f" {t['calls']} calls · {many(t['fresh'])} tokens · L{t['line']}"
            )
            if tools:
                print(f"   Used: {tools}")
            if t["agents"]:
                print(
                    f"   Agents: {t['agents']}, {t['agent_calls']} calls,"
                    f" {many(t['agent_fresh'])} tokens"
                )
            print(f"   Asked: {t['asked'] or '(unreadable)'}")
            print(f"   Answered: {t['answered'] or '(nothing)'}")
    elif args.sessions:
        for r in found:
            print(
                f"{when(r['started'])} · {r['title'][:100]}\n   {r['source']} {r['uid']} ·"
                f" {r['prompts']} prompts · {r['calls']} calls · {many(r['fresh'])} tokens ·"
                f" {r['agents']} agents, {many(r['agent_fresh'])} tokens"
            )
    else:
        for r in found:
            kind = r["tool"] or r["kind"]
            print(
                f"{when(r['time'])} · {kind} · {r['title'][:80]}\n   {r['source']}"
                f" {r['uid']} · L{r['line']}\n   {r['excerpt'] or '(the file has changed)'}"
            )
    if not args.json and not found:
        print("Nothing found. Run findhound traces --scan to read new sessions.")


def main(argv=None):
    parser = argparse.ArgumentParser(
        prog="findhound traces",
        description="Search what Claude Code and Codex did inside each session:"
        " prompts, replies, tool calls and results.",
    )
    parser.add_argument(
        "words", nargs="*", help='every word must match; quote a "phrase"'
    )
    parser.add_argument(
        "--scan", action="store_true", help="read new and changed sessions"
    )
    parser.add_argument("--workers", type=int, default=4, help="files to read at once")
    parser.add_argument(
        "--sessions", action="store_true", help="list sessions, not steps"
    )
    parser.add_argument("--show", metavar="ID", help="outline one session by prompt")
    parser.add_argument("--source", type=source_name, help="claude or codex")
    parser.add_argument("--kind", choices=KINDS)
    parser.add_argument("--tool", help="part of a tool name, such as WebSearch")
    parser.add_argument("--model", help="part of a model name")
    parser.add_argument("--folder", help="part of the folder the session started in")
    parser.add_argument("--since", type=day, metavar="DATE")
    parser.add_argument("--until", type=day, metavar="DATE", help="before this date")
    parser.add_argument(
        "--follow-ups",
        type=int,
        default=0,
        metavar="N",
        help="only sessions where a person wrote N or more messages after the first",
    )
    parser.add_argument("--limit", type=int, default=10)
    parser.add_argument("--chars", type=int, default=300, help="length of each excerpt")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    args.words = " ".join(
        f'"{w}"' if " " in w and '"' not in w else w for w in args.words
    )
    os.umask(0o077)
    root = Path(os.environ["FINDHOUND_HOME"])
    root.mkdir(parents=True, exist_ok=True)
    db = sqlite3.connect(root / "traces.sqlite", timeout=30)
    db.row_factory = sqlite3.Row
    db.execute("PRAGMA journal_mode=WAL")
    db.executescript(SCHEMA)
    if "last" not in {r["name"] for r in db.execute("PRAGMA table_info(runs)")}:
        with db:
            db.execute("ALTER TABLE runs ADD COLUMN last INT")
            db.execute(
                "UPDATE runs SET last=(SELECT max(id) FROM steps WHERE run=runs.id)"
            )
    if args.scan:
        if not shutil.which("zstd"):
            print("Compressed Codex sessions need zstd.", file=sys.stderr)
        return scan(db, args.source, args.workers)
    if args.show:
        show(args, outline(db, args.show, args.chars))
    else:
        show(args, list((sessions if args.sessions else search)(db, args)))


if __name__ == "__main__":
    raise SystemExit(main())
