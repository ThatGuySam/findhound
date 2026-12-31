// Only an explicit leading token switches from catalog search to local review.
use super::{store, Command, Value};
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

#[test]
fn preset_is_a_whole_leading_token() {
    assert_eq!(filter("  Audit:Claude   omission "), Some("omission"));
    assert_eq!(filter("audit:claude"), Some(""));
    assert_eq!(filter("audit:claudette"), None);
    assert_eq!(filter("about audit:claude"), None);
}
