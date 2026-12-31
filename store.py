"""The one catalog every Recall client reads.

One SQLite file per machine, in the same place whichever checkout or app asks.
Each snapshot is replaced in a single transaction, so readers see all of it or
none of it, and a failed scan leaves the last good records alone.
"""

import argparse
from contextlib import closing, contextmanager
import json
import os
from pathlib import Path
import shutil
import sqlite3
import sys
import time

CHECKOUT = Path(__file__).resolve().parent / "local"


def home():
    """Keep in step with home() in src/store.rs."""
    if os.environ.get("RECALL_HOME"):
        return Path(os.environ["RECALL_HOME"])
    if sys.platform == "darwin":
        return Path.home() / "Library/Application Support/Recall/local"
    data = os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share"
    return Path(data) / "recall"


ROOT = home()


def overrides():
    """Optional overrides.json in the store folder. See docs/reference.md."""
    try:
        data = json.loads((ROOT / "overrides.json").read_bytes())
    except FileNotFoundError:
        return {}
    except (OSError, ValueError) as err:
        print("overrides.json ignored:", type(err).__name__, file=sys.stderr)
        return {}
    return data if isinstance(data, dict) else {}


CLOUD = ("ChatGPT", "Claude Cloud", "Codex Cloud")
# Which copy of a conversation supplies the text when several snapshots have it.
RANKS = {"bucket": 0, "depth": 1, "cloud": 2, "local": 3}
SCHEMA = """
CREATE TABLE IF NOT EXISTS snapshots(
    name TEXT PRIMARY KEY, rank INTEGER NOT NULL, config TEXT,
    synced INTEGER NOT NULL DEFAULT 0, error TEXT);
CREATE TABLE IF NOT EXISTS records(
    id INTEGER PRIMARY KEY, snapshot TEXT NOT NULL, rank INTEGER NOT NULL,
    identity TEXT NOT NULL, key TEXT NOT NULL, host TEXT NOT NULL,
    source TEXT NOT NULL, uid TEXT NOT NULL, title TEXT NOT NULL,
    updated INTEGER NOT NULL, links TEXT NOT NULL, tags TEXT NOT NULL,
    origin TEXT, version INTEGER, text TEXT NOT NULL,
    UNIQUE(snapshot, identity));
CREATE INDEX IF NOT EXISTS by_identity ON records(identity);
CREATE INDEX IF NOT EXISTS by_updated ON records(updated);
CREATE TABLE IF NOT EXISTS skipped(
    snapshot TEXT, origin TEXT, version INTEGER, PRIMARY KEY(snapshot, origin));
CREATE TABLE IF NOT EXISTS embeddings(id TEXT PRIMARY KEY, mtime INTEGER, vec BLOB);
CREATE TABLE IF NOT EXISTS imported(path TEXT PRIMARY KEY, stamp TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS state(only INTEGER PRIMARY KEY CHECK(only=1), generation INTEGER);
INSERT OR IGNORE INTO state VALUES (1, 0);
-- One row per conversation. The newest copy wins. When a preferred copy is older,
-- its text is kept too, because it can hold messages the newer excerpt dropped.
-- Tags carry over from the newest tagged copy when the winner has none.
CREATE VIEW IF NOT EXISTS catalog AS
WITH copies AS (
    SELECT id,
        row_number() OVER (same ORDER BY updated DESC, rank, snapshot, id) AS place,
        first_value(id) OVER (same ORDER BY rank, snapshot, id) AS preferred,
        first_value(tags) OVER (same ORDER BY tags = '{}', updated DESC, rank, id) AS tags
    FROM records WHERE identity IN
        (SELECT identity FROM records GROUP BY identity HAVING count(*) > 1)
    WINDOW same AS (PARTITION BY identity))
SELECT r.id, r.rank, r.snapshot, r.key, r.host, r.source, r.uid, r.title, r.updated,
    r.links, CASE WHEN c.id IS NULL THEN r.tags ELSE json_patch(c.tags, r.tags) END AS tags,
    CASE WHEN p.id IS NULL OR p.id = r.id OR p.text = r.text THEN r.text
        ELSE r.text || ' ' || p.text END AS text
FROM records r LEFT JOIN copies c ON c.id = r.id LEFT JOIN records p ON p.id = c.preferred
WHERE c.id IS NULL OR c.place = 1;
"""


def safe(value):
    """Broken Unicode from a truncated log would otherwise stop the whole scan."""
    if isinstance(value, str):
        return value.encode("utf-8", "replace").decode()
    return value


def identity(row):
    if row["source"] in CLOUD:
        return safe(row["source"] + ":" + row["uid"])
    return safe(":".join((row["host"], row["source"], row["uid"])))


def connect():
    ROOT.mkdir(parents=True, exist_ok=True, mode=0o700)
    path = ROOT / "recall.sqlite"
    if not path.exists():
        os.close(os.open(path, os.O_CREAT | os.O_RDWR, 0o600))
    db = sqlite3.connect(path, timeout=30, isolation_level=None)
    db.execute("PRAGMA journal_mode=WAL")
    if not db.execute("SELECT 1 FROM sqlite_master WHERE name='catalog'").fetchone():
        db.executescript("BEGIN IMMEDIATE;" + SCHEMA + "COMMIT;")
    # Stores from before this index existed. newest() in src/store.rs needs it.
    db.execute("CREATE INDEX IF NOT EXISTS by_updated ON records(updated)")
    try:
        adopt(db)
    except BaseException:
        db.close()
        raise
    return db


@contextmanager
def opened():
    with closing(connect()) as db:
        yield db


@contextmanager
def change(db):
    """Commit a catalog change and tell open clients to reload."""
    db.execute("BEGIN IMMEDIATE")
    try:
        yield
        db.execute("UPDATE state SET generation = generation + 1")
        db.execute("COMMIT")
    except BaseException:
        db.execute("ROLLBACK")
        raise


def insert(db, snapshot, row):
    """Add or update one record. Unchanged records are not rewritten."""
    db.execute(
        """INSERT INTO records(snapshot,rank,identity,key,host,source,uid,
            title,updated,links,tags,origin,version,text)
            VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)
            ON CONFLICT(snapshot,identity) DO UPDATE SET (key,title,updated,links,tags,
                origin,version,text) = (excluded.key,excluded.title,excluded.updated,
                excluded.links,excluded.tags,excluded.origin,excluded.version,excluded.text)
            WHERE (key,title,updated,links,tags,origin,version,text) IS NOT
                (excluded.key,excluded.title,excluded.updated,excluded.links,excluded.tags,
                excluded.origin,excluded.version,excluded.text)""",
        tuple(
            safe(v)
            for v in (
                snapshot,
                RANKS.get(snapshot.split(":")[0], 4),
                identity(row),
                row["key"],
                row["host"],
                row["source"],
                row["uid"],
                row["title"],
                row["updated"],
                json.dumps(row.get("links") or {}),
                json.dumps(row.get("tags") or {}),
                row.get("origin"),
                row.get("version"),
                row.get("text") or "",
            )
        ),
    )


def note(db, snapshot, config=None, error=None, synced=None):
    db.execute(
        """INSERT INTO snapshots VALUES (?,?,?,?,?) ON CONFLICT(name) DO UPDATE SET
            config=coalesce(excluded.config,config), error=excluded.error,
            synced=CASE WHEN excluded.error IS NULL THEN excluded.synced ELSE synced END""",
        (
            snapshot,
            RANKS.get(snapshot.split(":")[0], 4),
            json.dumps(config) if config else None,
            0 if error else int(synced or time.time()),
            error,
        ),
    )


def replace(db, snapshot, rows, config=None, retain=(), synced=None):
    """Publish a complete scan. Call inside change()."""
    kept, seen = set(retain), set()
    folders = tuple(k for k in kept if k.endswith("/"))
    for row in rows:
        if identity(row) not in seen:
            seen.add(identity(row))
            insert(db, snapshot, row)
    old = db.execute(
        "SELECT id, uid, identity FROM records WHERE snapshot=?", (snapshot,)
    ).fetchall()
    db.executemany(
        "DELETE FROM records WHERE id=?",
        [
            (rid,)
            for rid, uid, ident in old
            if ident not in seen and uid not in kept and not uid.startswith(folders)
        ],
    )
    note(db, snapshot, config, synced=synced)


def remove(db, snapshot):
    """Forget a snapshot, including the pre-SQLite file it was imported from."""
    found = db.execute("DELETE FROM snapshots WHERE name=?", (snapshot,)).rowcount
    db.execute("DELETE FROM records WHERE snapshot=?", (snapshot,))
    db.execute("DELETE FROM skipped WHERE snapshot=?", (snapshot,))
    for folder in {ROOT, CHECKOUT}:
        for path in old_files(folder):
            if old_name(path) == snapshot:
                path.unlink()
    return found


def rows(db, snapshot):
    for r in db.execute(
        """SELECT key,host,source,uid,title,updated,links,tags,origin,version,text
            FROM records WHERE snapshot=? ORDER BY id""",
        (snapshot,),
    ):
        yield unpack(r[:8] + r[10:], origin=r[8], version=r[9])


def unpack(r, **extra):
    names = (
        "key",
        "host",
        "source",
        "uid",
        "title",
        "updated",
        "links",
        "tags",
        "text",
    )
    row = dict(zip(names, r), **extra)
    row["links"], row["tags"] = json.loads(row["links"]), json.loads(row["tags"])
    return row


def catalog(db):
    for r in db.execute(
        "SELECT key,host,source,uid,title,updated,links,tags,text FROM catalog ORDER BY rank,snapshot,id"
    ):
        yield unpack(r)


# A scan is a stream of records split by {"begin": part} and {"end": part}.
# {"failed": uid} and {"missing": folder} ask for previous copies to stay.
def ingest(db, name, lines):
    parts, part, bad = {}, None, []
    for line in lines:
        if not line.strip():
            continue
        try:
            row = json.loads(line)
        except ValueError:
            break  # An interrupted transfer. Its unfinished part is kept below.
        if "begin" in row:
            part = row["begin"]
            parts[part] = [[], [], False]
        elif "end" in row:
            parts[row["end"]][2] = True
            part = None
        elif "failed" in row:
            parts[part][1].append(row["failed"])
        elif "missing" in row:
            parts[part][1].append(row["missing"].rstrip("/") + "/")
        else:
            parts[part][0].append(row)
    if not parts:
        raise ValueError("No scan received")
    with change(db):
        for part, (found, failed, complete) in parts.items():
            snapshot = name + ":" + part
            had = db.execute(
                "SELECT count(*) FROM records WHERE snapshot=?", (snapshot,)
            ).fetchone()[0]
            if complete and (found or not had):
                replace(db, snapshot, found, retain=failed)
                if failed:
                    print(
                        snapshot,
                        len(failed),
                        "unreadable, old copies kept",
                        file=sys.stderr,
                    )
            else:
                why = "came back empty" if complete else "did not finish"
                note(db, snapshot, error="Last scan " + why)
                # A first scan that stops early is still better than nothing.
                if not had:
                    for row in found:
                        insert(db, snapshot, row)
                bad.append(snapshot)
                print(snapshot, why + ", kept", had or len(found), file=sys.stderr)
    return bad


# Import of the per-checkout files used before December 31, 2026.
def old_files(folder):
    if not folder.is_dir():
        return []
    return sorted(
        p
        for p in folder.iterdir()
        if p.is_file()
        and not p.name.startswith(".")
        and (p.name == "rows" or p.suffix in (".rows", ".bucket"))
    )


def old_name(path):
    stem = path.stem
    if path.name == "rows":
        return "local"
    if path.suffix == ".bucket":
        return "bucket:" + stem
    if stem == "index":
        return "athena"
    for prefix in ("depth", "assisted", "peer"):
        if stem.startswith(prefix + "-"):
            return prefix + ":" + stem[len(prefix) + 1 :]
    return {"cloud": "cloud:Rows", "relay": "relay:Rows", "import": "import:Rows"}.get(
        stem, "file:" + stem
    )


def old_part(name, row):
    """Match a pre-SQLite record to the collector that will refresh it."""
    if name not in ("local", "athena") and not name.startswith("peer:"):
        return name
    source, links = row["source"], row["links"]
    if source == "Codex Cloud" or (source == "Claude Cloud" and "Original" in links):
        part = "Cloud"
    elif source in CLOUD or (
        source == "Claude Code" and links.get("File", "").endswith(".md")
    ):
        part = "Exports"
    else:
        part = source
    return name + ":" + part


def adopt(db):
    """Import each old file once, or again if an old build rewrites it."""
    pending = []
    for folder in sorted({ROOT.resolve(), CHECKOUT.resolve()}):
        for path in old_files(folder):
            info = path.stat()
            stamp = f"{info.st_size}:{info.st_mtime_ns}"
            seen = db.execute(
                "SELECT 1 FROM imported WHERE path=? AND stamp=?", (str(path), stamp)
            ).fetchone()
            if not seen:
                pending.append((path, stamp, int(info.st_mtime)))
    if pending:
        with change(db):
            for path, stamp, when in pending:
                adopt_file(db, path, when)
                db.execute(
                    "INSERT OR REPLACE INTO imported VALUES (?,?)", (str(path), stamp)
                )
    for name in ("approved", "pairs", "preferences.json"):
        if (CHECKOUT / name).is_file() and not (ROOT / name).exists():
            shutil.copy2(CHECKOUT / name, ROOT / name)
    old = [p for p in {ROOT, CHECKOUT} if (p / "vectors.sqlite").is_file()]
    if old and not db.execute("SELECT 1 FROM embeddings").fetchone():
        for folder in old:
            uri = (folder / "vectors.sqlite").as_uri() + "?mode=ro"
            with closing(sqlite3.connect(uri, uri=True)) as source:
                if source.execute(
                    "SELECT 1 FROM sqlite_master WHERE name='embeddings'"
                ).fetchone():
                    db.execute("BEGIN IMMEDIATE")
                    db.executemany(
                        "INSERT OR IGNORE INTO embeddings VALUES (?,?,?)",
                        source.execute("SELECT id,mtime,vec FROM embeddings"),
                    )
                    db.execute("COMMIT")


def adopt_file(db, path, when):
    name, count, touched = old_name(path), 0, set()
    with path.open() as f:
        config = json.loads(next(f)) if path.suffix == ".bucket" else None
        for line in f:
            row = json.loads(line)
            snapshot = old_part(name, row)
            touched.add(snapshot)
            count += 1
            # Two checkouts can hold the same thread. Keep the newer copy.
            if not db.execute(
                "SELECT 1 FROM records WHERE snapshot=? AND identity=? AND updated>=?",
                (snapshot, identity(row), row["updated"]),
            ).fetchone():
                insert(db, snapshot, row)
    for snapshot in touched or {name}:
        if not db.execute(
            "SELECT 1 FROM snapshots WHERE name=? AND synced>=?", (snapshot, when)
        ).fetchone():
            note(db, snapshot, config, synced=when)
    print("Imported", count, "records from", path, file=sys.stderr)


def status(db):
    generation = db.execute("SELECT generation FROM state").fetchone()[0]
    total = db.execute("SELECT count(*) FROM catalog").fetchone()[0]
    print(ROOT / "recall.sqlite")
    print("version", generation, "·", total, "searchable records")
    for name, synced, error, count in db.execute(
        """SELECT name, synced, error,
            (SELECT count(*) FROM records WHERE snapshot=name)
            FROM snapshots ORDER BY rank, name"""
    ):
        when = (
            time.strftime("%Y-%m-%d %H:%M", time.localtime(synced))
            if synced
            else "never"
        )
        print(f"{count:>8}  {when}  {name}" + (f"  ({error})" if error else ""))


def peers(db):
    """Computers copied from before, with the flag that repeats the same copy."""
    parts = {}
    for (name,) in db.execute("SELECT name FROM snapshots WHERE name LIKE 'peer:%'"):
        _, host, part = (name + "::").split(":")[:3]
        parts.setdefault(host, set()).add(part)
    for host, found in sorted(parts.items()):
        print(host, *(["--files"] if found <= {"Files", "Sites"} else []))


def main():
    parser = argparse.ArgumentParser(prog="recall store")
    parser.add_argument(
        "action",
        nargs="?",
        default="status",
        choices=["status", "ingest", "prepare", "peers"],
    )
    parser.add_argument("name", nargs="?")
    a = parser.parse_args()
    os.umask(0o077)
    with opened() as db:
        if a.action == "status":
            status(db)
        elif a.action == "peers":
            peers(db)
        elif a.action == "ingest":
            if not a.name:
                parser.error("Name the scan")
            if ingest(db, a.name, sys.stdin):
                sys.exit(3)


if __name__ == "__main__":
    main()
