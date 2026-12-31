// Search results for a person at a terminal. Programs get JSON instead.
use super::{palette, preview, Value};
use std::fmt::Write;

/// Titles and links come from other apps, so nothing in them may control the terminal.
fn plain(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

/// What to type or open to get back to a result.
fn way_back(doc: &Value) -> Option<String> {
    let actions = palette::actions(doc);
    let find = |label: &str| actions.iter().find(|a| a.0 == label).map(|a| a.1);
    if doc["links"]["SSH"].is_null() {
        if let Some(id) = find("Terminal") {
            return Some(format!("findhound resume {id}"));
        }
    }
    ["Web", "File", "Folder", "App", "Editor"]
        .iter()
        .find_map(|label| find(label))
        .or_else(|| find("Show all").filter(|s| !s.is_empty()))
        .map(plain)
}

pub fn show(docs: &[Value], query: &str, color: bool) -> String {
    let paint = |code: &str, s: &str| match color {
        true => format!("\x1b[{code}m{s}\x1b[0m"),
        false => s.to_owned(),
    };
    let mut out = String::new();
    for doc in docs {
        for (part, matched) in preview::line(doc, query) {
            let part = plain(&part);
            out += &if matched { paint("1;33", &part) } else { part };
        }
        let detail = plain(&palette::detail(doc)).replace("  ·  ", " · ");
        let _ = write!(out, "\n  {}\n", paint("2", &detail));
        if let Some(way) = way_back(doc) {
            let _ = writeln!(out, "  {}", paint("36", &way));
        }
        out.push('\n');
    }
    out
}

#[test]
fn results_say_how_to_get_back() {
    use serde_json::json;
    let docs = [
        json!({"source":"Claude Code","uid":"sample-01","title":"Fix the \u{1b}[31mcalendar","links":{},"tags":{}}),
        json!({"source":"ChatGPT","uid":"sample-02","title":"Venues","links":{"ChatGPT web":"https://chatgpt.com/c/example"},"tags":{}}),
        json!({"source":"Devices","uid":"studio","title":"studio","links":{"SSH":"studio"},"tags":{}}),
    ];
    let text = show(&docs, "calendar", false);
    assert!(text.contains("findhound resume sample-01"), "{text}");
    assert!(text.contains("  https://chatgpt.com/c/example\n"), "{text}");
    assert!(!text.contains("resume studio"), "{text}");
    assert!(!text.contains('\u{1b}'), "{text}");
    assert!(show(&docs, "venues", true).contains("\u{1b}[1;33mVenues\u{1b}[0m"));
}
