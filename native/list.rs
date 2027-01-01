//! What a result says and where it is in the list, without any drawing. Rune and GPUI
//! share this. The Swift app has the same rules in Item.swift.
#![allow(dead_code)]

pub const ROW: f32 = 50.;
/// A row that also shows an excerpt.
pub const TALL: f32 = 68.;
pub const HEADER: f32 = 30.;
/// Space around the list.
pub const INSET: f32 = 8.;
/// Room for four buttons. It is always kept free, so a title never changes length.
pub const BUTTONS: usize = 4;

/// The details of a result, taken apart. The palette joins them with "  ·  ".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    /// Where it is open now, such as Rex.
    pub open: Option<String>,
    pub source: String,
    /// today, yesterday, 3d, 2mo or 1y.
    pub age: String,
    /// Project, repository, status and other tags.
    pub tags: Vec<String>,
    pub missing: bool,
}

fn is_age(s: &str) -> bool {
    let count = s.trim_start_matches(|c: char| c.is_ascii_digit());
    matches!(s, "today" | "yesterday") || count != s && matches!(count, "d" | "mo" | "y")
}

impl Info {
    pub fn new(details: &str, missing: bool) -> Self {
        let mut parts: Vec<_> = details.split("  ·  ").map(String::from).collect();
        let mut info = Self {
            missing,
            ..Default::default()
        };
        if let Some(place) = parts[0].strip_prefix("Open in ").map(String::from) {
            parts.remove(0);
            if parts.is_empty() {
                info.source = place.clone();
            }
            info.open = Some(place);
        }
        if !parts.is_empty() {
            info.source = parts.remove(0);
        }
        if parts.first().is_some_and(|p| p == "File missing") {
            parts.remove(0);
        }
        if parts.first().is_some_and(|p| is_age(p)) {
            info.age = parts.remove(0);
        }
        info.tags = parts;
        info
    }

    /// The line under the title, after any badge.
    pub fn line(&self) -> String {
        let parts = std::iter::once(&self.source).chain(&self.tags);
        parts.map(String::as_str).collect::<Vec<_>>().join("  ·  ")
    }

    /// Whether the badge File missing belongs in front of the details.
    pub fn lost(&self) -> bool {
        self.missing && self.source != "Findhound"
    }

    /// When it is from, in words.
    pub fn when(&self) -> String {
        let digits = self.age.chars().take_while(char::is_ascii_digit).count();
        let (count, unit) = self.age.split_at(digits);
        let unit = match unit {
            "d" if digits > 0 => "day",
            "mo" if digits > 0 => "month",
            "y" if digits > 0 => "year",
            _ => {
                let mut chars = self.age.chars();
                let first = chars.next().map(|c| c.to_ascii_uppercase());
                return first.into_iter().chain(chars).collect();
            }
        };
        format!("{count} {unit}{} ago", if count == "1" { "" } else { "s" })
    }

    /// The date at the end of a row. The headings already say today and yesterday.
    pub fn date(&self, grouped: bool) -> String {
        if grouped && self.age.ends_with("day") && self.open.is_none() {
            String::new()
        } else {
            self.when()
        }
    }

    /// The heading this belongs under before anything is typed.
    fn group(&self, leading: bool) -> &'static str {
        if leading && self.source == "Findhound" {
            return "Needs you";
        }
        // Open results lead, except in the list a window opens with. There the date counts.
        if leading && self.open.is_some() {
            return "Open now";
        }
        match self.age.as_str() {
            "today" => "Today",
            "yesterday" => "Yesterday",
            "" => "Other",
            age => match age.strip_suffix('d').and_then(|n| n.parse().ok()) {
                Some(0..=7u32) => "Past week",
                Some(_) => "Past month",
                None => "Older",
            },
        }
    }

    /// The drawn icon of the app this comes from, without .png. None for other things.
    pub fn app(&self) -> Option<&'static str> {
        Some(match self.source.as_str() {
            "Codex" | "Codex Cloud" => "app-codex",
            "ChatGPT" => "app-chatgpt",
            "Claude Code" | "Claude Cloud" | "Claude" => "app-claude",
            "Antigravity" => "app-antigravity",
            "OpenCode" => "app-opencode",
            "T3" => "app-t3",
            "Rex" => "app-rex",
            _ => return None,
        })
    }

    fn app_name(&self, icon: &str) -> String {
        match icon {
            "app-claude" => "Claude".into(),
            "app-codex" => "Codex".into(),
            "app-chatgpt" => "ChatGPT".into(),
            _ => self.source.clone(),
        }
    }

    /// What an action does, in words that make sense without its icon. The hint is what
    /// the palette says about it, and is often the label again.
    pub fn title(&self, label: &str, icon: &str, hint: &str) -> String {
        if !hint.is_empty() && hint != label {
            return hint.into();
        }
        match label {
            "App" => return format!("Open in {}", self.app_name(icon)),
            "Web" => "Open on the web",
            "Terminal" if self.source == "Device" => "Connect in the terminal",
            "Terminal" => "Resume in the terminal",
            "File" => "Open the file",
            "Folder" => "Show in Finder",
            "Editor" => "Open in the editor",
            "Details" => "Show what happened",
            _ => label,
        }
        .into()
    }

    /// Only the place, for a button that stands with others like it.
    pub fn place(&self, label: &str, icon: &str) -> String {
        match label {
            "App" => self.app_name(icon),
            "Web" => match icon {
                "web-claude" => "claude.ai",
                "web-chatgpt" | "web-codex" => "chatgpt.com",
                _ => "Website",
            }
            .into(),
            "Folder" => "Finder".into(),
            "Go to" => format!("Go to {}", self.open.as_deref().unwrap_or("Tab")),
            _ => label.into(),
        }
    }

    /// A short form for the bar at the bottom.
    pub fn short(&self, label: &str, icon: &str) -> String {
        match label {
            "App" => format!("Open in {}", self.app_name(icon)),
            "Web" => "Open on Web".into(),
            "File" => "Open File".into(),
            "Folder" => "Show in Finder".into(),
            "Go to" => format!("Go to {}", self.open.as_deref().unwrap_or("Tab")),
            _ => label.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry {
    Header(&'static str),
    Row(usize),
    Tall(usize),
}
impl Entry {
    /// Which result this is, unless it is a heading.
    pub fn row(self) -> Option<usize> {
        match self {
            Entry::Header(_) => None,
            Entry::Row(i) | Entry::Tall(i) => Some(i),
        }
    }
    pub fn height(self) -> f32 {
        match self {
            Entry::Header(_) => HEADER,
            Entry::Row(_) => ROW,
            Entry::Tall(_) => TALL,
        }
    }
}

/// Where each heading and row is. The list draws with these heights, so a press can be
/// matched to a list that is no longer on screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub entries: Vec<Entry>,
}
impl Layout {
    pub fn rows(count: usize) -> Self {
        let entries = (0..count).map(Entry::Row).collect();
        Self { entries }
    }

    /// The results, each with whether it shows an excerpt. Headings only help while the
    /// groups are in order. A ranked search has none.
    pub fn new<'a>(items: impl Iterator<Item = (&'a Info, bool)>, grouped: bool) -> Self {
        let items: Vec<_> = items.collect();
        let place = |(i, (_, tall)): (usize, &(&Info, bool))| {
            if *tall {
                Entry::Tall(i)
            } else {
                Entry::Row(i)
            }
        };
        let plain = Self {
            entries: items.iter().enumerate().map(place).collect(),
        };
        if !grouped {
            return plain;
        }
        let (mut seen, mut entries) = (Vec::<&str>::new(), Vec::new());
        for (i, (item, _)) in items.iter().enumerate() {
            let leading = seen.iter().all(|s| matches!(*s, "Needs you" | "Open now"));
            let group = item.group(leading);
            if seen.last() != Some(&group) {
                if seen.contains(&group) {
                    return plain;
                }
                seen.push(group);
                entries.push(Entry::Header(group));
            }
            entries.push(plain.entries[i]);
        }
        Self { entries }
    }

    pub fn grouped(&self) -> bool {
        matches!(self.entries.first(), Some(Entry::Header(_)))
    }

    /// The height of everything, with the space around it.
    pub fn height(&self) -> f32 {
        2. * INSET + self.entries.iter().map(|e| e.height()).sum::<f32>()
    }

    /// The row at this distance from the top of the content.
    pub fn row_at(&self, y: f32) -> Option<usize> {
        let mut top = INSET;
        for entry in &self.entries {
            if y >= top && y < top + entry.height() {
                return entry.row();
            }
            top += entry.height();
        }
        None
    }

    /// How far from the top of the content a row starts, and its height.
    pub fn place(&self, row: usize) -> (f32, f32) {
        let mut top = INSET;
        for entry in &self.entries {
            if entry.row() == Some(row) {
                return (top, entry.height());
            }
            top += entry.height();
        }
        (top, ROW)
    }

    /// The scroll offset that brings a row into a view this high, moving as little as
    /// possible. The first row brings its heading along.
    pub fn reveal(&self, row: usize, offset: f32, view: f32) -> f32 {
        let (top, height) = self.place(row);
        let end = top + height;
        let offset = if row == 0 {
            0.
        } else if top - INSET < offset {
            top - INSET
        } else if end + INSET > offset + view {
            end + INSET - view
        } else {
            offset
        };
        offset.clamp(0., (self.height() - view).max(0.))
    }
}

#[test]
fn details() {
    let info = Info::new("Open in Rex  ·  Codex  ·  2d  ·  Conference", false);
    assert_eq!(info.open.as_deref(), Some("Rex"));
    assert_eq!((info.source.as_str(), info.age.as_str()), ("Codex", "2d"));
    assert_eq!(info.line(), "Codex  ·  Conference");
    assert_eq!(info.when(), "2 days ago");
    let info = Info::new("Codex  ·  File missing  ·  1mo", true);
    assert!(info.lost() && info.tags.is_empty());
    assert_eq!(info.when(), "1 month ago");
    assert_eq!(Info::new("Open in Rex", false).source, "Rex");
    assert_eq!(Info::new("ChatGPT  ·  draft", false).tags, ["draft"]);
    assert_eq!(Info::new("ChatGPT  ·  today", false).date(true), "");
    assert_eq!(Info::new("ChatGPT  ·  today", false).date(false), "Today");
    assert_eq!(info.title("App", "app-codex", "App"), "Open in Codex");
    assert_eq!(
        info.title("Go to", "", "Switch to tab 2"),
        "Switch to tab 2"
    );
}
#[test]
fn headings() {
    let infos = |rows: &[&str]| -> Vec<_> { rows.iter().map(|r| Info::new(r, false)).collect() };
    let list = infos(&[
        "Codex  ·  today",
        "Codex  ·  3d",
        "Codex  ·  7d",
        "Codex  ·  8d",
    ]);
    let layout = Layout::new(list.iter().map(|i| (i, false)), true);
    use Entry::*;
    let entries = [
        Header("Today"),
        Row(0),
        Header("Past week"),
        Row(1),
        Row(2),
        Header("Past month"),
        Row(3),
    ];
    assert_eq!(layout.entries, entries);
    assert_eq!(layout.row_at(10.), None);
    assert_eq!(layout.row_at(INSET + HEADER), Some(0));
    assert_eq!(layout.row_at(INSET + 2. * HEADER + ROW + 1.), Some(1));
    assert_eq!(layout.reveal(0, 60., 200.), 0.);
    assert_eq!(layout.reveal(3, 0., 200.), layout.height() - 200.);
    // Out of order, so without headings.
    let mixed = infos(&["Codex  ·  today", "Codex  ·  3d", "Codex  ·  today"]);
    assert!(!Layout::new(mixed.iter().map(|i| (i, false)), true).grouped());
    assert!(!Layout::new(list.iter().map(|i| (i, false)), false).grouped());
}
