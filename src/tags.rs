// Metadata filters such as status:settled, repo:planner and -project:"Old work".
use serde_json::Value;

pub(super) const KEYS: [&str; 5] = ["project", "repo", "section", "status", "label"];

#[derive(Debug, PartialEq)]
pub(super) struct Filter {
    key: &'static str,
    value: String,
    exclude: bool,
}

pub(super) fn values<'a>(doc: &'a Value, key: &str) -> Vec<&'a str> {
    match &doc["tags"][key] {
        Value::String(s) => vec![s],
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    }
}

// Not tags, but useful to filter by: source:sites and device:server.
const FIELDS: [(&str, &str); 2] = [("source", "source"), ("device", "host")];

impl Filter {
    /// device:this is this computer, whatever its name.
    pub(super) fn this_device(&self) -> bool {
        self.key == "device" && self.value == "this"
    }
    /// Leaves out everything copied from other computers.
    pub(super) fn stays_here(&self) -> bool {
        self.this_device() && !self.exclude
    }
    pub(super) fn excludes(&self) -> bool {
        self.exclude
    }
    /// Whether one lowercase value of a tag or field fits, before -exclusion.
    pub(super) fn matches(&self, key: &str, value: &str) -> bool {
        let start = matches!(key, "source" | "device" | "status");
        key == self.key
            && if start {
                value.starts_with(&self.value)
            } else {
                value.contains(&self.value)
            }
    }
    pub(super) fn accepts(&self, doc: &Value) -> bool {
        if let Some((_, field)) = FIELDS.iter().find(|(key, _)| *key == self.key) {
            if self.this_device() {
                return (doc["away"] != true) != self.exclude;
            }
            let value = doc[field].as_str().unwrap_or("").to_lowercase();
            return self.matches(self.key, &value) != self.exclude;
        }
        let found = values(doc, self.key)
            .iter()
            .any(|v| self.matches(self.key, &v.to_lowercase()));
        found != self.exclude
    }
}

// Returns the remaining words and the filters. An unfinished filter (status:) has no effect.
// Unknown prefixes and URLs stay in the text.
pub(super) fn parse(query: &str) -> (String, Vec<Filter>) {
    let mut text = vec![];
    let mut filters = vec![];
    let mut rest = query.trim_start();
    while !rest.is_empty() {
        let word = rest.split(char::is_whitespace).next().unwrap();
        let (exclude, bare) = match word.strip_prefix('-') {
            Some(w) => (true, w),
            None => (false, word),
        };
        let key = bare.split_once(':').and_then(|(k, _)| {
            KEYS.iter()
                .chain(FIELDS.iter().map(|(key, _)| key))
                .find(|x| x.eq_ignore_ascii_case(k))
        });
        let mut used = word.len();
        if let Some(&key) = key {
            let start = usize::from(exclude) + key.len() + 1;
            let mut value = &rest[start..used];
            if let Some(quoted) = rest[start..].strip_prefix('"') {
                let end = quoted.find('"').unwrap_or(quoted.len());
                value = &quoted[..end];
                used = (start + end + 2).min(rest.len());
            }
            let value = value.trim().to_lowercase();
            if !value.is_empty() {
                filters.push(Filter {
                    key,
                    value,
                    exclude,
                });
            }
        } else {
            text.push(word);
        }
        rest = rest[used..].trim_start();
    }
    (text.join(" "), filters)
}

// Short text for a result row. A repository repeats most project names, so show one of them.
pub(super) fn summary(doc: &Value) -> String {
    let repos: Vec<_> = values(doc, "repo")
        .into_iter()
        .map(|r| r.rsplit('/').next().unwrap_or(r))
        .collect();
    // Status comes first because a long line loses its end. Active is the ordinary
    // state, so naming it on each row adds nothing.
    let mut parts: Vec<String> = values(doc, "status")
        .into_iter()
        .filter(|s| *s != "active")
        .map(String::from)
        .collect();
    parts.extend(
        values(doc, "project")
            .into_iter()
            .filter(|p| !repos.iter().any(|r| r.eq_ignore_ascii_case(p)))
            .map(String::from),
    );
    parts.extend(repos.iter().take(2).map(|r| r.to_string()));
    if repos.len() > 2 {
        parts.push(format!("+{} repos", repos.len() - 2));
    }
    parts.extend(values(doc, "section").iter().map(|s| s.to_string()));
    parts.extend(values(doc, "label").iter().map(|s| format!("#{s}")));
    // Rows have one line for this in every client, beside up to four buttons.
    let parts: Vec<_> = parts.iter().map(|p| clip(p, 24)).collect();
    clip(&parts.join("  ·  "), 64)
}

fn clip(s: &str, limit: usize) -> String {
    if s.chars().count() <= limit {
        return s.to_owned();
    }
    let short: String = s.chars().take(limit - 1).collect();
    // Drop a separator left hanging before the ellipsis.
    short.trim_end_matches([' ', '·']).to_owned() + "…"
}

#[test]
fn filters_leave_ordinary_text() {
    let (text, filters) = parse("calendar status:settled https://x.org/a note: -repo:Old due");
    assert_eq!(text, "calendar https://x.org/a note: due");
    assert_eq!(filters.len(), 2);
    assert!(filters[1].exclude && filters[1].value == "old");
    assert_eq!(parse("status:"), (String::new(), vec![]));
    for q in [
        "project:\"Codename Heron\" café",
        "PROJECT:\"codename heron\"café",
    ] {
        let (text, filters) = parse(q);
        assert_eq!(text, "café");
        assert_eq!(filters[0].value, "codename heron");
    }
    assert_eq!(parse("project:\"open é").1[0].value, "open é");
}

#[test]
fn filters_match_metadata() {
    let doc = serde_json::json!({"tags":{"project":"Findhound","repo":["Demo/planner","Demo/journal"],"status":["settled","pinned"]}});
    let ok = |q: &str| parse(q).1.iter().all(|f| f.accepts(&doc));
    assert!(ok("repo:journal status:pinned status:settled"));
    assert!(ok("-status:archived"));
    assert!(!ok("-status:settled"));
    assert!(!ok("section:anything"));
    assert_eq!(
        summary(&doc),
        "settled  ·  pinned  ·  Findhound  ·  planner  ·  journal"
    );
    let same =
        serde_json::json!({"tags":{"project":"journal","repo":"Demo/journal","status":"active"}});
    assert_eq!(summary(&same), "journal");
    let long = serde_json::json!({"tags":{"project":"é".repeat(80),"status":"settled"}});
    assert_eq!(summary(&long), format!("settled  ·  {}…", "é".repeat(23)));
    assert!(!parse("status:settled").1[0].accepts(&serde_json::json!({})));
    let (here, away) = (
        serde_json::json!({"host":"desk"}),
        serde_json::json!({"host":"thistle","away":true}),
    );
    let this = &parse("device:this").1[0];
    assert!(this.stays_here() && this.accepts(&here) && !this.accepts(&away));
    let other = &parse("-device:this").1[0];
    assert!(!other.stays_here() && !other.accepts(&here) && other.accepts(&away));
}
