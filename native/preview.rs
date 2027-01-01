//! The part of a conversation that a search found, and a new chat that starts with it,
//! without any drawing. Rune and GPUI share this. The Swift app has the same rules in
//! Preview.swift and Handoff.swift.
#![allow(dead_code)]

use super::{Item, Search, finder};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    ops::Range,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, channel},
    },
    time::{Duration, Instant},
};

/// So many of the best results go along with a search.
pub const MOST: usize = 5;
/// So many apps have a button of their own. The others are in the menu.
pub const BUTTONS: usize = 4;
/// Show the picked result once the arrow keys rest this long.
pub const FOLLOW: Duration = Duration::from_millis(120);
/// Waits shorter than this show nothing.
pub const PATIENCE: Duration = Duration::from_millis(250);

/// Work of another process. Look with `poll` whether it is done.
pub struct Task<T> {
    reply: Receiver<T>,
    child: Arc<Mutex<Option<Child>>>,
    /// Stop the process when nobody waits for it any more.
    stops: bool,
}
impl<T: Send + 'static> Task<T> {
    /// Run a command with this as its input. `wake` is called on another thread when the
    /// result is there.
    fn start(
        mut command: Command,
        input: String,
        stops: bool,
        wake: impl FnOnce() + Send + 'static,
        then: impl FnOnce(Option<String>) -> T + Send + 'static,
    ) -> Self {
        let (send, reply) = channel();
        let child = Arc::new(Mutex::new(None));
        let shared = child.clone();
        std::thread::spawn(move || {
            let text = (|| {
                let mut child = command
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .spawn()
                    .ok()?;
                let (to, from) = (child.stdin.take(), child.stdout.take());
                *shared.lock().unwrap() = Some(child);
                // A process that was stopped doesn't read all of it.
                let _ = to?.write_all(input.as_bytes());
                let mut text = String::new();
                from?.read_to_string(&mut text).ok()?;
                let mut child = shared.lock().unwrap().take()?;
                child.wait().ok()?.success().then_some(text)
            })();
            let _ = send.send(then(text));
            wake();
        });
        Self {
            reply,
            child,
            stops,
        }
    }
    /// The result, once. Sample data is there at once, so that pictures have it.
    pub fn poll(&self) -> Option<T> {
        if sample() && std::env::var_os("FINDHOUND_SLOW").is_none() {
            return self.reply.recv().ok();
        }
        self.reply.try_recv().ok()
    }
}
impl<T> Drop for Task<T> {
    fn drop(&mut self) {
        if let Some(child) = self.child.lock().unwrap().as_mut().filter(|_| self.stops) {
            let _ = child.kill();
        }
    }
}
fn sample() -> bool {
    std::env::var("FINDHOUND_DEMO").as_deref() == Ok("1")
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Message {
    /// user, assistant, other, or nothing for a document.
    pub who: String,
    pub text: String,
    /// Where it starts in the file, or 0.
    pub line: u64,
    /// In seconds since 1970, or 0.
    pub when: i64,
    /// Whether it has the words.
    pub hit: bool,
    /// How many messages are left out here. The rest is then empty.
    pub skipped: usize,
}
/// What native/preview.py found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Passage {
    pub messages: Vec<Message>,
    best: usize,
    /// How many messages have the words. Only some of them are shown.
    pub hits: usize,
    pub note: String,
}
impl Passage {
    fn new(text: Option<String>) -> Self {
        let value = text.and_then(|t| serde_json::from_str::<Value>(&t).ok());
        let Some(v) = value else {
            return Self {
                note: "This conversation could not be read.".into(),
                ..Default::default()
            };
        };
        let number = |v: &Value| v.as_u64().unwrap_or(0) as usize;
        let message = |m: &Value| Message {
            who: words(&m["who"]),
            text: words(&m["text"]),
            line: m["line"].as_u64().unwrap_or(0),
            when: m["when"].as_f64().unwrap_or(0.) as i64,
            hit: m["hit"] == true,
            skipped: number(&m["skipped"]),
        };
        Self {
            messages: list(&v["messages"]).iter().map(message).collect(),
            best: number(&v["best"]),
            hits: number(&v["hits"]),
            note: words(&v["note"]),
        }
    }
}
fn words(v: &Value) -> String {
    v.as_str().unwrap_or("").into()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

/// A place where a result can be opened.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub label: String,
    pub icon: String,
    pub hint: String,
}
/// What the preview shows, and where it can be opened.
pub struct Preview {
    /// The result, by the number of its list and its place there.
    pub number: usize,
    pub row: usize,
    pub item: Item,
    pub actions: Vec<Action>,
    pub terms: Vec<String>,
    limits: Vec<String>,
    /// What a review result is about.
    pub quote: String,
    /// None while it is being read.
    pub passage: Option<Passage>,
    /// The message that was scrolled to last, as an index.
    pub at: usize,
    /// Goes up when the preview should scroll there.
    pub reveal: usize,
    pub since: Instant,
    reading: Option<Task<Passage>>,
    /// Whether the file opens in VS Code, which can go to a line.
    editor: Option<Task<bool>>,
    goes_to_line: bool,
}
impl Preview {
    /// Whether the passage arrived just now. Ask this before drawing, or after the wake.
    pub fn poll(&mut self) -> bool {
        if let Some(yes) = self.editor.as_ref().and_then(Task::poll) {
            (self.goes_to_line, self.editor) = (yes, None);
        }
        let Some(passage) = self.reading.as_ref().and_then(Task::poll) else {
            return false;
        };
        self.reading = None;
        self.at = passage.best;
        self.passage = Some(passage);
        self.reveal += 1;
        true
    }
    /// Which messages have the words, as indexes.
    pub fn places(&self) -> Vec<usize> {
        let all = self
            .passage
            .iter()
            .flat_map(|p| p.messages.iter().enumerate());
        all.filter(|(_, m)| m.hit).map(|(i, _)| i).collect()
    }
    /// Go to the next message with the words, or the one before.
    pub fn step(&mut self, by: isize) {
        let places = self.places();
        if places.is_empty() {
            return;
        }
        let now = places.iter().position(|i| *i == self.at).unwrap_or(0) as isize;
        self.at = places[(now + by).rem_euclid(places.len() as isize) as usize];
        self.reveal += 1;
    }
    /// Whether this message is the one that was scrolled to, and has the words.
    pub fn current(&self, i: usize) -> bool {
        let messages = self.passage.as_ref().map(|p| &p.messages);
        i == self.at && messages.and_then(|m| m.get(i)).is_some_and(|m| m.hit)
    }
    /// The line above the messages: which match this is, or what is worth knowing.
    pub fn bar(&self) -> Option<String> {
        let passage = self.passage.as_ref().filter(|p| !p.messages.is_empty())?;
        let places = self.places();
        if !passage.note.is_empty() {
            return Some(passage.note.clone());
        }
        if places.is_empty() {
            return None;
        }
        if passage.hits == 1 {
            return Some("1 match".into());
        }
        let place = places.iter().position(|i| *i == self.at).unwrap_or(0) + 1;
        let of = format!("Match {place} of {}", places.len());
        Some(if passage.hits > places.len() {
            format!("{of}, the best of {}", passage.hits)
        } else {
            of
        })
    }
    /// Who wrote this, unless it is the same as right before.
    pub fn speaker(&self, i: usize) -> Option<&str> {
        let messages = &self.passage.as_ref()?.messages;
        let who = &messages.get(i)?.who;
        if i > 0 && messages[i - 1].who == *who {
            return None;
        }
        match who.as_str() {
            "user" => Some("You"),
            "assistant" => Some(match self.item.info.source.as_str() {
                "Claude Code" | "Claude Cloud" => "Claude",
                source => source,
            }),
            "other" => Some("Automatic message"),
            _ => None,
        }
    }
    /// What the line for messages that are left out says.
    pub fn gap(&self, count: usize) -> String {
        let messages = self.passage.iter().flat_map(|p| &p.messages);
        let document = messages
            .filter(|m| m.skipped == 0)
            .all(|m| m.who.is_empty());
        let what = if document { "paragraph" } else { "message" };
        format!("{count} {what}{}", if count == 1 { "" } else { "s" })
    }
    /// The line under the title.
    pub fn facts(&self) -> String {
        let info = &self.item.info;
        let when = info.when();
        let parts = [&info.source, &when].into_iter().chain(&info.tags);
        let parts: Vec<_> = parts
            .filter(|p| !p.is_empty())
            .map(String::as_str)
            .collect();
        parts.join("  ·  ")
    }
    /// What an action does, for its label, and the short name of the place on its button.
    pub fn names(&self, action: &Action) -> (String, String) {
        let Action { label, icon, hint } = action;
        let info = &self.item.info;
        (info.title(label, icon, hint), info.place(label, icon))
    }
    /// Why a place is missing from the buttons, and what none of them can do.
    pub fn footnote(&self) -> String {
        let mut lines = self.limits.clone();
        let chat = |a: &Action| matches!(a.label.as_str(), "App" | "Web" | "Terminal" | "Go to");
        if self.readable() == Some(true) && self.actions.iter().any(chat) {
            lines.push("Apps and websites open a chat at its end, not at this passage.".into());
        }
        lines.join(" ")
    }
    /// Whether there is something to read. None while that is not known.
    pub fn readable(&self) -> Option<bool> {
        self.passage.as_ref().map(|p| !p.messages.is_empty())
    }
    /// What a chat about this starts with. With nothing to read there is none.
    pub fn background(&self) -> Option<Background> {
        (self.readable() != Some(false)).then(|| Background::one(self.number, self.row))
    }
    fn line(&self) -> u64 {
        let messages = self.passage.as_ref().map(|p| &p.messages);
        let at = messages.and_then(|m| m.get(self.at));
        at.filter(|_| self.goes_to_line).map_or(0, |m| m.line)
    }
}

/// When a message was written, such as Jan 1, 6:49 PM.
pub fn when(seconds: i64) -> String {
    let time = jiff::Timestamp::from_second(seconds)
        .ok()
        .filter(|_| seconds > 0);
    time.map_or(String::new(), |t| {
        let here = t.to_zoned_datetime(jiff::tz::TimeZone::system());
        here.strftime("%b %-d, %-I:%M %p").to_string()
    })
}

impl Item {
    /// Whether there is something to read before opening it.
    pub fn readable(&self) -> bool {
        let source = self.info.source.as_str();
        !matches!(
            source,
            "Project" | "Section" | "Site" | "Device" | "Rex" | "Findhound"
        ) && self.actions.first().is_some_and(|a| a != "Complete")
    }
}

impl Search {
    /// Read what a result is about. None if there is nothing to read. `wake` is called on
    /// another thread when `Preview::poll` has something new.
    pub fn preview(
        &mut self,
        number: usize,
        row: usize,
        wake: impl FnOnce() + Send + 'static,
    ) -> Option<Preview> {
        let item = self.item(number, row).filter(|i| i.readable())?.clone();
        let request = self.facts(number, row);
        let facts: Value = serde_json::from_str(&request).unwrap_or_default();
        let strings = |v: &Value| list(v).iter().map(words).collect();
        let doc = &facts["doc"];
        let action = |a: &Value| Action {
            label: words(&a["label"]),
            icon: words(&a["icon"]),
            hint: words(&a["hint"]),
        };
        let mut command = Command::new(finder());
        command.arg("preview");
        let file = doc["links"]["File"].as_str();
        Some(Preview {
            number,
            row,
            item,
            actions: list(&facts["actions"]).iter().map(action).collect(),
            terms: strings(&facts["terms"]),
            limits: strings(&facts["limits"]),
            quote: if doc["rule"].is_null() {
                String::new()
            } else {
                words(&doc["excerpt"])
            },
            passage: None,
            at: 0,
            reveal: 0,
            since: Instant::now(),
            reading: Some(Task::start(
                command,
                request.clone(),
                true,
                wake,
                Passage::new,
            )),
            editor: file.and_then(opens_in_code),
            goes_to_line: false,
        })
    }
    /// A click on a row. Something to read is shown first, so this returns which result to
    /// preview. Everything else opens, as does a second click.
    pub fn click_row(&mut self, row: usize, second: bool) -> Option<(usize, usize)> {
        let (number, row) = self.click_or_aim(row, second)?;
        if number == self.number {
            self.pos = row;
        }
        Some((number, row))
    }
    /// Open the previewed result, at the passage where the app can go to one.
    pub fn open_preview(&mut self, preview: &Preview, action: usize) {
        let Some(found) = preview.actions.get(action) else {
            return;
        };
        let line = if found.label == "File" {
            preview.line()
        } else {
            0
        };
        let at = if line > 0 {
            format!("@{line}")
        } else {
            String::new()
        };
        let stdin = self.process.stdin.as_mut().unwrap();
        let _ = writeln!(stdin, "\t{}/{}:{action}{at}", preview.number, preview.row);
    }

    /// What a new chat starts with: the best results, or the picked conversation when
    /// nothing was searched for.
    pub fn background(&self) -> Option<Background> {
        if self.loading.is_some() || self.failed {
            return None;
        }
        if self.query.trim().is_empty() {
            let item = self.hits.get(self.pos).filter(|i| i.readable());
            return item.map(|_| Background::one(self.number, self.pos));
        }
        let rows = (0..self.hits.len()).filter(|i| self.hits[*i].readable());
        let rows: Vec<_> = rows.take(MOST).collect();
        (!rows.is_empty()).then_some(Background {
            number: self.number,
            rows,
            found: true,
        })
    }
    /// Open an app with a new chat that has these conversations in it. Nothing is sent.
    /// The reply lists the apps again, because their order follows what was used.
    pub fn start_chat(
        &mut self,
        app: &ChatApp,
        background: &Background,
        wake: impl FnOnce() + Send + 'static,
    ) -> Task<Option<Vec<ChatApp>>> {
        let (mut docs, mut about, mut terms) = (vec![], json!(""), json!([]));
        for row in &background.rows {
            let reply = self.facts(background.number, *row);
            if let Ok(mut facts) = serde_json::from_str::<Value>(&reply) {
                docs.push(facts["doc"].take());
                (about, terms) = (facts["about"].take(), facts["terms"].take());
            }
        }
        hand_off(
            json!({"to": app.id, "docs": docs, "about": about, "terms": terms, "query": self.query}),
            wake,
        )
    }
}

/// Whether a file opens in VS Code when nothing else is asked for.
fn opens_in_code(file: &str) -> Option<Task<bool>> {
    const ASK: &str = "function run(argv) { ObjC.import('AppKit'); \
        const app = $.NSWorkspace.sharedWorkspace.URLForApplicationToOpenURL($.NSURL.URLWithString(argv[0])); \
        return $.NSBundle.bundleWithURL(app).bundleIdentifier.js }";
    if !cfg!(target_os = "macos") || sample() {
        return None;
    }
    let mut command = Command::new("/usr/bin/osascript");
    command.args(["-l", "JavaScript", "-e", ASK, file]);
    command.stderr(Stdio::null());
    Some(Task::start(
        command,
        String::new(),
        true,
        || (),
        |id| id.is_some_and(|id| id.trim() == "com.microsoft.VSCode"),
    ))
}

/// An app that can start a chat with what was found, as native/handoff.py lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatApp {
    pub id: String,
    pub name: String,
    pub icon: String,
    /// Always first.
    pub pinned: bool,
    /// Whether the message arrives by itself. Otherwise it is on the clipboard.
    pub fills: bool,
    /// Another side of an app that is listed too, such as Claude Code in Claude.
    twin: bool,
}
impl ChatApp {
    fn read(text: &str) -> Option<Vec<Self>> {
        let all: Vec<Value> = serde_json::from_str(text).ok()?;
        let app = |a: &Value| Self {
            id: words(&a["id"]),
            name: words(&a["name"]),
            icon: words(&a["icon"]),
            pinned: a["pinned"] == true,
            fills: a["fills"] == true,
            twin: a["twin"] == true,
        };
        Some(all.iter().map(app).collect())
    }
    /// Two sides of one app have the same icon, so the one for code gets a mark.
    pub fn code(&self) -> bool {
        self.twin || ["claude-code", "codex"].contains(&self.id.as_str())
    }
    /// The name in the menu.
    pub fn entry(&self) -> String {
        if self.fills {
            self.name.clone()
        } else {
            format!("{} (copies, you paste)", self.name)
        }
    }
    /// The apps from last time, so that the buttons are there when the window opens.
    pub fn saved() -> Vec<Self> {
        let text = std::fs::read_to_string(saved_apps()).ok();
        let text = text.filter(|_| !sample());
        text.and_then(|t| Self::read(&t)).unwrap_or_default()
    }
    /// Ask for the apps on this Mac.
    pub fn load(wake: impl FnOnce() + Send + 'static) -> Task<Option<Vec<Self>>> {
        hand_off(json!({}), wake)
    }
    /// Keep this app in the first place.
    pub fn pin(&self, wake: impl FnOnce() + Send + 'static) -> Task<Option<Vec<Self>>> {
        hand_off(json!({"pin": self.id}), wake)
    }
}
fn saved_apps() -> PathBuf {
    super::icon_dir().with_file_name("chat-apps.json")
}
fn hand_off(request: Value, wake: impl FnOnce() + Send + 'static) -> Task<Option<Vec<ChatApp>>> {
    let mut command = Command::new(finder());
    command.arg("handoff");
    Task::start(command, request.to_string(), false, wake, |text| {
        let text = text?;
        let apps = ChatApp::read(&text)?;
        if !sample() {
            let _ = std::fs::write(saved_apps(), &text);
        }
        Some(apps)
    })
}

/// What a new chat starts with.
#[derive(Clone, Debug, PartialEq)]
pub struct Background {
    pub number: usize,
    pub rows: Vec<usize>,
    /// Whether these are the results of a search, rather than one conversation.
    found: bool,
}
impl Background {
    pub fn one(number: usize, row: usize) -> Self {
        Self {
            number,
            rows: vec![row],
            found: false,
        }
    }
    pub fn words(&self) -> String {
        match (self.found, self.rows.len()) {
            (false, _) => "this conversation".into(),
            (true, 1) => "this result".into(),
            (true, n) => format!("these {n} results"),
        }
    }
    /// What the button of an app does.
    pub fn title(&self, app: &ChatApp) -> String {
        if app.fills {
            format!("New chat in {} with {}", app.name, self.words())
        } else {
            format!("Copy {} and open {}", self.words(), app.name)
        }
    }
}

/// How a part of a text looks. All of it can hold at once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub heading: bool,
    /// The line in front of a quote.
    pub faint: bool,
    /// Websites only. Text from a chat must not open anything else.
    pub link: Option<String>,
}
/// The Markdown that agents write, as text. All ranges are in bytes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prose {
    pub text: String,
    /// The parts that don't look like the rest, in order and without overlap.
    pub styles: Vec<(Range<usize>, Style)>,
    /// The words searched for.
    pub marks: Vec<Range<usize>>,
}
impl Prose {
    pub fn new(source: &str, terms: &[String], quote: &str) -> Self {
        let mut out = Self::default();
        let mut code = false;
        for line in source.split('\n') {
            let bare = line.trim();
            if bare.starts_with("```") {
                code = !code;
                continue;
            }
            if !out.text.is_empty() {
                out.text.push('\n');
            }
            if code {
                let style = Style {
                    code: true,
                    ..Default::default()
                };
                out.add(line, &style);
            } else {
                out.line(line, bare);
            }
        }
        out.mark(terms, quote);
        out
    }
    fn add(&mut self, text: &str, style: &Style) {
        let start = self.text.len();
        self.text.push_str(text);
        let range = start..self.text.len();
        if range.is_empty() || *style == Style::default() {
            return;
        }
        match self.styles.last_mut() {
            Some((last, s)) if last.end == start && s == style => last.end = range.end,
            _ => self.styles.push((range, style.clone())),
        }
    }
    fn line(&mut self, line: &str, bare: &str) {
        let plain = Style::default();
        if bare == ">" || bare.starts_with("> ") {
            let faint = Style {
                faint: true,
                ..Default::default()
            };
            self.add("▎ ", &faint);
            let said = bare[1..].trim_start();
            return self.line(said, said);
        }
        let level = bare.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&level) && bare[level..].starts_with(' ') {
            let style = Style {
                heading: true,
                ..Default::default()
            };
            return self.inline(bare[level..].trim_start(), &style);
        }
        if bare.starts_with("- ") || bare.starts_with("* ") {
            let indent = line.len() - line.trim_start_matches(' ').len();
            self.add(&line[..indent], &plain);
            self.add("•  ", &plain);
            return self.inline(&bare[2..], &plain);
        }
        self.inline(line, &plain)
    }
    /// Bold, italic, code and links. Signs without a partner stay as they are.
    fn inline(&mut self, text: &str, style: &Style) {
        let (mut from, mut i) = (0, 0);
        while let Some(c) = text[i..].chars().next() {
            let rest = &text[i..];
            let before = text[..i].chars().next_back();
            // What this is, and how much of the source it took.
            let found: Option<(&str, Style, usize)> = match c {
                '\\' => {
                    if rest[1..].starts_with(|c: char| c.is_ascii_punctuation()) {
                        self.add(&text[from..i], style);
                        from = i + 1;
                        i += 1;
                    }
                    i += text[i..].chars().next().map_or(1, char::len_utf8);
                    continue;
                }
                '`' => code(rest).map(|(said, end)| {
                    let style = Style {
                        code: true,
                        ..style.clone()
                    };
                    (said, style, end)
                }),
                '[' => link(rest).map(|(said, url, end)| {
                    let site = url.starts_with("https://") || url.starts_with("http://");
                    let style = Style {
                        link: site.then(|| url.into()),
                        ..style.clone()
                    };
                    (said, style, end)
                }),
                '*' | '_' | '~' => emphasis(rest, before).map(|(said, sign, end)| {
                    let mut style = style.clone();
                    match sign {
                        "~~" => style.strike = true,
                        "**" | "__" => style.bold = true,
                        _ => style.italic = true,
                    }
                    (said, style, end)
                }),
                _ => None,
            };
            if let Some((said, inner, end)) = found {
                self.add(&text[from..i], style);
                if inner.code && !style.code {
                    self.add(said, &inner);
                } else {
                    self.inline(said, &inner);
                }
                i += end;
                from = i;
            } else {
                // Skip a whole run of the same sign, so that it isn't taken apart.
                let same = rest.chars().take_while(|x| *x == c).count();
                let count = if matches!(c, '*' | '_' | '~' | '`') {
                    same
                } else {
                    1
                };
                i += count * c.len_utf8();
            }
        }
        self.add(&text[from..], style);
    }
    fn mark(&mut self, terms: &[String], quote: &str) {
        self.marks = matches(&self.text, terms);
        if quote.is_empty() {
            return;
        }
        let start: String = quote.chars().take(60).collect();
        let found = [quote, &start].into_iter().find_map(|q| {
            let at = self.text.find(q)?;
            Some(at..at + q.len())
        });
        if let Some(range) = found {
            self.marks
                .retain(|m| m.end <= range.start || m.start >= range.end);
            self.marks.push(range);
            self.marks.sort_by_key(|m| m.start);
        }
    }
}
/// `code`, or ``code with a ` in it``.
fn code(text: &str) -> Option<(&str, usize)> {
    let ticks = text.bytes().take_while(|b| *b == b'`').count();
    let mut at = ticks;
    loop {
        at += text[at..].find('`')?;
        let run = text[at..].bytes().take_while(|b| *b == b'`').count();
        if run == ticks {
            let said = &text[ticks..at];
            let inner = said.strip_prefix(' ').and_then(|s| s.strip_suffix(' '));
            let said = inner.filter(|s| !s.trim().is_empty()).unwrap_or(said);
            return Some((said, at + ticks));
        }
        at += run;
    }
}
/// [words](address)
fn link(text: &str) -> Option<(&str, &str, usize)> {
    let mut depth = 0;
    let close = text.char_indices().find(|(_, c)| {
        depth += match c {
            '[' => 1,
            ']' => -1,
            _ => 0,
        };
        depth == 0
    })?;
    let url = text[close.0 + 1..].strip_prefix('(')?;
    let mut depth = 1;
    let end = url.char_indices().find(|(_, c)| {
        depth += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        depth == 0
    })?;
    let address = url[..end.0].split_whitespace().next().unwrap_or("");
    let address = address.trim_start_matches('<').trim_end_matches('>');
    Some((&text[1..close.0], address, close.0 + 2 + end.0 + 1))
}
/// **bold**, *italic* or ~~struck~~. Returns what is inside, the sign and where it ends.
fn emphasis(text: &str, before: Option<char>) -> Option<(&str, &'static str, usize)> {
    let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let sign = ["**", "__", "~~", "*", "_"]
        .into_iter()
        .find(|s| text.starts_with(s))?;
    let inner = &text[sign.len()..];
    if inner.starts_with(char::is_whitespace) || sign.starts_with('_') && letter(before) {
        return None;
    }
    let mut at = 0;
    while let Some(c) = inner[at..].chars().next() {
        if c == '`' {
            at += code(&inner[at..]).map_or(1, |(_, end)| end);
            continue;
        }
        if c == '\\' {
            at += 1 + inner[at + 1..].chars().next().map_or(0, char::len_utf8);
            continue;
        }
        if inner[at..].starts_with(&sign[..1]) {
            let run = inner[at..]
                .bytes()
                .take_while(|b| *b == sign.as_bytes()[0])
                .count();
            // In ***both***, the longer sign closes last.
            let fits = run == sign.len() || run >= 3;
            let end = at + run;
            let open = inner[..at]
                .chars()
                .next_back()
                .is_none_or(char::is_whitespace);
            let inside = sign.starts_with('_') && letter(inner[end..].chars().next());
            if fits && !open && !inside {
                let stop = end - sign.len();
                return Some((&inner[..stop], sign, sign.len() + end));
            }
            at = end;
            continue;
        }
        at += c.len_utf8();
    }
    None
}

/// Where a word starts with one of the terms, in bytes. Short terms have to be the whole
/// word if there are others, as in src/preview.rs.
pub fn matches(text: &str, terms: &[String]) -> Vec<Range<usize>> {
    let letters: Vec<(usize, char)> = text.char_indices().collect();
    let word = |i: usize| letters.get(i).is_some_and(|(_, c)| c.is_alphanumeric());
    let same = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
    let mut terms: Vec<Vec<char>> = terms.iter().map(|t| t.chars().collect()).collect();
    terms.retain(|t| !t.is_empty());
    terms.sort_by_key(|t| std::cmp::Reverse(t.len()));
    let mut out = vec![];
    for i in (0..letters.len()).filter(|i| word(*i) && (*i == 0 || !word(*i - 1))) {
        let hit = terms.iter().find(|term| {
            let here = letters.get(i..i + term.len());
            here.is_some_and(|l| l.iter().zip(*term).all(|((_, a), b)| same(*a, *b)))
                && (terms.len() == 1 || term.len() > 2 || !word(i + term.len()))
        });
        if let Some(term) = hit {
            let end = letters.get(i + term.len()).map_or(text.len(), |l| l.0);
            out.push(letters[i].0..end);
        }
    }
    out
}

#[test]
fn prose() {
    let terms = ["ship".to_string(), "it".to_string()];
    let p = Prose::new(
        "## Plan\n- **Ship *it* now**, see `a*b*` and [docs](https://example.com/a_(b))\n\
         > quoted\n```\nlet x = 2 * 3 * 4;\n```\nsnake_case_name, 2 * 3, item, \\*no\\*, [x](file:///etc)",
        &terms,
        "",
    );
    assert_eq!(
        p.text,
        "Plan\n•  Ship it now, see a*b* and docs\n▎ quoted\nlet x = 2 * 3 * 4;\n\
         snake_case_name, 2 * 3, item, *no*, x"
    );
    let style = |words: &str| {
        let at = p.text.find(words).unwrap();
        let found = p.styles.iter().find(|(r, _)| r.contains(&at));
        found.map(|(_, s)| s.clone()).unwrap_or_default()
    };
    assert!(style("Plan").heading && style("Ship").bold && !style("Ship").italic);
    assert!(style("it now").bold && style("it now").italic && !style(", see").bold);
    assert!(style("a*b*").code && style("let x").code && style("▎").faint);
    assert_eq!(
        style("docs").link.as_deref(),
        Some("https://example.com/a_(b)")
    );
    assert_eq!(style("case_name"), Style::default());
    assert!(p.text.ends_with('x') && p.styles.iter().all(|(r, _)| r.end < p.text.len()));
    let marked: Vec<_> = p.marks.iter().map(|m| &p.text[m.clone()]).collect();
    assert_eq!(marked, ["Ship", "it"]);
}
#[test]
fn prose_marks() {
    let one = |text: &str, term: &str| matches(text, &[term.to_string()]).len();
    assert_eq!(
        (
            one("Éclair éclair", "éclair"),
            one("a cat", "ca"),
            one("scat", "ca")
        ),
        (2, 1, 0)
    );
    let p = Prose::new("***all*** of **it", &[], "of **it");
    assert_eq!(
        (p.text.as_str(), p.marks.as_slice()),
        ("all of **it", &[4..11][..])
    );
    assert!(p.styles[0].1.bold && p.styles[0].1.italic);
    for odd in [
        "*", "**", "`", "``a`", "[a", "[a](", "\\", "a\\", "~~", "> ", ">", "_é_", "***", "**é",
    ] {
        Prose::new(odd, &[], "");
    }
}
#[test]
fn preview_and_chat() {
    if !sample() || std::env::var_os("FINDHOUND_SLOW").is_some() {
        return;
    }
    let mut s = Search::load();
    s.filter("conference");
    // Sooner, a click still counts for the list before.
    std::thread::sleep(super::LATE);
    let (number, row) = s
        .click_row(0, false)
        .expect("a chat is read before it opens");
    let mut p = s.preview(number, row, || ()).unwrap();
    assert!(p.poll() && !p.poll() && p.passage.is_some());
    assert!(!p.actions.is_empty() && p.terms == ["conference"]);
    let background = s.background().unwrap();
    assert!(s.hits.iter().any(|h| !h.excerpt.is_empty()));
    assert!(background.words().starts_with("these "));
    let apps = ChatApp::load(|| ()).poll().flatten().unwrap();
    assert!(apps[0].pinned && apps.len() > BUTTONS);
    let now = s.start_chat(&apps[0], &background, || ()).poll().flatten();
    assert_eq!(now.unwrap().len(), apps.len());
    assert!(apps[1].pin(|| ()).poll().flatten().unwrap()[0].id == apps[1].id);
}
