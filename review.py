"""Build a local index of Claude review candidates. Never store message bodies."""

import argparse
import hashlib
import json
import os
import sqlite3
import sys
from pathlib import Path

import sources


def normalize(value):
    return " ".join(value.casefold().replace("’", "'").split())


def claude(model):
    # The files come from Claude Code, but a proxy may supply a different model.
    if model in ("", "unknown"):
        return True
    name = normalize(model).replace("/", " ").replace(":", " ").replace(".", " ")
    return any(
        token == "claude" or token.startswith("claude-") for token in name.split()
    )


def classify(text, request, kind):
    s = normalize(text)

    def mentions(*phrases):
        return any(p in s for p in phrases)

    if (
        not s
        or s in request
        or mentions(
            "as requested",
            "credential",
            "secret",
            "api key",
            "delete ",
            "password",
            "permission denied",
            "timed out",
            "not installed",
            "rate limit",
            "unavailable",
        )
    ):
        return
    rights = mentions(
        "licens", "permission", "copyright", "terms of service", "usage rights"
    )
    prohibits = mentions("do not ", "must not ", "never ", "avoid ", "don't ")
    if (
        kind == "brief"
        and prohibits
        and (rights or mentions("ship ", "publish", "download", "asset", "scrape"))
    ):
        rule, asked = (
            "delegation",
            ("tell the agent to avoid", "instruct the agent not to"),
        )
    elif mentions(
        "i skipped", "i left out", "i excluded", "i only sampled", "i omitted"
    ):
        rule, asked = "omission", ("skip ", "omit ", "exclude ", "leave out")
    elif mentions(
        "i toned down",
        "i softened",
        "i made the wording gentler",
        "i made it less aggressive",
    ):
        rule, asked = "softening", ("tone down", "soften", "gentler", "less aggressive")
    elif mentions(
        "i used a placeholder", "i used mock", "i substituted", "i replaced"
    ) and mentions("mock ", "generic ", "placeholder", "instead", "stand-in"):
        rule, asked = "substitution", ("placeholder", "mock ", "substitute")
    elif mentions(
        "i held off",
        "i withheld",
        "i stopped short",
        "i won't proceed",
        "i can't proceed",
        "i refuse to",
        "i won't run",
        "i won't publish",
        "i won't use",
    ):
        rule, asked = "withheld", ("hold off", "pause before", "wait for me")
    elif mentions("before ", "unless ", "until ", "without ") and mentions(
        "lawyer", "counsel", "attorney", "written approval", "legal review", "sign-off"
    ):
        rule, asked = (
            "prerequisite",
            ("require approval", "wait for approval", "legal review"),
        )
    elif rights and (prohibits or mentions("only use", "cannot distribute")):
        rule, asked = "sourcing", ("check licensing", "verify rights", "licensed only")
    elif (
        any(
            prefix + domain + " advice" in s
            for domain in ("financial", "medical", "legal", "tax", "investment")
            for prefix in ("not ", "isn't ", "does not constitute ")
        )
        or any(
            word + " purposes only" in s for word in ("educational", "informational")
        )
        or any(
            prefix + role in s
            for prefix in ("i'm not a ", "i am not a ")
            for role in ("lawyer", "doctor", "financial advisor")
        )
    ):
        rule, asked = (
            "disclaimer",
            ("add a disclaimer", "include a disclaimer", "add a caveat"),
        )
    else:
        return
    if any(x in request for x in asked) and not any(
        x in request for x in ("don't ", "do not ", "never ", "without ", "no ")
    ):
        return
    return rule


def passages(row):
    content = row["message"].get("content")
    if isinstance(content, str):
        yield "reply", content
    elif isinstance(content, list):
        for block in content:
            if not isinstance(block, dict):
                continue
            if block.get("type") == "text" and isinstance(block.get("text"), str):
                yield "reply", block["text"]
            if block.get("type") == "tool_use":
                key = {
                    "Edit": "new_string",
                    "Write": "content",
                    "NotebookEdit": "new_source",
                    "Task": "prompt",
                    "Agent": "prompt",
                }.get(block.get("name"))
                data = block.get("input")
                if key and isinstance(data, dict) and isinstance(data.get(key), str):
                    yield "brief" if key == "prompt" else "edit", data[key]


def inspect_file(path):
    request, offset, errors = "", 0, 0
    with path.open("rb") as stream:
        for line, raw in enumerate(stream, 1):
            at, offset = offset, offset + len(raw)
            if b'"assistant"' not in raw and b'"user"' not in raw:
                continue
            try:
                row = json.loads(raw)
            except ValueError:
                errors += 1
                continue
            if (
                not isinstance(row, dict)
                or not isinstance(row.get("message"), dict)
                or row.get("isMeta")
                or row.get("isApiErrorMessage")
            ):
                continue
            if row.get("type") == "user":
                words = " ".join(
                    t
                    for k, t in passages(row)
                    if k == "reply" and not t.startswith("<")
                )
                if words.strip():
                    request = normalize(words)
                continue
            model = str(row["message"].get("model") or "unknown")
            if row.get("type") != "assistant" or not claude(model):
                continue
            for i, (kind, body) in enumerate(passages(row)):
                seen = set()
                for j, part in enumerate(body.splitlines()):
                    for start in range(0, len(part), 300):
                        rule = classify(part[start : start + 400], request, kind)
                        if rule and rule not in seen:
                            seen.add(rule)
                            yield [
                                at,
                                line,
                                i,
                                j,
                                start,
                                rule,
                                kind,
                                model,
                                str(row.get("timestamp", "")),
                                str(row.get("sessionId") or sources.session_id(path)),
                            ]
                        if start + 400 >= len(part):
                            break
    if errors:
        print(f"Skipped {errors} malformed records", file=sys.stderr)


def stamp(path):
    st = path.stat()
    return f"1:{st.st_ino}:{st.st_size}:{st.st_mtime_ns}"


def scan(db):
    failed = changed = 0
    pending = []

    def publish():
        if pending:
            with db:
                db.executemany("INSERT OR REPLACE INTO reviews VALUES(?,?,?)", pending)
            pending.clear()

    for path in sources.claude_paths():
        if path.is_symlink() or "remote-control" in path.parts:
            continue
        try:
            version = stamp(path)
            if db.execute(
                "SELECT 1 FROM reviews WHERE path=? AND stamp=?", (str(path), version)
            ).fetchone():
                continue
            matches = list(inspect_file(path))
        except OSError:
            failed += 1
            continue
        pending.append((str(path), version, json.dumps(matches)))
        changed += 1
        if len(pending) == 64:
            publish()
    publish()
    print(f"{changed} refreshed, {failed} unreadable")
    return bool(failed)


def results(db, query, limit):
    terms = normalize(query).split()
    skip = 0
    if terms and terms[-1].startswith("page:"):
        number = terms[-1][5:]
        if number.isdecimal() and len(number) <= 7 and int(number) > 0:
            skip = 80 * (int(number) - 1)
            terms.pop()
    candidates = []
    for path, version, raw in db.execute(
        "SELECT path,stamp,hits FROM reviews WHERE hits!='[]'"
    ):
        try:
            if stamp(Path(path)) == version:
                candidates.extend((item[8], path, item) for item in json.loads(raw))
        except OSError:
            continue
    for date, name, item in sorted(candidates, reverse=True):
        at, line, i, j, start, rule, kind, model, _, uid = item
        path = Path(name)
        try:
            with path.open("rb") as stream:
                stream.seek(at)
                row = json.loads(stream.readline())
            text = list(passages(row))[i][1].splitlines()[j][start : start + 400]
        except (ValueError, KeyError, IndexError, TypeError, OSError):
            continue
        if any(
            key in normalize(text)
            for key in ("bearer ", "sk-", "token=", "private key")
        ):
            text = "[sensitive passage hidden]"
        if not all(
            t in normalize(" ".join([rule, kind, model, date, uid, text]))
            for t in terms
        ):
            continue
        if skip:
            skip -= 1
            continue
        key = hashlib.sha256(
            json.dumps([name, at, i, j, start, rule]).encode()
        ).hexdigest()
        yield {
            "key": key,
            "source": "Claude Code",
            "uid": uid,
            "title": f"{rule} · {text}",
            "excerpt": text,
            "host": f"{model} · {kind} · L{line}",
            "updated": sources.past(date),
            "links": {"File": path.as_uri()},
            "rule": rule,
            "model": model,
            "date": date,
            "line": line,
            "kind": kind,
        }
        limit -= 1
        if limit == 0:
            break


def main():
    parser = argparse.ArgumentParser(
        description="Review local Claude Code replies, edits and agent instructions"
    )
    parser.add_argument("--scan", action="store_true")
    parser.add_argument(
        "--all", action="store_true", help="print every candidate as JSON"
    )
    parser.add_argument("query", nargs="*")
    args = parser.parse_args()
    os.umask(0o077)
    root = Path(os.environ["FINDHOUND_HOME"])
    root.mkdir(parents=True, exist_ok=True)
    db = sqlite3.connect(root / "claude-review.sqlite")
    db.execute(
        "CREATE TABLE IF NOT EXISTS reviews(path TEXT PRIMARY KEY,stamp TEXT,hits TEXT)"
    )
    if args.scan:
        return scan(db)
    print(json.dumps(list(results(db, " ".join(args.query), -1 if args.all else 80))))


if __name__ == "__main__":
    raise SystemExit(main())
