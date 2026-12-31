// Reads the catalog written by store.py. Every client goes through this file.
use super::{missing, Index};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    env, fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{mpsc, Arc, Condvar, Mutex},
    thread,
    time::Duration,
};

/// Keep in step with home() in store.py.
pub fn home() -> PathBuf {
    let set = |key: &str| env::var_os(key).filter(|v| !v.is_empty());
    if let Some(path) = set("RECALL_HOME") {
        return path.into();
    }
    let user = PathBuf::from(set("HOME").unwrap_or_default());
    if cfg!(target_os = "macos") {
        return user.join("Library/Application Support/Recall/local");
    }
    set("XDG_DATA_HOME")
        .map_or(user.join(".local/share"), PathBuf::from)
        .join("recall")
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
    packaged().map_or(env!("CARGO_MANIFEST_DIR").into(), |r| r.join("app"))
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
fn aliases() -> Vec<(String, String)> {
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

fn open() -> rusqlite::Result<Connection> {
    let db = Connection::open_with_flags(
        home().join("recall.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.busy_timeout(Duration::from_secs(30))?;
    db.pragma_update(None, "query_only", true)?;
    Ok(db)
}

/// The computer a record was copied from, by SSH name for peers. See copied in store.py.
fn other_computer(snapshot: &str) -> Option<&str> {
    let mut parts = snapshot.split(':');
    matches!(parts.next()?, "peer" | "copy").then(|| parts.next())?
}

/// The same question in SQL, for a column that names the snapshot.
fn away(column: &str) -> String {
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

fn generation(db: &Connection) -> rusqlite::Result<i64> {
    db.query_row("SELECT generation FROM state", [], |r| r.get(0))
}

/// Records whose app no longer lists them, with the time that was noticed. A copy
/// that another snapshot still finds is not lost. Stores from before have no table.
fn lost(db: &Connection) -> HashMap<i64, i64> {
    let rows = db.prepare(
        "SELECT l.id, l.since FROM lost l JOIN records r ON r.id = l.id WHERE NOT EXISTS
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

fn mark_missing(index: &mut Index) {
    let user = env::var_os("HOME").unwrap_or_default();
    missing::mark(index, Path::new(&user));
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
    let notices = missing::notices(&problems(&db));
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

/// Join the records of other computers to the ones here. A device lists its files only
/// when some were copied from it.
fn complete(index: &mut Index, rest: Index, copied: &HashSet<String>) {
    index.append(rest);
    for doc in &mut index.docs {
        let name = doc.meta["uid"].as_str().unwrap_or("").to_owned();
        if doc.meta["source"] == "Devices" && copied.contains(&name) {
            doc.meta["links"]["Show"] = json!(format!("device:{name}"));
        }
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
    let places = super::PLACES.map(|p| format!("'{p}'")).join(",");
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
    for doc in missing::notices(&problems(&db)) {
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
        let quick = "SELECT 1 FROM sqlite_master WHERE name='by_updated'";
        db.query_row(quick, [], |_| Ok(())).ok()?;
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
            return Err(io::Error::other("Could not prepare the Recall store"));
        }
    }
    Ok(())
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
    index: Arc<Index>,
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
        let index = Arc::new(index);
        Self(Arc::new((
            Mutex::new(State {
                index,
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
        prepare()?;
        let db = open().map_err(io::Error::other)?;
        let (version, index) = read_all(&db, threads()).map_err(io::Error::other)?;
        let live = Self::fixed(index);
        if watch {
            let target = live.clone();
            thread::spawn(move || target.watch(&db, version));
        }
        Ok(live)
    }
    /// Load in the background. The process ends if there is nothing to search.
    pub fn start() -> Self {
        let live = Self::new(Index::default(), Ready::Nothing);
        let target = live.clone();
        thread::spawn(move || {
            let load = || {
                prepare()?;
                let db = open().map_err(io::Error::other)?;
                let version = read(
                    &db,
                    threads(),
                    |here| target.set(here, Ready::Here),
                    |rest, copied| target.finish(rest, &copied),
                )
                .map_err(io::Error::other)?;
                // The packaged app scans when it opens, so it may start with nothing.
                if target.get().docs.is_empty() && packaged().is_none() {
                    return Err(io::Error::other("Run recall refresh first"));
                }
                Ok((db, version))
            };
            match load() {
                Ok((db, version)) => target.watch(&db, version),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1)
                }
            }
        });
        live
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
        let mut index = Arc::new(index);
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
            if let Some(index) = Arc::get_mut(&mut state.index) {
                complete(index, rest, copied);
                break;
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
    pub fn get(&self) -> Arc<Index> {
        self.0 .0.lock().unwrap().index.clone()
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
