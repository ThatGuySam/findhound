use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdout, Command, Stdio},
};
pub struct Item {
    pub title: String,
    /// Byte ranges of the title that matched the search.
    pub marks: Vec<std::ops::Range<usize>>,
    pub source: String,
    pub actions: Vec<String>,
    pub icons: Vec<String>,
    /// What each button says to screen readers. Usually the same as the action.
    pub names: Vec<String>,
    /// Why nothing can open this conversation. Empty when it can be opened.
    pub missing: String,
    key: String,
}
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
pub struct Search {
    process: Child,
    reply: BufReader<ChildStdout>,
    pub hits: Vec<Item>,
    pub pos: usize,
    pub query: String,
    pub failed: bool,
    /// Rows of the settings page. Some while it is open, empty if it failed to load.
    pub settings: Option<Vec<Setting>>,
    pub setting: usize,
    /// Highlight the current settings row once arrow keys are in use.
    pub keys: bool,
}
/// Behind matched words. The usual text colour stays readable on it, selected or not.
pub const MARK: u32 = 0x7a5600;
pub fn icon_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("HOME").unwrap())
        .join("Library/Application Support/Recall/local/icons")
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
pub const ROW: u32 = 0x1c1c20;
pub const ROW_HOVER: u32 = 0x3a3a44;
pub const PICKED: u32 = 0x284779;
pub const PICKED_HOVER: u32 = 0x33598f;
impl Drop for Search {
    fn drop(&mut self) {
        self.process.stdin.take();
        let _ = self.process.wait();
    }
}
impl Search {
    pub fn load() -> Self {
        let path = std::path::PathBuf::from(std::env::var_os("HOME").unwrap())
            .join("Library/Application Support/Recall/target/release/finder");
        let mut process = Command::new(path)
            .arg("palette")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("Install Recall CLI");
        let reply = BufReader::new(process.stdout.take().unwrap());
        let mut s = Self {
            process,
            reply,
            hits: vec![],
            pos: 0,
            query: String::new(),
            failed: false,
            settings: None,
            setting: 0,
            keys: false,
        };
        // Start in a given state, for offscreen renders. See demo/record.py.
        s.filter(&std::env::var("RECALL_QUERY").unwrap_or_default());
        if std::env::var("RECALL_VIEW").as_deref() == Ok("settings") {
            s.open_settings();
        }
        for key in std::env::var("RECALL_KEYS")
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
        self.query = q.into();
        self.pos = 0;
        self.hits.clear();
        self.failed = true;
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
            if v.len() != 9 {
                self.hits.clear();
                return;
            }
            // Four icon names, then the matched ranges, such as 3-7 12-15, then four names.
            let mut icons = v[7].split(',');
            let drawn = icons.by_ref().take(4).map(String::from).collect();
            let marks = icons.next().unwrap_or("").split(' ').filter_map(|m| {
                let (a, b) = m.split_once('-')?;
                let range = a.parse().ok()?..b.parse().ok()?;
                v[0].get(range.clone()).map(|_| range)
            });
            let marks = marks.collect();
            let mut names: Vec<_> = icons.map(String::from).collect();
            names.resize(4, String::new());
            self.hits.push(Item {
                title: v[0].into(),
                marks,
                source: v[1].into(),
                actions: [v[2], v[3], v[4], v[6]]
                    .into_iter()
                    .filter(|x| !x.is_empty())
                    .map(String::from)
                    .collect(),
                icons: drawn,
                names,
                missing: v[8].into(),
                key: v[5].into(),
            });
        }
        self.failed = false;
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
    fn ask_settings(&mut self, line: &str) {
        let mut data = vec![];
        let ok = writeln!(self.process.stdin.as_mut().unwrap(), "\t{line}").is_ok()
            && self.reply.read_until(0, &mut data).is_ok()
            && data.pop() == Some(0);
        let text = String::from_utf8_lossy(if ok { &data } else { &[] });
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
        let mut data = vec![];
        if writeln!(self.process.stdin.as_mut().unwrap(), "\t{line}").is_ok()
            && self.reply.read_until(0, &mut data).is_ok()
            && data.pop() == Some(0)
        {
            let q = String::from_utf8_lossy(&data);
            if !q.trim().is_empty() {
                self.filter(q.trim())
            }
        }
    }
    pub fn probe() -> bool {
        if std::env::var_os("RECALL_PROBE").is_none() {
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
    pub fn open(&mut self, i: usize, slot: usize) {
        if let Some(item) = self.hits.get(i) {
            let slot = if slot >= item.actions.len() { 0 } else { slot };
            // Show all lists what belongs to a project, section or device.
            if item.actions.get(slot).is_some_and(|a| a == "Show all") {
                return self.search_reply(&format!("show:{i}"));
            }
            let _ = writeln!(self.process.stdin.as_mut().unwrap(), "\t{i}:{slot}");
        }
    }
}
#[test]
fn check() {
    let mut s = Search::load();
    assert!(!s.failed);
    assert!(!s.hits.is_empty());
    s.shift(-1);
    assert_eq!(s.pos + 1, s.hits.len());
    s.filter("zzzzzzabsent8438581");
    assert!(!s.failed && s.hits.is_empty());
}
#[test]
fn settings() {
    // Demo mode answers from fixed sample rows and saves nothing.
    if std::env::var("RECALL_DEMO").as_deref() != Ok("1") {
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
