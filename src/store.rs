// Reads the catalog written by store.py. Every client goes through this file.
use super::{missing, Index};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    env, fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, RwLock},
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

/// The SSH name of the computer a record was copied from. See peer.
fn other_computer(snapshot: &str) -> Option<&str> {
    let mut parts = snapshot.split(':');
    (parts.next()? == "peer").then(|| parts.next())?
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

fn read(db: &Connection) -> rusqlite::Result<(i64, Index)> {
    // One transaction, so the version and the records describe the same moment.
    let db = db.unchecked_transaction()?;
    let version = generation(&db)?;
    let mut index = Index {
        aliases: aliases(),
        ..Default::default()
    };
    let mut all = db.prepare(
        "SELECT key,host,source,uid,title,updated,links,tags,text,snapshot,id FROM catalog ORDER BY rank,snapshot,id",
    )?;
    let lost = lost(&db);
    let mut copied = HashSet::new();
    let mut rows = all.query([])?;
    while let Some(r) = rows.next()? {
        let text = |i: usize| r.get::<_, String>(i);
        let source = text(2)?;
        let mut links: Value = serde_json::from_str(&text(6)?).unwrap_or_default();
        let mut host = text(1)?;
        let snapshot = text(9)?;
        let away = other_computer(&snapshot);
        if let Some(name) = away {
            host = name.to_owned();
            copied.insert(host.clone());
        }
        if matches!(source.as_str(), "Files" | "Sites" | "Projects") {
            open_locally(&mut links, away);
        }
        let tags: Value = serde_json::from_str(&text(7)?).unwrap_or_default();
        let gone = lost.get(&r.get::<_, i64>(10)?).copied().unwrap_or(0);
        index.add(json!({
            "lost": gone, "key": text(0)?, "host": host, "source": source, "uid": text(3)?,
            "title": text(4)?, "updated": r.get::<_, i64>(5)?, "links": links,
            "tags": tags, "text": text(8)?, "away": away.is_some(),
        }));
    }
    // A device lists its files only when some were copied from it.
    for doc in &mut index.docs {
        let name = doc.meta["uid"].as_str().unwrap_or("").to_owned();
        if doc.meta["source"] == "Devices" && copied.contains(&name) {
            doc.meta["links"]["Show"] = json!(format!("device:{name}"));
        }
    }
    let user = env::var_os("HOME").unwrap_or_default();
    missing::mark(&mut index, Path::new(&user));
    for doc in missing::notices(&problems(&db)) {
        index.add(doc);
    }
    Ok((version, index))
}

/// Create the store or import files from before it existed.
fn prepare() -> io::Result<()> {
    let old = || -> Option<bool> {
        let db = open().ok()?;
        generation(&db).ok()?;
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

/// The current index. A watcher swaps in a new one after each catalog change.
#[derive(Clone)]
pub struct Live(Arc<RwLock<Arc<Index>>>);

impl Live {
    pub fn fixed(index: Index) -> Self {
        Self(Arc::new(RwLock::new(Arc::new(index))))
    }
    pub fn load(watch: bool) -> io::Result<Self> {
        prepare()?;
        let db = open().map_err(io::Error::other)?;
        let (mut version, index) = read(&db).map_err(io::Error::other)?;
        let live = Self::fixed(index);
        if watch {
            let target = live.clone();
            thread::spawn(move || loop {
                thread::sleep(Duration::from_secs(1));
                if generation(&db).is_ok_and(|now| now != version) {
                    // On a read error the old index stays and the next pass retries.
                    if let Ok((now, index)) = read(&db) {
                        version = now;
                        *target.0.write().unwrap() = Arc::new(index);
                    }
                }
            });
        }
        Ok(live)
    }
    pub fn get(&self) -> Arc<Index> {
        self.0.read().unwrap().clone()
    }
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
}
