// Only an explicit leading token switches from catalog search to local review.
use super::{
    store::{self, Catalog},
    Command, Value,
};
use std::io;

pub fn filter(query: &str) -> Option<&str> {
    let text = query.trim();
    let preset = text.split_whitespace().next()?;
    preset
        .eq_ignore_ascii_case("audit:claude")
        .then(|| text[preset.len()..].trim())
}

pub fn hits(filter: &str) -> io::Result<Vec<Value>> {
    let out = Command::new(store::python())
        .arg("-B")
        .arg(store::root().join("review.py"))
        .args(["--", filter])
        .output()?;
    if !out.status.success() {
        return Err(io::Error::other(
            "Could not read Claude reviews. Run findhound audit --scan.",
        ));
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

/// A review knows only the transcript. The index knows what the chat is called, where it
/// can be opened and what it is tagged with.
pub fn name(reviews: &mut [Value], index: &Catalog) {
    for doc in reviews {
        let uid = doc["uid"].as_str().unwrap_or("").to_owned();
        if let Some((_, known)) = index.find("Claude Code", &uid) {
            for key in ["title", "links", "tags"] {
                doc[key] = known[key].clone();
            }
        } else {
            doc["title"] = "".into();
        }
    }
}

#[test]
fn reviews_are_named_after_their_chat() {
    use serde_json::json;
    let mut index = super::Index::default();
    index.add(
        json!({"source":"Claude Code","uid":"a","title":"Site plan","text":"","updated":1,
        "links":{"Claude app":"claude://x"},"tags":{"project":"site"}}),
    );
    let index = Catalog::Loaded(std::sync::Arc::new(index));
    let doc = |uid: &str| json!({"source":"Claude Code","uid":uid,"title":"omission · I skipped it","excerpt":"I skipped it","rule":"omission","links":{}});
    let mut found = [doc("a"), doc("b")];
    name(&mut found, &index);
    assert_eq!(found[0]["title"], "Site plan");
    assert_eq!(found[0]["links"]["Claude app"], "claude://x");
    assert_eq!(found[0]["excerpt"], "I skipped it");
    assert_eq!(found[1]["title"], "");
}

#[test]
fn preset_is_a_whole_leading_token() {
    assert_eq!(filter("  Audit:Claude   omission "), Some("omission"));
    assert_eq!(filter("audit:claude"), Some(""));
    assert_eq!(filter("audit:claudette"), None);
    assert_eq!(filter("about audit:claude"), None);
}
