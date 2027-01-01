use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};
#[path = "list.rs"]
pub mod list;
#[path = "preview.rs"]
pub mod preview;
/// A press this soon after the list changes was aimed at what was there before.
/// Nobody can see a new row, move to it and press in this time.
const LATE: Duration = Duration::from_millis(200);
/// Placeholder rows while a search waits. The button takes the slot after them.
pub const PLACEHOLDERS: usize = 6;
/// How often to ask again while a search waits.
pub const RETRY: Duration = Duration::from_millis(50);
#[derive(Clone)]
pub struct Item {
    pub title: String,
    /// Byte ranges of the title that matched the search.
    pub marks: Vec<std::ops::Range<usize>>,
    /// The words around the match, when the title alone does not explain it.
    pub excerpt: String,
    pub excerpt_marks: Vec<std::ops::Range<usize>>,
    pub source: String,
    pub actions: Vec<String>,
    pub icons: Vec<String>,
    /// What each button says to screen readers. Usually the same as the action.
    pub names: Vec<String>,
    /// Why nothing can open this conversation. Empty when it can be opened.
    pub missing: String,
    /// The details, taken apart.
    pub info: list::Info,
    key: String,
}
#[derive(Clone, Default)]
pub struct Setting {
    pub kind: String,
    pub id: String,
    pub label: String,
    pub detail: String,
    pub value: String,
    pub options: Vec<String>,
    /// One icon name per option, or one for the whole row.
    pub icons: Vec<String>,
}
impl Setting {
    pub fn on(&self) -> bool {
        self.value == "on"
    }
    /// An option that asks for something else, such as More…
    fn asks(option: &str) -> bool {
        option.ends_with('…')
    }
    pub fn icon(&self, i: usize) -> &str {
        self.icons.get(i).map(String::as_str).unwrap_or("")
    }
    fn control(&self) -> bool {
        matches!(self.kind.as_str(), "choice" | "switch" | "button")
    }
}
/// A search that waits for records to load.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loading {
    /// Leaving out other computers would help.
    pub others: bool,
}
/// What the results area showed, and since when.
#[derive(Clone)]
struct Shown {
    since: Instant,
    /// Counts the replies to searches, as the palette does.
    number: usize,
    /// The first row on screen.
    top: usize,
    hits: Vec<Item>,
    loading: Option<Loading>,
    layout: list::Layout,
    offset: f32,
}
/// What a press was aimed at.
#[derive(Debug, PartialEq)]
enum Aim {
    Open {
        number: usize,
        row: usize,
        action: usize,
    },
    ThisDevice,
    Nothing,
}
pub struct Search {
    process: Child,
    reply: BufReader<ChildStdout>,
    number: usize,
    since: Instant,
    /// Lists that were on screen until a moment ago, oldest first.
    past: Vec<Shown>,
    /// When the mouse button went down, and whether it still is.
    pressed: Option<Instant>,
    released: Option<Instant>,
    held: bool,
    /// Return was pressed while the search waits. Holds the action to run.
    queued: Option<usize>,
    /// Some while placeholders stand in for the results.
    pub loading: Option<Loading>,
    pub hits: Vec<Item>,
    pub pos: usize,
    pub query: String,
    pub failed: bool,
    /// Rows of the settings page. Some while it is open, empty if it failed to load.
    pub settings: Option<Vec<Setting>>,
    pub setting: usize,
    /// Highlight the current settings row once arrow keys are in use.
    pub keys: bool,
    /// Where the rows and headings are, for a client that scrolls the whole list. It
    /// keeps offset, the distance scrolled, up to date.
    pub layout: list::Layout,
    pub offset: f32,
    /// Where in the list area the mouse button went down, from its top.
    pressed_y: Option<f32>,
    /// Whether the finder knows how to answer for a preview, once that was asked.
    previews: Option<bool>,
}
/// Behind matched words. The usual text colour stays readable on it, selected or not.
pub const MARK: u32 = 0x7a5600;
pub fn icon_dir() -> std::path::PathBuf {
    // Keep in step with home() in src/store.rs.
    let support = std::path::PathBuf::from(std::env::var_os("HOME").unwrap())
        .join("Library/Application Support");
    let old = support.join("Recall/local");
    let beside = std::env::current_exe().map(|p| p.with_file_name("finder"));
    if beside.is_ok_and(|p| p.is_file()) {
        support.join("Findhound/icons")
    } else if old.is_dir() {
        old.join("icons")
    } else {
        support.join("Findhound Dev/icons")
    }
}
/// The packaged app has the finder beside it. Development builds use the checkout.
fn finder() -> std::path::PathBuf {
    let beside = std::env::current_exe().map(|p| p.with_file_name("finder"));
    beside.ok().filter(|p| p.is_file()).unwrap_or_else(|| {
        let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
        let new = home.join("findhound/target/release/finder");
        // Where the checkout was before the new name.
        let old = home.join("Library/Application Support/Recall/target/release/finder");
        if old.is_file() && !new.is_file() {
            old
        } else {
            new
        }
    })
}
/// What matched in a text, as the palette writes it: 3-7 12-15.
fn ranges(marks: &str, text: &str) -> Vec<std::ops::Range<usize>> {
    let range = |m: &str| {
        let (a, b) = m.split_once('-')?;
        let range = a.parse().ok()?..b.parse().ok()?;
        text.get(range.clone()).map(|_| range)
    };
    marks.split(' ').filter_map(range).collect()
}
impl Item {
    /// What the button at this place says when pointed at.
    pub fn hint(&self, i: usize) -> &str {
        if self.actions[i] == "Details" && !self.missing.is_empty() {
            return &self.missing;
        }
        &self.names[i]
    }
    /// The actions that keys reach. The selected row names them, since its buttons are icons.
    pub fn keys(&self) -> String {
        let keys = ["↩", "⌥↩"].iter().zip(&self.actions);
        let named: Vec<_> = keys.map(|(key, label)| format!("{key} {label}")).collect();
        named.join("   ")
    }
}
/// Row backgrounds. The pointer lightens a row without looking like the selection.
pub const ROW_HOVER: u32 = 0x3a3a44;
pub const PICKED: u32 = 0x284779;
pub const PICKED_HOVER: u32 = 0x33598f;
impl Drop for Search {
    fn drop(&mut self) {
        self.process.stdin.take();
        let _ = self.process.wait();
    }
}
#[allow(dead_code)]
impl Search {
    pub fn load() -> Self {
        let mut process = Command::new(finder())
            .args(["palette", "--retry", "--excerpts"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("Install Findhound CLI");
        let reply = BufReader::new(process.stdout.take().unwrap());
        let mut s = Self {
            process,
            reply,
            number: 0,
            since: Instant::now(),
            past: vec![],
            pressed: None,
            released: None,
            held: false,
            queued: None,
            loading: None,
            hits: vec![],
            pos: 0,
            query: String::new(),
            failed: false,
            settings: None,
            setting: 0,
            keys: false,
            layout: Default::default(),
            offset: 0.,
            pressed_y: None,
            previews: None,
        };
        // Start in a given state, for offscreen renders. See demo/record.py.
        s.filter(&std::env::var("FINDHOUND_QUERY").unwrap_or_default());
        if std::env::var("FINDHOUND_VIEW").as_deref() == Ok("settings") {
            s.open_settings();
        }
        for key in std::env::var("FINDHOUND_KEYS")
            .unwrap_or_default()
            .split_whitespace()
        {
            match key {
                _ if s.settings.is_some() => s.settings_key(key),
                "down" => s.shift(1),
                "up" => s.shift(-1),
                _ => {}
            }
        }
        s
    }
    pub fn filter(&mut self, q: &str) {
        self.queued = None;
        let now = Instant::now();
        let top = self.visible().start;
        let old = Shown {
            since: self.since,
            number: self.number,
            top,
            hits: std::mem::take(&mut self.hits),
            loading: self.loading,
            layout: std::mem::take(&mut self.layout),
            offset: self.offset,
        };
        // Before the first reply there was no list.
        if old.number > 0 {
            self.past.push(old);
        }
        self.since = now;
        // Keep the lists shown within the last moment and the one before them.
        let recent = |s: &Shown| now.duration_since(s.since) < 2 * LATE;
        let keep = self.past.iter().position(recent);
        let first = keep.unwrap_or(self.past.len()).saturating_sub(1);
        self.past.drain(..first);
        self.ask(q);
    }
    /// While a search waits, ask again. Results replace the placeholders once, and not
    /// under a pressed mouse button.
    pub fn retry(&mut self) {
        // The click itself can arrive just after the button comes up.
        let held = self.held || self.released.is_some_and(|t| t.elapsed() < RETRY);
        if self.loading.is_none() || held || self.settings.is_some() {
            return;
        }
        let old = Shown {
            since: self.since,
            number: self.number,
            top: 0,
            hits: vec![],
            loading: self.loading,
            layout: self.layout.clone(),
            offset: self.offset,
        };
        let query = self.query.clone();
        self.ask(&query);
        if self.loading != old.loading {
            self.past.push(old);
            self.since = Instant::now();
        }
        if self.loading.is_none() {
            if let Some(action) = self.queued.take() {
                self.enter(action);
            }
        }
    }
    fn ask(&mut self, q: &str) {
        self.read_results(q);
        self.offset = 0.;
        self.layout = if self.loading.is_some() {
            list::Layout::rows(PLACEHOLDERS + 1)
        } else {
            list::Layout::new(
                self.hits.iter().map(|h| (&h.info, !h.excerpt.is_empty())),
                q.trim().is_empty(),
            )
        };
    }
    fn read_results(&mut self, q: &str) {
        self.query = q.into();
        self.pos = 0;
        self.hits.clear();
        self.loading = None;
        self.failed = true;
        self.number += 1;
        let mut buf = Vec::new();
        if writeln!(
            self.process.stdin.as_mut().unwrap(),
            "{}",
            q.replace(['\r', '\n', '\t'], " ")
        )
        .is_err()
            || self.reply.read_until(0, &mut buf).is_err()
            || buf.pop() != Some(0)
        {
            return;
        }
        for line in String::from_utf8_lossy(&buf).lines() {
            let v: Vec<_> = line.split('\t').collect();
            if let ["", "loading", others] = v[..] {
                self.loading = Some(Loading {
                    others: others == "1",
                });
                continue;
            }
            // An older finder leaves out the excerpt and its marks.
            if !matches!(v.len(), 9 | 11) {
                self.hits.clear();
                return;
            }
            // Four icon names, then the matched ranges, such as 3-7 12-15, then four names.
            let mut icons = v[7].split(',');
            let drawn = icons.by_ref().take(4).map(String::from).collect();
            let marks = ranges(icons.next().unwrap_or(""), v[0]);
            let excerpt = v.get(9).copied().unwrap_or("");
            let mut names: Vec<_> = icons.map(String::from).collect();
            names.resize(4, String::new());
            self.hits.push(Item {
                title: v[0].into(),
                marks,
                excerpt: excerpt.into(),
                excerpt_marks: ranges(v.get(10).unwrap_or(&""), excerpt),
                source: v[1].into(),
                actions: [v[2], v[3], v[4], v[6]]
                    .into_iter()
                    .filter(|x| !x.is_empty())
                    .map(String::from)
                    .collect(),
                icons: drawn,
                names,
                missing: v[8].into(),
                info: list::Info::new(v[1], !v[8].is_empty()),
                key: v[5].into(),
            });
        }
        self.failed = false;
    }
    pub fn can_complete(&self) -> bool {
        self.loading.is_none()
            && self
                .hits
                .get(self.pos)
                .and_then(|item| item.actions.first())
                .is_some_and(|a| a == "Complete")
    }

    pub fn shift(&mut self, d: isize) {
        self.pos = (self.pos as isize + d).rem_euclid(self.hits.len().max(1) as isize) as usize;
    }
    pub fn row(&self, i: usize) -> &Item {
        &self.hits[i]
    }
    pub fn visible(&self) -> std::ops::Range<usize> {
        let start = self
            .pos
            .saturating_sub(5)
            .min(self.hits.len().saturating_sub(8));
        start..(start + 8).min(self.hits.len())
    }
    /// Move by this many rows and stop at the ends, as the page keys do.
    pub fn page(&mut self, d: isize) {
        let last = self.hits.len().saturating_sub(1);
        self.pos = self.pos.saturating_add_signed(d).min(last);
    }
    /// The look to draw, Swift or shadcn. Ask before the first window. See docs/looks.md.
    /// A finder from before this question says nothing to it, and waiting for it would take
    /// forever. So ask something after it that every finder answers at once.
    pub fn kit(&mut self) -> String {
        let _ = writeln!(self.process.stdin.as_mut().unwrap(), "\tkit");
        let first = self.exchange("show:0/0");
        if first.trim().is_empty() {
            return "Swift".into();
        }
        let mut rest = vec![];
        let _ = self.reply.read_until(0, &mut rest);
        first.trim().into()
    }
    /// What the palette knows about a result, as JSON. Empty from an older finder, which
    /// would never answer.
    fn facts(&mut self, number: usize, row: usize) -> String {
        if self.previews.is_none() {
            // Only the answer to the second question, which is not about a result, has a
            // line break. An older finder gives just that one.
            let _ = writeln!(self.process.stdin.as_mut().unwrap(), "\tpreview:0/0");
            self.previews = Some(self.exchange("show:0/0").is_empty());
            if self.previews == Some(true) {
                let _ = self.reply.read_until(0, &mut vec![]);
            }
        }
        if self.previews != Some(true) {
            return String::new();
        }
        self.exchange(&format!("preview:{number}/{row}"))
    }
    /// Earlier searches, newest first: the name to show and the search itself.
    pub fn recents(&mut self) -> Vec<(String, String)> {
        let text = self.exchange("recents");
        let rows = text.lines().filter_map(|l| l.split_once('\t'));
        rows.map(|(name, q)| (name.into(), q.into())).collect()
    }
    /// The number of results in words, for the bar at the bottom.
    pub fn count(&self) -> String {
        if self.loading.is_some() || self.failed || self.hits.is_empty() {
            return String::new();
        }
        let completes = |h: &&Item| h.actions.first().is_some_and(|a| a == "Complete");
        match self.hits.len() - self.hits.iter().take_while(completes).count() {
            80.. if self.query.is_empty() => "Newest 80".into(),
            80.. => "Best 80".into(),
            1 => "1 result".into(),
            n => format!("{n} results"),
        }
    }
    /// Send a line and wait for its reply. Empty when the finder is gone.
    fn exchange(&mut self, line: &str) -> String {
        let mut data = vec![];
        let ok = writeln!(self.process.stdin.as_mut().unwrap(), "\t{line}").is_ok()
            && self.reply.read_until(0, &mut data).is_ok()
            && data.pop() == Some(0);
        String::from_utf8_lossy(if ok { &data } else { &[] }).into_owned()
    }
    fn ask_settings(&mut self, line: &str) {
        let text = self.exchange(line);
        let rows = text.lines().filter_map(|line| {
            let v: Vec<_> = line.split('\t').map(String::from).collect();
            let options: Vec<_> = v
                .get(5..)?
                .iter()
                .take_while(|o| !o.is_empty())
                .cloned()
                .collect();
            let icons = v.get(6 + options.len()).map(String::as_str).unwrap_or("");
            Some(Setting {
                kind: v[0].clone(),
                id: v[1].clone(),
                label: v[2].clone(),
                detail: v[3].clone(),
                value: v[4].clone(),
                icons: icons.split(',').map(String::from).collect(),
                options,
            })
        });
        self.settings = Some(rows.collect());
    }
    pub fn open_settings(&mut self) {
        self.ask_settings("settings");
        self.keys = false;
        self.setting = 0;
        self.move_setting(1);
    }
    pub fn close_settings(&mut self) {
        self.settings = None;
    }
    /// Apply a change. The reply holds the settings as they now stand.
    pub fn set(&mut self, i: usize, value: &str) {
        let Some(id) = self
            .settings
            .as_ref()
            .and_then(|r| r.get(i))
            .map(|r| r.id.clone())
        else {
            return;
        };
        self.setting = i;
        self.ask_settings(&format!("set\t{id}\t{value}"));
    }
    /// Flip a switch, press a button or ask for more choices.
    pub fn press(&mut self, i: usize) {
        let Some(row) = self.settings.as_ref().and_then(|r| r.get(i)) else {
            return;
        };
        let value = match row.kind.as_str() {
            "switch" if row.on() => "off",
            "switch" => "on",
            "button" if !row.options.is_empty() => "",
            "choice" => match row.options.last() {
                Some(o) if Setting::asks(o) => o,
                _ => return,
            },
            _ => return,
        }
        .to_string();
        self.set(i, &value);
    }
    fn move_setting(&mut self, d: isize) {
        let rows = self.settings.as_deref().unwrap_or_default();
        let mut i = self.setting as isize;
        loop {
            i += d;
            match usize::try_from(i).ok().and_then(|i| rows.get(i)) {
                Some(row) if row.control() => {
                    self.setting = i as usize;
                    return;
                }
                Some(_) => {}
                None => return,
            }
        }
    }
    pub fn settings_key(&mut self, key: &str) {
        self.keys |= matches!(key, "up" | "down" | "left" | "right" | "enter" | "space");
        match key {
            "escape" => self.close_settings(),
            "up" => self.move_setting(-1),
            "down" => self.move_setting(1),
            "enter" | "space" => self.press(self.setting),
            "left" | "right" => {
                let Some(row) = self.settings.as_ref().and_then(|r| r.get(self.setting)) else {
                    return;
                };
                let at = row.options.iter().position(|o| *o == row.value);
                let next = at.and_then(|at| {
                    if key == "left" {
                        at.checked_sub(1)
                    } else {
                        Some(at + 1)
                    }
                });
                if let Some(value) = next.and_then(|n| row.options.get(n)).cloned() {
                    // Arrows only move between real choices.
                    if row.kind == "choice" && !Setting::asks(&value) {
                        self.set(self.setting, &value);
                    }
                }
            }
            _ => {}
        }
    }
    pub fn recent(&mut self) {
        self.search_reply("recent")
    }
    /// Ask the palette for a search, then run it.
    fn search_reply(&mut self, line: &str) {
        let q = self.exchange(line);
        if !q.trim().is_empty() {
            self.filter(q.trim())
        }
    }
    pub fn probe() -> bool {
        if std::env::var_os("FINDHOUND_PROBE").is_none() {
            return false;
        }
        let mut s = Self::load();
        for q in std::io::stdin().lock().lines() {
            s.filter(&q.unwrap());
            assert!(!s.failed);
            println!(
                "{}",
                s.hits
                    .iter()
                    .map(|h| h.key.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            );
        }
        true
    }
    /// The mouse button went down or up on a row or button.
    pub fn press_changed(&mut self, down: bool) {
        self.held = down;
        let now = Some(Instant::now());
        if down {
            (self.pressed, self.released) = (now, None);
        } else {
            self.released = now;
        }
    }
    /// The mouse button went down in a list that scrolls, this far below its top edge.
    pub fn press_at(&mut self, y: f32) {
        self.press_changed(true);
        self.pressed_y = Some(y);
    }
    /// Run an action of a row in the list that was current when a menu opened.
    pub fn open(&mut self, number: usize, row: usize, action: usize) {
        self.run(number, row, action)
    }
    /// Which list is on screen. It goes up with every reply.
    pub fn number(&self) -> usize {
        self.number
    }
    /// Return runs the first action of the picked row, or another one. It always means
    /// the latest search, so it waits if the results are not there yet.
    pub fn enter(&mut self, action: usize) {
        if self.loading.is_some() {
            self.queued = Some(action);
        } else {
            self.run(self.number, self.pos, action);
        }
    }
    /// A click on a row that is on screen now, or on one of its buttons. It counts for
    /// what was there when the button went down, if the list has just changed.
    pub fn click(&mut self, row: usize, button: Option<usize>) {
        let aim = self.release(row, button);
        self.follow(aim)
    }
    /// The same for a row, but leaves out opening what can be read first.
    fn click_or_aim(&mut self, row: usize, open: bool) -> Option<(usize, usize)> {
        let aim = self.release(row, None);
        if let Aim::Open { number, row, .. } = aim {
            if !open && self.item(number, row).is_some_and(Item::readable) {
                return Some((number, row));
            }
        }
        self.follow(aim);
        None
    }
    fn release(&mut self, row: usize, button: Option<usize>) -> Aim {
        // A press that was let go elsewhere has nothing to do with this click, which can
        // also come from the keyboard.
        let stale = self.released.is_some_and(|t| t.elapsed() > LATE);
        let pressed = self.pressed.take().filter(|_| !stale);
        let at = pressed.unwrap_or_else(Instant::now);
        self.held = false;
        let y = self.pressed_y.take().filter(|_| pressed.is_some());
        self.aim(at, y, row, button)
    }
    fn follow(&mut self, aim: Aim) {
        match aim {
            Aim::Open {
                number,
                row,
                action,
            } => self.run(number, row, action),
            Aim::ThisDevice => {
                let query = format!("{} device:this", self.query.trim());
                self.filter(query.trim())
            }
            Aim::Nothing => {}
        }
    }
    /// A click on Search this device only.
    pub fn click_this_device(&mut self) {
        self.click(PLACEHOLDERS, None)
    }
    fn aim(&self, at: Instant, y: Option<f32>, row: usize, button: Option<usize>) -> Aim {
        // A list that scrolls knows where every row was.
        if let Some(y) = y {
            return self.aim_at(at, y, row, button);
        }
        let slot = row - self.visible().start.min(row);
        let past = self.seen(at);
        let (number, top, hits, loading) = match past {
            Some(s) => (s.number, s.top, &s.hits, s.loading),
            None => (self.number, self.visible().start, &self.hits, self.loading),
        };
        if let Some(loading) = loading {
            return if slot == PLACEHOLDERS && loading.others {
                Aim::ThisDevice
            } else {
                Aim::Nothing
            };
        }
        let row = top + slot;
        let Some(item) = hits.get(row) else {
            return Aim::Nothing;
        };
        // Buttons line up on the right, so count from there.
        let shown = self.hits.get(self.visible().start + slot);
        let action = button.map_or(0, |b| {
            let count = shown.map_or(b + 1, |s| s.actions.len());
            (item.actions.len() + b).saturating_sub(count)
        });
        Aim::Open {
            number,
            row,
            action,
        }
    }
    /// The list that a press at this time was for, if it is no longer on screen.
    fn seen(&self, at: Instant) -> Option<&Shown> {
        let settled = |since: Instant| at.saturating_duration_since(since) >= LATE;
        if settled(self.since) {
            return None;
        }
        // The latest list that had been there long enough, or else the oldest one.
        let found = self.past.iter().rev().find(|s| settled(s.since));
        found.or(self.past.first())
    }
    fn aim_at(&self, at: Instant, y: f32, row: usize, button: Option<usize>) -> Aim {
        let shown = self.hits.get(row);
        let (number, row, hits, loading) = match self.seen(at) {
            Some(s) => match s.layout.row_at(y + s.offset) {
                Some(row) => (s.number, row, &s.hits, s.loading),
                None => return Aim::Nothing,
            },
            None => (self.number, row, &self.hits, self.loading),
        };
        if let Some(loading) = loading {
            let button = row == PLACEHOLDERS && loading.others;
            return if button {
                Aim::ThisDevice
            } else {
                Aim::Nothing
            };
        }
        let Some(item) = hits.get(row) else {
            return Aim::Nothing;
        };
        // Buttons line up on the right, so count from there.
        let action = button.map_or(0, |b| {
            let count = shown.map_or(b + 1, |s| s.actions.len());
            (item.actions.len() + b).saturating_sub(count)
        });
        Aim::Open {
            number,
            row,
            action,
        }
    }
    /// A result of the list on screen, or of one from a moment ago.
    fn item(&self, number: usize, row: usize) -> Option<&Item> {
        let past = self.past.iter().find(|s| s.number == number);
        past.map_or(&self.hits, |s| &s.hits).get(row)
    }
    fn run(&mut self, number: usize, row: usize, action: usize) {
        let Some(item) = self.item(number, row) else {
            return;
        };
        let action = if action < item.actions.len() {
            action
        } else {
            0
        };
        // Show all lists what belongs to a project, section or device.
        if item
            .actions
            .get(action)
            .is_some_and(|a| a == "Show all" || a == "Complete")
        {
            return self.search_reply(&format!("show:{number}/{row}"));
        }
        let stdin = self.process.stdin.as_mut().unwrap();
        let _ = writeln!(stdin, "\t{number}/{row}:{action}");
    }
    /// How bright the placeholders are now, from 0 to 1.
    pub fn pulse(&self) -> f32 {
        let turn = self.since.elapsed().as_secs_f32() / 1.4;
        0.5 - 0.5 * (turn * std::f32::consts::TAU).cos()
    }
}
#[test]
fn check() {
    let mut s = Search::load();
    while s.loading.is_some() {
        std::thread::sleep(RETRY);
        s.retry();
    }
    assert!(!s.failed);
    assert!(!s.hits.is_empty());
    assert!(["Swift", "shadcn"].contains(&s.kit().as_str()));
    s.shift(-1);
    assert_eq!(s.pos + 1, s.hits.len());
    s.filter("zzzzzzabsent8438581");
    assert!(!s.failed && s.hits.is_empty());
}
#[test]
fn settings() {
    // Demo mode answers from fixed sample rows and saves nothing.
    if std::env::var("FINDHOUND_DEMO").as_deref() != Ok("1")
        || std::env::var_os("FINDHOUND_SLOW").is_some()
    {
        return;
    }
    let mut s = Search::load();
    s.open_settings();
    let value = |s: &Search, id: &str| {
        let rows = s.settings.as_ref().unwrap();
        rows.iter().find(|r| r.id == id).unwrap().value.clone()
    };
    assert_eq!(value(&s, "browser"), "System default");
    s.settings_key("left");
    assert_eq!(value(&s, "browser"), "System default");
    s.settings_key("right");
    assert_eq!(value(&s, "browser"), "Safari");
    s.settings_key("up");
    s.settings_key("down");
    s.settings_key("down");
    s.settings_key("space");
    assert_eq!(value(&s, "remember"), "off");
    let id = |s: &Search| s.settings.as_ref().unwrap()[s.setting].id.clone();
    while id(&s) != "more" {
        s.settings_key("down");
    }
    let count = s.settings.as_ref().unwrap().len();
    s.settings_key("space");
    assert!(s.settings.as_ref().unwrap().len() > count);
    let i = s.setting;
    assert_eq!(value(&s, &id(&s)), "off");
    s.settings_key("space");
    assert_eq!((s.setting, value(&s, &id(&s))), (i, "on".into()));
    s.settings_key("escape");
    assert!(s.settings.is_none() && !s.hits.is_empty());
}
#[test]
fn late_clicks() {
    if std::env::var("FINDHOUND_DEMO").as_deref() != Ok("1")
        || std::env::var_os("FINDHOUND_SLOW").is_some()
    {
        return;
    }
    let ms = Duration::from_millis;
    let mut s = Search::load();
    let open = |number, row, action| Aim::Open {
        number,
        row,
        action,
    };
    let first = s.number;
    let start = s.since;
    // Nothing came before the first list.
    assert_eq!(s.aim(start, None, 1, None), open(first, 1, 0));
    std::thread::sleep(LATE);
    s.filter("conference");
    let (now, second) = (s.since, s.number);
    assert_eq!(second, first + 1);
    // Just after the change, the press was aimed at the first list. Later it was not.
    assert_eq!(s.aim(now + ms(50), None, 1, None), open(first, 1, 0));
    assert_eq!(s.aim(now + ms(250), None, 1, None), open(second, 1, 0));
    // The same button from the right, or the row itself where there was no button.
    let (old, new) = (s.past.last().unwrap().hits.clone(), s.hits.clone());
    for (row, item) in new.iter().enumerate() {
        for button in 0..item.actions.len() {
            let right = item.actions.len() - button;
            let was = old[row].actions.len().saturating_sub(right);
            assert_eq!(s.aim(now, None, row, Some(button)), open(first, row, was));
        }
    }
    // In a list that scrolls, the place of the press decides, headings included.
    let old = s.past.last().unwrap().layout.clone();
    assert!(old.grouped() && !s.layout.grouped());
    let y = list::INSET + list::HEADER + 1.;
    assert_eq!(s.aim(now, Some(y), 0, None), open(first, 0, 0));
    assert_eq!(s.aim(now, Some(list::INSET + 1.), 0, None), Aim::Nothing);
    assert_eq!(s.aim(now + ms(250), Some(y), 0, None), open(second, 0, 0));
    // Typing fast does not bring back a list that nobody had time to see.
    s.filter("conf");
    assert_eq!(s.aim(s.since + ms(20), None, 0, None), open(first, 0, 0));
    // Placeholders open nothing, and their button keeps working for a moment.
    std::thread::sleep(LATE);
    s.past.push(Shown {
        since: s.since,
        number: s.number,
        top: 0,
        hits: vec![],
        loading: Some(Loading { others: true }),
        layout: list::Layout::rows(PLACEHOLDERS + 1),
        offset: 0.,
    });
    s.since = Instant::now();
    assert_eq!(s.aim(s.since, None, 0, None), Aim::Nothing);
    assert_eq!(s.aim(s.since, None, PLACEHOLDERS, Some(0)), Aim::ThisDevice);
}
#[test]
fn waiting_for_other_computers() {
    // Run with FINDHOUND_DEMO=1 FINDHOUND_SLOW=400, which loads the sample data in two steps.
    if std::env::var_os("FINDHOUND_SLOW").is_none() {
        return;
    }
    let mut s = Search::load();
    s.filter("conference");
    assert_eq!(s.loading, Some(Loading { others: true }));
    // Nothing changes under a pressed button.
    s.press_changed(true);
    std::thread::sleep(Duration::from_millis(1000));
    s.retry();
    assert!(s.loading.is_some());
    // Nor before the click that follows its release has arrived.
    s.press_changed(false);
    s.retry();
    assert!(s.loading.is_some());
    std::thread::sleep(2 * RETRY);
    s.retry();
    assert!(s.loading.is_none() && !s.hits.is_empty());
    let mut s = Search::load();
    s.filter("conference");
    std::thread::sleep(LATE);
    s.click_this_device();
    assert_eq!(s.query, "conference device:this");
    while s.loading.is_some() {
        std::thread::sleep(RETRY);
        s.retry();
    }
    assert!(!s.hits.is_empty());
}
