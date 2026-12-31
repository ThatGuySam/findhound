//! Keeps the saved index in step with the store. The file holds the store as it was at
//! one moment. Records that changed since then are hidden there and kept in a small
//! index in memory. The words of a result come from the store, not from the file.
use super::{
    fast::{self, Fast, Group, Now, Scratch},
    missing::{self, Seen},
    store, Index,
};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    panic::{catch_unwind, AssertUnwindSafe},
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// Write a new file once this many conversations have changed.
const MANY: usize = 1000;
/// More threads were slower on a laptop with 12 cores.
const THREADS: usize = 4;
/// A slot is the place of a result in the order of the catalog, for ties. Its low bits
/// are the position in the small index, or all ones for a record of the file.
const LOW: u32 = 20;
const FILE: usize = (1 << LOW) - 1;

fn path(end: &str) -> PathBuf {
    store::home().join(format!("search.{end}"))
}

/// Everything besides the store that decides what the file holds. Any change in the
/// code counts, so nobody has to remember to raise a version.
fn stamp() -> io::Result<Value> {
    let code = [
        include_str!("fast.rs"),
        include_str!("main.rs"),
        include_str!("missing.rs"),
        include_str!("saved.rs"),
        include_str!("store.rs"),
        include_str!("tags.rs"),
    ];
    let code = code.map(|text| fast::hash(text.as_bytes()));
    let store = fs::metadata(store::home().join("recall.sqlite"))?;
    Ok(json!({
        "code": format!("{code:x?}"),
        "aliases": store::aliases(),
        "store": format!("{}:{}", store.dev(), store.ino()),
    }))
}

/// Open the file if it belongs to this store and this version of Findhound.
fn current(db: &Connection) -> io::Result<Fast> {
    let file = Fast::open(&path("index"))?;
    let wanted = stamp()?;
    let same = wanted
        .as_object()
        .is_some_and(|all| all.iter().all(|(key, value)| file.stamp[key] == *value));
    let last = store::last_change(db).map_err(io::Error::other)?;
    // A store put back from a backup can be older than the file.
    if !same || file.stamp["changed"].as_i64().is_none_or(|n| n > last) {
        return Err(io::Error::other("The saved index is out of date"));
    }
    Ok(file)
}

fn changes(db: &Connection, file: &Fast) -> rusqlite::Result<usize> {
    let since = file.stamp["changed"].as_i64();
    db.query_row("SELECT count(*) FROM changed WHERE n>?", [since], |r| {
        r.get::<_, i64>(0).map(|n| n as usize)
    })
}

/// With more changes than this, reading everything takes no longer.
fn most(file: &Fast) -> usize {
    MANY.max(file.n / 4).min(FILE - 100)
}

/// Write the file again if it is needed. False if another process is doing that.
pub fn write(db: &Connection) -> io::Result<bool> {
    let private = |end: &str| {
        let mut how = OpenOptions::new();
        how.write(true).create(true).truncate(true).mode(0o600);
        how.open(path(end))
    };
    // The lock ends with this process, whatever happens to it.
    let lock = private("lock")?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => return Ok(false),
        Err(fs::TryLockError::Error(e)) => return Err(e),
    }
    let fine = |file: Fast| {
        changes(db, &file).is_ok_and(|n| n <= MANY) && file.intact().is_ok_and(|same| same)
    };
    if current(db).is_ok_and(fine) {
        return Ok(true);
    }
    let made = || {
        let out = private("tmp")?;
        let store = store::home().join("recall.sqlite");
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let threads = cores.div_ceil(2).min(THREADS);
        let seen = Seen::new(&store::user());
        fast::build(&store, &out, threads, &store::aliases(), &seen, stamp()?)?;
        // Without this a power cut could leave a file with the right name and no data.
        out.sync_all()?;
        fs::rename(path("tmp"), path("index"))?;
        File::open(store::home())?.sync_all()
    };
    // A mistake in here must not end the thread that keeps the results current.
    let result = catch_unwind(AssertUnwindSafe(made))
        .unwrap_or_else(|_| Err(io::Error::other("The index could not be built")));
    if result.is_err() {
        let _ = fs::remove_file(path("tmp"));
    }
    result.map(|()| true)
}

/// The saved index and what has changed since. A change makes a new one of these.
pub struct Saved {
    file: Arc<Fast>,
    scratch: Arc<Mutex<Scratch>>,
    db: Arc<Mutex<Connection>>,
    alive: Option<Vec<u8>>,
    why: Vec<u8>,
    small: Index,
    slots: Vec<usize>,
    lost: HashMap<i64, i64>,
    /// Other computers that some records came from.
    copied: HashSet<String>,
    notices: Vec<Value>,
    last: i64,
    /// Version of the store that this describes.
    pub version: i64,
    pub changes: usize,
}

/// What a change of the store means for the saved index.
pub enum Next {
    Same,
    Changed(Box<Saved>),
    /// Only a new file will do.
    Outdated,
}

impl Saved {
    /// None if there is no file for this store, or so much has changed that reading
    /// everything takes no longer.
    pub fn open(db: &Connection) -> Option<Self> {
        let file = current(db).ok()?;
        if changes(db, &file).ok()? > most(&file) {
            return None;
        }
        let reader = store::open().ok()?;
        let reader = Arc::new(Mutex::new(reader));
        let new = || Self::new(db, Arc::new(file), Default::default(), reader, false).ok();
        // A damaged file can name records that it doesn't have.
        catch_unwind(AssertUnwindSafe(new)).ok()?
    }
    /// The same with files that went missing or came back.
    pub fn marked(&self, db: &Connection) -> rusqlite::Result<Self> {
        let (file, scratch, reader) = (&self.file, &self.scratch, &self.db);
        Self::new(db, file.clone(), scratch.clone(), reader.clone(), true)
    }
    pub fn next(&self, db: &Connection) -> rusqlite::Result<Next> {
        if self.file.stamp["aliases"] != json!(store::aliases()) {
            return Ok(Next::Outdated);
        }
        let last = store::last_change(db)?;
        if last == self.last && store::notices(db) == self.notices {
            return Ok(Next::Same);
        }
        if changes(db, &self.file)? > most(&self.file) {
            return Ok(Next::Outdated);
        }
        Ok(Next::Changed(Box::new(self.marked(db)?)))
    }
    fn new(
        db: &Connection,
        file: Arc<Fast>,
        scratch: Arc<Mutex<Scratch>>,
        reader: Arc<Mutex<Connection>>,
        look: bool,
    ) -> rusqlite::Result<Self> {
        let db = db.unchecked_transaction()?;
        let version = store::generation(&db)?;
        let last = store::last_change(&db)?;
        let lost = store::lost(&db);
        let notices = store::notices(&db);
        let mut seen = None;
        let mut why = file.why().to_vec();
        if look {
            let seen = seen.insert(Seen::new(&store::user()));
            store::markable(&db, &lost, |place, doc| {
                if let Ok(i) = position(&file, place) {
                    why[i] = seen.why(doc);
                }
            })?;
        }
        // The newest copy of every conversation that changed, in the order of the catalog.
        let mut alive: Option<Vec<u8>> = None;
        let mut fresh = vec![];
        let mut all = db.prepare("SELECT identity FROM changed WHERE n>?")?;
        let mut rows = all.query([file.stamp["changed"].as_i64()])?;
        let mut changes = 0;
        while let Some(r) = rows.next()? {
            changes += 1;
            let identity = r.get_ref(0)?.as_str()?;
            for i in file.of(identity) {
                alive.get_or_insert_with(|| vec![1; file.n])[i] = 0;
            }
            if let Some(id) = store::winner(&db, identity)? {
                fresh.extend(store::record(&db, id, &lost)?);
            }
        }
        fresh.sort_by(|a, b| a.order().cmp(&b.order()));
        let mut small = Index {
            aliases: store::aliases(),
            ..Default::default()
        };
        let mut slots = vec![];
        let mut copied = HashSet::new();
        let ends = file.groups.iter().skip(1).map(|g| g.start).chain([file.n]);
        for (g, end) in file.groups.iter().zip(ends) {
            if let Some(name) = store::other_computer(&g.snapshot) {
                let some = |a: &Vec<u8>| a[g.start..end].contains(&1);
                if alive.as_ref().is_none_or(some) {
                    copied.insert(name.to_owned());
                }
            }
        }
        // What Findhound needs from the person comes after this computer's records.
        let mut waiting = Some(&notices);
        let mut add = |doc: Value, at: usize, small: &mut Index| {
            slots.push(at << LOW | small.docs.len());
            small.add(doc);
        };
        for found in fresh {
            if found.away() {
                for doc in waiting.take().into_iter().flatten() {
                    add(doc.clone(), file.first_away, &mut small);
                }
                copied.extend(store::other_computer(found.snapshot()).map(String::from));
            }
            let at = position(&file, found.order()).unwrap_or_else(|i| i);
            let mut doc = found.record();
            let source = doc["source"].as_str().unwrap_or("");
            if missing::possible(source) || doc["lost"] != 0 {
                let seen = seen.get_or_insert_with(|| Seen::new(&store::user()));
                let why = seen.why(&doc);
                missing::apply(&mut doc, why);
            }
            add(doc, at, &mut small);
        }
        for doc in waiting.into_iter().flatten() {
            add(doc.clone(), file.first_away, &mut small);
        }
        for doc in &mut small.docs {
            store::link_device(&mut doc.meta, &copied);
        }
        drop(rows);
        drop(all);
        Ok(Self {
            alive,
            why,
            small,
            slots,
            lost,
            copied,
            notices,
            last,
            version,
            changes,
            file,
            scratch,
            db: reader,
        })
    }
    pub fn shares_file(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.file, &other.file)
    }
    /// Whether the file still holds what was written.
    pub fn intact(&self) -> bool {
        self.file.intact().unwrap_or(false)
    }
    /// Whether a new file is worth writing.
    pub fn worn(&self) -> bool {
        self.changes > MANY
    }
    pub fn len(&self) -> usize {
        let gone = |a: &Vec<u8>| a.iter().filter(|x| **x == 0).count();
        self.file.n - self.alive.as_ref().map_or(0, gone) + self.small.docs.len()
    }
    /// Compare with the store itself, in case a change went unnoticed. None if the
    /// store has moved on.
    pub fn agrees(&self, db: &Connection) -> rusqlite::Result<Option<bool>> {
        let db = db.unchecked_transaction()?;
        if store::generation(&db)? != self.version {
            return Ok(None);
        }
        let mut sums = (self.notices.len() as i64, 0i64);
        sums.0 = self.len() as i64 - sums.0;
        let still = |i: &usize| self.alive.as_ref().is_none_or(|a| a[*i] == 1);
        for i in (0..self.file.n).filter(still) {
            sums.1 = sums.1.wrapping_add(self.file.updated()[i]);
        }
        for doc in &self.small.docs {
            sums.1 = sums.1.wrapping_add(doc.updated);
        }
        let sql = "SELECT count(*),coalesce(sum(updated),0) FROM catalog";
        let real = db.query_row(sql, [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(Some(real == sums))
    }
    /// Score, time and slot, best first. See Index::ranked.
    pub fn ranked(&self, query: &str, limit: usize) -> Vec<(usize, i64, usize)> {
        let now = Now {
            alive: self.alive.as_deref(),
            why: &self.why,
        };
        // Working memory only, so it is no worse after a search that failed.
        let mut scratch = self.scratch.lock().unwrap_or_else(|e| e.into_inner());
        let mut hits = self.file.ranked(&mut scratch, &now, query, limit);
        for hit in &mut hits {
            hit.2 = hit.2 << LOW | FILE;
        }
        if !self.small.docs.is_empty() {
            let more = self.small.places(query, "", limit).into_iter();
            hits.extend(more.map(|(score, updated, i)| (score, updated, self.slots[i])));
            hits.sort_unstable_by(|a, b| b.cmp(a));
            hits.truncate(limit);
        }
        hits
    }
    /// The records in these slots, or None for one that was deleted a moment ago.
    pub fn docs(&self, slots: impl Iterator<Item = usize>) -> Vec<Option<Value>> {
        let db = self.db.lock().unwrap_or_else(|e| e.into_inner());
        // One transaction for all, because starting one takes longer than reading a row.
        let _view = db.unchecked_transaction();
        slots.map(|slot| self.doc(&db, slot)).collect()
    }
    fn doc(&self, db: &Connection, slot: usize) -> Option<Value> {
        if slot & FILE != FILE {
            return Some(self.small.docs[slot & FILE].meta.clone());
        }
        let i = slot >> LOW;
        let found = store::record(db, self.file.ids()[i], &self.lost).ok()??;
        // SQLite can give the number of a deleted record to a new one.
        if fast::hash(found.identity().as_bytes()) != self.file.who()[i] {
            return None;
        }
        let mut doc = found.record();
        missing::apply(&mut doc, self.why[i]);
        super::lengthen(&mut doc);
        super::tidy(&mut doc);
        store::link_device(&mut doc, &self.copied);
        Some(doc)
    }
    /// The first record with this ID that fits, in the order of the catalog.
    pub fn with_uid(&self, uid: &str, fits: impl Fn(&Value) -> bool) -> Option<(usize, Value)> {
        let old = self
            .file
            .with_uid(uid)
            .filter(|i| self.alive.as_ref().is_none_or(|a| a[*i] == 1))
            .map(|i| i << LOW | FILE)
            .find_map(|slot| {
                Some((slot, self.docs([slot].into_iter()).pop()??)).filter(|x| fits(&x.1))
            });
        let new = self.small.docs.iter().position(|d| fits(&d.meta));
        let new = new.map(|i| (self.slots[i], self.small.docs[i].meta.clone()));
        [old, new].into_iter().flatten().min_by_key(|x| x.0)
    }
}

/// Where a record is in the file, or where it would be.
fn position(file: &Fast, place: (bool, i64, &str, i64)) -> Result<usize, usize> {
    let (away, rank, snapshot, id) = place;
    let key = |g: &Group| (g.away, g.rank);
    let at = file
        .groups
        .partition_point(|g| (key(g), g.snapshot.as_str()) < ((away, rank), snapshot));
    let Some(group) = file.groups.get(at) else {
        return Err(file.n);
    };
    if (key(group), group.snapshot.as_str()) != ((away, rank), snapshot) {
        return Err(group.start);
    }
    let end = file.groups.get(at + 1).map_or(file.n, |g| g.start);
    let ids = &file.ids()[group.start..end];
    match ids.binary_search(&id) {
        Ok(i) => Ok(group.start + i),
        Err(i) => Err(group.start + i),
    }
}

/// `finder index` writes the file, so that the next window doesn't have to.
pub fn save() -> io::Result<()> {
    let db = store::ready()?;
    write(&db).map(drop)
}

/// Remove a file that turned out to be wrong.
pub fn discard() {
    let _ = fs::remove_file(path("index"));
}
