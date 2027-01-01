"""Show the part of a conversation that a search found.

Reads {"doc": a result, "terms": the words searched for} and prints JSON:

    messages    what to show, oldest first. Each has who, text, line, when and hit, or
                skipped, which counts the messages left out at that place
    best        the message the search was most likely about, as an index
    hits        how many messages have the words
    note        what is worth knowing, such as why only an excerpt is shown

The store keeps an excerpt of what the user wrote. This reads the original, so that
answers are found too. It only reads, and nothing leaves this computer.
"""

from contextlib import closing
import json
import os
from pathlib import Path
import re
import sqlite3
import sys
import time
from urllib.parse import unquote, urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import locate
import sources

SECONDS = 4  # A longer file is shown as far as it was read.
MOST = 40  # Messages with the words, before the weaker ones are left out.
LONG, SHORT = 1600, 500  # Characters of a message with the words, and of one beside it.
TAIL = 6  # Messages to show when nothing was searched for.
WRITING = {".md", ".markdown", ".txt", ".rst", ".org"}
GONE = "The conversation itself can't be read here, so this is the excerpt Findhound saved."


class Slow(Exception):
    """Reading took too long. What was read so far still counts."""


def claude(path, doc):
    with path.open("rb") as stream:
        for number, line in enumerate(stream, 1):
            said = b'"assistant"' in line and b'"text"' in line
            if not said and b'"user"' not in line and b'"queued_command"' not in line:
                yield None
                continue
            try:
                entry = json.loads(line)
                when = sources.past(entry.get("timestamp"))
                if entry.get("type") == "assistant":
                    parts = entry["message"]["content"]
                    parts = [p["text"] for p in parts if p.get("type") == "text"]
                    yield "assistant", "\n\n".join(parts), number, when
                    continue
                text = sources.message(entry, "Claude Code", dict(linked=[], cwd=""))
            except (ValueError, TypeError, AttributeError, KeyError):
                continue
            if text and not text.startswith("<"):
                who = "user" if sources.by_user(entry, text) else "other"
                yield who, text, number, when


def codex_index(uid, path):
    """Codex's own message index, which has both sides of the conversation."""
    home = locate.codex_home(Path.home())
    found = [
        p for f in locate.codex_folders(home) for p in f.glob("thread_history_*.sqlite")
    ]
    version = sources.session_id(path) if path else uid
    for option in sorted(found, key=locate.number, reverse=True):
        with closing(locate.connect(option)) as db:
            has = locate.columns(db, "thread_items")
            if not {"thread_id", "item_type", "item_json"} <= has:
                continue
            when = "created_at_ms" if "created_at_ms" in has else "0"
            for key in dict.fromkeys((version, uid)):
                rows = db.execute(
                    f"""SELECT item_type,item_json,{when} FROM thread_items
                        WHERE thread_id=? AND item_type IN ('userMessage','agentMessage')
                        ORDER BY rollout_ordinal""",
                    (key,),
                ).fetchall()
                if not any(kind == "userMessage" for kind, *_ in rows):
                    continue
                for kind, raw, at in rows:
                    try:
                        item = json.loads(raw)
                        text = locate.text(item.get("content")) or locate.text(item)
                    except (ValueError, TypeError, AttributeError):
                        continue
                    who = "user" if kind == "userMessage" else "assistant"
                    if text and not text.startswith(("<", "# AGENTS.md")):
                        yield who, text, 0, sources.past(at)
                return


def codex_file(path, doc):
    with path.open("rb") as stream:
        for number, line in enumerate(stream, 1):
            if b"essage" not in line:
                yield None
                continue
            try:
                entry = json.loads(line)
                body = entry["payload"]
                item = body.get("item") if body.get("type") == "item_completed" else {}
                kind = (item.get("type") or body.get("type") or "").lower()
                text = locate.text(item.get("content") or item or body.get("message"))
            except (ValueError, TypeError, AttributeError, KeyError):
                continue
            kind = kind.replace("_", "")
            if kind in ("usermessage", "agentmessage") and text:
                if not text.startswith(("<", "# AGENTS.md")):
                    who = "user" if kind == "usermessage" else "assistant"
                    yield who, text, number, sources.past(entry.get("timestamp"))


def codex(path, doc):
    found = []
    try:
        found = list(codex_index(doc["uid"], path))
    except (OSError, sqlite3.Error):
        pass  # The session file holds the same messages.
    if found or not path or path.suffix == ".zst":
        yield from found
    else:
        yield from codex_file(path, doc)


def first(kind, uid, queries):
    """Rows of role, text and time from the first database that has the chat."""
    for path in locate.databases(kind, Path.home()):
        with closing(locate.connect(path)) as db:
            for table, sql in queries:
                if not locate.columns(db, table):
                    continue
                try:
                    rows = db.execute(sql, (uid,)).fetchall()
                except sqlite3.Error:
                    continue
                if rows:
                    for role, text, when in rows:
                        if text:
                            who = role if role in ("user", "assistant") else "other"
                            yield who, text, 0, sources.past(when)
                    return


def t3(path, doc):
    v2 = sources.T3_V2 + "messages"
    yield from first(
        "t3",
        doc["uid"],
        [
            (
                v2,
                f"""SELECT role,json_extract(payload_json,'$.text'),created_at FROM {v2}
                    WHERE thread_id=? AND json_valid(payload_json) ORDER BY created_at""",
            ),
            (
                "projection_thread_messages",
                """SELECT role,text,created_at FROM projection_thread_messages
                    WHERE thread_id=? ORDER BY created_at""",
            ),
        ],
    )


def opencode(path, doc):
    yield from first(
        "opencode",
        doc["uid"],
        [
            (
                "session_message",
                """SELECT type,json_extract(data,'$.text'),0 FROM session_message
                    WHERE session_id=? AND json_valid(data) ORDER BY seq""",
            ),
            (
                "part",
                """SELECT json_extract(m.data,'$.role'),json_extract(p.data,'$.text'),
                    p.time_created FROM part p JOIN message m ON m.id=p.message_id
                    WHERE p.session_id=? AND json_valid(p.data) AND json_valid(m.data)
                    AND json_extract(p.data,'$.type')='text' ORDER BY p.time_created""",
            ),
        ],
    )


def writing(path, doc):
    """Paragraphs of a document."""
    part, start = [], 1
    with path.open(errors="replace") as stream:
        for number, line in enumerate(stream, 1):
            if line.strip():
                start = start if part else number
                part.append(line.rstrip())
            elif part:
                yield "", "\n".join(part), start, 0
                part = []
    if part:
        yield "", "\n".join(part), start, 0


READERS = {"Claude Code": claude, "Codex": codex, "T3": t3, "OpenCode": opencode}


def local(doc):
    """The file of a result, when it is on this computer."""
    link = urlsplit(str((doc.get("links") or {}).get("File") or ""))
    if link.scheme != "file" or doc.get("away"):
        return None
    path = Path(unquote(link.path))
    return path if path.is_file() else None


def read(doc):
    """Every message, and whether all of them could be read in time."""
    path, source = local(doc), doc.get("source")
    reader = READERS.get(source)
    if doc.get("away"):
        reader = None
    elif path and path.suffix.lower() in WRITING:
        reader = writing
    elif reader is claude and not path:
        reader = None
    found, end = [], time.monotonic() + SECONDS
    if doc.get("messages"):  # Sample data.
        return [(m["who"], m["text"], 0, 0) for m in doc["messages"]], True
    if not reader:
        return found, True
    for n, item in enumerate(reader(path, doc)):
        if item and item[1].strip():
            found.append(item)
        if n % 100 == 0 and time.monotonic() > end:
            return found, False
    return found, True


# Which messages to show ------------------------------------------------------------


def pattern(terms):
    """Words that start with a search word, as src/preview.rs marks them."""
    parts = []
    for term in sorted(set(terms), key=len, reverse=True):
        whole = len(term) <= 2 and len(terms) > 1
        parts.append(f"({re.escape(term)})" + (r"(?![^\W_])" if whole else ""))
    return (
        re.compile(r"(?<![^\W_])(?:" + "|".join(parts) + ")", re.I) if parts else None
    )


def found_in(text, words):
    """(different words, most of them close together, where that is)"""
    places = [(m.start(), m.lastindex) for m in words.finditer(text)] if words else []
    best, at = 0, 0
    for i, (start, _) in enumerate(places):
        near = {which for where, which in places[i : i + 20] if where <= start + 60}
        if len(near) > best:
            best, at = len(near), start
    return len({which for _, which in places}), best, at


def clip(text, limit, at=0):
    """Part of a long message, from a little before the place that matters."""
    text = text.strip()
    if len(text) <= limit:
        return text
    start = max(0, min(at - limit // 4, len(text) - limit))
    if start:  # From a new line or word.
        line = text.find("\n", start, at)
        space = text.find(" ", start, at)
        start = (line if line >= 0 else space if space >= 0 else start - 1) + 1
    end = min(len(text), start + limit)
    if end < len(text):
        end = max(text.rfind(" ", start, end), start + limit // 2)
    return (
        ("… " if start else "")
        + text[start:end].strip()
        + (" …" if end < len(text) else "")
    )


def choose(messages, terms, line=0):
    """Pick the messages with the words, and the ones right before and after each."""
    words = pattern(terms)
    scores = [found_in(m[1], words) for m in messages]
    if line:  # A review result names the line.
        near = [abs(m[2] - line) for m in messages]
        hits = [near.index(min(near))] if near else []
        best = hits[0] if hits else 0
    else:
        most = max((s[0] for s in scores), default=0)
        hits = [i for i, s in enumerate(scores) if most and s[0] == most]
        best = max(hits, key=lambda i: (scores[i][1], i), default=len(messages) - 1)
        if len(hits) > MOST:
            hits = sorted(sorted(hits, key=lambda i: (scores[i][1], i))[-MOST:])
    shown = {i + step for i in hits for step in (-1, 0, 1)}
    if not hits:
        last = len(messages)
        shown = set(range(TAIL) if terms else range(last - TAIL, last))
        best = 0 if terms else last - 1
    shown = sorted(i for i in shown if 0 <= i < len(messages))
    out, before = [], -1
    for i in [*shown, len(messages)]:
        if i - before > 1:
            out.append({"skipped": i - before - 1})
        if i < len(messages):
            who, text, number, when = messages[i]
            hit = i in hits
            part = clip(text, LONG if hit or not hits else SHORT, scores[i][2])
            if i == best:
                best_at = len(out)
            out.append(dict(who=who, text=part, line=number, when=when, hit=hit))
        before = i
    return out, best_at if shown else 0, len(hits)


def review(doc, messages):
    """A review result can be about an edit, which is not one of the messages."""
    path, line = local(doc), doc.get("line")
    if "hidden]" in str(doc.get("excerpt")):
        return []
    if path and line and not any(m[2] == line for m in messages):
        import review as rules

        with path.open("rb") as stream:
            for number, raw in enumerate(stream, 1):
                if number == line:
                    parts = [t for _, t in rules.passages(json.loads(raw))]
                    parts = [t for t in parts if doc["excerpt"][:80] in t] or parts
                    when = sources.past(doc.get("date"))
                    messages = [*messages, ("assistant", parts[0], line, when)]
                    break
    return sorted(messages, key=lambda m: m[2])


def main(data):
    doc, terms = data["doc"], [t.lower() for t in data.get("terms") or []]
    note, line = "", 0
    try:
        messages, whole = read(doc)
        if doc.get("rule"):
            line = doc.get("line") or 0
            messages = review(doc, messages)
            if not messages:
                return dict(
                    messages=[],
                    best=0,
                    hits=0,
                    note="This passage looks like a password or key, so it stays hidden.",
                )
    except (*locate.FAILURES, IndexError, KeyError) as err:
        print("preview:", type(err).__name__, file=sys.stderr)
        messages, whole = [], True
    if not messages and str(doc.get("text") or "").strip():
        messages = [("user" if doc.get("source") != "Files" else "", doc["text"], 0, 0)]
        note = "" if doc.get("source") == "Files" else GONE
    shown, best, hits = choose(messages, terms, line)
    if terms and messages and not hits:
        note = note or "The words are in the title, folder or tags, so this is how it starts."
    if not whole:
        note = "This conversation is very long. Only its first part was searched here."
    return dict(messages=shown, best=best, hits=hits, note=note)


if __name__ == "__main__":
    os.umask(0o077)
    print(json.dumps(main(json.load(sys.stdin))))
