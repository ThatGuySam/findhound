mod fast;
mod live;
mod missing;
mod palette;
mod preview;
mod store;
mod tags;
use serde_json::{json, Value};
use std::{
    sync::Arc,
    collections::{BTreeMap, HashMap, HashSet},
    env,
    fs::{self, File},
    io::{self, BufRead, BufReader, Read},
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

impl Index {
    fn add(&mut self, mut m: Value) {
        let i = self.docs.len();
        // Some transcripts use the first 180 characters of the prompt as their title.
        // Recover a bounded continuation only when it is demonstrably the same text.
        let heading = m["title"].as_str().unwrap_or("");
        let text = m["text"].as_str().unwrap_or("");
        if m["source"] != "Files" && heading.chars().count() == 180 && text.starts_with(heading) {
            m["title"] = Value::String(text.chars().take(320).collect());
        }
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
        // Searching uses the original words. Results show a tidier version.
        if m["source"] != "Files" {
            let text = m["text"].as_str().unwrap_or("");
            let name = preview::name(m["title"].as_str().unwrap_or(""), text);
            let text = preview::tidy(text);
            m["title"] = Value::String(name);
            m["text"] = Value::String(text);
        }
        *self
            .counts
            .entry(m["source"].as_str().unwrap().to_owned())
            .or_default() += 1;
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
            place: PLACES.iter().any(|p| m["source"] == *p),
            updated: m["updated"].as_i64().unwrap_or_default(),
            meta: m,
            title,
            body,
        })
    }
    fn find(&self, source: &str, uid: &str) -> Option<&Value> {
        let i = self.ids.get(&(source.to_owned(), uid.to_owned()))?;
        Some(&self.docs[*i].meta)
    }
    fn search(&self, q: &str, source: &str, limit: usize) -> Vec<&Value> {
        let hits = self.ranked(q, source, limit);
        hits.into_iter().map(|(_, _, doc)| doc).collect()
    }
    // Score, time and record, best first.
    fn ranked(&self, q: &str, source: &str, limit: usize) -> Vec<(usize, i64, &Value)> {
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
            // Recent lists work. A project is as new as its last chat and would repeat it.
            if d.place && terms.is_empty() && source.is_empty() && filters.is_empty() {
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
        hits.into_iter()
            .map(|(score, updated, i)| (score, updated, &self.docs[i].meta))
            .collect()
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
                let idx = live.get();
                let (text, filters) = tags::parse(query);
                let hits = if matches!(mode, "semantic" | "remote") && !text.is_empty() {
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
                    idx.search(query, source, 80)
                };
                let hits: Vec<_> = hits.iter().map(|d| preview::record(d, &text)).collect();
                (
                    "application/json",
                    json!({"counts":idx.counts,"facets":idx.facets,"hits":hits,"error":error})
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

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    // Every helper started from here uses the same store.
    env::set_var("RECALL_HOME", std::path::absolute(store::home())?);
    if matches!(cmd, "config" | "store") {
        let script = if cmd == "config" {
            concat!(env!("CARGO_MANIFEST_DIR"), "/configure.py")
        } else {
            concat!(env!("CARGO_MANIFEST_DIR"), "/store.py")
        };
        let status = Command::new(store::python())
            .arg(script)
            .args(&args[1..])
            .status()?;
        std::process::exit(status.code().unwrap_or(1))
    }
    env::set_current_dir(env!("CARGO_MANIFEST_DIR"))?;
    if cmd == "help" || cmd == "--help" {
        println!("recall config --help | store | refresh [--rollouts] | search WORDS | palette | gui [PORT] | sources | embed [COUNT] | semantic WORDS | sync | remote WORDS | eval");
        return Ok(());
    }
    if matches!(cmd, "refresh" | "embed" | "semantic" | "sync" | "remote") {
        let status = if cmd == "refresh" {
            Command::new("./refresh").args(&args[1..]).status()?
        } else {
            Command::new("local/env/bin/python")
                .arg("vectors.py")
                .args(&args)
                .status()?
        };
        std::process::exit(status.code().unwrap_or(1))
    }
    if cmd == "palette" && env::var("RECALL_DEMO").as_deref() == Ok("1") {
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
            if n == 5 {
                doc["open"] = json!("rex:sample/tab");
            }
            index.add(doc);
        }
        return palette::run(store::Live::fixed(index));
    }
    let file = store::home().join("index.fast");
    let gone = |i: usize| i % 53 == 0;
    if cmd == "build" {
        let t: usize = args.get(1).and_then(|x| x.parse().ok()).unwrap_or(4);
        return fast::build(&store::home().join("recall.sqlite"), &file, t, &store::aliases(), &gone);
    }
    if cmd == "quick" {
        // Launch to first ranked list.
        let t = Instant::now();
        let mut f = fast::Fast::open(&file)?;
        let opened = t.elapsed();
        let hits = f.ranked(&args[1..].join(" "), 80);
        println!("open {opened:?} first {:?} hits {} of {}", t.elapsed(), hits.len(), f.n);
        return Ok(());
    }
    if cmd == "ahead" {
        // While someone types: after each letter, prepare the lists for every next letter.
        let mut f = fast::Fast::open(&file)?;
        let db = rusqlite::Connection::open(store::home().join("recall.sqlite")).unwrap();
        let texts: Vec<(String, String)> = db.prepare("SELECT title,substr(text,1,3000) FROM records WHERE id%97=0").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        let (mut one, mut fan) = (vec![], vec![]);
        for q in queries(&texts, 150).iter().filter(|q| q.len() < 40) {
            let mut p = String::new();
            for c in q.chars() { p.push(c);
                let t = Instant::now(); std::hint::black_box(f.ranked(&p, 80)); one.push(t.elapsed().as_nanos());
                let t = Instant::now();
                for c in "abcdefghijklmnopqrstuvwxyz0123456789 ".chars() { std::hint::black_box(f.ranked(&format!("{p}{c}"), 80)); }
                fan.push(t.elapsed().as_nanos());
            }
        }
        println!("keystrokes {} | this list us p50 {:.0} p99 {:.0} | all 37 next lists ms p50 {:.1} p95 {:.1} p99 {:.1} max {:.1}", one.len(), pick(&mut one, 50), pick(&mut one, 99), pick(&mut fan, 50)/1e3, pick(&mut fan, 95)/1e3, pick(&mut fan, 99)/1e3, pick(&mut fan, 100)/1e3);
        return Ok(());
    }
    if cmd == "live" { return live_test(&file); }
    if cmd == "fbench" { return bench(&file); }
    let live = store::Live::load(matches!(cmd, "palette" | "gui"))?;
    if cmd == "same" { return same(&file, live); }
    let index = live.get();
    if index.docs.is_empty() {
        return Err(io::Error::other("Run recall refresh first"));
    }
    match cmd {
        "palette" => palette::run(live)?,
        "gui" => serve(live, args.get(1).map(String::as_str).unwrap_or("9473"))?,
        "bench" => {
            for q in ["recall","r","research","claude code","sqlite index performance","how do i make search faster on my mac","zzzzqqq","the","repo:r5 notes"] {
                let mut t: Vec<_> = (0..15).map(|_| { let s=Instant::now(); std::hint::black_box(index.search(q,"",80)); s.elapsed().as_micros() }).collect();
                t.sort(); println!("{q:45} p50 {:>7}us max {:>7}us hits {}", t[7], t[14], index.search(q,"",80).len());
            }
        }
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
        "search" => {
            let query = args[1..].join(" ");
            let hits = index.search(&query, "", 80);
            let hits: Vec<_> = hits.iter().map(|d| preview::record(d, &query)).collect();
            println!("{}", json!(hits))
        }
        _ => return Err(io::Error::other("Unknown command, see recall help")),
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
            json!({"repo":"Demo/recall","status":["settled"]}),
        ),
        (
            "Calendar two",
            json!({"project":"Recall","repo":"demo/Recall","status":["active"]}),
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
    assert_eq!(titles("recall").len(), 2);
    assert!(titles("settled").is_empty());
    assert_eq!(titles("calendar status:").len(), 3);
    assert_eq!(i.facets["repo"]["Demo/recall"], 2);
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

fn pick(v: &mut [u128], p: usize) -> f64 { v.sort(); v[(v.len() * p / 100).min(v.len() - 1)] as f64 / 1000.0 }
/// Real-looking searches: phrases from random records, cut at a random letter as if still typing.
fn queries(f: &[(String, String)], count: usize) -> Vec<String> {
    let mut x = 88172645463325252u64 ^ env::var("SEED").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0).wrapping_mul(0x9e3779b97f4a7c15);
    let mut r = move |n: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % n.max(1) as u64) as usize };
    let mut out = vec![];
    while out.len() < count {
        let (t, b) = &f[r(f.len())];
        let s = if r(3) == 0 { t } else { b };
        let w: Vec<&str> = s.split_whitespace().collect();
        if w.is_empty() { continue }
        let (a, n) = (r(w.len()), 1 + r(6));
        let mut q = match r(8) {
            0 => (0..n).map(|_| w[r(w.len())]).collect::<Vec<_>>().join(" "), // words out of order
            1 => words(s).nth(a).unwrap_or("a").to_string(),
            2 => t.clone(),
            _ => w[a..(a + n).min(w.len())].join(" "),
        };
        let c = q.chars().count();
        if r(2) == 0 { q = q.chars().take(1 + r(c)).collect() }
        match r(20) { 0 => q.push_str(" repo:r5"), 1 => q.push_str(" -status:arch"), 2 => q.push_str(" source:files"), 3 => q.insert_str(0, "device:mac "), 4 => q = q.to_uppercase(), 5 => q.push_str(" my"), _ => {} }
        out.push(q);
    }
    out
}
fn same(file: &std::path::Path, live: store::Live) -> io::Result<()> {
    let mut index = Arc::try_unwrap(live.take()).ok().unwrap();
    // Both sides use the same made-up missing files, whatever this computer has lost.
    for (i, d) in index.docs.iter_mut().enumerate() { d.meta["missing"] = if i % 53 == 0 { json!("gone") } else { Value::Null } }
    let mut f = fast::Fast::open(file)?;
    assert_eq!(index.docs.len(), f.n);
    let texts: Vec<_> = index.docs.iter().step_by(7).map(|d| (d.title.clone(), d.body.chars().take(3000).collect::<String>())).collect();
    let at: HashMap<*const Value, usize> = index.docs.iter().enumerate().map(|(i, d)| (&d.meta as *const _, i)).collect();
    let n: usize = env::var("N").ok().and_then(|x| x.parse().ok()).unwrap_or(1000);
    let mut qs: Vec<String> = ["", "r", "e", "the", "search my", "my the", "how do i make search faster on my mac", "!!!", "status:active", "status:zzz", "source:files", "-source:files a", "mailbox", "po box", "日本", "é", "a a", "claude code", "repo:r5", "i\u{307}", "ΟΔΟΣ", "claude claude claude code"].iter().map(|s| s.to_string()).collect();
    qs.extend(queries(&texts, n));
    let (mut bad, mut old, mut new) = (0, vec![], vec![]);
    for q in &qs {
        let t = Instant::now(); let a = index.ranked(q, "", 80); old.push(t.elapsed().as_nanos());
        let t = Instant::now(); let b = f.ranked(q, 80); let d = t.elapsed().as_nanos(); new.push(d); if d > 2_000_000 && env::var_os("SLOW").is_some() { println!("{}us {:?} words {} long {} chars {}", d / 1000, f.trace, q.split_whitespace().count(), q.split_whitespace().filter(|w| w.len() > 3).count(), q.len()) }
        let a: Vec<_> = a.into_iter().map(|(s, u, m)| (s, u, at[&(m as *const _)])).collect();
        if a != b { bad += 1; if bad < 6 { let k = a.iter().zip(&b).position(|(x, y)| x != y); println!("DIFF at {k:?} lens {} {} old {:?} new {:?}", a.len(), b.len(), k.map(|k| a[k]), k.map(|k| b[k])); if env::var_os("SHOW").is_some() { println!("  {q:?}") } } }
    }
    println!("queries {} different {bad}\nold us p50 {:.1} p95 {:.1} p99 {:.1} max {:.1}\nnew us p50 {:.1} p95 {:.1} p99 {:.1} max {:.1}", qs.len(), pick(&mut old, 50), pick(&mut old, 95), pick(&mut old, 99), pick(&mut old, 100), pick(&mut new, 50), pick(&mut new, 95), pick(&mut new, 99), pick(&mut new, 100));
    Ok(())
}
fn bench(file: &std::path::Path) -> io::Result<()> {
    let mut f = fast::Fast::open(file)?;
    for q in ["recall","r","research","claude code","sqlite index performance","how do i make search faster on my mac","zzzzqqq","the","repo:r5 notes"] {
        let mut t: Vec<_> = (0..200).map(|_| { let s = Instant::now(); std::hint::black_box(f.ranked(q, 80)); s.elapsed().as_nanos() }).collect();
        // Every list one more key could ask for: 26 letters, 10 digits, space.
        let s = Instant::now();
        for c in "abcdefghijklmnopqrstuvwxyz0123456789 ".chars() { std::hint::black_box(f.ranked(&format!("{q}{c}"), 80)); }
        let ahead = s.elapsed();
        println!("{:?} {q:40} p50 {:>7.1}us p99 {:>7.1}us | all 37 next keys {ahead:?}", f.trace, pick(&mut t, 50), pick(&mut t, 99));
    }
    Ok(())
}

/// Change K records without touching the big file: hide the old copies and keep new ones in a small ordinary index.
fn live_test(file: &std::path::Path) -> io::Result<()> {
    let db = rusqlite::Connection::open(store::home().join("recall.sqlite")).unwrap();
    let mut all = Index { aliases: store::aliases(), ..Default::default() };
    let mut f = fast::Fast::open(file)?;
    let k: usize = env::var("K").ok().and_then(|x| x.parse().ok()).unwrap_or(500);
    let mut small = Index { aliases: store::aliases(), ..Default::default() };
    let (mut pos, mut dead, mut adds) = (vec![], vec![1u8; f.n], vec![]);
    let mut q = db.prepare("SELECT key,host,source,uid,title,updated,links,tags,text FROM catalog ORDER BY rank,snapshot,id").unwrap();
    let mut rows = q.query([]).unwrap(); let mut i = 0;
    while let Some(r) = rows.next().unwrap() {
        let t = |i: usize| r.get::<_, String>(i).unwrap();
        // Every record edited: one in n/k gains a new word and today's date.
        let changed = i % (f.n / k) == 0;
        let mut text = t(8); let mut updated: i64 = r.get(5).unwrap();
        if changed { text.push_str(" freshword edited"); updated += 5000; }
        let doc = json!({"key":t(0),"host":t(1),"source":t(2),"uid":t(3),"title":t(4),"updated":updated,"links":{},"tags":serde_json::from_str::<Value>(&t(7)).unwrap(),"text":text});
        if changed { dead[i] = 0; pos.push(i); let d = doc.clone(); let s = Instant::now(); small.add(d); adds.push(s.elapsed().as_nanos()); }
        all.add(doc); i += 1;
    }
    for (i, d) in all.docs.iter_mut().enumerate() { if i % 53 == 0 { d.meta["missing"] = json!("gone") } }
    for (j, d) in small.docs.iter_mut().enumerate() { if pos[j] % 53 == 0 { d.meta["missing"] = json!("gone") } }
    f.dead = Some(dead);
    let ptr = |ix: &Index| -> HashMap<*const Value, usize> { ix.docs.iter().enumerate().map(|(i, d)| (&d.meta as *const _, i)).collect() };
    let (pa, ps) = (ptr(&all), ptr(&small));
    let texts: Vec<_> = all.docs.iter().step_by(7).map(|d| (d.title.clone(), d.body.chars().take(3000).collect::<String>())).collect();
    let mut qs = queries(&texts, 1500); qs.extend(["freshword", "edited", "", "r", "freshword the"].map(String::from));
    let (mut bad, mut times) = (0, vec![]);
    for q in &qs {
        let want: Vec<_> = all.ranked(q, "", 80).into_iter().map(|(s, u, m)| (s, u, pa[&(m as *const _)])).collect();
        let t = Instant::now();
        let mut got = f.ranked(q, 80);
        got.extend(small.ranked(q, "", 80).into_iter().map(|(s, u, m)| (s, u, pos[ps[&(m as *const _)]])));
        got.sort_unstable_by(|a, b| b.cmp(a)); got.truncate(80);
        times.push(t.elapsed().as_nanos());
        bad += (want != got) as usize;
    }
    println!("changed {} queries {} different {bad} | add one record us p50 {:.0} p95 {:.0} | search us p50 {:.0} p95 {:.0} p99 {:.0}", pos.len(), qs.len(), pick(&mut adds, 50), pick(&mut adds, 95), pick(&mut times, 50), pick(&mut times, 95), pick(&mut times, 99));
    Ok(())
}
