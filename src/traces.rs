//! Conversations that match by what an agent did inside them. steps.py keeps the index, and
//! only after someone ran `findhound traces --scan`. A conversation is listed once: a match
//! inside it, or inside a helper agent it started, leads to the row it already has.
use super::{store, tags, words, Value};
use rusqlite::{Connection, OpenFlags};
use serde_json::json;
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    env,
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

/// A window searches after each letter, so it can't wait as long as a command.
pub const TYPING: Duration = Duration::from_millis(150);
pub const COMMAND: Duration = Duration::from_millis(1500);
/// More would bury the conversations that match some of the words.
const ROWS: usize = 40;
/// Longer lines hold pictures or whole files.
const LINE: u64 = 4 << 20;
const AROUND: usize = 300;
/// Keep in step with HIDE in steps.py.
const HIDE: [&str; 7] = [
    "bearer ",
    "sk-",
    "token=",
    "private key",
    "password=",
    "api_key",
    "secret=",
];

struct Run {
    id: i64,
    last: i64,
    source: String,
    uid: String,
    parent: String,
    person: bool,
    ended: i64,
}

/// A conversation, and the step in it or in one of its helpers that holds every word.
struct Match {
    source: String,
    uid: String,
    person: bool,
    ended: i64,
    run: i64,
    step: i64,
    helper: bool,
}

/// What to ask the index: every word, where the last one may still be unfinished.
fn question(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let terms: Vec<_> = words(&lower).take(16).collect();
    if !terms.iter().any(|t| t.chars().count() >= 3) {
        return None;
    }
    let mut ask = terms
        .iter()
        .map(|t| format!("\"{t}\""))
        .collect::<Vec<_>>()
        .join(" ");
    if terms.last().is_some_and(|t| t.chars().count() >= 4) {
        ask.push('*');
    }
    Some(ask)
}

fn open(path: &Path) -> Option<Connection> {
    // SQLite would make the file, and a search must not.
    path.exists().then_some(())?;
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(path, flags).ok()?;
    db.pragma_update(None, "query_only", true).ok()?;
    Some(db)
}

fn runs(db: &Connection) -> rusqlite::Result<Vec<Run>> {
    // An index from before this column has an error here and is left out of searches.
    let sql = "SELECT id,last,source,uid,parent,prompts>0,ended FROM runs
        WHERE last>0 ORDER BY last";
    let mut all = db.prepare(sql)?;
    let rows = all.query_map([], |r| {
        Ok(Run {
            id: r.get(0)?,
            last: r.get(1)?,
            source: r.get(2)?,
            uid: r.get(3)?,
            parent: r.get(4)?,
            person: r.get(5)?,
            ended: r.get(6)?,
        })
    })?;
    rows.collect()
}

// A typed search can reuse session metadata, never matches or excerpts.
// SQLite data_version is meaningful only on the connection that read it.
struct Reader {
    path: PathBuf,
    file: (u64, u64, u32, u32, u32),
    db: Connection,
    version: Option<i64>,
    family: Family,
}

thread_local! {
    static READER: Cell<Option<Reader>> = const { Cell::new(None) };
}

fn reader(path: &Path) -> Option<Reader> {
    let previous = READER.take();
    let meta = path.metadata().ok()?;
    let file = (meta.dev(), meta.ino(), meta.mode(), meta.uid(), meta.gid());
    if let Some(r) = previous.filter(|r| r.path == path && r.file == file) {
        return Some(r);
    }
    let db = open(path)?;
    Some(Reader {
        path: path.into(),
        file,
        db,
        version: None,
        family: Family::default(),
    })
}

/// All sessions, and which of them started which.
#[derive(Default)]
struct Family {
    runs: Vec<Run>,
    // Only helper sessions need parent lookup. Keep row numbers, not a
    // second copy of every UID and source string, between keystrokes.
    parents: HashMap<usize, usize>,
    helpers: Vec<usize>,
}

impl Family {
    fn new(runs: Vec<Run>) -> Self {
        let mut parents = HashMap::new();
        let mut helpers = Vec::new();
        if runs.iter().any(|r| !r.parent.is_empty()) {
            let known: HashMap<_, _> = runs
                .iter()
                .enumerate()
                .map(|(i, r)| ((r.source.as_str(), r.uid.as_str()), i))
                .collect();
            for (i, r) in runs
                .iter()
                .enumerate()
                .filter(|(_, r)| !r.parent.is_empty())
            {
                let source = r.source.as_str();
                if let Some(&parent) = known.get(&(source, r.parent.as_str())) {
                    parents.insert(i, parent);
                }
                // A later row for this UID supersedes its earlier role.
                if known.get(&(source, r.uid.as_str())) == Some(&i) {
                    helpers.push(i);
                }
            }
            helpers.sort_unstable_by_key(|&i| (&runs[i].source, &runs[i].uid));
        }
        Self {
            runs,
            parents,
            helpers,
        }
    }

    fn top(&self, mut i: usize) -> (&str, bool) {
        let mut seen = HashSet::new();
        loop {
            let run = &self.runs[i];
            if run.parent.is_empty() {
                return (&run.uid, run.person);
            }
            seen.insert(run.uid.as_str());
            if seen.contains(run.parent.as_str()) {
                return (&run.uid, run.person);
            }
            let Some(&parent) = self.parents.get(&i) else {
                return (&run.parent, false);
            };
            i = parent;
        }
    }

    fn starter(&self, source: &str, uid: &str) -> Option<&str> {
        let pos = self
            .helpers
            .binary_search_by(|&i| {
                let run = &self.runs[i];
                (run.source.as_str(), run.uid.as_str()).cmp(&(source, uid))
            })
            .ok()?;
        let top = self.top(self.helpers[pos]).0;
        (top != uid).then_some(top)
    }
}

/// Conversations with a step that holds every word. Those a person wrote in come first,
/// then the newest. When time is up, this is what was found until then.
fn matches(
    db: &Connection,
    family: &Family,
    ask: &str,
    until: Instant,
) -> rusqlite::Result<Vec<Match>> {
    let runs = &family.runs;
    let mut steps =
        db.prepare("SELECT rowid FROM words WHERE words MATCH ? ORDER BY rowid DESC")?;
    let mut found: HashMap<usize, i64> = HashMap::new();
    let mut rows = steps.query([ask])?;
    // An interrupted search ends with an error, and what came before it still counts.
    while let Ok(Some(row)) = rows.next() {
        let step: i64 = row.get(0)?;
        // Each session's steps were numbered in one go, so the last one tells them apart.
        let i = runs.partition_point(|r| r.last < step);
        if i < runs.len() {
            found.entry(i).or_insert(step);
        }
        if Instant::now() > until {
            break;
        }
    }
    let mut threads: HashMap<(&str, &str), Match> = HashMap::new();
    for (i, step) in found {
        let run = &runs[i];
        let (uid, person) = family.top(i);
        let new = Match {
            source: run.source.clone(),
            uid: uid.to_owned(),
            person,
            ended: run.ended,
            run: run.id,
            step,
            helper: uid != run.uid,
        };
        let key = (run.source.as_str(), uid);
        // Its own steps say more about a conversation than those of its helpers.
        let better = |old: &Match| (!new.helper, new.ended) > (!old.helper, old.ended);
        if threads.get(&key).is_none_or(better) {
            threads.insert(key, new);
        }
    }
    let mut threads: Vec<_> = threads.into_values().collect();
    threads.sort_by(|a, b| (b.person, b.ended, &b.uid).cmp(&(a.person, a.ended, &a.uid)));
    Ok(threads)
}

fn id(doc: &Value) -> (String, String) {
    let get = |k: &str| doc[k].as_str().unwrap_or("").to_owned();
    (get("source"), get("uid"))
}

/// Put the conversation that started a helper agent in the place of that helper.
fn gather(
    docs: Vec<Value>,
    family: &Family,
    find: impl Fn(&str, &str) -> Option<Value>,
) -> Vec<Value> {
    let listed: HashSet<_> = docs.iter().map(id).collect();
    let mut shown = HashSet::new();
    let mut out = vec![];
    for doc in docs {
        let (source, uid) = id(&doc);
        let Some(top) = family.starter(&source, &uid) else {
            out.push(doc);
            continue;
        };
        let key = (source, top.to_owned());
        if listed.contains(&key) || shown.contains(&key) {
            continue;
        }
        // A helper whose starter is gone is all there is.
        let Some(mut starter) = find(&key.0, top) else {
            out.push(doc);
            continue;
        };
        starter["text"] = doc["text"].clone();
        starter["found"] = "In a helper agent".into();
        shown.insert(key);
        out.push(starter);
    }
    out
}

/// Every text inside a record.
fn texts<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    match value {
        Value::String(s) => out.push(s),
        Value::Array(all) => all.iter().for_each(|v| texts(v, out)),
        Value::Object(all) => all.values().for_each(|v| texts(v, out)),
        _ => (),
    }
}

fn secret(text: &str) -> bool {
    let text = text.to_lowercase();
    HIDE.iter().any(|mark| {
        text.match_indices(mark)
            // A "task-list" is not a key.
            .any(|(i, _)| *mark != "sk-" || !text[..i].ends_with(char::is_alphanumeric))
    })
}

/// The words around the match, read back from the transcript. None if the file has gone,
/// has changed, is compressed or may show a password there.
fn passage(path: &str, at: u64, query: &str) -> Option<String> {
    if path.ends_with(".zst") {
        return None;
    }
    let mut file = File::open(path).ok()?;
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut line = vec![];
    BufReader::new(file.take(LINE))
        .read_until(b'\n', &mut line)
        .ok()?;
    let record: Value = serde_json::from_slice(&line).ok()?;
    let mut all = vec![];
    for part in ["message", "payload", "attachment"] {
        texts(&record[part], &mut all);
    }
    let query = query.to_lowercase();
    let terms: Vec<_> = words(&query).collect();
    let held = |s: &str| {
        let s = s.to_lowercase();
        terms.iter().filter(|t| s.contains(*t)).count()
    };
    let (count, text) =
        all.into_iter()
            .map(|s| (held(s), s))
            .reduce(|a, b| if b.0 > a.0 { b } else { a })?;
    if count == 0 {
        return None;
    }
    let chars: Vec<char> = text.chars().collect();
    // Lower case can change the length of a text, so compare letter by letter.
    let low: Vec<char> = chars
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let first = terms
        .iter()
        .filter_map(|t| {
            let t: Vec<char> = t.chars().collect();
            low.windows(t.len()).position(|w| w == t)
        })
        .min()?;
    let (from, to) = (first.saturating_sub(AROUND), first + 2 * AROUND);
    let shown: String = chars[from..to.min(chars.len())].iter().collect();
    (!secret(&shown)).then_some(shown)
}

/// The record holds every word itself, so it needs no help from its steps.
fn whole(doc: &Value, terms: &[&str]) -> bool {
    let mut all = vec![];
    for part in ["title", "text", "source", "uid", "host", "tags", "links"] {
        texts(&doc[part], &mut all);
    }
    let all: Vec<_> = all.iter().map(|s| s.to_lowercase()).collect();
    terms.iter().all(|t| all.iter().any(|s| s.contains(t)))
}

/// Add conversations that match by their steps to a list of results. They follow those that
/// hold every word themselves and come before those that hold only some.
pub fn add(
    query: &str,
    docs: Vec<Value>,
    limit: usize,
    time: Duration,
    find: impl Fn(&str, &str) -> Option<Value>,
) -> Vec<Value> {
    let off = |key: &str, value: &str| env::var(key).as_deref() == Ok(value);
    if off("FINDHOUND_TRACES", "0") || off("FINDHOUND_DEMO", "1") {
        READER.set(None);
        return docs;
    }
    join(
        &store::home().join("traces.sqlite"),
        query,
        docs,
        limit,
        time,
        find,
    )
}

fn join(
    path: &Path,
    query: &str,
    docs: Vec<Value>,
    limit: usize,
    time: Duration,
    find: impl Fn(&str, &str) -> Option<Value>,
) -> Vec<Value> {
    let (text, filters) = tags::parse(query);
    let Some(ask) = question(&text) else {
        return docs;
    };
    let request = Request {
        text,
        filters,
        ask,
        limit,
        time,
    };
    if time != TYPING {
        let Some(db) = open(path) else { return docs };
        let Ok(rows) = runs(&db) else { return docs };
        return complete(&db, &Family::new(rows), request, docs, find);
    }
    let Some(mut r) = reader(path) else {
        return docs;
    };
    // Pin one snapshot before inspecting its version. A concurrent commit
    // will be visible to the next search, including when the DB uses WAL.
    let Ok(tx) = r.db.unchecked_transaction() else {
        return docs;
    };
    let Ok(version) = tx.query_row("PRAGMA data_version", [], |row| row.get::<_, i64>(0)) else {
        return docs;
    };
    #[cfg(all(test, feature = "engine-study"))]
    crate::probe::mark(crate::probe::Step::Open);
    let changed = if r.version != Some(version) {
        let Ok(rows) = runs(&tx) else { return docs };
        Some(rows)
    } else {
        None
    };
    #[cfg(all(test, feature = "engine-study"))]
    crate::probe::mark(crate::probe::Step::Runs);
    if let Some(rows) = changed {
        r.family = Family::new(rows);
        r.version = Some(version);
    }
    let result = complete(&tx, &r.family, request, docs, find);
    if tx.commit().is_ok() {
        READER.set(Some(r));
    }
    result
}

struct Request {
    text: String,
    filters: Vec<tags::Filter>,
    ask: String,
    limit: usize,
    time: Duration,
}

fn complete(
    db: &Connection,
    family: &Family,
    request: Request,
    mut docs: Vec<Value>,
    find: impl Fn(&str, &str) -> Option<Value>,
) -> Vec<Value> {
    let Request {
        text,
        filters,
        ask,
        limit,
        time,
    } = request;
    let lower = text.to_lowercase();
    let terms: Vec<_> = words(&lower).take(16).collect();
    #[cfg(all(test, feature = "engine-study"))]
    crate::probe::mark(crate::probe::Step::Family);
    docs = gather(docs, family, |from, uid| {
        find(from, uid).filter(|d| filters.iter().all(|f| f.accepts(d)))
    });
    // With one word, whatever is listed holds it.
    let place = match terms.len() {
        1 => docs.len(),
        _ => docs.iter().take_while(|d| whole(d, &terms)).count(),
    };
    #[cfg(all(test, feature = "engine-study"))]
    crate::probe::mark(crate::probe::Step::Gather);
    if place >= limit {
        return docs;
    }
    let until = Instant::now() + time;
    let (done, wait) = mpsc::channel::<()>();
    let stop = db.get_interrupt_handle();
    let timer = thread::spawn(move || {
        if wait.recv_timeout(time) == Err(mpsc::RecvTimeoutError::Timeout) {
            stop.interrupt();
        }
    });
    let found = matches(db, family, &ask, until).unwrap_or_default();
    drop(done);
    // A late interrupt must not cancel a later query on the same connection.
    if time == TYPING {
        let _ = timer.join();
    }

    #[cfg(all(test, feature = "engine-study"))]
    crate::probe::mark(crate::probe::Step::Match);
    let mut rest = docs.split_off(place);
    let mut shown: HashSet<_> = docs.iter().map(id).collect();
    let most = ROWS.min(limit - place);
    // Scripts give many sessions the same instructions. The newest stands for all of them.
    let mut alike: HashMap<(String, String), (usize, usize)> = HashMap::new();
    for hit in found {
        if docs.len() - place >= most {
            break;
        }
        if !shown.insert((hit.source.clone(), hit.uid.clone())) {
            continue;
        }
        let sql = "SELECT r.path,r.title,s.at,s.kind FROM steps s JOIN runs r ON r.id=s.run
            WHERE s.id=? AND r.id=?";
        let row = db.query_row(sql, [hit.step, hit.run], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        });
        let Ok((file, title, at, kind)): rusqlite::Result<(String, String, i64, String)> = row
        else {
            continue;
        };
        let listed = rest
            .iter()
            .position(|d| id(d) == (hit.source.clone(), hit.uid.clone()));
        let mut doc = match listed {
            Some(i) => rest.remove(i),
            None => match find(&hit.source, &hit.uid) {
                Some(doc) => doc,
                // Newer than the last refresh. Runs without a person stay out, as they do there.
                None if hit.person && !hit.helper => json!({
                    "source":hit.source,"uid":hit.uid,"title":title,"updated":hit.ended,
                    "key":format!("steps:{}",hit.uid),"host":"","links":{},"tags":{},"text":""}),
                None => continue,
            },
        };
        if !filters.iter().all(|f| f.accepts(&doc)) {
            continue;
        }
        if !hit.person {
            let name = doc["title"].as_str().unwrap_or("").to_owned();
            if let Some((_, more)) = alike.get_mut(&(hit.source.clone(), name.clone())) {
                *more += 1;
                continue;
            }
            alike.insert((hit.source.clone(), name), (docs.len(), 0));
        }
        let part = match kind.as_str() {
            "prompt" => "message",
            "brief" => "instructions",
            "reply" => "reply",
            "call" => "tool call",
            _ => "tool result",
        };
        doc["found"] = match hit.helper {
            true => format!("In a helper agent's {part}"),
            false => format!("In a {part}").replace("a instructions", "its instructions"),
        }
        .into();
        // What a row quotes is the step. Without one it shows only what it is called.
        let quote = (Instant::now() < until)
            .then(|| passage(&file, at as u64, &text))
            .flatten();
        doc["text"] = quote.unwrap_or_default().into();
        docs.push(doc);
    }
    for (i, more) in alike.into_values().filter(|(_, more)| *more > 0) {
        docs[i]["alike"] = more.into();
    }
    docs.append(&mut rest);
    #[cfg(all(test, feature = "engine-study"))]
    crate::probe::mark(crate::probe::Step::Excerpts);
    docs.truncate(limit);
    docs
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    struct Folder(PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Sessions as steps.py saves them: ID, parent, prompts, end and the text of each step.
    fn index(name: &str, sessions: &[(&str, &str, i64, i64, &[(&str, &str)])]) -> Folder {
        let root = env::temp_dir().join(format!("findhound-{name}-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let db = Connection::open(root.join("traces.sqlite")).unwrap();
        db.execute_batch(
            "CREATE TABLE runs(id INTEGER PRIMARY KEY,path,source,uid,parent,title,ended INT,
                prompts INT,last INT);
            CREATE TABLE steps(id INTEGER PRIMARY KEY,run INT,at INT,kind);
            CREATE VIRTUAL TABLE words USING fts5(
                body, content='', contentless_delete=1, tokenize='porter unicode61');",
        )
        .unwrap();
        let mut step = 0;
        for (i, (uid, parent, prompts, ended, steps)) in sessions.iter().enumerate() {
            let path = root.join(uid);
            let mut file = String::new();
            for (kind, text) in *steps {
                step += 1;
                db.execute(
                    "INSERT INTO steps VALUES(?,?,?,?)",
                    (step, i as i64, file.len() as i64, kind),
                )
                .unwrap();
                db.execute("INSERT INTO words(rowid,body) VALUES(?,?)", (step, text))
                    .unwrap();
                file += &json!({"message":{"content":[{"type":"text","text":text}]}}).to_string();
                file.push('\n');
            }
            fs::write(&path, file).unwrap();
            db.execute(
                "INSERT INTO runs VALUES(?,?,'Codex',?,?,?,?,?,?)",
                (
                    i as i64,
                    path.to_str().unwrap(),
                    uid,
                    parent,
                    format!("Run {uid}"),
                    ended,
                    prompts,
                    step,
                ),
            )
            .unwrap();
        }
        Folder(root)
    }

    #[test]
    fn typing_reloads_after_commit_removal_and_replacement() {
        let root = index("watch", &[("first", "", 1, 2, &[("reply", "alder")])]);
        let path = root.0.join("traces.sqlite");
        let lookup = || join(&path, "alder", vec![], 80, TYPING, |_, _| None);
        let writer = Connection::open(&path).unwrap();
        writer.pragma_update(None, "journal_mode", "WAL").unwrap();
        assert_eq!(ids(&lookup()), ["first"]);
        assert_eq!(ids(&lookup()), ["first"]);
        writer.execute("UPDATE runs SET uid='second'", []).unwrap();
        assert_eq!(ids(&lookup()), ["second"]);
        drop(writer);
        READER.set(None);
        let replacement = index("replacement", &[("third", "", 1, 4, &[("reply", "alder")])]);
        let another = index("source", &[("other", "", 1, 3, &[("reply", "alder")])]);
        let file = another.0.join("traces.sqlite");
        let read = || join(&file, "alder", vec![], 80, TYPING, |_, _| None);
        assert_eq!(ids(&read()), ["other"]);
        fs::rename(replacement.0.join("traces.sqlite"), &file).unwrap();
        assert_eq!(ids(&read()), ["third"]);
        fs::remove_file(&file).unwrap();
        assert!(read().is_empty());
    }

    #[test]
    fn typing_keeps_one_wal_snapshot_during_parent_resolution() {
        let root = index(
            "snapshot",
            &[
                ("owner", "", 1, 1, &[("prompt", "garden")]),
                ("agent", "owner", 0, 2, &[("reply", "garden")]),
                ("match", "", 1, 3, &[("reply", "alder")]),
            ],
        );
        let path = root.0.join("traces.sqlite");
        let writer = Connection::open(&path).unwrap();
        writer.pragma_update(None, "journal_mode", "WAL").unwrap();
        writer.busy_timeout(Duration::ZERO).unwrap();
        let lookup = || join(&path, "alder", vec![], 80, TYPING, |_, _| None);
        assert_eq!(ids(&lookup()), ["match"]);
        // gather calls find after validating the cache and before FTS.
        let result = join(
            &path,
            "alder",
            vec![chat("agent", "alder")],
            80,
            TYPING,
            |_, uid| {
                if uid != "owner" {
                    return None;
                }
                writer
                    .execute_batch(
                        "BEGIN;
                UPDATE runs SET parent='' WHERE uid='agent';
                DELETE FROM words WHERE rowid=3;
                COMMIT;",
                    )
                    .unwrap();
                Some(chat(uid, "garden"))
            },
        );
        assert_eq!(ids(&result), ["owner", "match"]);
        assert!(lookup().is_empty());
        let result = join(
            &path,
            "alder",
            vec![chat("agent", "alder")],
            80,
            TYPING,
            |_, uid| Some(chat(uid, "garden")),
        );
        assert_eq!(ids(&result), ["agent"]);
    }

    #[test]
    fn parent_resolution_handles_duplicate_keys_cycles_and_missing_parents() {
        let run = |source: &str, uid: &str, parent: &str, person| Run {
            id: 0,
            last: 1,
            ended: 0,
            source: source.into(),
            uid: uid.into(),
            parent: parent.into(),
            person,
        };
        let family = Family::new(vec![
            run("A", "one", "missing", false),
            run("A", "child", "one", false),
            run("A", "one", "", true),
            run("B", "one", "child", false),
            run("B", "child", "one", true),
            run("A", "self", "self", true),
            run("A", "leaf", "absent", true),
        ]);
        assert_eq!(family.top(0), ("missing", false));
        assert_eq!(family.top(1), ("one", true));
        assert_eq!(family.starter("A", "one"), None);
        assert_eq!(family.starter("A", "child"), Some("one"));
        assert_eq!(family.top(3), ("child", true));
        assert_eq!(family.top(4), ("one", false));
        assert_eq!(family.starter("A", "self"), None);
        assert_eq!(family.top(6), ("absent", false));
    }

    fn chat(uid: &str, text: &str) -> Value {
        json!({"source":"Codex","uid":uid,"title":format!("Chat {uid}"),"text":text,"tags":{"repo":"demo/garden"}})
    }

    fn search(folder: &Folder, query: &str, docs: Vec<Value>, known: &[&str]) -> Vec<Value> {
        let find = |_: &str, uid: &str| known.contains(&uid).then(|| chat(uid, "own words"));
        let path = folder.0.join("traces.sqlite");
        join(&path, query, docs, 80, Duration::from_secs(20), find)
    }

    fn ids(docs: &[Value]) -> Vec<&str> {
        docs.iter().map(|d| d["uid"].as_str().unwrap()).collect()
    }

    #[test]
    fn a_conversation_is_listed_once() {
        let folder = index(
            "once",
            &[
                (
                    "a",
                    "",
                    1,
                    10,
                    &[
                        ("call", "prune the quince tree"),
                        ("result", "quince pruned"),
                    ],
                ),
                ("a1", "a", 0, 50, &[("call", "quince disease")]),
                ("a2", "a1", 0, 60, &[("result", "quince rust")]),
                ("b", "", 1, 20, &[("call", "water the beds")]),
                ("b1", "b", 0, 30, &[("reply", "A quince needs sun")]),
                ("c", "", 0, 90, &[("brief", "check every quince")]),
                ("loop", "loop", 1, 5, &[("prompt", "quince jam")]),
            ],
        );
        let known = ["a", "b", "c", "loop"];
        let found = search(&folder, "quince", vec![], &known);
        // People's conversations first, then the newest. Helpers lead to what started them.
        assert_eq!(ids(&found), ["b", "a", "loop", "c"]);
        assert_eq!(found[0]["found"], "In a helper agent's reply");
        assert_eq!(found[0]["text"], "A quince needs sun");
        assert_eq!(found[1]["found"], "In a tool result");
        assert_eq!(found[3]["found"], "In its instructions");
        // One that is listed for its own words stays as it is.
        let found = search(&folder, "quince", vec![chat("a", "my quince")], &known);
        assert_eq!(ids(&found), ["a", "b", "loop", "c"]);
        assert_eq!(found[0]["text"], "my quince");
        assert!(found[0].get("found").is_none());
    }

    #[test]
    fn listed_helpers_become_what_started_them() {
        let folder = index(
            "helpers",
            &[
                ("a", "", 1, 10, &[("prompt", "pears")]),
                ("a1", "a", 0, 20, &[("call", "plums")]),
                ("a2", "a", 0, 30, &[("call", "plums")]),
                ("lost", "gone", 0, 40, &[("call", "plums")]),
            ],
        );
        let listed = || {
            vec![
                chat("a1", "a quince"),
                chat("lost", "quince"),
                chat("a2", "quince"),
            ]
        };
        let found = search(&folder, "quince", listed(), &["a"]);
        assert_eq!(ids(&found), ["a", "lost"]);
        assert_eq!(found[0]["found"], "In a helper agent");
        assert_eq!(found[0]["text"], "a quince");
        let mut both = listed();
        both.push(chat("a", "my quince"));
        let found = search(&folder, "quince", both, &["a"]);
        assert_eq!(ids(&found), ["lost", "a"]);
        assert_eq!(found[1]["text"], "my quince");
    }

    #[test]
    fn scripted_sessions_with_one_name_share_a_row() {
        let names = ["a", "b", "c"];
        let steps: &[(&str, &str)] = &[("call", "quince")];
        let runs: Vec<_> = (0..3).map(|i| (names[i], "", 0, i as i64, steps)).collect();
        let folder = index("alike", &runs);
        let find = |_: &str, uid: &str| {
            let mut doc = chat(uid, "");
            doc["title"] = "Check the beds".into();
            names.contains(&uid).then_some(doc)
        };
        let path = folder.0.join("traces.sqlite");
        let found = join(&path, "quince", vec![], 80, Duration::from_secs(20), find);
        assert_eq!(ids(&found), ["c"]);
        assert_eq!(found[0]["alike"], 2);
    }

    #[test]
    fn steps_with_every_word_precede_partial_matches() {
        let folder = index(
            "order",
            &[
                ("a", "", 1, 10, &[("call", "prune the quince tree")]),
                ("b", "", 1, 20, &[("call", "quince"), ("call", "prune")]),
            ],
        );
        let docs = vec![
            chat("x", "prune a quince"),
            chat("y", "prune"),
            chat("a", "quince"),
        ];
        let found = search(&folder, "quince prune", docs, &["a", "b"]);
        assert_eq!(ids(&found), ["x", "a", "y"]);
        assert_eq!(found[1]["text"], "prune the quince tree");
    }

    #[test]
    fn filters_and_unknown_sessions() {
        let folder = index(
            "filters",
            &[
                ("a", "", 1, 10, &[("call", "quince")]),
                ("new", "", 1, 20, &[("prompt", "quince")]),
                ("script", "", 0, 30, &[("brief", "quince")]),
            ],
        );
        let find = |q: &str| search(&folder, q, vec![], &["a"]);
        assert_eq!(ids(&find("quince")), ["new", "a"]);
        assert_eq!(find("quince")[0]["title"], "Run new");
        assert_eq!(ids(&find("quince repo:garden")), ["a"]);
        assert!(find("quince repo:other").is_empty());
        for nothing in ["", "q", "repo:garden", "\" AND (", "pear"] {
            assert!(find(nothing).is_empty(), "{nothing}");
        }
        assert_eq!(ids(&find("quin")), ["new", "a"]);
    }

    #[test]
    fn hides_passwords_and_survives_missing_files() {
        let folder = index(
            "hide",
            &[
                ("a", "", 1, 30, &[("result", "quince password=hunter")]),
                ("b", "", 1, 20, &[("result", "quince task-list")]),
                ("c", "", 1, 10, &[("result", "quince")]),
            ],
        );
        fs::remove_file(folder.0.join("c")).unwrap();
        let found = search(&folder, "quince", vec![], &["a", "b", "c"]);
        assert_eq!(ids(&found), ["a", "b", "c"]);
        let texts: Vec<_> = found.iter().map(|d| d["text"].as_str().unwrap()).collect();
        assert_eq!(texts, ["", "quince task-list", ""]);
        let none = Folder(env::temp_dir().join("findhound-no-such-folder"));
        assert_eq!(search(&none, "quince", vec![chat("x", "")], &[]).len(), 1);
        assert!(!none.0.exists());
    }

    #[test]
    fn an_index_without_step_ranges_is_left_out() {
        let folder = index("old", &[("a", "", 1, 30, &[("result", "quince")])]);
        let db = Connection::open(folder.0.join("traces.sqlite")).unwrap();
        db.execute_batch("ALTER TABLE runs DROP COLUMN last")
            .unwrap();
        assert!(search(&folder, "quince", vec![], &["a"]).is_empty());
    }
}
