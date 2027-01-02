"""Inspect statement shapes against an empty SQLite schema. No application imports."""
import ast
import csv
from pathlib import Path
import sqlite3
import sys


def literal(path, name):
    for node in ast.parse(Path(path).read_text()).body:
        if isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id == name for t in node.targets):
            return ast.literal_eval(node.value)
    raise ValueError(name)


def statement(path, start):
    # Read actual SQL from the source. Fail if the named fragment disappears.
    source = Path(path).read_text()
    if source.count(start) != 1:
        raise ValueError((path, start))
    return " ".join((start + source.split(start)[1].split('"')[0]).split())


db = sqlite3.connect(":memory:")
db.executescript(literal("store.py", "SCHEMA"))
db.executescript(literal("steps.py", "SCHEMA"))
db.executescript(statement("store.py", "CREATE TABLE IF NOT EXISTS changed("))
db.execute("PRAGMA query_only=ON")
away = statement("src/store.rs", "({column} LIKE 'peer:%'").format(column="snapshot")
sql = {
    "build_order": statement("src/fast.rs", "SELECT id,{0},rank,snapshot").format(away),
    "build_worker": statement("src/fast.rs", "SELECT id,host,source,uid,title,updated,tags,text,snapshot,links").format(away),
    "build_identities": statement("src/fast.rs", "SELECT id,identity FROM records"),
    "refresh": statement("store.py", "SELECT id,uid,identity,source,updated,length(text),"),
    "changes": statement("src/saved.rs", "SELECT identity FROM changed WHERE n>"),
    "winner": statement("src/store.rs", "SELECT id FROM records WHERE identity=? ORDER BY updated"),
    "hydrate": statement("src/store.rs", "SELECT key,host,source,uid,title,updated,links,\n        CASE") + " " + away + " FROM records r WHERE id=?",
    "semantic_vectors": statement("vectors.py", "SELECT id,vec FROM embeddings"),
    "semantic_catalog": statement("store.py", "SELECT key,host,source,uid,title,updated,links,tags,text FROM catalog ORDER BY rank"),
    "trace_family": statement("src/traces.rs", "SELECT id,last,source,uid,parent,prompts>0,ended"),
    "trace_fts": statement("src/traces.rs", "SELECT rowid FROM words WHERE words MATCH"),
}
writer = csv.writer(sys.stdout, lineterminator="\n")
writer.writerow(["sqlite", "phase", "id", "parent", "detail", "sql"])
for label, query in sql.items():
    for i, (node, parent, _, detail) in enumerate(db.execute("EXPLAIN QUERY PLAN " + query,
                                                           (1,) * query.count("?"))):
        writer.writerow([sqlite3.sqlite_version, label, node, parent, detail, query if i == 0 else ""])
