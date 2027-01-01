// Marks conversations whose saved file has left this computer. The apps still list
// them, or an older snapshot does, but nothing can open them.
use super::Index;
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

const CODEX: &str = "Codex's saved file for this conversation is no longer on this computer. It was moved or deleted, for example by a cleanup, so Codex can't open it.";
const CLAUDE: &str = "Claude Code's saved file for this conversation is not on this computer, so it can't be opened. By default, Claude Code deletes conversations after 30 days. The cleanupPeriodDays setting changes that.";

const LOST: &str = "no longer lists this conversation. It vanished together with many others, for example in a cleanup or a failed update, so Findhound kept its own copy. The conversation may not open.";

/// For the sample data in demo mode.
pub const EXAMPLE: &str = CODEX;

/// Lower a missing conversation by less than one matching word is worth, so it
/// loses to similar results but still leads when it is clearly the best match.
pub const PENALTY: usize = 40;

pub fn reason(doc: &Value) -> &str {
    doc["missing"].as_str().unwrap_or("")
}

/// The few words a result shows. The reason itself appears on hover.
pub fn label(doc: &Value) -> &str {
    match doc["source"].as_str() {
        _ if reason(doc).is_empty() => "",
        Some(NOTICE) => "Needs you",
        _ if doc["lost"].as_i64().unwrap_or(0) > 0 => "Findhound's copy only",
        _ => "File missing",
    }
}

/// Source name of a message from Findhound itself.
pub const NOTICE: &str = "Findhound";

/// Part of a problem that choosing a folder can solve. See CHOOSE in locate.py.
pub const CHOOSE: &str = "Choose folder here";

/// One result per app that needs something from the person, with what to do. A
/// problem without a next step fixes itself, so only `findhound store` lists it.
pub fn notices(problems: &[(String, i64, String)]) -> Vec<Value> {
    let mut found: Vec<Value> = vec![];
    for (snapshot, _, problem) in problems {
        let mut lines = problem.lines();
        let (Some(what), Some(next)) = (lines.next(), lines.next()) else {
            continue;
        };
        // The same app can have a scheduled and a full scan. Say it once.
        let part = snapshot.rsplit(':').next().unwrap_or("");
        let app = match part {
            "codex" => "Codex",
            "claude-code" => "Claude Code",
            "opencode" => "OpenCode",
            "t3" | "T3" => "T3 Code",
            "antigravity" => "Antigravity",
            other => other,
        };
        let place = match snapshot
            .strip_prefix("peer:")
            .and_then(|s| s.split(':').next())
        {
            Some(host) => format!("{app} on {host}"),
            None => app.to_owned(),
        };
        if found.iter().any(|d| d["uid"] == place.as_str()) {
            continue;
        }
        // The step comes first, because a narrow window cuts the end.
        let first = |text: &str| {
            let end = text.find(". ").map_or(text.len(), |i| i + 1);
            text[..end].to_owned()
        };
        let away = match place.split_once(" on ") {
            Some((_, host)) => format!(" (on {host})"),
            None => String::new(),
        };
        found.push(json!({
            "key": format!("notice:{place}"), "uid": place, "source": NOTICE, "host": "",
            "title": format!("{} {}{}", first(next), first(what), away), "text": what, "links": {}, "tags": {},
            "updated": 0, "missing": format!("{what} {next}"),
        }));
    }
    found
}

/// Read another app's database. Without a -wal file the app is closed, and then only
/// immutable mode leaves no files beside it. Keep in step with connect() in locate.py.
fn open(path: &Path) -> Option<Connection> {
    let live = Path::new(&format!("{}-wal", path.display())).exists();
    let name = path.to_str()?.replace('%', "%25");
    let name = name.replace('?', "%3f").replace('#', "%23");
    let end = if live { "" } else { "&immutable=1" };
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI;
    Connection::open_with_flags(format!("file:{name}?mode=ro{end}"), flags).ok()
}

/// File for each thread Codex lists, or None if its database can't be read.
fn codex_files(home: &Path) -> Option<HashMap<String, String>> {
    let mut found: Vec<PathBuf> = fs::read_dir(home.join(".codex"))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("state_") && name.ends_with(".sqlite")
        })
        .collect();
    // state_10 is newer than state_9, which sorting names gets wrong.
    found.sort_by_key(|p| {
        let name = p.file_stem().unwrap_or_default().to_string_lossy();
        let number = name.rsplit('_').next().and_then(|n| n.parse::<u32>().ok());
        (number, name.into_owned())
    });
    let db = open(found.last()?)?;
    let mut all = db.prepare("SELECT id,rollout_path FROM threads").ok()?;
    let rows = all
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .ok()?
        .collect::<Result<_, _>>();
    rows.ok()
}

/// IDs with a Claude Code transcript, or None if the folder can't be read.
fn claude_ids(home: &Path) -> Option<HashSet<String>> {
    fn walk(dir: &Path, ids: &mut HashSet<String>) -> std::io::Result<()> {
        for entry in fs::read_dir(dir)?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type()?.is_dir() {
                walk(&entry.path(), ids)?;
            } else if name.ends_with(".jsonl") {
                // sources.py keeps the last 36 characters of the name as the ID.
                let stem = name.split('.').next().unwrap_or("");
                let skip = stem.chars().count().saturating_sub(36);
                ids.insert(stem.chars().skip(skip).collect());
            }
        }
        Ok(())
    }
    let mut ids = HashSet::new();
    walk(&home.join(".claude/projects"), &mut ids).ok()?;
    Some(ids)
}

/// What Codex and Claude Code still have on this computer. Unreadable app data marks
/// nothing, because then nothing is known to be missing.
pub struct Seen {
    home: PathBuf,
    codex: Option<HashMap<String, String>>,
    claude: Option<HashSet<String>>,
}

/// Whether a conversation of this app can be marked without its app having lost it.
pub fn possible(source: &str) -> bool {
    matches!(source, "Codex" | "Claude Code")
}

impl Seen {
    pub fn new(home: &Path) -> Self {
        Self {
            home: home.to_owned(),
            codex: codex_files(home),
            claude: claude_ids(home),
        }
    }
    /// A number for the reason why a conversation can't be opened, or 0. apply() turns
    /// it into words. The saved index keeps these numbers.
    pub fn why(&self, m: &Value) -> u8 {
        let exists = |path: &str| Path::new(path).is_file();
        let web = m["links"].as_object().is_some_and(|l| {
            l.values()
                .any(|v| v.as_str().unwrap_or("").starts_with("https://"))
        });
        // Another computer's files can't be checked from here.
        if web || m["away"] == true {
            return 0;
        }
        let id = m["uid"].as_str().unwrap_or("");
        // Codex compresses older files itself and can still open those.
        // The file Findhound read is still there, in whichever folder it found it.
        let here = m["links"]["File"]
            .as_str()
            .and_then(|f| f.strip_prefix("file://"))
            .is_some_and(|f| (f.ends_with(".jsonl") || f.ends_with(".zst")) && exists(f));
        if here {
            return 0;
        }
        let codex = || {
            let all = self.codex.as_ref()?;
            let p = all.get(id).filter(|p| !p.is_empty())?;
            // Codex can archive a file and keep the old path in its list.
            let name = p.rsplit('/').next().unwrap_or("");
            let archived = self.home.join(".codex/archived_sessions").join(name);
            let archived = archived.to_string_lossy();
            [p.as_str(), &*archived]
                .iter()
                .all(|p| !exists(p) && !exists(&format!("{p}.zst")))
                .then_some(1)
        };
        let gone = match m["source"].as_str() {
            Some("Codex") => codex(),
            Some("Claude Code") => self
                .claude
                .as_ref()
                .is_some_and(|all| !all.contains(id))
                .then_some(2),
            _ => None,
        };
        // The more exact reason wins.
        gone.unwrap_or(if m["lost"].as_i64().unwrap_or(0) > 0 {
            3
        } else {
            0
        })
    }
}

/// Mark a record for the reason that why() found.
pub fn apply(m: &mut Value, why: u8) {
    let reason = match why {
        0 => return,
        1 => CODEX,
        2 => CLAUDE,
        _ => {
            let app = m["source"].as_str().unwrap_or("").to_owned();
            m["missing"] = json!(format!("{app} {LOST}"));
            return;
        }
    };
    // Keep a link to an exported copy, but not to the file that is gone.
    let copy = m["links"]["File"]
        .as_str()
        .is_some_and(|f| !f.ends_with(".jsonl") && !f.ends_with(".zst"));
    if !copy {
        if let Some(links) = m["links"].as_object_mut() {
            links.remove("File");
        }
    }
    m["missing"] = json!(reason);
    m["lost"] = json!(0);
}

pub fn mark(index: &mut Index, seen: &Seen) {
    for doc in &mut index.docs {
        let why = seen.why(&doc.meta);
        apply(&mut doc.meta, why);
    }
}

#[test]
fn marks_only_files_that_are_gone() {
    let home = std::env::temp_dir().join(format!("findhound-missing-{}", std::process::id()));
    let sessions = home.join(".codex/sessions");
    let project = home.join(".claude/projects/-demo/parent/subagents");
    fs::create_dir_all(&sessions).unwrap();
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("agent-here01.jsonl"), "").unwrap();
    fs::write(sessions.join("plain.jsonl"), "").unwrap();
    fs::write(sessions.join("packed.jsonl.zst"), "").unwrap();
    let db = Connection::open(home.join(".codex/state_5.sqlite")).unwrap();
    db.execute("CREATE TABLE threads (id, rollout_path)", [])
        .unwrap();
    for id in ["plain", "packed", "gone"] {
        let path = sessions.join(format!("{id}.jsonl"));
        db.execute(
            "INSERT INTO threads VALUES (?,?)",
            (id, path.to_str().unwrap()),
        )
        .unwrap();
    }
    let load = |home: &Path| {
        let mut index = Index::default();
        for (source, id, links) in [
            ("Codex", "plain", json!({})),
            ("Codex", "packed", json!({})),
            ("Codex", "gone", json!({"File":"file:///gone.jsonl"})),
            ("Codex", "unlisted", json!({})),
            ("Claude Code", "agent-here01", json!({})),
            ("Claude Code", "gone", json!({"File":"file:///export.md"})),
            (
                "Claude Code",
                "cloud",
                json!({"Original":"https://claude.ai/code/x"}),
            ),
            ("T3", "gone", json!({})),
        ] {
            index.add(json!({"source":source,"uid":id,"title":"Demo","links":links}));
        }
        mark(&mut index, &Seen::new(home));
        index
    };
    let index = load(&home);
    let marked: Vec<_> = index
        .docs
        .iter()
        .map(|d| &d.meta)
        .filter(|m| !reason(m).is_empty())
        .collect();
    assert_eq!(marked.len(), 2);
    assert!(marked.iter().all(|m| m["uid"] == "gone"));
    assert!(marked[0]["links"]["File"].is_null());
    assert_eq!(marked[1]["links"]["File"], "file:///export.md");
    let nothing = load(&home.join("absent"));
    assert!(nothing.docs.iter().all(|d| reason(&d.meta).is_empty()));
    drop(db);
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn kept_copies_and_notices() {
    let mut index = Index::default();
    for (source, id, links, lost) in [
        ("T3", "kept", json!({}), 9),
        ("T3", "listed", json!({}), 0),
        (
            "ChatGPT",
            "web",
            json!({"ChatGPT web":"https://chatgpt.com/c/x"}),
            9,
        ),
    ] {
        index.add(json!({"source":source,"uid":id,"title":"Demo","links":links,"lost":lost}));
    }
    mark(&mut index, &Seen::new(Path::new("/nowhere")));
    let labels: Vec<_> = index.docs.iter().map(|d| label(&d.meta)).collect();
    assert_eq!(labels, ["Findhound's copy only", "", ""]);
    assert!(reason(&index.docs[0].meta).starts_with("T3 no longer lists"));

    let problem = |name: &str, text: &str| (name.to_string(), 0, text.to_string());
    let found = notices(&[
        problem(
            "depth:codex",
            "Codex moved.\nOpen Codex once. Then refresh.",
        ),
        problem(
            "local:Codex",
            "Codex moved.\nOpen Codex once. Then refresh.",
        ),
        problem("peer:desk:T3", "It changed.\nUpdate Findhound."),
        problem("local:T3", "T3 Code was busy."),
    ]);
    let titles: Vec<_> = found.iter().map(|d| d["title"].as_str().unwrap()).collect();
    assert_eq!(
        titles,
        [
            "Open Codex once. Codex moved.",
            "Update Findhound. It changed. (on desk)"
        ]
    );
    for doc in found {
        index.add(doc);
    }
    // First until it is solved, never in the way of a search for something else.
    assert_eq!(index.search("", "", 9)[0]["source"], NOTICE);
    assert_eq!(index.search("demo", "", 9).len(), 3);
    assert_eq!(index.search("codex moved", "", 9).len(), 1);
    assert!(!index.counts.contains_key(NOTICE));
}
