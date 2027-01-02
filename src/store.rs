// Reads the catalog written by store.py. Every client goes through this file.
use super::{
    missing,
    saved::{self, Next, Saved},
    traces, Index,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    env, fs, io,
    os::unix::fs::MetadataExt,
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Path, PathBuf},
    process::Command,
    sync::{mpsc, Arc, Condvar, Mutex},
    thread,
    time::Duration,
};

pub const EMPTY: &str = "Nothing is indexed yet. Run: findhound refresh\n\
    If you just did, it found no conversations from the apps it knows on this computer.";

/// Keep in step with home() in store.py.
pub fn home() -> PathBuf {
    let set = |key: &str| env::var_os(key).filter(|v| !v.is_empty());
    // A schedule from before the new name still passes the second one.
    if let Some(path) = set("FINDHOUND_HOME").or_else(|| set("RECALL_HOME")) {
        return path.into();
    }
    let user = PathBuf::from(set("HOME").unwrap_or_default());
    let (old, new) = if cfg!(target_os = "macos") {
        let data = user.join("Library/Application Support");
        if packaged().is_some() {
            return data.join("Findhound");
        }
        // A build from a checkout can sit beside the app, so it has its own data.
        (data.join("Recall/local"), data.join("Findhound Dev"))
    } else {
        let data = set("XDG_DATA_HOME").map_or(user.join(".local/share"), PathBuf::from);
        (data.join("recall"), data.join("findhound"))
    };
    // The name before Findhound. Whoever has that folder keeps using it.
    if old.is_dir() {
        old
    } else {
        new
    }
}

/// Where store.py keeps the old index after someone starts over.
pub fn aside() -> PathBuf {
    home().join("before-start-over.sqlite")
}

/// Someone started over and nothing has been read since.
pub fn starting_over() -> bool {
    let empty = || {
        let db = Connection::open_with_flags(file(), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.query_row("SELECT NOT EXISTS(SELECT 1 FROM records)", [], |r| r.get(0))
    };
    aside().exists() && empty().unwrap_or(false)
}

/// The store. Keep in step with file() in store.py.
pub fn file() -> PathBuf {
    let (old, new) = (
        home().join("recall.sqlite"),
        home().join("findhound.sqlite"),
    );
    // An app may have the old file open, so it is used as it is and never renamed.
    if old.exists() && !new.exists() {
        old
    } else {
        new
    }
}

/// Contents/Resources when this program runs inside the packaged app.
pub fn packaged() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?.canonicalize().ok()?;
    let resources = exe.parent()?.parent()?.join("Resources");
    resources
        .join("app/store.py")
        .is_file()
        .then_some(resources)
}

/// The folder with the helper scripts: the packaged app's copy or the checkout.
pub fn root() -> PathBuf {
    // private.sh sets FINDHOUND_CHECKOUT, to leave its own folder out of the download.
    let checkout = option_env!("FINDHOUND_CHECKOUT")
        .or(option_env!("RECALL_CHECKOUT"))
        .unwrap_or(env!("CARGO_MANIFEST_DIR"));
    packaged().map_or(checkout.into(), |r| r.join("app"))
}

/// The packaged app brings its own Python. A checkout prefers Homebrew's, because
/// apps started from Finder have a short PATH.
pub fn python() -> PathBuf {
    if let Some(resources) = packaged() {
        return resources.join("python/bin/python3");
    }
    let brew = Path::new("/opt/homebrew/bin/python3");
    if brew.exists() {
        brew.into()
    } else {
        "python3".into()
    }
}

/// Misheard words and what was meant, from "aliases" in overrides.json.
pub fn aliases() -> Vec<(String, String)> {
    let raw = fs::read(home().join("overrides.json")).unwrap_or_default();
    let all: Value = serde_json::from_slice(&raw).unwrap_or_default();
    let lower = |s: &str| s.to_lowercase();
    all["aliases"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(heard, meant)| Some((lower(heard), lower(meant.as_str()?))))
        .collect()
}

pub fn open() -> rusqlite::Result<Connection> {
    let path = file();
    let mut db = Connection::open_with_flags(
        &path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.busy_timeout(Duration::from_secs(30))?;
    // An agent's sandbox may not write here, and SQLite then can't make the two files it
    // shares with other readers. Without a log beside it the store is complete by itself.
    let mut log = path.clone().into_os_string();
    log.push("-wal");
    if db
        .query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
        .is_err()
        && !Path::new(&log).exists()
    {
        let mut uri = String::from("file:");
        for b in path.as_os_str().as_encoded_bytes() {
            match b {
                b'/' | b'.' | b'-' | b'_' => uri.push(*b as char),
                b if b.is_ascii_alphanumeric() => uri.push(*b as char),
                b => uri += &format!("%{b:02X}"),
            }
        }
        db = Connection::open_with_flags(
            uri + "?immutable=1",
            OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_NO_MUTEX
                | OpenFlags::SQLITE_OPEN_URI,
        )?;
    }
    db.pragma_update(None, "query_only", true)?;
    Ok(db)
}

/// The computer a record was copied from, by SSH name for peers. See copied in store.py.
pub fn other_computer(snapshot: &str) -> Option<&str> {
    let mut parts = snapshot.split(':');
    matches!(parts.next()?, "peer" | "copy").then(|| parts.next())?
}

/// The same question in SQL, for a column that names the snapshot.
pub fn away(column: &str) -> String {
    format!("({column} LIKE 'peer:%' OR {column} LIKE 'copy:%')")
}

/// Add an editor link for a path. A path on another computer opens over SSH, because
/// the same path here would be missing or a different file.
fn open_locally(links: &mut Value, away: Option<&str>) {
    let Some(path) = ["File", "Folder"]
        .iter()
        .find_map(|k| links[k].as_str()?.strip_prefix("file://"))
        .map(String::from)
    else {
        return;
    };
    links["VS Code"] = json!(match away {
        Some(host) => format!("vscode://vscode-remote/ssh-remote+{host}{path}"),
        None => format!("vscode://file{path}"),
    });
    if away.is_some() {
        let links = links.as_object_mut().unwrap();
        links.remove("File");
        links.remove("Folder");
    }
}

pub fn generation(db: &Connection) -> rusqlite::Result<i64> {
    db.query_row("SELECT generation FROM state", [], |r| r.get(0))
}

/// Number of the last change to a record. store.py notes which conversation it was.
pub fn last_change(db: &Connection) -> rusqlite::Result<i64> {
    db.query_row("SELECT coalesce(max(n),0) FROM changed", [], |r| r.get(0))
}

/// Records whose app no longer lists them, with the time that was noticed. A copy
/// that another snapshot still finds is not lost. Stores from before have no table.
pub fn lost(db: &Connection) -> HashMap<i64, i64> {
    // CROSS keeps SQLite from going through every record to look for the few lost ones.
    let rows = db.prepare(
        "SELECT l.id, l.since FROM lost l CROSS JOIN records r ON r.id = l.id WHERE NOT EXISTS
            (SELECT 1 FROM records x WHERE x.identity = r.identity
                AND x.id NOT IN (SELECT id FROM lost))",
    );
    let Ok(mut rows) = rows else {
        return HashMap::new();
    };
    rows.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .and_then(Iterator::collect)
        .unwrap_or_default()
}

/// Snapshot name, when it last worked and what went wrong since.
fn problems(db: &Connection) -> Vec<(String, i64, String)> {
    let Ok(mut rows) = db
        .prepare("SELECT name, synced, error FROM snapshots WHERE error IS NOT NULL ORDER BY name")
    else {
        return vec![];
    };
    rows.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .and_then(Iterator::collect)
        .unwrap_or_default()
}

/// Results that tell the person what Findhound needs from them.
pub fn notices(db: &Connection) -> Vec<Value> {
    missing::notices(&problems(db))
}

/// Columns of the catalog, in the order record() reads them.
const COLUMNS: &str = "key,host,source,uid,title,updated,links,tags,text,snapshot,id";

struct Row {
    text: [String; 9],
    updated: i64,
    /// When its app stopped listing it, or 0.
    lost: i64,
}

impl Row {
    fn new(r: &rusqlite::Row, lost: &HashMap<i64, i64>) -> rusqlite::Result<Self> {
        let mut text: [String; 9] = Default::default();
        for (slot, i) in text.iter_mut().zip([0, 1, 2, 3, 4, 6, 7, 8, 9]) {
            *slot = r.get(i)?;
        }
        Ok(Self {
            text,
            updated: r.get(5)?,
            lost: lost.get(&r.get(10)?).copied().unwrap_or(0),
        })
    }
    fn record(self) -> Value {
        let (updated, gone) = (self.updated, self.lost);
        let [key, mut host, source, uid, title, links, tags, text, snapshot] = self.text;
        let mut links: Value = serde_json::from_str(&links).unwrap_or_default();
        let away = other_computer(&snapshot);
        if let Some(name) = away {
            host = name.to_owned();
        }
        if matches!(source.as_str(), "Files" | "Sites" | "Projects") {
            open_locally(&mut links, away);
        }
        let tags: Value = serde_json::from_str(&tags).unwrap_or_default();
        json!({
            "key": key, "host": host, "source": source, "uid": uid, "title": title,
            "updated": updated, "links": links, "tags": tags, "text": text,
            "away": away.is_some(), "lost": gone,
        })
    }
}

/// One record of the catalog, with what decides its place there.
pub struct Found {
    row: Row,
    id: i64,
    identity: String,
    rank: i64,
    away: bool,
}

impl Found {
    pub fn away(&self) -> bool {
        self.away
    }
    pub fn snapshot(&self) -> &str {
        &self.row.text[8]
    }
    pub fn identity(&self) -> &str {
        &self.identity
    }
    /// The order in which read() goes through the catalog.
    pub fn order(&self) -> (bool, i64, &str, i64) {
        (self.away, self.rank, self.snapshot(), self.id)
    }
    pub fn record(self) -> Value {
        self.row.record()
    }
}

/// The copy of a conversation that the catalog view in store.py shows.
pub fn winner(db: &Connection, identity: &str) -> rusqlite::Result<Option<i64>> {
    db.prepare_cached(
        "SELECT id FROM records WHERE identity=? ORDER BY updated DESC,rank,snapshot,id LIMIT 1",
    )?
    .query_row([identity], |r| r.get(0))
    .optional()
}

/// One row of the catalog view, which would take far longer to ask for a single one.
pub fn record(
    db: &Connection,
    id: i64,
    lost: &HashMap<i64, i64>,
) -> rusqlite::Result<Option<Found>> {
    let sql = "SELECT key,host,source,uid,title,updated,links,
        CASE (SELECT count(*) FROM records c WHERE c.identity=r.identity) WHEN 1 THEN tags
            ELSE json_patch((SELECT c.tags FROM records c WHERE c.identity=r.identity
                ORDER BY c.tags='{}',c.updated DESC,c.rank,c.id LIMIT 1), tags) END,
        text || coalesce((SELECT ' ' || p.text FROM records p WHERE p.id=
            (SELECT c.id FROM records c WHERE c.identity=r.identity
                ORDER BY c.rank,c.snapshot,c.id LIMIT 1) AND p.id<>r.id AND p.text<>r.text), ''),
        snapshot,id,identity,rank,";
    db.prepare_cached(&format!(
        "{sql} {} FROM records r WHERE id=?",
        away("snapshot")
    ))?
    .query_row([id], |r| {
        Ok(Found {
            row: Row::new(r, lost)?,
            id,
            identity: r.get(11)?,
            rank: r.get(12)?,
            away: r.get(13)?,
        })
    })
    .optional()
}

/// Every record that missing::Seen::why can say something about, and its place.
pub fn markable(
    db: &Connection,
    lost: &HashMap<i64, i64>,
    mut each: impl FnMut((bool, i64, &str, i64), &Value),
) -> rusqlite::Result<()> {
    let mut all = db.prepare(&format!(
        "SELECT id,rank,snapshot,source,uid,links,{} FROM records
            WHERE source IN ('Codex','Claude Code') OR id IN (SELECT id FROM lost)",
        away("snapshot")
    ))?;
    let mut rows = all.query([])?;
    while let Some(r) = rows.next()? {
        let id = r.get(0)?;
        let snapshot = r.get_ref(2)?.as_str()?;
        let links: Value = serde_json::from_str(r.get_ref(5)?.as_str()?).unwrap_or_default();
        let doc = json!({
            "source": r.get_ref(3)?.as_str()?, "uid": r.get_ref(4)?.as_str()?, "links": links,
            "away": other_computer(snapshot).is_some(), "lost": lost.get(&id).unwrap_or(&0),
        });
        each((r.get(6)?, r.get(1)?, snapshot, id), &doc);
    }
    Ok(())
}

/// The home folder, where other apps keep their files.
pub fn user() -> PathBuf {
    env::var_os("HOME").unwrap_or_default().into()
}

fn mark_missing(index: &mut Index) {
    missing::mark(index, &missing::Seen::new(&user()));
}

/// Read the whole catalog, indexing it on `threads` threads. Records of this computer
/// come first and go to `here` as soon as they are ready, then `rest` gets the others.
fn read(
    db: &Connection,
    threads: usize,
    here: impl FnOnce(Index) + Send,
    rest: impl FnOnce(Index, HashSet<String>) + Send,
) -> rusqlite::Result<i64> {
    // One transaction, so the version and the records describe the same moment.
    let db = db.unchecked_transaction()?;
    let version = generation(&db)?;
    let lost = lost(&db);
    let notices = notices(&db);
    let mut all = db.prepare(&format!(
        "SELECT {COLUMNS} FROM catalog ORDER BY {},rank,snapshot,id",
        away("snapshot")
    ))?;
    let mut rows = all.query([])?;
    // One large part per thread, because joining many small ones costs more than it saves.
    let count = |kind: &str| -> rusqlite::Result<usize> {
        let which = away("snapshot");
        let sql = format!("SELECT count(*) FROM records WHERE {kind} {which}");
        let n: i64 = db.query_row(&sql, [], |r| r.get(0))?;
        Ok((n as usize / threads + 1).clamp(1024, 16384))
    };
    let (part_here, part_away) = (count("NOT")?, count("")?);
    let words = aliases();
    let empty = || Index {
        aliases: words.clone(),
        ..Default::default()
    };
    let (work, queue) = mpsc::channel::<(usize, Vec<Row>)>();
    let queue = Mutex::new(queue);
    let (built, parts) = mpsc::channel();
    thread::scope(|scope| {
        for _ in 0..threads {
            let (built, queue, empty) = (built.clone(), &queue, &empty);
            scope.spawn(move || loop {
                let next = queue.lock().unwrap().recv();
                let Ok((n, rows)) = next else { return };
                let mut part = empty();
                for row in rows {
                    part.add(row.record());
                }
                let _ = built.send(Built::Part(n, part));
            });
        }
        scope.spawn(|| join(parts, empty(), empty(), notices, here, rest));
        let mut copied = HashSet::new();
        let mut part = vec![];
        let mut sent = 0;
        let mut away = false;
        // Dropped on every way out, so the other threads stop.
        let (work, built) = (work, built);
        while let Some(r) = rows.next()? {
            let row = Row::new(r, &lost)?;
            let from = other_computer(&row.text[8]);
            let first = from.is_some() && !away;
            if let Some(name) = from.filter(|name| !copied.contains(*name)) {
                copied.insert(name.to_owned());
            }
            if first || part.len() == if away { part_away } else { part_here } {
                if !part.is_empty() {
                    let _ = work.send((sent, std::mem::take(&mut part)));
                    sent += 1;
                }
                if first {
                    away = true;
                    let _ = built.send(Built::Here(sent));
                }
            }
            part.push(row);
        }
        if !part.is_empty() {
            let _ = work.send((sent, part));
            sent += 1;
        }
        if !away {
            let _ = built.send(Built::Here(sent));
        }
        let _ = built.send(Built::All(sent, copied));
        Ok(version)
    })
}

enum Built {
    /// A part of the index and its place in the order of reading.
    Part(usize, Index),
    /// How many parts hold this computer's records.
    Here(usize),
    /// How many parts there are, and the computers that some came from.
    All(usize, HashSet<String>),
}

/// Parts finish in any order and are joined in the order they were read, so the result
/// is the same as adding every record in turn. After a read error, `rest` is not called.
fn join(
    parts: mpsc::Receiver<Built>,
    mut index: Index,
    others: Index,
    notices: Vec<Value>,
    here: impl FnOnce(Index),
    rest: impl FnOnce(Index, HashSet<String>),
) {
    let mut early = BTreeMap::new();
    let mut joined = 0;
    let (mut end, mut all) = (None, None);
    let (mut here, mut others) = (Some((here, notices)), Some(others));
    for part in parts {
        match part {
            Built::Part(n, part) => drop(early.insert(n, part)),
            Built::Here(n) => end = Some(n),
            Built::All(n, copied) => all = Some((n, copied)),
        }
        loop {
            if end == Some(joined) {
                if let (Some((here, notices)), Some(others)) = (here.take(), others.take()) {
                    mark_missing(&mut index);
                    for doc in notices {
                        index.add(doc);
                    }
                    here(std::mem::replace(&mut index, others));
                }
            }
            let Some(part) = early.remove(&joined) else {
                break;
            };
            index.append(part);
            joined += 1;
        }
        if all.as_ref().is_some_and(|(n, _)| *n == joined) {
            return rest(index, all.unwrap().1);
        }
    }
}

pub fn link_device(doc: &mut Value, copied: &HashSet<String>) {
    let name = doc["uid"].as_str().unwrap_or("").to_owned();
    if doc["source"] == "Devices" && copied.contains(&name) {
        doc["links"]["Show"] = json!(format!("device:{name}"));
    }
}

/// Join the records of other computers to the ones here. A device lists its files only
/// when some were copied from it.
fn complete(index: &mut Index, rest: Index, copied: &HashSet<String>) {
    index.append(rest);
    for doc in &mut index.docs {
        link_device(&mut doc.meta, copied);
    }
}

fn read_all(db: &Connection, threads: usize) -> rusqlite::Result<(i64, Index)> {
    let whole = Mutex::new(Index::default());
    let version = read(
        db,
        threads,
        |here| *whole.lock().unwrap() = here,
        |rest, copied| complete(&mut whole.lock().unwrap(), rest, &copied),
    )?;
    Ok((version, whole.into_inner().unwrap()))
}

/// The newest records alone, for the list a window opens with. It takes a few
/// milliseconds, and an empty search of the full index gives the same rows. None if the
/// store is not ready for it. The index on updated is what keeps it quick.
pub fn newest() -> Option<Index> {
    let db = open().ok()?;
    let lost = lost(&db);
    let places = super::PLACES.map(|p| format!("'{p}'")).join(",") + ",'Files'";
    let copied = away("r.snapshot");
    // Copies of one conversation merge as they do in the catalog view in store.py.
    let sql = format!(
        "WITH pool AS (SELECT id,identity,updated,rank,snapshot FROM records INDEXED BY by_updated
            WHERE source NOT IN ({places}) ORDER BY updated DESC LIMIT 400),
        best AS (SELECT id, row_number() OVER
            (PARTITION BY identity ORDER BY updated DESC,rank,snapshot,id) AS place FROM pool),
        top AS (SELECT r.*, {copied} AS away FROM best JOIN records r USING(id)
            WHERE place=1 ORDER BY updated DESC,away DESC,rank DESC,snapshot DESC,id DESC LIMIT 80)
        SELECT key,host,source,uid,title,updated,links,json_patch(
            (SELECT c.tags FROM records c WHERE c.identity=top.identity
                ORDER BY c.tags='{{}}',c.updated DESC,c.rank,c.id LIMIT 1), tags),
            text,snapshot,id FROM top ORDER BY away,rank,snapshot,id"
    );
    let mut index = Index::default();
    let mut all = db.prepare(&sql).ok()?;
    let rows = all.query_map([], |r| Row::new(r, &lost)).ok()?;
    for row in rows {
        index.add(row.ok()?.record());
    }
    mark_missing(&mut index);
    if index.docs.is_empty() {
        return None;
    }
    for doc in notices(&db) {
        index.add(doc);
    }
    Some(index)
}

/// Whether records were copied here from other computers.
fn has_copies() -> bool {
    let found = |db: Connection| {
        let sql = format!("SELECT 1 FROM snapshots WHERE {} LIMIT 1", away("name"));
        db.query_row(&sql, [], |_| Ok(()))
    };
    open().and_then(found).is_ok()
}

/// Create the store or import files from before it existed.
fn prepare() -> io::Result<()> {
    let old = || -> Option<bool> {
        let db = open().ok()?;
        generation(&db).ok()?;
        for part in ["by_updated", "note_delete"] {
            let has = "SELECT 1 FROM sqlite_master WHERE name=?";
            db.query_row(has, [part], |_| Ok(())).ok()?;
        }
        for folder in [home(), "local".into()] {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                let kind = path.extension().and_then(|v| v.to_str());
                let name = entry.file_name();
                if name.to_string_lossy().starts_with('.')
                    || !(name == "rows" || matches!(kind, Some("rows" | "bucket")))
                {
                    continue;
                }
                let path = path.canonicalize().ok()?;
                let m = fs::metadata(&path).ok()?;
                let stamp = format!("{}:{}", m.len(), m.mtime() * 1_000_000_000 + m.mtime_nsec());
                db.query_row(
                    "SELECT 1 FROM imported WHERE path=? AND stamp=?",
                    (path.to_str()?, stamp),
                    |_| Ok(()),
                )
                .optional()
                .ok()??;
            }
        }
        Some(true)
    };
    if old().is_none() {
        let done = Command::new(python())
            .args(["store.py", "prepare"])
            .status()?;
        if !done.success() {
            return Err(io::Error::other("Could not prepare the Findhound store"));
        }
    }
    Ok(())
}

/// Open the store after preparing it.
pub fn ready() -> io::Result<Connection> {
    prepare()?;
    open().map_err(io::Error::other)
}

/// What searches use: the saved index, or all records in memory.
#[derive(Clone)]
pub enum Catalog {
    Loaded(Arc<Index>),
    Saved(Arc<Saved>),
}

impl Catalog {
    /// Score, time and slot, best first.
    pub fn ranked(&self, query: &str, limit: usize) -> Vec<(usize, i64, usize)> {
        match self {
            Self::Loaded(index) => index.places(query, "", limit),
            Self::Saved(saved) => saved.ranked(query, limit),
        }
    }
    pub fn docs(&self, slots: impl Iterator<Item = usize>) -> Vec<Option<Value>> {
        match self {
            Self::Loaded(index) => slots
                .map(|slot| Some(index.docs[slot].meta.clone()))
                .collect(),
            Self::Saved(saved) => saved.docs(slots),
        }
    }
    /// The conversation of an app with this ID.
    pub fn find(&self, source: &str, uid: &str) -> Option<(usize, Value)> {
        match self {
            Self::Loaded(index) => index.find(source, uid),
            Self::Saved(saved) => saved.with_uid(uid, |m| {
                source != "Files" && m["source"] == source && m["uid"] == uid
            }),
        }
    }
    /// The first record with this ID in any letter case that fits.
    pub fn with_uid(&self, uid: &str, fits: impl Fn(&Value) -> bool) -> Option<Value> {
        let fits = |m: &Value| {
            m["uid"]
                .as_str()
                .is_some_and(|x| x.eq_ignore_ascii_case(uid))
                && fits(m)
        };
        match self {
            Self::Loaded(index) => {
                let mut all = index.docs.iter().map(|d| &d.meta);
                all.find(|m| fits(m)).cloned()
            }
            Self::Saved(saved) => saved.with_uid(uid, fits).map(|(_, doc)| doc),
        }
    }
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Loaded(index) => index.docs.is_empty(),
            Self::Saved(saved) => saved.len() == 0,
        }
    }
}

/// How much of the catalog can be searched.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Ready {
    Nothing,
    /// Records of this computer, while those copied from others still load.
    Here,
    All,
}

struct State {
    index: Catalog,
    /// A search of the saved index failed.
    broken: bool,
    ready: Ready,
    /// Sample data standing in for a slow start.
    sample: bool,
}

/// The current index. A watcher swaps in a new one after each catalog change. A list
/// already on screen does not change with it. Only the next search does.
#[derive(Clone)]
pub struct Live(Arc<(Mutex<State>, Condvar)>);

impl Live {
    fn new(index: Index, ready: Ready) -> Self {
        let index = Catalog::Loaded(Arc::new(index));
        Self(Arc::new((
            Mutex::new(State {
                index,
                broken: false,
                ready,
                sample: false,
            }),
            Condvar::new(),
        )))
    }
    pub fn fixed(index: Index) -> Self {
        Self::new(index, Ready::All)
    }
    /// Sample data that arrives in two steps, to show and test what loading looks like.
    pub fn slow(index: Index, step: Duration) -> Self {
        let live = Self::new(Index::default(), Ready::Nothing);
        live.change(|state| state.sample = true);
        let target = live.clone();
        thread::spawn(move || {
            thread::sleep(step);
            target.set(index, Ready::Here);
            thread::sleep(step);
            target.change(|state| state.ready = Ready::All);
        });
        live
    }
    /// Load everything, then return.
    pub fn load(watch: bool) -> io::Result<Self> {
        let db = ready()?;
        let (version, index) = read_all(&db, threads()).map_err(io::Error::other)?;
        let live = Self::fixed(index);
        if watch {
            let target = live.clone();
            thread::spawn(move || target.watch(&db, version));
        }
        Ok(live)
    }
    /// One search, for a command that then ends. It uses the saved index if that fits
    /// and never writes one. None means that nothing is indexed.
    pub fn once(query: &str, limit: usize) -> io::Result<Option<Vec<Value>>> {
        let db = ready()?;
        let hits = |index: &Catalog| {
            let docs = || {
                let hits = index.docs(index.ranked(query, limit).into_iter().map(|hit| hit.2));
                let hits = hits.into_iter().flatten().collect();
                let find = |from: &str, uid: &str| index.find(from, uid).map(|(_, doc)| doc);
                traces::add(query, hits, limit, traces::COMMAND, find)
            };
            let some = || (!index.is_empty()).then(docs);
            catch_unwind(AssertUnwindSafe(some))
        };
        if env::var("FINDHOUND_SAVED").as_deref() != Ok("0") {
            if let Some(saved) = Saved::open(&db).filter(Saved::intact) {
                if let Ok(found) = hits(&Catalog::Saved(Arc::new(saved))) {
                    return Ok(found);
                }
            }
        }
        let (_, index) = read_all(&db, threads()).map_err(io::Error::other)?;
        hits(&Catalog::Loaded(Arc::new(index))).map_err(|_| io::Error::other("The search failed"))
    }
    /// Open the saved index, or load everything if there is none that fits. This happens
    /// in the background. The process ends if there is nothing to search.
    pub fn start() -> Self {
        let live = Self::new(Index::default(), Ready::Nothing);
        let target = live.clone();
        thread::spawn(move || {
            // Comparisons and people with too little disk space can go without the file.
            let save = env::var("FINDHOUND_SAVED").as_deref() != Ok("0");
            let load = || {
                let db = ready()?;
                let saved = if save { Saved::open(&db) } else { None };
                let (version, saved, empty) = match saved {
                    Some(saved) => {
                        let saved = Arc::new(saved);
                        target.put(Catalog::Saved(saved.clone()), Ready::All);
                        // Not asked of the current index, because a search that finds the
                        // file damaged replaces that with an empty one until all is loaded.
                        (saved.version, Some(saved.clone()), saved.len() == 0)
                    }
                    None => (target.read(&db)?, None, target.get().is_empty()),
                };
                // The packaged app scans when it opens, so it may start with nothing.
                if empty && packaged().is_none() && !starting_over() {
                    return Err(io::Error::other(EMPTY));
                }
                Ok((db, version, saved))
            };
            match load() {
                Ok((db, version, saved)) if save => target.keep(&db, version, saved),
                Ok((db, version, _)) => target.watch(&db, version),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1)
                }
            }
        });
        live
    }
    fn read(&self, db: &Connection) -> io::Result<i64> {
        read(
            db,
            threads(),
            |here| self.set(here, Ready::Here),
            |rest, copied| self.finish(rest, &copied),
        )
        .map_err(io::Error::other)
    }
    /// Follow the store with the saved index. An error leaves things as they are until
    /// the store changes again.
    fn keep(&self, db: &Connection, mut version: i64, mut saved: Option<Arc<Saved>>) {
        // Look once at what opening the file doesn't show: whether it is damaged, whether
        // other apps still have their files, and whether the store changed without a note.
        let mut look = saved.is_some();
        let mut tried = None;
        loop {
            if let (true, Some(old)) = (std::mem::take(&mut look), &saved) {
                let agrees = if old.intact() {
                    old.agrees(db)
                } else {
                    Ok(Some(false))
                };
                match agrees {
                    Ok(Some(true)) => {
                        if let Ok(new) = old.marked(db) {
                            version = new.version;
                            saved = Some(self.follow(new));
                        }
                    }
                    Ok(Some(false)) => {
                        self.give_up(&Catalog::Saved(old.clone()));
                        self.pause();
                        saved = None;
                        version = self.reload(db);
                    }
                    _ => look = true,
                }
            }
            let worn = saved.as_ref().is_none_or(|s| s.worn());
            if worn && tried != Some(version) {
                tried = Some(version);
                match saved::write(db) {
                    Ok(true) => {
                        if let Some(new) = Saved::open(db) {
                            version = new.version;
                            saved = Some(self.follow(new));
                            look = true;
                        }
                    }
                    // Another window is writing it.
                    Ok(false) => tried = None,
                    Err(e) => eprintln!("Could not save the search index: {e}"),
                }
            }
            if self.pause() {
                saved = None;
                version = self.reload(db);
                continue;
            }
            let Some(now) = generation(db).ok().filter(|now| *now != version) else {
                continue;
            };
            match saved.as_ref().map(|s| s.next(db)) {
                Some(Ok(Next::Same)) => version = now,
                Some(Ok(Next::Changed(new))) => {
                    version = new.version;
                    saved = Some(self.follow(*new));
                }
                Some(Err(_)) => {}
                Some(Ok(Next::Outdated)) | None => {
                    if let Ok((now, index)) = read_all(db, 1) {
                        version = now;
                        saved = None;
                        self.set(index, Ready::All);
                    }
                }
            }
        }
    }
    /// Load everything as if there had been no file.
    fn reload(&self, db: &Connection) -> i64 {
        saved::discard();
        self.read(db).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1)
        })
    }
    fn follow(&self, saved: Saved) -> Arc<Saved> {
        let saved = Arc::new(saved);
        self.put(Catalog::Saved(saved.clone()), Ready::All);
        saved
    }
    /// Wait a second, or less if a search of the saved index failed. True if one did.
    fn pause(&self) -> bool {
        let state = self.0 .0.lock().unwrap();
        let fine = |s: &mut State| !s.broken;
        let second = Duration::from_secs(1);
        let (mut state, _) = self.0 .1.wait_timeout_while(state, second, fine).unwrap();
        std::mem::take(&mut state.broken)
    }
    /// Stop using the saved index. Searches wait until everything is loaded.
    /// Another index that took its place in the meantime stays.
    pub fn give_up(&self, failed: &Catalog) {
        self.change(|state| {
            let same = match (&state.index, failed) {
                (Catalog::Saved(a), Catalog::Saved(b)) => a.shares_file(b),
                _ => false,
            };
            if same {
                state.broken = true;
                state.ready = Ready::Nothing;
                state.index = Catalog::Loaded(Default::default());
            }
        });
    }
    fn watch(&self, db: &Connection, mut version: i64) {
        loop {
            thread::sleep(Duration::from_secs(1));
            if generation(db).is_ok_and(|now| now != version) {
                // On a read error the old index stays and the next pass retries. One thread
                // is enough, because the old index keeps answering.
                if let Ok((now, index)) = read_all(db, 1) {
                    version = now;
                    self.set(index, Ready::All);
                }
            }
        }
    }
    fn change(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.0 .0.lock().unwrap());
        self.0 .1.notify_all();
    }
    fn set(&self, index: Index, ready: Ready) {
        self.put(Catalog::Loaded(Arc::new(index)), ready);
    }
    fn put(&self, mut index: Catalog, ready: Ready) {
        self.change(|state| {
            std::mem::swap(&mut state.index, &mut index);
            state.ready = ready;
        });
        // The old index is freed here, after searches can use the new one.
    }
    fn finish(&self, rest: Index, copied: &HashSet<String>) {
        let mut state = self.0 .0.lock().unwrap();
        loop {
            // A search can hold on to the index for a few milliseconds.
            if let Catalog::Loaded(index) = &mut state.index {
                if let Some(index) = Arc::get_mut(index) {
                    complete(index, rest, copied);
                    break;
                }
            }
            state = self
                .0
                 .1
                .wait_timeout(state, Duration::from_millis(2))
                .unwrap()
                .0;
        }
        state.ready = Ready::All;
        self.0 .1.notify_all();
    }
    pub fn get(&self) -> Catalog {
        self.0 .0.lock().unwrap().index.clone()
    }
    /// All records in memory, for clients that called load().
    pub fn loaded(&self) -> Arc<Index> {
        match self.get() {
            Catalog::Loaded(index) => index,
            Catalog::Saved(_) => unreachable!("load() never opens the saved index"),
        }
    }
    /// The current index if this much is ready. Asking for both at once matters, because
    /// a damaged index can be taken away at any time.
    pub fn ready(&self, wanted: Ready) -> Option<Catalog> {
        let state = self.0 .0.lock().unwrap();
        (state.ready >= wanted).then(|| state.index.clone())
    }
    /// Whether searches may have to wait for records of other computers.
    pub fn has_copies(&self) -> bool {
        self.0 .0.lock().unwrap().sample || has_copies()
    }
    /// Wait until this much is ready, or until the time is up. Says what is ready then.
    pub fn wait(&self, wanted: Ready, limit: Duration) -> Ready {
        let state = self.0 .0.lock().unwrap();
        let short = |s: &mut State| s.ready < wanted;
        let (state, _) = self.0 .1.wait_timeout_while(state, limit, short).unwrap();
        state.ready
    }
}

fn threads() -> usize {
    thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 8))
}

#[test]
fn paths_on_another_computer_open_over_ssh() {
    let open = |snapshot: &str| {
        let mut links = json!({"File":"file:///work/a.md","Original":"https://example.org/"});
        open_locally(&mut links, other_computer(snapshot));
        links
    };
    let here = open("local:Files");
    assert_eq!(here["VS Code"], "vscode://file/work/a.md");
    assert_eq!(here["File"], "file:///work/a.md");
    let there = open("peer:server:Files");
    assert_eq!(
        there["VS Code"],
        "vscode://vscode-remote/ssh-remote+server/work/a.md"
    );
    assert!(there["File"].is_null() && there["Original"].is_string());
    assert!(open("copy:server:Files")["File"].is_null());
    assert!(open("earlier:Files")["File"].is_string());
}
