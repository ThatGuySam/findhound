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

/// For the sample data in demo mode.
pub const EXAMPLE: &str = CODEX;

/// Lower a missing conversation by less than one matching word is worth, so it
/// loses to similar results but still leads when it is clearly the best match.
pub const PENALTY: usize = 40;

pub fn reason(doc: &Value) -> &str {
    doc["missing"].as_str().unwrap_or("")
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
    found.sort();
    let db = Connection::open_with_flags(found.last()?, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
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

/// Unreadable app data marks nothing, because then nothing is known to be missing.
pub fn mark(index: &mut Index, home: &Path) {
    let codex = codex_files(home);
    let claude = claude_ids(home);
    let exists = |path: &str| Path::new(path).is_file();
    for doc in &mut index.docs {
        let m = &doc.meta;
        let web = m["links"].as_object().is_some_and(|l| {
            l.values()
                .any(|v| v.as_str().unwrap_or("").starts_with("https://"))
        });
        // Another computer's files can't be checked from here.
        if web || m["away"] == true {
            continue;
        }
        let id = m["uid"].as_str().unwrap_or("");
        let gone = match m["source"].as_str() {
            // Codex compresses older files itself and can still open those.
            Some("Codex") => codex
                .as_ref()
                .and_then(|all| all.get(id))
                .is_some_and(|p| !p.is_empty() && !exists(p) && !exists(&format!("{p}.zst")))
                .then_some(CODEX),
            Some("Claude Code") => claude
                .as_ref()
                .is_some_and(|all| !all.contains(id))
                .then_some(CLAUDE),
            _ => None,
        };
        if let Some(why) = gone {
            // Keep a link to an exported copy, but not to the file that is gone.
            let copy = m["links"]["File"]
                .as_str()
                .is_some_and(|f| !f.ends_with(".jsonl") && !f.ends_with(".zst"));
            if !copy {
                if let Some(links) = doc.meta["links"].as_object_mut() {
                    links.remove("File");
                }
            }
            doc.meta["missing"] = json!(why);
        }
    }
}

#[test]
fn marks_only_files_that_are_gone() {
    let home = std::env::temp_dir().join(format!("recall-missing-{}", std::process::id()));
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
        mark(&mut index, home);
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
