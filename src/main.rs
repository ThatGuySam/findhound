#[cfg(feature = "engine-study")]
mod study;
mod app;
mod compare;
mod completion;
mod copies;
mod fast;
mod list;
mod live;
mod missing;
mod palette;
mod preview;
mod review;
mod saved;
mod store;
mod tags;
mod traces;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    env,
    fs::{self, File},
    io::{self, BufRead, BufReader, IsTerminal, Read, Write},
    process::Command,
    time::Instant,
};
use tiny_http::{Header, Method, Response, Server};

// Results that are not conversations. They must match every word, so that a long
// question still finds chats first.
const PLACES: [&str; 4] = ["Projects", "Sections", "Sites", "Devices"];

struct Doc {
    meta: Value,
    title: String,
    body: String,
    thread: bool,
    place: bool,
    updated: i64,
}
#[derive(Default)]
struct Index {
    docs: Vec<Doc>,
    postings: HashMap<String, Vec<usize>>,
    counts: BTreeMap<String, usize>,
    facets: BTreeMap<&'static str, BTreeMap<String, usize>>,
    // Conversation position by source and ID, to match what is open now.
    ids: HashMap<(String, String), usize>,
    // First spelling of each tag. Git remotes differ in letter case for one repository.
    spellings: HashMap<String, String>,
    // Words that dictation gets wrong, from overrides.json, with what was meant.
    aliases: Vec<(String, String)>,
}

fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
}
fn exact_word(text: &str, term: &str) -> bool {
    text.match_indices(term).any(|(i, _)| {
        !text[..i].ends_with(char::is_alphanumeric)
            && !text[i + term.len()..].starts_with(char::is_alphanumeric)
    })
}
// Reuse a compiled substring search per query term. UTF-8 needles start on character boundaries.
fn strength(text: &str, term: &memchr::memmem::Finder<'_>) -> usize {
    let mut prefix = 0;
    for i in term.find_iter(text.as_bytes()) {
        if !text[..i].ends_with(char::is_alphanumeric) {
            if !text[i + term.needle().len()..].starts_with(char::is_alphanumeric) {
                return 2;
            }
            prefix = 1;
        }
    }
    prefix
}
fn prefix(s: &str) -> &str {
    &s[..s.char_indices().nth(4).map_or(s.len(), |x| x.0)]
}

fn age_days(timestamp: i64) -> i64 {
    if timestamp <= 0 {
        return i64::MAX;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let seconds = if timestamp > 100000000000 {
        timestamp / 1000
    } else {
        timestamp
    };
    (now - seconds).max(0) / 86400
}

/// Some transcripts use the first 180 characters of the prompt as their title.
/// Recover a bounded continuation only when it is demonstrably the same text.
fn lengthen(m: &mut Value) {
    let heading = m["title"].as_str().unwrap_or("");
    let text = m["text"].as_str().unwrap_or("");
    if m["source"] != "Files" && heading.chars().count() == 180 && text.starts_with(heading) {
        m["title"] = Value::String(text.chars().take(320).collect());
    }
}
/// Searching uses the original words. Results show a tidier version.
fn tidy(m: &mut Value) {
    if m["source"] != "Files" {
        let text = m["text"].as_str().unwrap_or("");
        let name = preview::name(m["title"].as_str().unwrap_or(""), text);
        let text = preview::tidy(text);
        m["title"] = Value::String(name);
        m["text"] = Value::String(text);
    }
}

impl Index {
    fn add(&mut self, mut m: Value) {
        let i = self.docs.len();
        lengthen(&mut m);
        let title = m["title"].as_str().unwrap_or("").to_lowercase();
        let mut body = format!(
            "{} {} {} {}",
            m["source"].as_str().unwrap_or(""),
            m["uid"].as_str().unwrap_or(""),
            m["host"].as_str().unwrap_or(""),
            m["text"].as_str().unwrap_or("")
        )
        .to_lowercase();
        // Expand only known alternate spellings in the search index. Preserve original text for display.
        let has = |phrase: &str| exact_word(&body, phrase) || exact_word(&title, phrase);
        let post_box = [
            "po box",
            "p.o. box",
            "post office box",
            "mail box",
            "mailbox",
        ]
        .iter()
        .any(|p| has(p));
        let spoken: Vec<_> = self
            .aliases
            .iter()
            .filter(|(heard, _)| has(heard))
            .map(|(_, meant)| meant.clone())
            .collect();
        if post_box {
            body.push_str(" mailbox po box");
        }
        for meant in spoken {
            body.push(' ');
            body.push_str(&meant);
        }
        for key in tags::KEYS {
            for value in tags::values(&m, key) {
                let name = self
                    .spellings
                    .entry(value.to_lowercase())
                    .or_insert_with(|| value.to_owned());
                *self
                    .facets
                    .entry(key)
                    .or_default()
                    .entry(name.clone())
                    .or_default() += 1;
                // Status words are too common in prose. Match those only through a filter.
                // One project can have dozens of sites, which would bury its chats.
                if key != "status" && m["source"] != "Sites" {
                    body.push(' ');
                    body.push_str(&value.to_lowercase());
                }
            }
        }
        tidy(&mut m);
        if m["source"] != missing::NOTICE {
            *self
                .counts
                .entry(m["source"].as_str().unwrap().to_owned())
                .or_default() += 1;
        }
        for token in words(&title) {
            for n in 1..=3 {
                let key: String = token.chars().take(n).collect();
                let list = self.postings.entry(key).or_default();
                if list.last() != Some(&i) {
                    list.push(i)
                }
            }
        }
        for token in words(&title).chain(words(&body)).filter(|t| t.len() >= 4) {
            let key = prefix(token);
            if let Some(list) = self.postings.get_mut(key) {
                if list.last() != Some(&i) {
                    list.push(i)
                }
            } else {
                self.postings.insert(key.to_owned(), vec![i]);
            }
        }
        if m["source"] != "Files" {
            if let (Some(source), Some(uid)) = (m["source"].as_str(), m["uid"].as_str()) {
                self.ids.entry((source.into(), uid.into())).or_insert(i);
            }
        }
        self.docs.push(Doc {
            thread: m["source"] != "Files",
            place: PLACES.iter().any(|p| m["source"] == *p) || m["source"] == missing::NOTICE,
            updated: m["updated"].as_i64().unwrap_or_default(),
            meta: m,
            title,
            body,
        })
    }
    /// Join an index of the records that follow. The result is the same as adding them here.
    fn append(&mut self, other: Index) {
        let start = self.docs.len();
        if start == 0 {
            let aliases = std::mem::take(&mut self.aliases);
            *self = Index { aliases, ..other };
            return;
        }
        for (key, list) in other.postings {
            let list = list.into_iter().map(|i| i + start);
            self.postings.entry(key).or_default().extend(list);
        }
        for (source, n) in other.counts {
            *self.counts.entry(source).or_default() += n;
        }
        for (lower, name) in other.spellings {
            self.spellings.entry(lower).or_insert(name);
        }
        for (key, names) in other.facets {
            let all = self.facets.entry(key).or_default();
            for (name, n) in names {
                let name = self.spellings[&name.to_lowercase()].clone();
                *all.entry(name).or_default() += n;
            }
        }
        for (id, i) in other.ids {
            self.ids.entry(id).or_insert(i + start);
        }
        self.docs.extend(other.docs);
    }
    fn find(&self, source: &str, uid: &str) -> Option<(usize, Value)> {
        let i = *self.ids.get(&(source.to_owned(), uid.to_owned()))?;
        Some((i, self.docs[i].meta.clone()))
    }
    fn search(&self, q: &str, source: &str, limit: usize) -> Vec<&Value> {
        let hits = self.ranked(q, source, limit);
        hits.into_iter().map(|(_, _, doc)| doc).collect()
    }
    // Score, time and record, best first.
    fn ranked(&self, q: &str, source: &str, limit: usize) -> Vec<(usize, i64, &Value)> {
        let hits = self.places(q, source, limit).into_iter();
        hits.map(|(score, updated, i)| (score, updated, &self.docs[i].meta))
            .collect()
    }
    // Score, time and position, best first. Fast::ranked in fast.rs must do the same.
    fn places(&self, q: &str, source: &str, limit: usize) -> Vec<(usize, i64, usize)> {
        let (q, filters) = tags::parse(q);
        let q = q.trim().to_lowercase();
        let terms: Vec<_> = words(&q).take(16).collect();
        let long_count = terms.iter().filter(|w| w.chars().count() >= 4).count();
        let needles: Vec<_> = terms
            .iter()
            .map(|t| memchr::memmem::Finder::new(t.as_bytes()))
            .collect();
        let mut candidates = vec![0u16; self.docs.len()];
        let mut hits = vec![];
        // Short queries search titles. Longer queries also admit partial matches in conversations.
        let short = terms.len() == 1 && terms[0].chars().count() < 4;
        if short {
            if let Some(list) = self.postings.get(terms[0]) {
                for &i in list {
                    candidates[i] = 1
                }
            }
        } else if terms.is_empty() {
            candidates.fill(1);
        } else {
            for (bit, t) in terms.iter().enumerate() {
                if t.chars().count() < 4 {
                    continue;
                }
                if let Some(list) = self.postings.get(prefix(t)) {
                    for &i in list {
                        candidates[i] |= 1 << bit
                    }
                }
            }
            if terms.iter().all(|t| t.chars().count() < 4) {
                candidates.fill(1)
            }
        }
        for (i, count) in candidates.into_iter().enumerate() {
            if count == 0 {
                continue;
            }
            let d = &self.docs[i];
            if !source.is_empty() && d.meta["source"] != source {
                continue;
            }
            if !filters.iter().all(|f| f.accepts(&d.meta)) {
                continue;
            }
            let thread = d.thread;
            // Something Findhound needs from the person comes first until it is solved.
            if d.meta["source"] == missing::NOTICE && terms.is_empty() {
                if source.is_empty() && filters.is_empty() {
                    hits.push((1, 0, i));
                }
                continue;
            }
            // The newest are chats. A project is as new as its last chat and would repeat it,
            // and agents write far more files than anyone wants to see here.
            if (d.place || !thread) && terms.is_empty() && source.is_empty() && filters.is_empty() {
                continue;
            }
            let strict = !thread || d.place;
            if strict && (count.count_ones() as usize) < long_count {
                continue;
            }
            let mut score = 0;
            if !q.is_empty() {
                let mut matched = 0;
                let mut exact = 0;
                for (bit, needle) in needles.iter().enumerate() {
                    if terms[bit].chars().count() >= 4 && count & (1 << bit) == 0 {
                        continue;
                    }
                    let title = strength(&d.title, needle);
                    if title > 0 {
                        score += 10 + 8 * title;
                        exact += usize::from(title == 2);
                    } else if !short {
                        let body = strength(&d.body, needle);
                        if body == 0 {
                            continue;
                        }
                        score += 4 + 8 * body;
                        exact += usize::from(body == 2);
                    } else {
                        continue;
                    }
                    matched += 1;
                }
                if matched == 0 || (strict && matched < terms.len()) {
                    continue;
                }
                if matched == terms.len() {
                    score += 10
                }
                score += matched * 42 + exact * 12;
                if thread {
                    let age = age_days(d.updated) as f64;
                    score += (32.0 * (-age / 60.0).exp2()).round() as usize;
                    if matched == terms.len() && matched > 1 && exact_word(&d.body, &q) {
                        score += 24
                    }
                }
                if d.title == q {
                    score += 60
                } else if exact_word(&d.title, &q) {
                    score += if d.title.starts_with(&q) { 12 } else { 8 }
                }
                if thread {
                    // A mention in a short conversation is more specific than one in a long dump.
                    score += 12 + (6usize.saturating_sub(d.body.len() / 200))
                }
            }
            if !missing::reason(&d.meta).is_empty() {
                score = score.saturating_sub(missing::PENALTY)
            }
            hits.push((score, d.updated, i));
        }
        if hits.len() > limit {
            hits.select_nth_unstable_by(limit, |a, b| b.cmp(a));
            hits.truncate(limit)
        }
        hits.sort_unstable_by(|a, b| b.cmp(a));
        hits
    }
}

fn serve(live: store::Live, addr: &str) -> io::Result<()> {
    let server = Server::http(format!("127.0.0.1:{addr}")).map_err(io::Error::other)?;
    println!("http://127.0.0.1:{addr}/");
    for mut req in server.incoming_requests() {
        let host = format!("127.0.0.1:{addr}");
        if !req
            .headers()
            .iter()
            .any(|h| h.field.equiv("Host") && h.value.as_str() == host)
            || req
                .headers()
                .iter()
                .any(|h| h.field.equiv("Origin") && h.value.as_str() != format!("http://{host}"))
        {
            let _ = req.respond(Response::empty(403));
            continue;
        }
        let (mime, data) = match (req.method(), req.url()) {
            (Method::Get, "/" | "/?demo") => ("text/html", fs::read_to_string("index.html")?),
            (Method::Post, "/search")
                if req.headers().iter().any(|h| h.field.equiv("X-Finder")) =>
            {
                let mut raw = String::new();
                if req.as_reader().take(4096).read_to_string(&mut raw).is_err() {
                    continue;
                }
                let payload: Value = serde_json::from_str(&raw).unwrap_or_default();
                let query = payload["q"].as_str().unwrap_or("");
                let source = payload["source"].as_str().unwrap_or("");
                let mode = payload["mode"].as_str().unwrap_or("");
                let mut error = "";
                let mut plain = false;
                let idx = live.loaded();
                let (text, filters) = tags::parse(query);
                let reviews;
                let hits = if let Some(filter) = review::filter(query) {
                    reviews = review::hits(filter).unwrap_or_else(|_| {
                        error = "Claude review unavailable. Run findhound audit --scan.";
                        vec![]
                    });
                    reviews
                        .iter()
                        .filter(|d| source.is_empty() || d["source"] == source)
                        .collect()
                } else if matches!(mode, "semantic" | "remote") && !text.is_empty() {
                    let output = Command::new("local/env/bin/python")
                        .args(["vectors.py", mode, &text])
                        .env("FINDER_KEYS", "1")
                        .output();
                    match output
                        .ok()
                        .filter(|p| p.status.success())
                        .and_then(|p| serde_json::from_slice::<Vec<String>>(&p.stdout).ok())
                    {
                        Some(ids) => {
                            let found: HashMap<_, _> = idx
                                .docs
                                .iter()
                                .map(|d| (d.meta["key"].as_str().unwrap_or(""), &d.meta))
                                .filter(|(key, _)| ids.iter().any(|id| id == key))
                                .collect();
                            ids.iter()
                                .filter_map(|id| found.get(id.as_str()).copied())
                                .filter(|d| source.is_empty() || d["source"] == source)
                                .filter(|d| filters.iter().all(|f| f.accepts(d)))
                                .collect()
                        }
                        None => {
                            error = "Vector search unavailable";
                            vec![]
                        }
                    }
                } else {
                    plain = true;
                    idx.search(query, source, 80)
                };
                let mut hits: Vec<_> = hits.into_iter().cloned().collect();
                if plain {
                    hits = traces::add(query, hits, 80, traces::TYPING, |from, uid| {
                        let known = idx.find(from, uid).map(|(_, doc)| doc);
                        known.filter(|_| source.is_empty() || source == from)
                    });
                    hits.retain(|d| source.is_empty() || d["source"] == source);
                }
                let hits: Vec<_> = hits.iter().map(|d| preview::record(d, &text)).collect();
                (
                    "application/json",
                    json!({"counts":idx.counts,"facets":idx.facets,"hits":hits,"suggestions":completion::suggestions(query),"error":error})
                        .to_string(),
                )
            }
            _ => {
                let _ = req.respond(Response::empty(404));
                continue;
            }
        };
        let mut response = Response::from_string(data);
        for (k,v) in [("Content-Type",mime),("Cache-Control","no-store"),("Content-Security-Policy","default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'")]{
            response.add_header(Header::from_bytes(k,v).unwrap())
        }
        let _ = req.respond(response);
    }
    Ok(())
}

const HELP: &str = "\
Find your AI conversations and jump back into them.

  findhound refresh             Read your conversations. Run this first
  findhound search WORDS        List the best matches, newest first without words
  findhound resume ID           Reopen a conversation in this terminal
  findhound app                 Open the Mac app, and put it in Applications
  findhound gui [PORT]          Search in your browser, on this computer only
  findhound store               Show where the index is and what is in it
  findhound config --help       Add ChatGPT and Claude exports, and other settings
  findhound completions SHELL   Print Bash or Zsh completion definitions
  findhound audit --scan        Check local Claude Code transcripts
  findhound search audit:claude  Review flagged replies and edits
  findhound traces WORDS        Search tool calls, replies and results in sessions
  findhound traces --help       Read new sessions, filter, or outline one session

Search lists 10 results. These options go before the words:
  --limit N                  List up to N results, at most 80. --all is 80
  --json                     Print JSON, as a pipe gets
  --fields title,uid,links   Print only these fields, one JSON result per line

Filter with tags, such as: findhound search status:active repo:planner calendar

More: https://github.com/ThatGuySam/findhound
";
const COMMANDS: [&str; 12] = [
    "refresh", "search", "gui", "palette", "sources", "index", "same", "eval", "embed", "semantic",
    "sync", "remote",
];

/// Print the results for a person, or as JSON.
fn search(args: &[String]) -> io::Result<()> {
    let mut json = !io::stdout().is_terminal();
    let (mut limit, mut fields, mut from) = (None, vec![], 1);
    while let Some(flag) = args.get(from) {
        let value = args.get(from + 1).map_or("", String::as_str);
        match flag.as_str() {
            "--json" => json = true,
            "--all" => limit = Some(80),
            "--limit" => {
                let n = value.parse().ok().filter(|n| (1..=80).contains(n));
                limit =
                    Some(n.ok_or_else(|| io::Error::other("--limit needs a number from 1 to 80"))?);
                from += 1;
            }
            "--fields" => {
                fields = value.split(',').collect();
                if let Some(odd) = fields.iter().find(|f| !preview::FIELDS.contains(f)) {
                    return Err(io::Error::other(format!(
                        "There is no field \"{odd}\". Choose from: {}",
                        preview::FIELDS.join(",")
                    )));
                }
                from += 1;
            }
            _ => break,
        }
        from += 1;
    }
    let query = args[from..].join(" ");
    let mut hits = if let Some(filter) = review::filter(&query) {
        review::hits(filter)?
    } else {
        store::Live::once(&query, 80)?.ok_or_else(|| io::Error::other(store::EMPTY))?
    };
    let mut out = io::stdout().lock();
    if json || !fields.is_empty() {
        hits.truncate(limit.unwrap_or(80));
    }
    if !fields.is_empty() {
        for doc in &hits {
            writeln!(out, "{}", preview::pick(doc, &query, &fields))?;
        }
        return Ok(());
    }
    if json {
        let hits: Vec<_> = hits.iter().map(|d| preview::record(d, &query)).collect();
        return writeln!(out, "{}", json!(hits));
    }
    if hits.is_empty() {
        return writeln!(out, "Nothing found. Try fewer words.");
    }
    let shown = &hits[..hits.len().min(limit.unwrap_or(10))];
    let color = env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
    write!(out, "{}", list::show(shown, &query, color))?;
    if hits.len() > shown.len() {
        writeln!(out, "More matches: {} search --all {query}", copies::name())?;
    }
    Ok(())
}

fn main() {
    if let Err(err) = run() {
        // The reader of a pipe, such as head, may stop early.
        if err.kind() != io::ErrorKind::BrokenPipe {
            eprintln!("{}", copies::named(&err.to_string()));
            std::process::exit(1)
        }
    }
}

/// Say so when a terminal finds another copy of the command first.
fn explain() {
    if let Some(text) = copies::notice() {
        eprintln!("{text}\n");
    }
}

fn run() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    #[cfg(feature = "engine-study")]
    if args.first().is_some_and(|a| a == "engine-study") {
        return study::run(&args[1]);
    }
    if completion::handle(&args) {
        return Ok(());
    }
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    // Every helper started from here uses the same store.
    env::set_var("FINDHOUND_HOME", std::path::absolute(store::home())?);
    if store::packaged().is_some() {
        // Writing into the app would break its signature.
        env::set_var("PYTHONDONTWRITEBYTECODE", "1");
    }
    if matches!(cmd, "help" | "--help" | "-h") {
        print!("{}", copies::named(HELP));
        return Ok(());
    }
    if matches!(cmd, "version" | "--version" | "-V") {
        println!("{} {}", copies::name(), env!("CARGO_PKG_VERSION"));
        explain();
        return Ok(());
    }
    if cmd == "app" {
        explain();
        return app::open();
    }
    if matches!(
        cmd,
        "config" | "store" | "resume" | "audit" | "traces" | "preview" | "handoff"
    ) {
        let script = match cmd {
            "preview" => "native/preview.py", // For the apps. See palette::preview.
            "handoff" => "native/handoff.py", // For the Swift app.
            "audit" => "review.py",
            "traces" => "steps.py",
            "config" => "configure.py",
            "store" => "store.py",
            _ => "resume.py",
        };
        let status = Command::new(store::python())
            .arg(store::root().join(script))
            .args(&args[1..])
            .status()?;
        std::process::exit(status.code().unwrap_or(1))
    }
    env::set_current_dir(store::root())?;
    if !COMMANDS.contains(&cmd) {
        explain();
        return Err(io::Error::other(format!(
            "There is no command {cmd}. Try: findhound search {}",
            args.join(" ")
        )));
    }
    if matches!(cmd, "refresh" | "embed" | "semantic" | "sync" | "remote") {
        if store::packaged().is_some() {
            if cmd != "refresh" {
                eprintln!("Search by meaning needs a source checkout. See docs/reference.md");
                std::process::exit(1)
            }
            // The refresh script calls python3.
            let bin = store::python().with_file_name("");
            let path = env::var("PATH").unwrap_or_default();
            env::set_var("PATH", format!("{}:{path}", bin.display()));
        }
        // The refresh script saves the search index with this program.
        env::set_var("FINDHOUND_FINDER", env::current_exe()?);
        let person = cmd == "refresh" && io::stderr().is_terminal();
        if person {
            eprintln!("Reading your conversations. The first time can take a few minutes.");
        }
        let status = if cmd == "refresh" {
            Command::new("./refresh").args(&args[1..]).status()?
        } else {
            Command::new("local/env/bin/python")
                .arg("vectors.py")
                .args(&args)
                .status()?
        };
        if person && status.success() {
            eprintln!("Done. Try: findhound search WORDS");
        }
        std::process::exit(status.code().unwrap_or(1))
    }
    if cmd == "palette" && env::var("FINDHOUND_DEMO").as_deref() == Ok("1") {
        let mut index = Index::default();
        for (n, title) in [
            "Conference planning",
            "Venue shortlist",
            "Volunteer schedule",
            "@\"/Users/demo/.claude/uploads/0ee8f2fc/a1b2c3d4-notes.png\" Turn these notes into a project plan",
            "Design review",
            "Travel receipts",
            "Speaker checklist",
            "Post office box renewal",
        ]
        .into_iter()
        .enumerate()
        {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let (source, links) = match n % 3 {
                0 => (
                    "Claude Cloud",
                    json!({"Claude web":"https://claude.ai/chat/example"}),
                ),
                1 => (
                    "ChatGPT",
                    json!({"ChatGPT web":"https://chatgpt.com/c/example"}),
                ),
                _ => (
                    "Codex",
                    json!({"Codex":"codex://threads/example","File":"file:///dev/null"}),
                ),
            };
            let text = match n {
                1 => "The library hall is free, so ask about a conference rate for March",
                4 => "Compare the badge layouts before the conference printer closes",
                _ => "",
            };
            // One row carries more than fits, so offscreen renders show how it is cut.
            let tags = match n {
                7 => {
                    json!({"project":"Unbroken".repeat(12),"repo":["demo/calendar","demo/venue-website","demo/tools"],"status":["settled","pinned"]})
                }
                6 => {
                    json!({"project":"Autumn conference","repo":"demo/venue-website","section":"This week","status":"settled"})
                }
                5 => json!({}),
                _ => json!({"project":"Conference","status":"active"}),
            };
            let mut doc = json!({"key":n.to_string(),"uid":format!("example{n}"),"source":source,"title":title,"updated":now-(7-n) as u64*86400,"links":links,"tags":tags,"text":text});
            if n == 2 {
                doc["missing"] = json!(missing::EXAMPLE);
            }
            if matches!(n, 1 | 4) {
                let (ask, answer) = match n {
                    1 => ("Which places near the park fit **150 people**, and which are free in March?", "Three fit:\n\n- **Library hall**, 180 seats, free on all weekends\n- Old mill, 160 seats, free from March 14\n- Boat house, 150 seats, already booked\n\nThe library hall is the best fit. Ask about a conference rate, because `hall-rates.pdf` only lists weekday prices."),
                    _ => ("Compare the badge layouts before the conference printer closes", "The second layout reads better from two meters away. The name is **twice as large**, and the company moves below it."),
                };
                doc["messages"] = json!([
                    {"who":"user","text":"Let's plan this step by step."},
                    {"who":"assistant","text":"Good idea. What is the first question?"},
                    {"who":"user","text":ask},
                    {"who":"assistant","text":answer},
                    {"who":"user","text":"Great, write to them about the conference rate."},
                    {"who":"assistant","text":"Here is a short draft:\n\n> Hello, we are planning a conference for 150 people."},
                    {"who":"user","text":"Thanks!"},
                ]);
            }
            if n == 5 {
                doc["open"] = json!("rex:sample/tab");
            }
            index.add(doc);
        }
        // FINDHOUND_SLOW is how many milliseconds each part of the sample data takes to load.
        let slow = env::var("FINDHOUND_SLOW").ok().and_then(|v| v.parse().ok());
        return palette::run(match slow {
            Some(ms) => store::Live::slow(index, std::time::Duration::from_millis(ms)),
            None => store::Live::fixed(index),
        });
    }
    if cmd == "palette" {
        return palette::run(store::Live::start());
    }
    if cmd == "index" {
        return saved::save();
    }
    if cmd == "search" {
        return search(&args);
    }
    let live = store::Live::load(cmd == "gui")?;
    let index = live.loaded();
    if index.docs.is_empty() {
        return Err(io::Error::other(store::EMPTY));
    }
    match cmd {
        "gui" => serve(live, args.get(1).map(String::as_str).unwrap_or("9473"))?,
        "same" => compare::run(&index, args.get(1).and_then(|n| n.parse().ok()))?,
        "sources" => println!("{}", json!(index.counts)),
        "eval" => {
            let ids: HashSet<_> = index
                .docs
                .iter()
                .map(|d| d.meta["uid"].as_str().unwrap())
                .collect();
            let (mut total, mut present, mut hit, mut times) = (0, 0, 0, vec![]);
            for line in BufReader::new(File::open(store::home().join("pairs"))?).lines() {
                let [q, id]: [String; 2] = serde_json::from_str(&line?)?;
                total += 1;
                if !ids.contains(id.as_str()) {
                    continue;
                }
                present += 1;
                let start = Instant::now();
                if index.search(&q, "", 10).iter().any(|m| m["uid"] == id) {
                    hit += 1
                }
                times.push(start.elapsed().as_micros());
            }
            times.sort();
            println!(
                "pairs={total} indexed={present} hit@10={hit} p95_us={:?}",
                times.get(times.len() * 95 / 100)
            );
        }
        _ => return Err(io::Error::other("Unknown command, see findhound help")),
    }
    Ok(())
}
#[test]
fn ranking() {
    let mut i = Index::default();
    for (source, title, text) in [
        ("Files", "other", "City skyline"),
        ("Codex", "City skyline", ""),
    ] {
        i.add(json!({"title":title,"source":source,"text":text}))
    }
    assert_eq!(i.search("cit sky", "", 2)[0]["source"], "Codex");
    assert_eq!(i.search("city", "Files", 2).len(), 1);
    assert!(i.search("xyzzy", "", 1).is_empty());
}

#[test]
fn spoken_names_and_mail() {
    let mut i = Index {
        aliases: vec![("acmay".into(), "acme".into())],
        ..Default::default()
    };
    for (title, text) in [
        ("Bandana review", ""),
        ("Project", "Send Dana the PO box for Acmay"),
        ("Other", "Dana Example"),
    ] {
        i.add(json!({"source":"Claude Code","title":title,"text":text}));
    }
    assert_eq!(i.search("dana", "", 8).len(), 2);
    assert_eq!(
        i.search("dana example mailbox acme", "", 8)[0]["title"],
        "Project"
    );
    assert!(i.search("dana", "Files", 8).is_empty());
}

#[test]
fn clipped_prompt() {
    let mut i = Index::default();
    let prefix = "topic ".repeat(30);
    i.add(json!({"title":prefix,"source":"Claude Code","text":format!("{prefix}Dana renewed the PO box")}));
    assert_eq!(i.search("dana mailbox", "", 8).len(), 1);
    assert_eq!(i.search("dan", "", 8).len(), 1);
}

#[test]
fn freshness_respects_specificity() {
    let mut i = Index::default();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    for (title, text, updated) in [
        ("Dana calendar", "", now - 700 * 86400),
        ("Renewal", "Dana documents", now),
        ("Annual meeting", "Dana Monroe mailbox", now - 400 * 86400),
    ] {
        i.add(json!({"source":"Codex","title":title,"text":text,"updated":updated}));
    }
    assert_eq!(i.search("dana", "", 8)[0]["title"], "Renewal");
    assert_eq!(
        i.search("dana monroe mailbox", "", 8)[0]["title"],
        "Annual meeting"
    );
}

#[test]
fn missing_files_rank_lower() {
    let mut i = Index::default();
    for (title, text, gone) in [
        ("Venue visit", "", "gone"),
        ("Venue", "", ""),
        ("Notes", "venue", ""),
        ("Calendar shortlist", "", "gone"),
        ("Calendar", "", ""),
    ] {
        i.add(json!({"source":"Codex","title":title,"text":text,"missing":gone}));
    }
    let first = |q: &str| i.search(q, "", 8)[0]["title"].as_str().unwrap().to_string();
    assert_eq!(i.search("venue", "", 8)[2]["title"], "Venue visit");
    // A clearly better match still leads.
    assert_eq!(first("calendar shortlist"), "Calendar shortlist");
}

#[test]
fn metadata_filters() {
    let mut i = Index::default();
    for (title, tags) in [
        (
            "Calendar one",
            json!({"repo":"Demo/findhound","status":["settled"]}),
        ),
        (
            "Calendar two",
            json!({"project":"Findhound","repo":"demo/Findhound","status":["active"]}),
        ),
        ("Calendar three", json!({})),
    ] {
        i.add(json!({"source":"T3","title":title,"text":"","tags":tags}));
    }
    let titles = |q: &str| {
        i.search(q, "", 8)
            .iter()
            .map(|m| m["title"].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(titles("status:settled"), ["Calendar one"]);
    assert_eq!(titles("calendar -status:settled").len(), 2);
    assert_eq!(titles("findhound").len(), 2);
    assert!(titles("settled").is_empty());
    assert_eq!(titles("calendar status:").len(), 3);
    assert_eq!(i.facets["repo"]["Demo/findhound"], 2);
}

#[test]
fn places_need_every_word() {
    let mut i = Index::default();
    for (source, title, text) in [
        ("T3", "Plan the shop launch", ""),
        ("Projects", "Shop", "T3"),
        ("Sites", "shop.example.com", "shop"),
    ] {
        i.add(json!({"source":source,"host":"Desk","title":title,"text":text,"updated":1,"tags":{"project":"Storefront"}}));
    }
    let sources = |q: &str| {
        i.search(q, "", 8)
            .iter()
            .map(|m| m["source"].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(sources("shop")[0], "Projects");
    assert_eq!(sources("example site shop launch"), ["T3"]);
    assert_eq!(sources(""), ["T3"]);
    assert_eq!(sources("project:storefront").len(), 3);
    assert!(!sources("storefront").contains(&"Sites"));
    assert_eq!(sources("source:sites"), ["Sites"]);
    assert_eq!(sources("device:desk -source:t3").len(), 2);
}

#[test]
fn joined_parts_match_one_index() {
    let docs: Vec<_> = (0..12)
        .map(|n| {
            json!({"source":if n % 4 == 0 {"Projects"} else {"Codex"},"uid":format!("id{}", n % 7),
                "title":format!("Calendar {n}"),"text":if n % 2 == 0 {"venue"} else {"budget"},
                "updated":n % 3,"tags":{"project":if n % 5 == 0 {"SHOP"} else {"Shop"},"repo":format!("demo/r{n}")}})
        })
        .collect();
    let build = |docs: &[Value]| {
        let mut index = Index::default();
        docs.iter().for_each(|d| index.add(d.clone()));
        index
    };
    let whole = build(&docs);
    let mut joined = Index::default();
    for part in docs.chunks(5) {
        joined.append(build(part));
    }
    assert_eq!(joined.postings, whole.postings);
    assert_eq!(joined.counts, whole.counts);
    assert_eq!(joined.facets, whole.facets);
    assert_eq!(joined.spellings, whole.spellings);
    assert_eq!(joined.ids, whole.ids);
    for q in ["calendar", "venue shop", "", "cal", "project:shop budget"] {
        assert_eq!(joined.search(q, "", 9), whole.search(q, "", 9), "{q}");
    }
}

#[cfg(test)]
#[path = "../study/probe.rs"]
mod probe;
