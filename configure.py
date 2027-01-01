"""One private snapshot per named source, replaced whole in the shared store."""

import argparse
from contextlib import redirect_stdout
import hashlib
import json
import io
import os
from pathlib import Path
import re
import subprocess
import sys
import zipfile

import locate
import sources as s
import store

KINDS = ("trace", "r2", "chatgpt", "claude", "codex", "claude-code", "files")
FAILURES = (
    OSError,
    ValueError,
    TypeError,
    KeyError,
    AttributeError,
    IndexError,
    zipfile.BadZipFile,
)


def conversations(path):
    if path.suffix.lower() == ".zip":
        with zipfile.ZipFile(path) as archive:
            for member in archive.infolist():
                if re.fullmatch(
                    r"conversations[-_0-9]*\.json", Path(member.filename).name
                ):
                    with archive.open(member) as f:
                        yield from locate.items(json.load(f))
    else:
        yield from locate.items(json.loads(path.read_bytes()))


def export(chat, kind, path):
    parts = []
    tags = None
    if kind == "claude":
        source, uid = "Claude Cloud", chat["uuid"]
        title, updated = chat.get("name"), chat.get("updated_at")
        for msg in chat["chat_messages"]:
            if msg.get("sender") in ("human", "assistant"):
                parts.append(
                    msg.get("text")
                    or " ".join(
                        c["text"]
                        for c in msg.get("content", [])
                        if c.get("type") == "text"
                    )
                )
    else:
        source, uid = "ChatGPT", chat.get("conversation_id") or chat["id"]
        title, updated = chat.get("title"), chat.get("update_time")
        tags = s.chatgpt_tags(chat)
        for node in chat["mapping"].values():
            msg = node.get("message") or {}
            if msg.get("author", {}).get("role") in ("user", "assistant"):
                parts.extend(
                    v for v in msg["content"].get("parts", []) if isinstance(v, str)
                )
    s.emit(source, uid, title, updated, " ".join(reversed(parts)), path, tags=tags)


PARTS = {
    "codex": "Codex",
    "claude-code": "Claude Code",
    "t3": "T3",
    "antigravity": "Antigravity",
}


def snapshots(kind):
    """The scans of one app on this computer."""
    found = ["depth:" + kind]
    return [*found, "local:" + PARTS[kind]] if kind in PARTS else found


def solved(kind):
    """Someone chose the folder, so stop asking. The next scan speaks up if it failed."""
    with store.opened() as db, store.change(db):
        for name in snapshots(kind):
            db.execute("UPDATE snapshots SET error=NULL WHERE name=?", (name,))


def rescan(kind):
    """Read one app again, without waiting for the next refresh."""
    here = Path(__file__).resolve().parent
    if kind in PARTS:
        scan = subprocess.run(
            [sys.executable, str(here / "sources.py"), "--only", PARTS[kind]],
            stdout=subprocess.PIPE,
        )
        with store.opened() as db:
            store.ingest(db, "local", scan.stdout.decode().splitlines())
    with store.opened() as db:
        known = db.execute(
            "SELECT 1 FROM snapshots WHERE name=?", ("depth:" + kind,)
        ).fetchone()
    if known or kind not in PARTS:
        run = [sys.executable, str(here / "background.py"), "run", kind]
        subprocess.run([*run, "--batch", "50"])


def wrangler(config, *args):
    cached = (
        Path.home() / ".npm/_npx/32026684e21afda6/node_modules/wrangler/bin/wrangler.js"
    )
    cmd = ["node", str(cached)] if cached.exists() else ["wrangler"]
    try:
        return subprocess.run(
            [*cmd, *args, "--remote", "--config", config],
            check=True,
            env={**os.environ, "WRANGLER_HIDE_BANNER": "true"},
            capture_output=True,
            timeout=60,
        ).stdout
    except (subprocess.SubprocessError, OSError):
        raise ValueError(
            "Wrangler read failed. Check login and bucket settings."
        ) from None


def remote(c):
    sql = (
        "SELECT object_key FROM trace_batches GROUP BY object_key "
        "ORDER BY max(end_time_unix_nano) DESC LIMIT " + str(c["limit"])
    )
    result = json.loads(
        wrangler(c["path"], "d1", "execute", c["database"], "--command", sql, "--json")
    )
    for row in result[0]["results"]:
        key = row["object_key"]
        yield json.loads(
            wrangler(
                c["path"], "r2", "object", "get", c["bucket"] + "/" + key, "--pipe"
            )
        )


def field(row, key):
    for part in key.split("."):
        if not isinstance(row, dict):
            return ""
        row = row.get(part)
    return s.clean(row) if isinstance(row, (str, float, int)) else ""


def traces(data, c, path=None):
    label = "Trace · " + c["name"]
    for row in data if isinstance(data, list) else [data]:
        if "resourceSpans" in row:
            for resource in row["resourceSpans"]:
                for scope in resource.get("scopeSpans", []):
                    for span in scope.get("spans", []):
                        text = " ".join(
                            field(a, "value.stringValue")
                            for a in span.get("attributes", [])
                            if a["key"] in c["attribute"]
                        )
                        uid = span["traceId"] + "/" + span["spanId"]
                        s.emit(
                            label,
                            uid,
                            span["name"],
                            int(span["startTimeUnixNano"]) // 10**9,
                            text,
                            path,
                        )
            continue
        title = field(row, c["title"])
        body = " ".join(field(row, k) for k in c["text"]).strip()
        if not (title or body):
            continue
        when = field(row, c["time"])
        event = hashlib.sha256(json.dumps([title, body, when]).encode()).hexdigest()[
            :16
        ]
        uid = field(row, c["id"]) + "/" + event
        s.emit(label, uid, title or body, when, body, path)


def collect(c):
    kind, root = c["kind"], Path(c["path"])
    if kind == "r2":
        for data in remote(c):
            traces(data, c)
        return
    if kind == "files":
        if not root.is_dir():
            raise ValueError("Expected a directory")
        s.files([root])
        return
    paths = sorted(root.rglob("*")) if root.is_dir() else [root]
    for p in paths:
        if not p.is_file() or p.is_symlink() or s.private(p):
            continue
        if kind in ("codex", "claude-code"):
            if p.name.endswith((".jsonl", ".jsonl.zst")):
                s.transcript(p, "Codex" if kind == "codex" else "Claude Code")
        elif kind == "trace":
            if p.suffix in (".jsonl", ".ndjson"):
                with p.open() as f:
                    for line in f:
                        if line.strip():
                            traces(json.loads(line), c, p)
            elif p.suffix == ".json":
                traces(json.loads(p.read_bytes()), c, p)
        elif p == root or re.fullmatch(r"conversations[-_0-9]*\.json", p.name):
            for chat in conversations(p):
                export(chat, kind, p)


def snapshot(c):
    s.seen.clear()
    s.configured = True
    out = io.StringIO()
    with redirect_stdout(out):
        collect(c)
    if not s.seen:
        raise ValueError("No matching records. Check format, path and field names.")
    with store.opened() as db, store.change(db):
        store.replace(
            db, "bucket:" + c["name"], map(json.loads, out.getvalue().splitlines()), c
        )
    print(c["name"], len(s.seen), "records")


def name(value):
    if not re.fullmatch("[a-zA-Z0-9][a-zA-Z0-9_-]{0,62}", value):
        raise argparse.ArgumentTypeError("Use letters, digits, _ or -")
    return value


def main():
    if sys.argv[1:2] == ["background"]:
        import background

        return background.main(sys.argv[2:])
    if sys.argv[1:2] == ["assist"]:
        import assist

        return assist.main(sys.argv[2:])
    if sys.argv[1:2] == ["locate"]:
        parser = argparse.ArgumentParser(prog="findhound config locate")
        parser.add_argument("app", choices=sorted(locate.NAMES))
        parser.add_argument("folder", help="Where that app keeps its data")
        a = parser.parse_args(sys.argv[2:])
        try:
            print("Findhound will read", locate.locate(a.app, a.folder))
        except (OSError, ValueError) as err:
            raise SystemExit(str(err)) from None
        solved(a.app)
        rescan(a.app)
        return
    if sys.argv[1:2] == ["rescan"]:  # After settings.py saved a folder.
        rescan(sys.argv[2])
        return
    parser = argparse.ArgumentParser(
        prog="findhound config",
        epilog="Also available: background --help, assist --help, locate --help",
    )
    sub = parser.add_subparsers(dest="action", required=True)
    add = sub.add_parser("add", help="Index or replace a named source")
    add.add_argument("kind", choices=KINDS)
    add.add_argument("name", type=name)
    add.add_argument(
        "path", type=lambda x: str(Path(x).expanduser().resolve(strict=True))
    )
    for key in ("title", "id", "time"):
        add.add_argument("--" + key, default="updated" if key == "time" else key)
    add.add_argument(
        "--text", action="append", help="Repeat for multiple nested fields"
    )
    add.add_argument(
        "--attribute", action="append", default=[], help="OTLP span string attribute"
    )
    add.add_argument("--database", type=name)
    add.add_argument("--bucket", type=name)
    add.add_argument("--limit", type=int, default=5)
    sub.add_parser("list")
    sub.add_parser("remove").add_argument("name", type=name)
    sub.add_parser("sync").add_argument("name", type=name, nargs="?")
    c = vars(parser.parse_args())
    action = c.pop("action")
    target = c.get("name")
    if action == "add":
        if c["kind"] == "r2" and not (
            c["database"] and c["bucket"] and 1 <= c["limit"] <= 100
        ):
            parser.error(
                "r2 requires --database, --bucket and --limit between 1 and 100"
            )
        c["text"] = c["text"] or ["text"]
        snapshot(c)
    elif action == "remove":
        with store.opened() as db, store.change(db):
            if not store.remove(db, "bucket:" + target):
                raise ValueError("No source with that name")
    else:
        with store.opened() as db:
            saved = [
                json.loads(row[0])
                for row in db.execute(
                    "SELECT config FROM snapshots WHERE name LIKE 'bucket:%' AND config IS NOT NULL ORDER BY name"
                )
            ]
        chosen = [cfg for cfg in saved if target in (None, cfg["name"])]
        if target and not chosen:
            raise ValueError("No source with that name")
        failed = []
        for cfg in chosen:
            if action == "list":
                print(json.dumps(cfg))
            elif target or cfg["kind"] != "r2":
                try:
                    snapshot(cfg)
                except FAILURES:
                    # One bad source must not stop the ones after it.
                    failed.append(cfg["name"])
        if failed:
            raise ValueError("Not updated: " + ", ".join(failed))


if __name__ == "__main__":
    try:
        main()
    except FAILURES as e:
        raise SystemExit(
            f"Source unchanged ({e if str(e).startswith('Not updated') else type(e).__name__}). Check path, format, fields or Wrangler login."
        ) from None
