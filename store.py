"""The one catalog every Findhound client reads.

One SQLite file per machine, in the same place whichever checkout or app asks.
Each snapshot is replaced in a single transaction, so readers see all of it or
none of it, and a failed scan leaves the last good records alone.
"""

import argparse
from contextlib import closing, contextmanager
from datetime import date
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import sys
import time

CHECKOUT = Path(__file__).resolve().parent / "local"


def packaged():
    """Whether this runs inside the app, and not from a checkout."""
    return Path(__file__).resolve().parents[1].name == "Resources"


def home():
    """Keep in step with home() in src/store.rs."""
    # A schedule from before the new name still passes the second one.
    for key in ("FINDHOUND_HOME", "RECALL_HOME"):
        if os.environ.get(key):
            return Path(os.environ[key])
    if sys.platform == "darwin":
        data = Path.home() / "Library/Application Support"
        if packaged():
            return data / "Findhound"
        # A build from a checkout can sit beside the app, so it has its own data.
        old, new = data / "Recall/local", data / "Findhound Dev"
    else:
        data = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share")
        old, new = data / "recall", data / "findhound"
    # The name before Findhound. Whoever has that folder keeps using it.
    return old if old.is_dir() else new


ROOT = home()


def file():
    """The store. Keep in step with file() in src/store.rs."""
    old, new = ROOT / "recall.sqlite", ROOT / "findhound.sqlite"
    # An app may have the old file open, so it is used as it is and never renamed.
    return old if old.exists() and not new.exists() else new


def schedule():
    """The background schedule's file. One from before the new name counts until it is
    stopped, and the next one gets the new name."""
    agents = Path.home() / "Library/LaunchAgents"
    if packaged():
        return agents / "lc.sam.findhound.index.plist"
    old = agents / "lc.sam.recall.index.plist"
    return old if old.exists() else agents / "lc.sam.findhound.dev.index.plist"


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


# Conversations their app stopped listing, which Findhound kept. See sudden().
LOST = """
CREATE TABLE IF NOT EXISTS lost(id INTEGER PRIMARY KEY, since INTEGER NOT NULL);
CREATE TRIGGER IF NOT EXISTS forget AFTER DELETE ON records
    BEGIN DELETE FROM lost WHERE id = old.id; END;
"""
# The last change to each conversation, by number. The saved search index in
# src/saved.rs uses it to catch up. Changing only origin or version changes no result.
SHOWN = "snapshot rank identity key host source uid title updated links tags text"
SAME = "({}) IS ({})".format(
    *(",".join(f"{side}.{name}" for name in SHOWN.split()) for side in ("old", "new"))
)


def noted(name, when, *identities):
    return (
        f"CREATE TRIGGER IF NOT EXISTS {name} AFTER {when} BEGIN "
        + "".join(
            f"""DELETE FROM changed WHERE identity IN ({i});
            INSERT INTO changed(identity) SELECT * FROM ({i}) WHERE 1;"""
            for i in identities
        )
        + " END;"
    )


CHANGED = (
    """CREATE TABLE IF NOT EXISTS changed(
        n INTEGER PRIMARY KEY AUTOINCREMENT, identity TEXT NOT NULL UNIQUE);"""
    + noted("note_insert", "INSERT ON records", "SELECT new.identity")
    + noted(
        "note_update",
        f"UPDATE ON records WHEN NOT ({SAME})",
        "SELECT old.identity",
        "SELECT new.identity",
    )
    + noted(
        "note_lost", "INSERT ON lost", "SELECT identity FROM records WHERE id=new.id"
    )
    + noted(
        "note_found", "DELETE ON lost", "SELECT identity FROM records WHERE id=old.id"
    )
    # Last, because src/store.rs looks for this one.
    + noted("note_delete", "DELETE ON records", "SELECT old.identity")
)
# The name this computer had when its first scan was saved. A network can give a computer
# another name at any time, and every record's identity starts with it.
COMPUTER = """
CREATE TABLE IF NOT EXISTS computer(only INTEGER PRIMARY KEY CHECK(only=1), name TEXT NOT NULL);
"""
OWN = ("local", "depth", "assisted")
# When to keep conversations that vanished from their app: "sudden" keeps them only
# if many go at once, "always" keeps every one, and "never" keeps none.
KEEP = "sudden"
PLACES = ("Files", "Projects", "Sections", "Sites", "Devices")


# How sources.py and background.py date a conversation. Raise it when that changes, so
# that a refresh accepts dates earlier than the ones it saved before. 2: the user's last
# message. Before that it was the last change to the file. 3: without scripted runs and
# the summaries that apps write.
DATES = 3


def sudden(gone, had):
    """A person deletes a few chats. A cleanup or a broken update takes many."""
    if KEEP != "sudden":
        return KEEP == "always"
    return gone >= 5 and gone > had * 0.3


def prefer(old, new):
    """The better text and date of two (updated, length of text) readings.

    An app that falls back to an old database, or stops showing messages, must not
    replace what an earlier scan read. Returns "old", "text" to keep only the old
    text, or "new".
    """
    if new.get("source") in PLACES or not old:
        return "new"
    updated, length = old
    # A date in the future was read wrongly, so any other date is better.
    if new["updated"] < updated <= time.time() + 86400:
        return "old"
    if new.get("bare") and length > len(new.get("text") or ""):
        return "text"
    return "new"


def known(source):
    """IDs of this computer's conversations from one app, without creating a store."""
    path = file()
    if not path.is_file():
        return set()
    try:
        with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
            return {
                uid
                for (uid,) in db.execute(
                    "SELECT uid FROM records WHERE source=? AND snapshot NOT LIKE 'peer:%'"
                    " AND snapshot NOT LIKE 'copy:%'",
                    (source,),
                )
            }
    except sqlite3.Error:
        return set()


def safe(value):
    """Broken Unicode from a truncated log would otherwise stop the whole scan."""
    if isinstance(value, str):
        return value.encode("utf-8", "replace").decode()
    return value


def identity(row):
    if row["source"] in CLOUD:
        return safe(row["source"] + ":" + row["uid"])
    return safe(":".join((row["host"], row["source"], row["uid"])))


def usual(db, names):
    """The name most records in these snapshots have, or None."""
    found = db.execute(
        "SELECT host FROM records WHERE "
        + " OR ".join("snapshot GLOB ?" for _ in names)
        + " GROUP BY host ORDER BY count(*) DESC, min(id) LIMIT 1",
        [name + ":*" for name in names],
    ).fetchone()
    return found and found[0]


def named(db):
    """The saved name of this computer, or the one that an older store used."""
    if db.execute("SELECT 1 FROM sqlite_master WHERE name='computer'").fetchone():
        found = db.execute("SELECT name FROM computer").fetchone()
        if found:
            return found[0]
    return usual(db, OWN[:2])


def computer():
    """What records of this computer are saved under. Creates nothing."""
    # ./peer sends the name that this computer's earlier copies have.
    name = os.environ.get("FINDHOUND_HOST")
    if not name and file().is_file():
        try:
            uri = file().absolute().as_uri() + "?mode=ro"
            with closing(sqlite3.connect(uri, timeout=30, uri=True)) as db:
                name = named(db)
        except sqlite3.Error:
            pass
    return name or socket.gethostname().split(".")[0]


def same_computer(db):
    """Join records that were saved while a computer had another name."""
    groups = [(OWN, named(db))]
    for (name,) in db.execute(
        "SELECT DISTINCT substr(name,6) FROM snapshots WHERE name GLOB 'peer:*'"
    ).fetchall():
        peer = "peer:" + name.split(":")[0]
        if all(names != (peer,) for names, _ in groups):
            groups.append(((peer,), usual(db, (peer,))))
    for names, host in groups:
        query = (
            "SELECT id,snapshot,host,source,uid,key FROM records WHERE ("
            + " OR ".join("snapshot GLOB ?" for _ in names)
            + ") AND host<>?"
        )
        values = [*(name + ":*" for name in names), host]
        if not host or not db.execute(query, values).fetchone():
            continue
        with change(db):
            for rid, snapshot, other, source, uid, key in db.execute(
                query, values
            ).fetchall():
                join(db, rid, snapshot, host, other, source, uid, key)


def join(db, rid, snapshot, host, other, source, uid, key):
    ident = identity(dict(host=host, source=source, uid=uid))
    # A copy the last scan found goes before one that is marked as lost.
    both = db.execute(
        """SELECT id, text='' FROM records WHERE id=? OR snapshot=? AND identity=?
            ORDER BY id IN (SELECT id FROM lost), updated DESC, length(text) DESC, id""",
        (rid, snapshot, ident),
    ).fetchall()
    best, empty = both[0]
    for worse, _ in both[1:]:
        if empty:
            db.execute(
                "UPDATE records SET text=(SELECT text FROM records WHERE id=?) WHERE id=?",
                (worse, best),
            )
        db.execute("DELETE FROM records WHERE id=?", (worse,))
    if best == rid:
        if key == key_of(other, source, uid):
            key = key_of(host, source, uid)
        db.execute(
            "UPDATE records SET host=?, identity=?, key=? WHERE id=?",
            (host, ident, key, rid),
        )


def key_of(host, source, uid):
    return hashlib.sha256(
        f"{host}/{source}/{uid}".encode("utf-8", "replace")
    ).hexdigest()


def connect():
    ROOT.mkdir(parents=True, exist_ok=True, mode=0o700)
    path = file()
    if not path.exists():
        os.close(os.open(path, os.O_CREAT | os.O_RDWR, 0o600))
    db = sqlite3.connect(
        path.absolute().as_uri(), timeout=30, isolation_level=None, uri=True
    )
    db.execute("PRAGMA journal_mode=WAL")
    if not db.execute("SELECT 1 FROM sqlite_master WHERE name='catalog'").fetchone():
        db.executescript("BEGIN IMMEDIATE;" + SCHEMA + "COMMIT;")
    if not db.execute("SELECT 1 FROM sqlite_master WHERE name='forget'").fetchone():
        db.executescript("BEGIN IMMEDIATE;" + LOST + "COMMIT;")
    if not db.execute(
        "SELECT 1 FROM sqlite_master WHERE name='note_delete'"
    ).fetchone():
        db.executescript("BEGIN IMMEDIATE;" + CHANGED + "COMMIT;")
    if not db.execute("SELECT 1 FROM sqlite_master WHERE name='computer'").fetchone():
        name = computer()
        db.executescript("BEGIN IMMEDIATE;" + COMPUTER + "COMMIT;")
        db.execute("INSERT OR IGNORE INTO computer VALUES (1,?)", (name,))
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


def unchanged_files(db, snapshot, rows):
    """Compare the first row per identity, including edits with preserved mtimes."""
    incoming = {}
    for row in rows:
        incoming.setdefault(identity(row), row)
    for ident, key, host, uid, title, updated, text, links, tags in db.execute(
        """SELECT identity,key,host,uid,title,updated,text,links,tags
           FROM records WHERE snapshot=? AND source='Files'
           AND origin IS NULL AND version IS NULL""",
        (snapshot,),
    ):
        r = incoming.get(ident)
        if (r and r["source"] == "Files" and r["key"] == key
                and r["host"] == host and r["uid"] == uid
                and r["title"] == title and r["updated"] == updated
                and (r.get("text") or "") == text
                and r.get("origin") is None and r.get("version") is None
                and json.dumps(r.get("links") or {}) == links
                and json.dumps(r.get("tags") or {}) == tags):
            yield ident


def replace(
    db, snapshot, rows, config=None, retain=(), synced=None, guard=False, error=None
):
    """Publish a complete scan. Call inside change().

    With guard, a sudden loss of many conversations is not believed. They stay and
    are marked as lost until the app lists them again. Returns how many are new.
    """
    kept, seen = set(retain), set()
    folders = tuple(k for k in kept if k.endswith("/") or not k)
    saved = db.execute("SELECT config FROM snapshots WHERE name=?", (snapshot,))
    saved = json.loads((saved.fetchone() or [None])[0] or "{}")
    dated = saved.get("dates") == DATES
    old = {
        ident: (rid, uid, source, (updated if dated and current else 0, length))
        for rid, uid, ident, source, updated, length, current in db.execute(
            # background.py clears the version of what it is about to read again.
            """SELECT id,uid,identity,source,updated,length(text),
                origin IS NULL OR version IS NOT NULL FROM records WHERE snapshot=?""",
            (snapshot,),
        )
    }
    if old and snapshot == "local:Files" and isinstance(rows, list):
        seen.update(unchanged_files(db, snapshot, rows))
    for row in rows:
        ident = identity(row)
        if ident in seen:
            continue
        seen.add(ident)
        have = old.get(ident)
        choice = prefer(have and have[3], row) if guard else "new"
        if choice == "text":
            key, text = db.execute(
                "SELECT key,text FROM records WHERE id=?", (have[0],)
            ).fetchone()
            row = {**row, "key": key, "text": text}
        if choice != "old":
            insert(db, snapshot, row)
    if guard and not dated:
        config = {**saved, "dates": DATES}
    already = {rid for (rid,) in db.execute("SELECT id FROM lost")}
    db.executemany(
        "DELETE FROM lost WHERE id=?",
        [
            (rid,)
            for ident, (rid, *_) in old.items()
            if rid in already and ident in seen
        ],
    )
    chats = {rid for rid, _, source, _ in old.values() if source not in PLACES}
    gone = [
        rid
        for ident, (rid, uid, _, _) in old.items()
        if ident not in seen
        and uid not in kept
        and not uid.startswith(folders)
        and rid not in already
    ]
    lost = [rid for rid in gone if rid in chats] if guard else []
    if sudden(len(lost), len(chats - already)):
        when = int(time.time())
        db.executemany("INSERT INTO lost VALUES (?,?)", [(rid, when) for rid in lost])
        gone = set(gone) - set(lost)
        print(snapshot, len(lost), "vanished at once, copies kept", file=sys.stderr)
    else:
        lost = []
    db.executemany("DELETE FROM records WHERE id=?", [(rid,) for rid in gone])
    note(db, snapshot, config, error, synced=synced)
    return len(lost)


def forget(db, snapshot=None):
    """Drop conversations that Findhound kept after their app lost them."""
    return db.execute(
        "DELETE FROM records WHERE id IN (SELECT id FROM lost)"
        + (" AND snapshot=?" if snapshot else ""),
        (snapshot,) if snapshot else (),
    ).rowcount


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
# {"blank": uid} does too, for a chat that was read but holds no typed message.
# {"keep": true} asks that for every one, when a scan knows it is incomplete.
# {"problem": text} says what went wrong, in words for a person. See locate.explain.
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
            parts[part] = [[], [], False, None, []]
        elif "end" in row:
            parts[row["end"]][2] = True
            part = None
        elif "keep" in row:
            parts[part][1].append("")
        elif "problem" in row:
            parts[part][3] = row["problem"]
        elif "failed" in row:
            parts[part][1].append(row["failed"])
        elif "blank" in row:
            parts[part][4].append(row["blank"])
        elif "missing" in row:
            parts[part][1].append(row["missing"].rstrip("/") + "/")
        else:
            parts[part][0].append(row)
    if not parts:
        raise ValueError("No scan received")
    with change(db):
        for part, (found, failed, complete, problem, blank) in parts.items():
            snapshot = name + ":" + part
            had = db.execute(
                "SELECT count(*) FROM records WHERE snapshot=?", (snapshot,)
            ).fetchone()[0]
            if complete and (found or not had):
                kept = [*failed, *blank]
                replace(db, snapshot, found, retain=kept, guard=True, error=problem)
                if problem:
                    bad.append(snapshot)
                    print(snapshot, problem.split("\n")[0], file=sys.stderr)
                if any(failed):
                    print(
                        snapshot,
                        len(failed),
                        "unreadable, old copies kept",
                        file=sys.stderr,
                    )
                if blank:
                    print(
                        snapshot,
                        len(blank),
                        "without a typed message, skipped",
                        file=sys.stderr,
                    )
            else:
                why = "came back empty" if complete else "did not finish"
                # A part that never had anything is an app nobody uses here.
                if had or problem:
                    note(db, snapshot, error=problem or "Last scan " + why)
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
    if stem == "index":  # Each record names the computer it came from.
        return "copy"
    for prefix in ("depth", "assisted", "peer"):
        if stem.startswith(prefix + "-"):
            return prefix + ":" + stem[len(prefix) + 1 :]
    return {"cloud": "cloud:Rows", "relay": "relay:Rows", "import": "import:Rows"}.get(
        stem, "file:" + stem
    )


def copied(host):
    """Where records from index.rows go. Unlike a peer, nothing refreshes them."""
    return "earlier" if host == computer() else "copy:" + host


# The first part of every snapshot name. Earlier versions used one more, for index.rows.
NAMES = "bucket depth cloud local peer assisted relay import file copy earlier".split()


def rename_copies(db):
    """Move records an earlier version took for this computer's own."""
    for (name,) in db.execute("SELECT name FROM snapshots").fetchall():
        prefix, _, part = name.partition(":")
        if prefix in NAMES or not part:
            continue
        with change(db):
            for (host,) in db.execute(
                "SELECT DISTINCT host FROM records WHERE snapshot=?", (name,)
            ).fetchall():
                new = f"{copied(host)}:{part}"
                db.execute(
                    "UPDATE OR IGNORE records SET snapshot=? WHERE snapshot=? AND host=?",
                    (new, name, host),
                )
                db.execute(
                    """INSERT OR IGNORE INTO snapshots
                        SELECT ?,rank,config,synced,error FROM snapshots WHERE name=?""",
                    (new, name),
                )
            db.execute("DELETE FROM records WHERE snapshot=?", (name,))
            db.execute("DELETE FROM snapshots WHERE name=?", (name,))


def old_part(name, row):
    """Match a pre-SQLite record to the collector that will refresh it."""
    if name == "copy":
        name = copied(row["host"])
    elif name != "local" and not name.startswith("peer:"):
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
    rename_copies(db)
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


# What an index holds. The rest of the store is settings and notes about old files.
INDEX = ("records", "snapshots", "skipped")


def aside():
    """Where set_aside() keeps the old index. Keep in step with aside() in src/store.rs."""
    return ROOT / "before-start-over.sqlite"


def before():
    """The day the index was set aside and how many records it has, or None."""
    try:
        with closing(sqlite3.connect(aside().as_uri() + "?mode=ro", uri=True)) as db:
            count = db.execute("SELECT count(*) FROM records").fetchone()[0]
        return date.fromtimestamp(aside().stat().st_mtime), count
    except (OSError, sqlite3.Error):
        return None


def elsewhere():
    """How many records a scan of this computer would not find again."""
    path = file()
    if not path.is_file():
        return 0
    try:
        with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
            return db.execute(
                """SELECT count(*) FROM records WHERE snapshot NOT LIKE 'local:%'
                    AND snapshot NOT LIKE 'depth:%' OR id IN (SELECT id FROM lost)"""
            ).fetchone()[0]
    except sqlite3.Error:
        return 0


def set_aside(db):
    """Empty the index, as for a new user, and keep the old one in a file of its own."""
    if aside().exists():
        raise ValueError("An older index is already set aside. Bring it back first.")
    path = file()
    # The copy, and the log of everything that is removed after it.
    if shutil.disk_usage(ROOT).free < 3 * path.stat().st_size:
        raise ValueError("There is not enough free space to set the index aside.")
    partial = aside().with_suffix(".partial")
    partial.unlink(missing_ok=True)
    os.close(os.open(partial, os.O_CREAT | os.O_RDWR, 0o600))
    try:
        with change(db):  # Nobody else can write between the copy and the removal.
            with (
                closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as old,
                closing(sqlite3.connect(partial)) as new,
            ):
                old.backup(new)
                new.execute("PRAGMA journal_mode=DELETE")
                for table in (*INDEX, "lost"):
                    count = f"SELECT count(*) FROM {table}"
                    if new.execute(count).fetchone() != db.execute(count).fetchone():
                        raise ValueError("The index could not be copied, so it stays.")
                if new.execute("PRAGMA quick_check").fetchone()[0] != "ok":
                    raise ValueError("The index could not be copied, so it stays.")
            for table in INDEX:
                db.execute(f"DELETE FROM {table}")
            os.replace(partial, aside())
    except BaseException:
        partial.unlink(missing_ok=True)
        raise


def bring_back(db):
    """Put the old index back. What was added since under other names stays too."""
    if not aside().is_file():
        raise ValueError("No index is set aside.")
    db.execute("ATTACH ? AS old", (aside().as_uri() + "?mode=ro",))
    try:
        with change(db):
            mine = "IN (SELECT name FROM old.snapshots UNION SELECT snapshot FROM old.records)"
            for table in INDEX:
                column = "name" if table == "snapshots" else "snapshot"
                db.execute(f"DELETE FROM {table} WHERE {column} {mine}")
                # New numbers, because records added since can have the old ones.
                names = ",".join(
                    name
                    for _, name, *_ in db.execute(f"PRAGMA old.table_info({table})")
                    if name != "id"
                )
                db.execute(
                    f"INSERT INTO {table}({names}) SELECT {names} FROM old.{table}"
                )
            db.execute("""INSERT INTO lost(id,since) SELECT r.id, l.since FROM old.lost l
                JOIN old.records o ON o.id=l.id
                JOIN records r ON r.snapshot=o.snapshot AND r.identity=o.identity""")
            back = db.execute(f"SELECT count(*) FROM records WHERE snapshot {mine}")
            had = db.execute("SELECT count(*) FROM old.records")
            if back.fetchone() != had.fetchone():
                raise ValueError("The old index could not be read, so it stays aside.")
    finally:
        db.execute("DETACH old")
    aside().unlink()


def status(db):
    generation = db.execute("SELECT generation FROM state").fetchone()[0]
    total = db.execute("SELECT count(*) FROM catalog").fetchone()[0]
    print(file())
    print("version", generation, "·", total, "searchable records")
    for name, synced, error, count, newest in db.execute("""SELECT name, synced, error,
            (SELECT count(*) FROM records WHERE snapshot=name),
            (SELECT max(updated) FROM records WHERE snapshot=name)
            FROM snapshots ORDER BY rank, name"""):
        when = (
            time.strftime("%Y-%m-%d %H:%M", time.localtime(synced))
            if synced
            else "never"
        )
        # An export reads fine for years and still says nothing about newer chats.
        old = newest and newest < time.time() - 30 * 86400
        until = time.strftime("  (newest %Y-%m-%d)", time.localtime(newest or 0))
        print(f"{count:>8}  {when}  {name}" + (until if old else ""))
        for line in (error or "").splitlines():
            print(" " * 28 + line)
        if "Choose folder" in (error or ""):
            print(" " * 28 + "Or run: findhound config locate APP FOLDER")
    kept = db.execute("SELECT count(*) FROM lost").fetchone()[0]
    if kept:
        print(
            kept,
            "copies kept after their app lost them. Remove: findhound store forget",
        )


def peers(db):
    """Computers copied from before, with the flag that repeats the same copy."""
    parts = {}
    for (name,) in db.execute("SELECT name FROM snapshots WHERE name LIKE 'peer:%'"):
        _, host, part = (name + "::").split(":")[:3]
        parts.setdefault(host, set()).add(part)
    for host, found in sorted(parts.items()):
        print(host, *(["--files"] if found <= {"Files", "Sites"} else []))


def main():
    parser = argparse.ArgumentParser(prog="findhound store")
    parser.add_argument(
        "action",
        nargs="?",
        default="status",
        choices=[
            *("status", "ingest", "prepare", "peers", "name", "forget"),
            *("start-over", "bring-back"),
        ],
    )
    parser.add_argument("name", nargs="?")
    a = parser.parse_args()
    os.umask(0o077)
    with opened() as db:
        if a.action == "status":
            status(db)
        elif a.action == "prepare":
            same_computer(db)
        elif a.action == "peers":
            peers(db)
        elif a.action == "name":
            print((usual(db, (a.name,)) if a.name else named(db)) or "")
        elif a.action == "forget":
            with change(db):
                print("Removed", forget(db, a.name), "kept copies")
        elif a.action == "start-over":
            try:
                set_aside(db)
            except ValueError as err:
                raise SystemExit(str(err)) from None
            print("The index is empty. Run: findhound refresh")
            print("The old one is in", aside())
            print("To return to it, run: findhound store bring-back")
        elif a.action == "bring-back":
            try:
                bring_back(db)
            except ValueError as err:
                raise SystemExit(str(err)) from None
            print("The old index is back")
        elif a.action == "ingest":
            if not a.name:
                parser.error("Name the scan")
            if ingest(db, a.name, sys.stdin):
                sys.exit(3)


if __name__ == "__main__":
    main()
