// The line that stands for a record: what it is called, why it matched and the words that did.
use super::{tags, words, Value};
use std::ops::Range;

/// Clients cut to their own width. Rows with several buttons fit about 45 characters.
const WIDTH: usize = 60;
/// Enough to fill a line of a wide window, where the client cuts it.
const LONG: usize = 220;
const RESUMED: &str = "This session is being continued from a previous conversation";
const ROOTS: [&str; 8] = [
    "/Users/",
    "/home/",
    "/root/",
    "/tmp/",
    "/private/",
    "/var/",
    "/mnt/",
    "~/",
];

pub(super) fn clean(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('\0', "")
}

fn base(path: &str) -> &str {
    path.rsplit('/').find(|p| !p.is_empty()).unwrap_or(path)
}

/// Drop attachment paths, shorten other local paths to the file name and skip the notice
/// that opens a continued session.
pub(super) fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        if rest.starts_with(RESUMED) {
            rest = resumed(rest);
            continue;
        }
        if out.is_empty() || out.ends_with(|c: char| c.is_whitespace() || c == '(') {
            if let Some((path, after)) = path(rest) {
                // A file dropped in front of the words, rather than one they are about.
                let dropped = clean(&out).is_empty() && !after.trim().is_empty() && attached(path);
                if !path.contains("/uploads/") && !dropped {
                    out.push_str(&plain(base(path)));
                }
                rest = after;
                continue;
            }
            if let Some(after) = picture(rest) {
                rest = after;
                continue;
            }
        }
        let c = rest.chars().next().unwrap();
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    clean(&out)
}

/// Terminals put a backslash before each space of a file that is dropped on them.
fn attached(path: &str) -> bool {
    let end = path.rsplit('.').next().unwrap_or("").to_lowercase();
    path.contains("\\ ")
        || ["png", "jpg", "jpeg", "gif", "webp", "heic", "tiff"].contains(&end.as_str())
}

/// A file name without those backslashes.
fn plain(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut escaped = false;
    for c in name.chars() {
        escaped = c == '\\' && !escaped;
        if !escaped {
            out.push(c);
        }
    }
    out
}

/// What follows a marker such as [Image #1], which stands for a pasted picture.
fn picture(text: &str) -> Option<&str> {
    let (number, after) = text.strip_prefix("[Image #")?.split_once(']')?;
    let digits = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    digits.then_some(after)
}

/// What follows the notice. Its summary starts with the request, which says the most.
fn resumed(text: &str) -> &str {
    let end = text.char_indices().nth(1200).map_or(text.len(), |x| x.0);
    let notice = &text[..end];
    ["Primary Request and Intent:", "Summary:", "Analysis:", ". "]
        .iter()
        .find_map(|m| notice.find(m).map(|i| &text[i + m.len()..]))
        .unwrap_or(&text[end..])
}

/// A local path at the start of the text, and what follows it.
fn path(text: &str) -> Option<(&str, &str)> {
    let bare = text.strip_prefix('@').unwrap_or(text);
    let quote = bare.chars().next().filter(|c| matches!(c, '"' | '\''));
    let bare = quote.map_or(bare, |_| &bare[1..]);
    if !ROOTS.iter().any(|r| bare.starts_with(r)) {
        return None;
    }
    let mut escaped = false;
    let end = bare
        .find(|c: char| {
            let ends = match quote {
                Some(quote) => c == quote,
                None => c.is_whitespace() && !escaped,
            };
            escaped = c == '\\' && !escaped;
            ends
        })
        .unwrap_or(bare.len());
    let after = &bare[end..];
    let after = quote.and_then(|q| after.strip_prefix(q)).unwrap_or(after);
    Some((&bare[..end], after))
}

/// Sources without a title use the start of the first prompt, cut at 180 characters.
/// When that says nothing, read on in the text.
pub(super) fn name(title: &str, text: &str) -> String {
    let opening = |s: &str| tidy(&s.chars().take(2000).collect::<String>());
    let resumed = title.starts_with(RESUMED);
    let cut = title.chars().count() == 180;
    let found = (cut || resumed).then(|| text.find(title)).flatten();
    let mut name = match found {
        Some(at) => opening(&text[at..]),
        None if resumed => String::new(),
        None => tidy(title),
    };
    if name.is_empty() {
        name = opening(text);
    }
    if name.is_empty() {
        name = match path(title) {
            Some((path, _)) => {
                let file = base(path);
                // Uploads get eight hex digits in front of the name they had.
                match file.split_once('-') {
                    Some((id, rest))
                        if id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit()) =>
                    {
                        rest
                    }
                    _ => file,
                }
                .replace('\\', "")
            }
            None if resumed => "Continued session".into(),
            None if picture(title).is_some() => "Picture".into(),
            None => clean(title),
        };
    }
    name.chars().take(320).collect()
}

/// Lowercase without moving any byte, so offsets hold in the original.
fn fold(s: &str) -> String {
    s.chars()
        .map(|c| {
            let mut low = c.to_lowercase();
            match (low.next(), low.next()) {
                (Some(l), None) if l.len_utf8() == c.len_utf8() => l,
                _ => c,
            }
        })
        .collect()
}

/// Where query words start a word, as ranking counts them, with the number of the word.
/// One or two letters must be the whole word, unless they are all that was typed.
fn matches(text: &str, terms: &[&str]) -> Vec<(Range<usize>, usize)> {
    if terms.is_empty() {
        return vec![];
    }
    let low = fold(text);
    let mut out = vec![];
    let mut inside = false;
    for (i, c) in low.char_indices() {
        let word = c.is_alphanumeric();
        if word && !inside {
            let hit = terms
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    low[i..].strip_prefix(**t).is_some_and(|after| {
                        terms.len() == 1
                            || t.chars().count() > 2
                            || !after.starts_with(char::is_alphanumeric)
                    })
                })
                .max_by_key(|(_, t)| t.len());
            if let Some((n, t)) = hit {
                out.push((i..i + t.len(), n));
            }
        }
        inside = word;
    }
    out
}

/// The place where most different query words sit close together, and how many do.
fn densest(found: &[(Range<usize>, usize)]) -> (usize, Range<usize>) {
    let mut best = (0, 0..0);
    for (i, (at, _)) in found.iter().enumerate() {
        let near = found[i..]
            .iter()
            .take_while(|(r, _)| r.end <= at.start + 40)
            .fold(1u32 << found[i].1, |set, (_, n)| set | 1 << n)
            .count_ones() as usize;
        if near > best.0 {
            best = (near, at.clone());
        }
    }
    best
}

/// The first characters, ending on a whole word where that keeps at least half.
fn cut(s: &str, limit: usize) -> String {
    let Some((end, next)) = s.char_indices().nth(limit) else {
        return s.to_owned();
    };
    let mut short = &s[..end];
    if !next.is_whitespace() {
        if let Some(space) = short.rfind(char::is_whitespace) {
            if short[..space].chars().count() * 2 >= limit {
                short = &short[..space];
            }
        }
    }
    short.trim_end().to_owned() + "…"
}

/// Text from just before a match, starting on a whole word.
fn around(text: &str, at: usize) -> &str {
    let back = text[..at].char_indices().rev().take(14).last();
    let from = back.map_or(at, |x| x.0);
    if from == 0 {
        return text;
    }
    let lead = text[from..at].find(char::is_whitespace);
    text[lead.map_or(at, |i| from + i)..].trim_start()
}

/// Text in pieces. True marks the words that matched.
pub(super) type Pieces = Vec<(String, bool)>;

/// What a result is called.
fn called(doc: &Value) -> String {
    let get = |k: &str| doc[k].as_str().unwrap_or("");
    let title = clean(get("title"));
    // A site or device is named by its address, which is also its ID.
    let named = super::PLACES.contains(&get("source"));
    if title.is_empty() || (title == get("uid") && !named) {
        return format!("Untitled · {}", get("source"));
    }
    title
}

/// Where the text has more of the query close together than the title does.
fn told(doc: &Value, title: &str, terms: &[&str]) -> Option<Range<usize>> {
    let named = densest(&matches(title, terms)).0;
    let mut distinct = terms.to_vec();
    distinct.sort_unstable();
    distinct.dedup();
    if named >= distinct.len() {
        return None;
    }
    let (told, at) = densest(&matches(doc["text"].as_str().unwrap_or(""), terms));
    (told > named).then_some(at)
}

/// The whole title, and the words around the match when the title does not explain it.
/// For clients that have a line for each.
pub(super) fn both(doc: &Value, query: &str) -> (Pieces, Pieces) {
    let query = tags::parse(query).0.to_lowercase();
    let terms: Vec<_> = words(&query).take(16).collect();
    let title = called(doc);
    // A review result is about one passage, whatever was searched for.
    let excerpt = if let Some(passage) = doc["excerpt"].as_str() {
        cut(&clean(passage), LONG)
    } else if let Some(at) = told(doc, &title, &terms) {
        let text = doc["text"].as_str().unwrap_or("");
        let quote = around(text, at.start);
        let lead = if quote.len() < text.len() { "…" } else { "" };
        let part: String = quote.chars().take(4 * LONG).collect();
        format!("{lead}{}", cut(&clean(&part), LONG))
    } else {
        String::new()
    };
    (pieces(&cut(&title, LONG), &terms), pieces(&excerpt, &terms))
}

/// One line for a result.
pub(super) fn line(doc: &Value, query: &str) -> Pieces {
    let get = |k: &str| doc[k].as_str().unwrap_or("");
    let query = tags::parse(query).0.to_lowercase();
    let terms: Vec<_> = words(&query).take(16).collect();
    if let Some(passage) = doc["excerpt"].as_str() {
        let shown = format!("{} · {}", get("rule"), clean(passage));
        return pieces(&cut(&shown, WIDTH), &terms);
    }
    let title = called(doc);
    let (named, at) = densest(&matches(&title, &terms));
    let text = get("text");
    let shown = if let Some(there) = told(doc, &title, &terms) {
        // The text explains the match better, so keep the start of the name and quote it.
        let head = cut(&title, 20);
        let quote = around(text, there.start);
        let lead = if quote.len() < text.len() { "…" } else { "" };
        let room = WIDTH.saturating_sub(head.chars().count() + 4);
        format!("{head} · {lead}{}", cut(quote, room))
    } else if named > 0 && title[..at.end].chars().count() > 42 {
        let head = cut(&title, 20);
        let room = WIDTH.saturating_sub(head.chars().count() + 1);
        format!("{head} {}", cut(around(&title, at.start), room))
    } else if named == 0 && get("source") == "Files" && title.chars().count() > 56 {
        // The end of a file name holds its version and type.
        let tail = title.char_indices().rev().nth(20).unwrap().0;
        let head: String = title.chars().take(34).collect();
        format!("{}…{}", head.trim_end(), title[tail..].trim_start())
    } else {
        cut(&title, WIDTH)
    };
    pieces(&clean(&shown), &terms)
}

fn pieces(shown: &str, terms: &[&str]) -> Pieces {
    let mut marked: Vec<Range<usize>> = vec![];
    for (r, _) in matches(shown, terms) {
        match marked.last_mut() {
            // Neighbouring words read as one match.
            Some(last) if shown[last.end..r.start].chars().count() == 1 => last.end = r.end,
            _ => marked.push(r),
        }
    }
    let mut parts = vec![];
    let mut from = 0;
    for r in marked {
        if r.start > from {
            parts.push((shown[from..r.start].to_owned(), false));
        }
        parts.push((shown[r.clone()].to_owned(), true));
        from = r.end;
    }
    if from < shown.len() {
        parts.push((shown[from..].to_owned(), false));
    }
    parts
}

/// A record for JSON clients, with its line in place of the full text.
pub(super) fn record(doc: &Value, query: &str) -> Value {
    let mut out = doc.clone();
    out["preview"] = serde_json::json!(line(doc, query));
    out["label"] = super::missing::label(doc).into();
    out.as_object_mut().unwrap().remove("text");
    out
}

/// What a client can ask for by name.
pub(super) const FIELDS: [&str; 13] = [
    "source", "title", "uid", "updated", "links", "tags", "preview", "label", "host", "away",
    "lost", "key", "found",
];

/// A record with only these fields, in this order. The preview is plain text here.
pub(super) fn pick(doc: &Value, query: &str, fields: &[&str]) -> String {
    let parts: Vec<_> = fields
        .iter()
        .map(|&field| {
            let value = match field {
                "preview" => line(doc, query)
                    .into_iter()
                    .map(|p| p.0)
                    .collect::<String>()
                    .into(),
                "label" => super::missing::label(doc).into(),
                _ => doc[field].clone(),
            };
            format!("{}:{value}", Value::from(field))
        })
        .collect();
    format!("{{{}}}", parts.join(","))
}

#[test]
fn picks_fields_in_order() {
    let doc = serde_json::json!({"source":"Codex","uid":"x","title":"Say \"hi\"","text":"long"});
    assert_eq!(
        pick(&doc, "hi", &["title", "source", "links", "preview"]),
        r#"{"title":"Say \"hi\"","source":"Codex","links":null,"preview":"Say \"hi\""}"#
    );
}

#[cfg(test)]
fn show(doc: Value, query: &str) -> String {
    line(&doc, query)
        .into_iter()
        .map(|(s, on)| if on { format!("[{s}]") } else { s })
        .collect()
}

#[test]
fn names_skip_paths_and_notices() {
    let upload = "@\"/Users/demo/.claude/uploads/0ee8f2fc-2fdb/a1b2c3d4-Screen shot.png\"";
    let plain = |t: &str| name(t, "");
    assert_eq!(plain(&format!("{upload} Fix the header")), "Fix the header");
    assert_eq!(plain(upload), "Screen shot.png");
    assert_eq!(name(upload, &format!("{upload} {upload} Fix it")), "Fix it");
    assert_eq!(
        plain("/tmp/handoff-2026.md Go ahead (see ~/Code/app/plan.md)"),
        "handoff-2026.md Go ahead (see plan.md)"
    );
    for same in [
        "/review the diff",
        "https://x.org/Users/a/b",
        "a/tmp/b",
        "é",
    ] {
        assert_eq!(plain(same), same);
    }
    let first = format!("{RESUMED} that ran out of context. The summary below covers the earlier portion of the conversation. Summary: 1. Primary Request and Intent: Move the calendar to the new host and keep old links");
    let title: String = first.chars().take(180).collect();
    assert_eq!(
        name(&title, &format!("Newest prompt {first}")),
        "Move the calendar to the new host and keep old links"
    );
    assert_eq!(name(&title, "Newest prompt"), "Newest prompt");
    assert_eq!(name(&title, ""), "Continued session");
    // A path cut off by the title limit reads on from the text.
    let long = format!("{upload} {upload} {upload} Compare these");
    let title: String = long.chars().take(180).collect();
    assert_eq!(name(&title, &format!("Later. {long}")), "Compare these");
}

#[test]
fn names_start_with_the_first_words() {
    let plain = |t: &str| name(t, "");
    let dropped = r"/Users/demo/Google\ Drive\ -\ mirror/Site\ plan.pdf";
    assert_eq!(plain(&format!("{dropped} Compare these")), "Compare these");
    assert_eq!(
        plain(&format!("{dropped} {dropped} Compare these")),
        "Compare these"
    );
    assert_eq!(plain(dropped), "Site plan.pdf");
    assert_eq!(
        plain(&format!("Look at {dropped} first")),
        "Look at Site plan.pdf first"
    );
    assert_eq!(plain("'/tmp/two words.png' Why?"), "Why?");
    assert_eq!(
        plain("[Image #1] How do I turn this on?"),
        "How do I turn this on?"
    );
    assert_eq!(plain("[Image #1] [Image #2] Compare"), "Compare");
    assert_eq!(plain("See [Image #12] here"), "See here");
    assert_eq!(plain("[Image #1]"), "Picture");
    assert_eq!(plain("[Image of a dog]"), "[Image of a dog]");
    // The title limit can cut a path. The words after it are in the text.
    let long = format!("{dropped} {dropped} {dropped} {dropped} What changed?");
    let title: String = long.chars().take(180).collect();
    assert_eq!(name(&title, &format!("Later. {long}")), "What changed?");
}

#[test]
fn a_title_stays_whole_beside_its_excerpt() {
    let join = |p: Pieces| -> String {
        p.into_iter()
            .map(|(s, on)| if on { format!("[{s}]") } else { s })
            .collect()
    };
    let doc = serde_json::json!({"source":"Codex","uid":"x","title":"Plan the whole spring conference",
        "text":"Some earlier words. Then ask Anna whether the venue is free"});
    let (title, excerpt) = both(&doc, "anna");
    assert_eq!(join(title), "Plan the whole spring conference");
    assert_eq!(join(excerpt), "…Then ask [Anna] whether the venue is free");
    let (title, excerpt) = both(&doc, "spring");
    assert_eq!(join(title), "Plan the whole [spring] conference");
    assert!(excerpt.is_empty());
}

#[test]
fn lines_show_why_a_result_matched() {
    let doc = |title: &str, text: &str| serde_json::json!({"source":"Codex","uid":"x","title":title,"text":text});
    assert_eq!(
        show(doc("Anna and Savannah", ""), "ann"),
        "[Ann]a and Savannah"
    );
    assert_eq!(
        show(doc("Anna Cobb Shopify", ""), "cobb anna"),
        "[Anna Cobb] Shopify"
    );
    assert_eq!(show(doc("To do today", ""), "to do"), "[To do] today");
    assert_eq!(show(doc("Anna", ""), "status:settled"), "Anna");
    assert_eq!(show(doc("Anna", ""), "xyz"), "Anna");
    let text =
        "Some earlier words. Then ask Anna whether the venue is free on Friday or on Saturday";
    assert_eq!(
        show(doc("Plan the spring conference", text), "anna"),
        "Plan the spring… · …Then ask [Anna] whether the venue is free…"
    );
    // The part with more of the query wins, and the name keeps its own marks.
    assert_eq!(
        show(
            doc("Anna", "Is it free? Anna checks the venue"),
            "anna venue"
        ),
        "[Anna] · Is it free? [Anna] checks the [venue]"
    );
    let late =
        "Use rclone to copy every scan from the drive and then send a list to Anna tonight please";
    assert_eq!(
        show(doc(late, late), "anna"),
        "Use rclone to copy… a list to [Anna] tonight please"
    );
    let odd = show(
        doc(&"İK".repeat(50), &format!("{} Émile", "İ".repeat(90))),
        "émile",
    );
    assert!(odd.contains("[Émile]"), "{odd}");
    let file = serde_json::json!({"source":"Files","uid":"x","title":"conference-planning-notes-for-the-whole-spring-team-v12-final.md"});
    assert_eq!(
        show(file, ""),
        "conference-planning-notes-for-the-…ing-team-v12-final.md"
    );
}
