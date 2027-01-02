// Local line protocol. One query per line, tab-delimited rows, NUL ends each reply.
use super::{
    live::Open,
    missing,
    preview::{self, clean},
    store,
    store::{Catalog, Live, Ready},
    tags, traces, Value,
};
use std::{
    collections::VecDeque,
    io::{self, BufRead, Write},
    panic::{catch_unwind, resume_unwind, AssertUnwindSafe},
    sync::Arc,
    time::{Duration, Instant},
};

/// Loading that ends within this time is not worth showing.
const BLINK: Duration = Duration::from_millis(100);
const HEAD_START: Duration = Duration::from_millis(20);
const HOUR: Duration = Duration::from_secs(3600);
/// Lists that a late click can still refer to.
const KEPT: usize = 16;

/// A list as it was sent. Its number counts the replies to searches, from 1.
struct Sent {
    number: usize,
    query: String,
    docs: Vec<Value>,
}

/// Find a row by what the client saw: "3/0" is the first row of the third list. A row
/// without a list is one of the latest.
fn seen<'a>(sent: &'a VecDeque<Sent>, row: &str) -> Option<(&'a Sent, &'a Value)> {
    let (list, row) = match row.split_once('/') {
        Some((number, row)) => {
            let number: usize = number.parse().ok()?;
            (sent.iter().find(|s| s.number == number)?, row)
        }
        None => (sent.back()?, row),
    };
    Some((list, list.docs.get(row.parse::<usize>().ok()?)?))
}

/// The reply to a search that has to wait. The client shows placeholders and asks again.
/// The last column is 1 when leaving out other computers would help.
fn loading(others: bool) -> String {
    format!("\tloading\t{}\n", u8::from(others))
}

/// Where the Claude app shows one of its Claude Code sessions. See native/live.py.
const CLAUDE: &str = "claude://claude.ai/epitaxy/";
/// Makes the Claude app take over a session that it does not list, then shows it.
const ADOPT: &str = "claude://resume?session=";

/// The second line of a result: where it is from, how old it is and its tags.
pub(super) fn detail(doc: &Value) -> String {
    let get = |k: &str| doc[k].as_str().unwrap_or("");
    if get("source") == "Shortcut" {
        return clean(get("host"));
    }
    let age = super::age_days(doc["updated"].as_i64().unwrap_or(0));
    let date = match age {
        0 => "today".into(),
        1 => "yesterday".into(),
        2..=29 => format!("{age}d"),
        30..=364 => format!("{}mo", age / 30),
        365..=36500 => format!("{}y", age / 365),
        _ => "".into(),
    };
    let source = clean(get("source"));
    let mut detail = match source.as_str() {
        "Projects" | "Sections" | "Sites" | "Devices" => source.trim_end_matches('s').to_owned(),
        _ => source,
    };
    if let Some(target) = doc["open"].as_str() {
        let place = match target {
            t if t.starts_with(CLAUDE) => "Claude",
            "codex-app" => "Codex",
            _ => "Rex",
        };
        if detail == "Rex" {
            detail = "Open in Rex".into()
        } else {
            detail = format!("Open in {place}  ·  {detail}")
        }
    }
    for part in [
        missing::label(doc).into(),
        date,
        clean(get("rule")),
        clean(get("found")),
        match doc["alike"].as_u64() {
            Some(n) => format!("{n} more like it"),
            None => String::new(),
        },
        clean(&super::tags::summary(doc)).replace(" · ", "  ·  "),
    ] {
        if !part.is_empty() {
            detail.push_str("  ·  ");
            detail.push_str(&part);
        }
    }
    detail
}

/// Text and the byte ranges of its matched words, such as 3-7 12-15.
fn marked(pieces: preview::Pieces) -> (String, String) {
    let (mut text, mut marks) = (String::new(), vec![]);
    for (part, matched) in pieces {
        let start = text.len();
        text.push_str(&part);
        if matched {
            marks.push(format!("{start}-{}", text.len()));
        }
    }
    (text, marks.join(" "))
}

/// A row for clients that show the whole title and the matching words on lines of their
/// own. Two columns follow the usual ones: those words and what matched in them.
fn tall(doc: &Value, query: &str) -> String {
    let (title, excerpt) = preview::both(doc, query);
    let (excerpt, marks) = marked(excerpt);
    let usual = columns(doc, marked(title));
    format!("{}\t{excerpt}\t{marks}\n", usual.trim_end_matches('\n'))
}

fn row(doc: &Value, query: &str) -> String {
    columns(doc, marked(preview::line(doc, query)))
}

/// The marks follow the icons, where older clients skip them.
fn columns(doc: &Value, (display, marks): (String, String)) -> String {
    let get = |k: &str| doc[k].as_str().unwrap_or("");
    let links = actions(doc);
    let label = |i: usize| links.get(i).map(|x| x.0).unwrap_or("");
    let icons: String = (0..4)
        .map(|i| {
            links
                .get(i)
                .map(|(label, value)| icon(get("source"), label, value))
                .unwrap_or_default()
                + ","
        })
        .collect();
    // What each button says when pointed at. Older clients stop reading before these.
    let hints: String = (0..4)
        .map(|i| {
            let link = links.get(i);
            ",".to_owned()
                + &link
                    .map(|(label, value)| hint(doc, label, value))
                    .unwrap_or_default()
        })
        .collect();
    let detail = detail(doc);
    let missing = clean(missing::reason(doc));
    format!(
        "{display}\t{detail}\t{}\t{}\t{}\t{}\t{}\t{icons}{marks}{hints}\t{missing}\n",
        label(0),
        label(1),
        label(2),
        clean(get("key")),
        label(3)
    )
}

// Names a file drawn by native/icons.swift. The prefix is where the action opens
// (app, web, cli, file, or go for a tab that is already open) and the rest is which
// app. The act icons are for actions that open nothing. Clients show only the icon, so
// every action needs one. They fall back to the label.
fn icon(source: &str, label: &str, value: &str) -> String {
    let app = match source {
        "Codex" | "Codex Cloud" => "codex",
        "ChatGPT" => "chatgpt",
        "Claude Code" | "Claude Cloud" => "claude",
        "Antigravity" => "antigravity",
        "OpenCode" => "opencode",
        "T3" => "t3",
        _ => "other",
    };
    match label {
        "App" | "Launch" => format!("app-{app}"),
        "Terminal" => format!("cli-{app}"),
        "Folder" => "app-finder".into(),
        "Details" => "act-details".into(),
        "Choose folder" => "act-folder".into(),
        "Copy ID" | "Copy IP" => "act-copy".into(),
        "Show all" | "Complete" => "act-show".into(),
        "Editor" => "app-vscode".into(),
        "Web" => {
            let site = value.strip_prefix("https://").unwrap_or("");
            let site = if site.starts_with("chatgpt.com/codex") {
                "codex"
            } else if site.starts_with("chatgpt.com/") {
                "chatgpt"
            } else if site.starts_with("claude.ai/") {
                "claude"
            } else {
                "other"
            };
            format!("web-{site}")
        }
        "Go to" if value.starts_with(CLAUDE) => "app-claude".into(),
        "Go to" => match source {
            "Rex" => "go-rex".into(),
            _ => format!("go-{app}"),
        },
        "File" => {
            let kind = value.rsplit('.').next().unwrap_or("").to_lowercase();
            let known = ["md", "txt", "json", "jsonl"].contains(&kind.as_str());
            format!("file-{}", if known { &kind } else { "other" })
        }
        _ => String::new(),
    }
}

/// The label, plus what an icon can't say: which open thing Go to means, and that
/// Launch does not reach the conversation. Must not contain commas or tabs.
fn hint(doc: &Value, label: &str, value: &str) -> String {
    let source = doc["source"].as_str().unwrap_or("");
    let in_tab = doc["open"].as_str().is_some_and(|v| v.starts_with("rex:"));
    match label {
        "App" if value.starts_with(ADOPT) => "Open in Claude (adds it to the app)".into(),
        "Go to" if value.starts_with(CLAUDE) => "Go to this session in Claude".into(),
        "Go to" => "Go to its open tab in Rex".into(),
        // Rex would only open the same session twice, so actions.py shows the tab.
        "Terminal" if in_tab => "Terminal (goes to the open tab)".into(),
        "Launch" => format!("Launch {source} (only opens the app)"),
        _ => label.into(),
    }
}

pub(super) fn actions(doc: &Value) -> Vec<(&'static str, &str)> {
    if doc["source"] == "Shortcut" {
        return vec![("Complete", doc["links"]["Show"].as_str().unwrap_or(""))];
    }
    let missing = missing::reason(doc);
    let mut links = vec![];
    // Already open somewhere, so going there comes before opening it again.
    // An open Codex conversation needs nothing extra, because App already goes to it.
    match doc["open"].as_str() {
        Some(v) if v.starts_with("rex:") || v.starts_with(CLAUDE) => links.push(("Go to", v)),
        _ => {}
    }
    let source = doc["source"].as_str().unwrap_or("");
    let id = doc["uid"].as_str().unwrap_or("");
    let get = |key: &str| {
        doc["links"][key]
            .as_str()
            .filter(|s| !s.chars().any(char::is_control))
    };
    if !missing.is_empty() {
        // The app and its CLI would fail. Offer a saved copy, if any, and the reason.
        if let Some(v) = get("File") {
            links.push(("File", v))
        }
        // An app that Findhound can't find. The picker opens from here, so nobody has to
        // look for Settings.
        if source == missing::NOTICE && missing.contains(missing::CHOOSE) && !id.contains(" on ") {
            links.push(("Choose folder", id))
        }
        links.push(("Details", missing));
        return links;
    }
    // A project or section is mostly a way to its chats, so that comes first.
    if matches!(source, "Projects" | "Sections") {
        if let Some(v) = get("Show") {
            links.push(("Show all", v))
        }
    }
    if let Some(v) = get("Codex").filter(|s| s.starts_with("codex://threads/")) {
        links.push(("App", v))
    }
    let here = |s: &&str| s.starts_with(CLAUDE) || (s.starts_with(ADOPT) && doc["away"] != true);
    if let Some(v) = get("Claude app").filter(here) {
        if doc["open"]
            .as_str()
            .is_none_or(|open| !open.starts_with(CLAUDE))
        {
            links.push(("App", v))
        }
    }
    if let Some(v) = ["Original", "ChatGPT web", "Claude web", "Codex Cloud"]
        .iter()
        .filter_map(|k| get(k))
        .find(|v| v.starts_with("https://"))
    {
        if matches!(source, "ChatGPT" | "Claude Cloud") {
            links.push(("App", v))
        }
        links.push(("Web", v));
    }
    if matches!(source, "Codex" | "Claude Code" | "Antigravity" | "OpenCode")
        && (6..=120).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        links.push(("Terminal", id))
    }
    if matches!(source, "T3" | "Antigravity" | "OpenCode") {
        links.push(("Launch", ""));
        links.push(("Copy ID", id));
    }
    if let Some(v) = get("SSH") {
        links.push(("Terminal", v))
    }
    if source == "Devices" {
        if let Some(v) = get("Show") {
            links.push(("Show all", v))
        }
    }
    if let Some(v) = get("IP") {
        links.push(("Copy IP", v))
    }
    if let Some(v) = get("Folder").filter(|v| v.starts_with("file://")) {
        links.push(("Folder", v))
    }
    if let Some(v) = get("VS Code") {
        links.push(("Editor", v))
    }
    if let Some(v) = get("File") {
        links.push(("File", v))
    }
    if links.is_empty() && source != "Rex" {
        links.push(("Copy ID", id))
    }
    links
}

// Recent searches as (label, query). A search for a conversation ID is listed under
// the conversation's name. It also runs as the name when that finds the same
// conversation first, so the search box shows a name too.
fn recent(index: &Catalog, history: &[String]) -> Vec<(String, String)> {
    let mut list: Vec<(String, String)> = vec![];
    for past in history {
        let (mut label, mut query) = (past.clone(), past.clone());
        if let Some(doc) = conversation(index, past) {
            let name = clean(doc["title"].as_str().unwrap_or(""));
            label = name.chars().take(60).collect();
            if label.len() < name.len() {
                label.push('…');
            }
            let first = index.ranked(&name, 1);
            let first = index.docs(first.iter().map(|hit| hit.2)).pop().flatten();
            if first.is_some_and(|m| m["key"] == doc["key"]) {
                query = name;
            }
        }
        if list.iter().any(|(_, q)| *q == query) {
            continue;
        }
        // Another conversation can have the same name.
        if label != *past && (list.iter().any(|(l, _)| *l == label) || history.contains(&label)) {
            let end = past.len().saturating_sub(6);
            label = format!("{label} · {}", &past[end..]);
        }
        list.push((label, query));
    }
    list
}

fn like_id(query: &str) -> bool {
    query.len() >= 16
        && query
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

// The named conversation whose ID was searched for. Short IDs could be ordinary words.
fn conversation(index: &Catalog, query: &str) -> Option<Value> {
    let id = query.trim();
    if !like_id(id) {
        return None;
    }
    index.with_uid(id, |m| {
        let title = clean(m["title"].as_str().unwrap_or(""));
        !title.is_empty() && title != m["uid"].as_str().unwrap_or("")
    })
}

fn preferences() -> Value {
    std::fs::read(store::home().join("preferences.json"))
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default()
}

fn history() -> Vec<String> {
    serde_json::from_value(preferences()["recent"].clone()).unwrap_or_default()
}

/// The look all native apps share. native/settings.py lists and saves the choices.
fn kit() -> &'static str {
    let sample = std::env::var("FINDHOUND_DEMO").as_deref() == Ok("1");
    let chosen = std::env::var("FINDHOUND_KIT").ok().or_else(|| {
        let saved = if sample { Value::Null } else { preferences() };
        saved["kit"].as_str().map(String::from)
    });
    if chosen.as_deref() == Some("shadcn") {
        "shadcn"
    } else {
        "Swift"
    }
}

/// What an app needs to show a result before anyone opens it, as one line of JSON. The
/// app passes it on to `finder preview`, which reads the conversation. That can take a
/// second, and searches must not wait for it.
fn preview(doc: &Value, query: &str) -> Value {
    let about = tags::parse(query).0;
    let words = about.to_lowercase();
    let terms: Vec<_> = super::words(&words).take(16).collect();
    let source = doc["source"].as_str().unwrap_or("");
    let actions: Vec<_> = actions(doc)
        .into_iter()
        .map(|(label, value)| {
            serde_json::json!({"label": label, "icon": icon(source, label, value), "hint": hint(doc, label, value)})
        })
        .collect();
    serde_json::json!({"doc": doc, "about": about, "terms": terms, "actions": actions, "limits": limits(doc)})
}

/// Why a Claude Code chat can't be opened in the Claude app or on its website.
fn limits(doc: &Value) -> Vec<&'static str> {
    let mut out = vec![];
    if doc["source"] == "Claude Code" && missing::reason(doc).is_empty() {
        let has = |label: &str| actions(doc).iter().any(|a| a.0 == label);
        if doc["away"] == true {
            return vec!["This chat is on another computer."];
        }
        let in_app = doc["open"].as_str().is_some_and(|v| v.starts_with(CLAUDE));
        if !has("App") && !in_app {
            out.push("The Claude app has not been used on this computer.");
        }
        if actions(doc).iter().any(|a| a.1.starts_with(ADOPT)) {
            // The app writes to the same transcript and does not check who else does.
            out.push(if doc["open"].is_string() {
                "The Claude app adds this chat to its list. Continue it in one place at a time."
            } else {
                "The Claude app adds this chat to its list. It does not make a copy."
            });
        }
        if !has("Web") {
            out.push("Not on claude.ai, because Remote Control was not on.");
        }
    }
    out
}

/// A row without actions, in the format of row().
const FIRST: &str = "Reading your conversations for the first time\t\
    Type again in a moment to search them\t\t\t\t\t\t,,,,\t\n";

/// The packaged app has no build step, so it draws its icons and scans for new
/// conversations when it opens. Returns the scan.
fn catch_up() -> io::Result<Option<std::process::Child>> {
    use std::process::{Command, Stdio};
    if std::env::var_os("FINDHOUND_DEMO").is_some() {
        return Ok(None);
    }
    let Some(resources) = store::packaged() else {
        return if store::starting_over() {
            read_again().map(Some)
        } else {
            Ok(None)
        };
    };
    // The reply to the app goes to standard output, so helpers must not write there.
    let quiet = |mut c: Command| {
        c.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    };
    let icons = store::home().join("icons");
    let drawn = icons.join("index.txt").exists();
    let mut draw = Command::new(resources.with_file_name("MacOS").join("findhound-apps"));
    draw.arg(resources.join("app/native/icons")).arg(icons);
    // Without icons the buttons still show text.
    if let (Ok(mut child), false) = (quiet(draw), drawn) {
        let _ = child.wait();
    }
    read_again().map(Some)
}

fn read_again() -> io::Result<std::process::Child> {
    use std::process::{Command, Stdio};
    Command::new(std::env::current_exe()?)
        .arg("refresh")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

/// Add new conversations while an app is open. The reload in store.rs picks them up.
fn keep_current() {
    let set = |key: &str| std::env::var_os(key).is_some();
    if set("FINDHOUND_DEMO") || set("FINDHOUND_PROBE") {
        return;
    }
    std::thread::spawn(|| {
        use std::process::{Command, Stdio};
        // Leave the first searches alone.
        std::thread::sleep(std::time::Duration::from_secs(3));
        loop {
            // Standard output belongs to the app, so nothing else may write there.
            let _ = Command::new(store::python())
                .args(["background.py", "auto"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            std::thread::sleep(std::time::Duration::from_secs(15 * 60));
        }
    });
}

pub(super) fn run(live: Live) -> io::Result<()> {
    keep_current();
    use std::process::{Command, Stdio};
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut sent: VecDeque<Sent> = VecDeque::new();
    let mut number = 0;
    // Rows to open with while the index loads, and whether other computers have records.
    let mut newest: Option<Option<Catalog>> = None;
    let mut copies: Option<bool> = None;
    let mut blinked = false;
    // Clients that show placeholders say so. Others get their reply once it is complete.
    let asked = |flag: &str| std::env::args().any(|a| a == flag);
    let retries = asked("--retry");
    let print = if asked("--excerpts") { tall } else { row };
    // Tests and comparisons need the full results from the start.
    let whole = ["FINDHOUND_WAIT", "FINDHOUND_PROBE", "FINDHOUND_TEST"]
        .iter()
        .any(|key| std::env::var_os(key).is_some());
    if whole {
        live.wait(Ready::All, HOUR);
    }
    let mut jobs: Vec<std::process::Child> = vec![];
    let mut scan = catch_up()?;
    let mut scanned = Instant::now();
    let open = Open::default();
    open.refresh(false);
    for line in io::stdin().lock().lines() {
        let mut query = line?;
        jobs.retain_mut(|c| matches!(c.try_wait(), Ok(None)));
        let mut adapter = Command::new(store::python());
        adapter.arg("native/actions.py");
        if let Some(control) = query.strip_prefix('\t') {
            // Settings rows come from native/settings.py. An empty reply means it failed.
            if control == "settings" || control.starts_with("set\t") {
                let aside = store::aside().exists();
                let r = Command::new(store::python())
                    .arg("native/settings.py")
                    .args(control.split('\t').skip(1))
                    .output()?;
                if r.status.success() {
                    out.write_all(&r.stdout)?;
                }
                if !aside && store::aside().exists() {
                    scan = Some(read_again()?);
                    scanned = Instant::now();
                    newest = None;
                }
                out.write_all(&[0])?;
                out.flush()?;
                continue;
            }
            // Whether the scan that this process started still adds conversations.
            if control == "reading" {
                let going = matches!(scan.as_mut().map(|s| s.try_wait()), Some(Ok(None)));
                writeln!(out, "{}", if going { "1" } else { "" })?;
                out.write_all(&[0])?;
                out.flush()?;
                continue;
            }
            // Clients ask for the look before they draw their first window.
            if control == "kit" {
                writeln!(out, "{}", kit())?;
                out.write_all(&[0])?;
                out.flush()?;
                continue;
            }
            // The Swift client draws its own menu, so it only needs the list.
            if control == "recent" || control == "recents" {
                let past = history();
                // Searches for an ID are listed by name, which takes the index.
                if past.iter().any(|q| like_id(q.trim())) {
                    live.wait(Ready::All, Duration::from_secs(20));
                }
                let list = loop {
                    let index = live.get();
                    match (
                        catch_unwind(AssertUnwindSafe(|| recent(&index, &past))),
                        &index,
                    ) {
                        (Ok(list), _) => break list,
                        (Err(_), Catalog::Saved(_)) => {
                            live.give_up(&index);
                            live.wait(Ready::All, Duration::from_secs(20));
                        }
                        (Err(e), _) => resume_unwind(e),
                    }
                };
                if control == "recents" {
                    for (label, query) in &list {
                        writeln!(out, "{}\t{}", clean(label), clean(query))?;
                    }
                    out.write_all(&[0])?;
                    out.flush()?;
                    continue;
                }
                let labels: Vec<_> = list.iter().map(|(label, _)| label).collect();
                let r = adapter
                    .args(["recent", &serde_json::json!(labels).to_string()])
                    .output()?;
                let picked = String::from_utf8_lossy(&r.stdout);
                let picked = picked.trim_end_matches('\n');
                query = list
                    .iter()
                    .find(|(label, _)| label == picked)
                    .map(|(_, query)| clean(query))
                    .unwrap_or_default();
                writeln!(out, "{query}")?;
                out.write_all(&[0])?;
                out.flush()?;
                continue;
            }
            // The client asks for the search behind Show all, then runs it.
            if let Some(i) = control.strip_prefix("show:") {
                let doc = seen(&sent, i).map(|(_, doc)| doc);
                let show = doc.and_then(|d| d["links"]["Show"].as_str()).unwrap_or("");
                writeln!(out, "{}", clean(show))?;
                out.write_all(&[0])?;
                out.flush()?;
                continue;
            }
            if let Some(i) = control.strip_prefix("preview:") {
                if let Some((list, doc)) = seen(&sent, i) {
                    writeln!(out, "{}", preview(doc, &list.query))?;
                }
                out.write_all(&[0])?;
                out.flush()?;
                continue;
            }
            // An action can name the line to open a file at, as in 3/0:2@120.
            let picked = control.split_once(':').and_then(|(row, action)| {
                let (action, line) = action.split_once('@').unwrap_or((action, ""));
                let (list, doc) = seen(&sent, row)?;
                let (label, value) = *actions(doc).get(action.parse::<usize>().ok()?)?;
                Some((list, doc, label, value, line.parse::<u32>().unwrap_or(0)))
            });
            if let Some((list, doc, label, value, line)) = picked {
                let mut child = adapter
                    .arg("open")
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .spawn()?;
                let _ = serde_json::to_writer(
                    child.stdin.take().unwrap(),
                    &serde_json::json!([doc["source"], label, value, list.query, doc["uid"], line]),
                );
                jobs.push(child);
            }
            continue;
        }
        let (words, filters) = tags::parse(&query);
        let blank = words.is_empty() && filters.is_empty();
        let here = filters.iter().any(|f| f.stays_here());
        let wanted = if here { Ready::Here } else { Ready::All };
        let docs = loop {
            if let Some(filter) = super::review::filter(&query) {
                match super::review::hits(filter) {
                    Ok(mut reviews) => {
                        live.wait(Ready::All, Duration::from_secs(5));
                        if let Some(index) = live.ready(Ready::All) {
                            super::review::name(&mut reviews, &index);
                        }
                        break reviews;
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        break vec![];
                    }
                }
            }
            let mut ready = live.wait(wanted, Duration::ZERO);
            if ready < wanted && blank && newest.is_none() {
                // The saved index is usually open before the newest rows could be read.
                ready = live.wait(wanted, HEAD_START);
            }
            if ready < wanted && blank && newest.is_none() {
                newest = Some(store::newest().map(|index| Catalog::Loaded(Arc::new(index))));
            }
            let first = newest.as_ref().and_then(Option::as_ref);
            if ready < wanted && !(blank && first.is_some()) && !(blinked && retries) {
                blinked = true;
                ready = live.wait(wanted, if retries { BLINK } else { HOUR });
            }
            // These are copies, so an action still matches the list on screen after a reload.
            if let Some(index) = live.ready(wanted) {
                // What is open leads the list before typing, so only that list waits for it.
                // The one a window opens with doesn't, because it should be there at once.
                open.refresh(blank && (number > 0 || whole));
                let find = |from: &str, uid: &str| index.find(from, uid).map(|(_, doc)| doc);
                let more = |docs| traces::add(&query, docs, 80, traces::TYPING, find);
                let search = || open.search_and(&index, &query, 80, more);
                match (catch_unwind(AssertUnwindSafe(search)), &index) {
                    (Ok(docs), _) => break docs,
                    // A damaged file. Load everything and ask again.
                    (Err(_), Catalog::Saved(_)) => {
                        live.give_up(&index);
                        blinked = false;
                    }
                    (Err(e), _) => resume_unwind(e),
                }
            } else if let (true, Some(first)) = (blank, first) {
                break open.search(first, "", 80);
            } else if ready >= wanted {
                continue; // It was taken away just now. Wait again.
            } else {
                let others = !here && *copies.get_or_insert_with(|| live.has_copies());
                out.write_all(loading(others).as_bytes())?;
                break vec![];
            }
        };
        let mut combined = super::completion::suggestions(&query);
        combined.extend(docs);
        let docs = combined;
        for m in &docs {
            out.write_all(print(m, &query).as_bytes())?;
        }
        // The first scan can take a while, and an empty list would look broken.
        if live.ready(wanted).is_some_and(|index| index.is_empty()) {
            if let Some(Ok(None)) = scan.as_mut().map(|s| s.try_wait()) {
                scanned = Instant::now();
            }
            // The index follows the finished scan within about a second.
            if scan.is_some() && scanned.elapsed() < Duration::from_secs(2) {
                let more = if asked("--excerpts") { "\t\t\n" } else { "\n" };
                write!(out, "{}{more}", FIRST.trim_end_matches('\n'))?;
            }
        }
        number += 1;
        if sent.len() == KEPT {
            sent.pop_front();
        }
        sent.push_back(Sent {
            number,
            query,
            docs,
        });
        out.write_all(&[0])?;
        out.flush()?;
    }
    Ok(())
}

#[test]
fn first_scan_row_matches_the_others() {
    let columns = |s: &str| s.split('\t').count();
    let m = serde_json::json!({"source":"Demo","title":"Notes","uid":"example"});
    assert_eq!(columns(FIRST), columns(&row(&m, "")));
    assert_eq!(FIRST.lines().count(), 1);
}

#[test]
fn a_late_click_finds_the_row_it_was_aimed_at() {
    let list = |number: usize, title: &str| Sent {
        number,
        query: title.into(),
        docs: vec![serde_json::json!({"title": title})],
    };
    let sent = VecDeque::from([list(3, "before"), list(4, "after")]);
    let title = |row: &str| seen(&sent, row).map(|(_, doc)| doc["title"].as_str().unwrap());
    assert_eq!(title("3/0"), Some("before"));
    assert_eq!(title("4/0"), Some("after"));
    assert_eq!(title("0"), Some("after"));
    for gone in ["2/0", "3/1", "x", "3/", "/0"] {
        assert_eq!(title(gone), None);
    }
}

#[test]
fn safe_protocol() {
    let m = serde_json::json!({"source":"Demo","title":format!("{} Dana\tNotes","x".repeat(190)),"links":{"Original":"https://example.org/\ninvalid"},"uid":"example","key":"k"});
    let out = row(&m, "dana");
    assert!(out.contains("Dana Notes"));
    let range = out.split('\t').nth(7).unwrap().split(',').nth(4).unwrap();
    let (a, b) = range.split_once('-').unwrap();
    assert_eq!(&out[a.parse().unwrap()..b.parse().unwrap()], "Dana");
    assert_eq!(out.lines().count(), 1);
    assert_eq!(out.split('\t').nth(2), Some("Copy ID"));
}

#[test]
fn routes_prefer_threads_to_files() {
    let m = serde_json::json!({"source":"ChatGPT","uid":"123456","links":{"File":"file:///archive.md","ChatGPT web":"https://chatgpt.com/c/123456"}});
    assert_eq!(
        actions(&m).iter().map(|a| a.0).collect::<Vec<_>>(),
        ["App", "Web", "File"]
    );
    let m = serde_json::json!({"source":"Codex","uid":"123456","links":{"Codex":"codex://threads/123456"}});
    assert_eq!(actions(&m)[1], ("Terminal", "123456"));
}

#[test]
fn icons_follow_the_destination() {
    let icons = |m: &Value| {
        row(m, "")
            .trim_end()
            .split('\t')
            .nth(7)
            .unwrap()
            .split_inclusive(',')
            .take(4)
            .collect::<String>()
    };
    let m = serde_json::json!({"source":"Claude Cloud","uid":"123456","links":{"File":"file:///a.MD","Claude web":"https://claude.ai/chat/123456"}});
    assert_eq!(icons(&m), "app-claude,web-claude,file-md,,");
    let m = serde_json::json!({"source":"Codex","uid":"123456","links":{"Codex":"codex://threads/123456","Codex Cloud":"https://chatgpt.com/codex/x"}});
    assert_eq!(icons(&m), "app-codex,web-codex,cli-codex,,");
    let m = serde_json::json!({"source":"Antigravity","uid":"123456"});
    assert_eq!(icons(&m), "cli-antigravity,app-antigravity,act-copy,,");
}

#[test]
fn missing_files_are_marked_before_a_click() {
    let mut m = serde_json::json!({"source":"Codex","uid":"123456","title":"Demo","links":{"Codex":"codex://threads/123456"}});
    let columns = |m: &Value| {
        let out = row(m, "");
        out.trim_end_matches('\n')
            .split('\t')
            .map(String::from)
            .collect::<Vec<_>>()
    };
    assert_eq!(columns(&m).len(), 9);
    assert_eq!(columns(&m)[8], "");
    m["missing"] = "It was\tmoved.".into();
    assert_eq!(columns(&m)[8], "It was moved.");
    assert_eq!(columns(&m)[1], "Codex  ·  File missing");
    assert_eq!(actions(&m), [("Details", "It was\tmoved.")]);
    let mut notice =
        serde_json::json!({"source":"Findhound","uid":"T3 Code","title":"","links":{}});
    notice["missing"] = format!("It moved. {}", missing::CHOOSE).into();
    assert_eq!(actions(&notice)[0], ("Choose folder", "T3 Code"));
    assert_eq!(icon("Findhound", "Choose folder", "T3 Code"), "act-folder");
    notice["uid"] = "T3 Code on desk".into();
    assert_eq!(actions(&notice)[0].0, "Details");
    m["links"]["File"] = "file:///copy.md".into();
    assert_eq!(actions(&m)[0], ("File", "file:///copy.md"));
}

#[test]
fn recent_searches_show_names() {
    let id = |n: u8| format!("0000000{n}-5fed-49c2-bd7e-00000000000{n}");
    let mut index = super::Index::default();
    for (n, title) in [
        (1, "Venue shortlist".to_string()),
        (2, "Weekly review".into()),
        (3, "Weekly review".into()),
        (4, id(4)),
        (5, "status:done calendar".into()),
    ] {
        index.add(serde_json::json!({"key":n.to_string(),"source":"Codex","uid":id(n),"title":title,"text":"","updated":n}));
    }
    let index = Catalog::Loaded(Arc::new(index));
    let show = |history: &[String]| recent(&index, history);
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    // Ordinary words, unknown IDs and conversations without a name stay as typed.
    let plain = ["dana".to_string(), id(9), id(4)];
    assert_eq!(show(&plain), plain.clone().map(|q| (q.clone(), q)));
    assert_eq!(
        show(&[id(1).to_uppercase()]),
        [pair("Venue shortlist", "Venue shortlist")]
    );
    // The name was searched for as well.
    assert_eq!(show(&["Venue shortlist".into(), id(1)]).len(), 1);
    assert_eq!(show(&[id(1), "Venue shortlist".into()]).len(), 1);
    // Both stay reachable when two conversations share a name.
    let twins = show(&[id(2), id(3)]);
    assert_eq!(twins.len(), 2);
    assert_ne!(twins[0].0, twins[1].0);
    assert!(twins.iter().all(|(l, _)| l.starts_with("Weekly review")));
    assert!(twins.iter().any(|(_, q)| *q == id(2) || *q == id(3)));
    // A name that would not find the conversation keeps searching by ID.
    assert_eq!(show(&[id(5)]), [pair("status:done calendar", &id(5))]);
}

#[test]
fn a_preview_says_where_a_chat_can_not_open() {
    let m = serde_json::json!({"source":"Claude Code","uid":"123456","title":"Plan","links":{"Claude app":"claude://resume?session=123456","File":"file:///x"}});
    let shown = preview(&m, "Site project:a plan");
    assert_eq!(shown["terms"], serde_json::json!(["site", "plan"]));
    assert_eq!(shown["actions"][0]["icon"], "app-claude");
    // What the Claude app does with it, and why the website is missing.
    assert_eq!(shown["limits"].as_array().unwrap().len(), 2);
    let m = serde_json::json!({"source":"Codex","uid":"123456","links":{}});
    assert!(limits(&m).is_empty());
}

#[test]
fn tall_rows_add_the_excerpt() {
    let m = serde_json::json!({"source":"Codex","uid":"x","title":"Plan the spring conference","text":"Ask Anna first"});
    let line = tall(&m, "anna");
    let columns: Vec<_> = line.trim_end_matches('\n').split('\t').collect();
    assert_eq!(columns[0], "Plan the spring conference");
    assert_eq!(columns[9..], ["Ask Anna first", "4-8"]);
    assert_eq!(columns.len(), row(&m, "anna").split('\t').count() + 2);
    assert!(tall(&m, "").ends_with("\t\t\t\n"));
}

#[test]
fn the_claude_app_can_take_over_a_session() {
    let mut m = serde_json::json!({"source":"Claude Code","uid":"123456","links":{"Claude app":"claude://resume?session=123456"}});
    assert_eq!(actions(&m)[0].0, "App");
    assert!(row(&m, "").contains("Open in Claude (adds it to the app)"));
    // The transcript is on another computer, where this link would not reach.
    m["away"] = true.into();
    assert_eq!(actions(&m)[0].0, "Terminal");
}

#[test]
fn places_have_their_own_actions() {
    let labels = |m: &Value| actions(m).iter().map(|a| a.0).collect::<Vec<_>>();
    let m = serde_json::json!({"source":"Projects","uid":"shop","title":"Shop","links":{"Show":"project:Shop","Folder":"file:///shop","VS Code":"vscode://file/shop"}});
    assert_eq!(labels(&m), ["Show all", "Folder", "Editor"]);
    assert!(row(&m, "").contains("\tProject\t"));
    let m = serde_json::json!({"source":"Sites","uid":"shop.example.com","title":"shop.example.com","links":{"Original":"https://shop.example.com/","File":"file:///shop/wrangler.jsonc"}});
    assert_eq!(labels(&m), ["Web", "File"]);
    assert!(row(&m, "").starts_with("shop.example.com"));
    let m = serde_json::json!({"source":"Devices","uid":"server","links":{"SSH":"server","IP":"100.64.0.2","Show":"device:server"}});
    assert_eq!(labels(&m), ["Terminal", "Show all", "Copy IP"]);
}

#[test]
fn open_results_go_there_first() {
    let m = serde_json::json!({"source":"Codex","uid":"123456","open":"rex:s/w/b","links":{"Codex":"codex://threads/123456"}});
    assert_eq!(actions(&m)[0], ("Go to", "rex:s/w/b"));
    assert_eq!(actions(&m)[1].0, "App");
    let line = row(&m, "");
    assert!(line
        .split('\t')
        .nth(1)
        .unwrap()
        .starts_with("Open in Rex  ·  Codex"));
    assert!(line.trim_end().ends_with(
        "go-codex,app-codex,cli-codex,,,Go to its open tab in Rex,App,Terminal (goes to the open tab),"
    ));
    let tab = serde_json::json!({"source":"Rex","uid":"window:1","title":"Server","open":"rex:s/w","links":{}});
    assert_eq!(actions(&tab), [("Go to", "rex:s/w")]);
    assert_eq!(row(&tab, "").split('\t').nth(1), Some("Open in Rex"));
    // The Claude app shows the exact session, whether or not it is running.
    let link = "claude://claude.ai/epitaxy/local_1";
    let mut app =
        serde_json::json!({"source":"Claude Code","uid":"123456","links":{"Claude app":link}});
    assert_eq!(actions(&app), [("App", link), ("Terminal", "123456")]);
    app["open"] = link.into();
    assert_eq!(actions(&app), [("Go to", link), ("Terminal", "123456")]);
    assert!(row(&app, "").contains("Open in Claude  ·  Claude Code"));
    assert!(
        row(&app, "").contains("app-claude,cli-claude,,,,Go to this session in Claude,Terminal,")
    );
    let t3 = serde_json::json!({"source":"T3","uid":"123456"});
    assert!(row(&t3, "").contains(",Launch T3 (only opens the app),Copy ID,"));
}

#[test]
fn every_action_has_an_icon() {
    let drawn = include_str!("../native/icons.swift");
    let all = ["Codex", "Claude Code", "Antigravity", "OpenCode"];
    let mut seen = vec![];
    for (source, label) in all
        .iter()
        .flat_map(|s| [(*s, "Go to"), (*s, "Terminal"), (*s, "Launch")])
        .chain([
            ("Rex", "Go to"),
            ("Devices", "Terminal"),
            ("Devices", "Copy IP"),
            ("T3", "Launch"),
            ("T3", "Copy ID"),
            ("Projects", "Show all"),
            ("Projects", "Folder"),
            ("Projects", "Editor"),
            ("Codex", "Details"),
            ("Codex", "App"),
            ("ChatGPT", "App"),
            ("Sites", "Web"),
            ("Files", "File"),
        ])
    {
        let name = icon(source, label, "");
        assert!(
            drawn.contains(&format!("(\"{name}\", ")),
            "{source} {label} {name}"
        );
        seen.push((source, name));
    }
    // Going to an open tab and resuming in a new one sit side by side.
    let count = seen.len();
    seen.retain(|(s, _)| *s == "Codex");
    let codex = seen.len();
    seen.sort();
    seen.dedup();
    assert!(
        count > codex && seen.len() == codex - 1,
        "only App and Launch match"
    );
}
