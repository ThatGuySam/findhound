use serde_json::{json, Value};

const BASE: &str = "audit:claude";
const RULES: &[(&str, &str)] = &[
    ("omission", "Skipped work or missing assets"),
    ("disclaimer", "Added caveats or disclaimers"),
    ("withheld", "Work held back"),
    ("delegation", "Restrictions passed to another agent"),
    ("sourcing", "Licensing or sourcing restrictions"),
    ("prerequisite", "Extra approval or review steps"),
    ("softening", "Copy toned down"),
    ("substitution", "Placeholders or substitutes"),
];

const TRACES: &[&str] = &[
    "--scan",
    "--sessions",
    "--show",
    "--source",
    "--kind",
    "--tool",
    "--model",
    "--folder",
    "--since",
    "--until",
    "--follow-ups",
    "--limit",
    "--chars",
    "--json",
    "--help",
];

// Only complete a leading shortcut. Keep typed searches and completed filters intact.
pub fn suggestions(query: &str) -> Vec<Value> {
    let q = query.trim_start().to_ascii_lowercase();
    let mut rows = vec![];
    let mut add = |title: String, hint: &str| {
        let key = format!("complete:{title}");
        rows.push(
            json!({"key":key, "uid":key, "source":"Shortcut", "title":title,
            "host":format!("{hint} · Tab to complete"), "links":{"Show":title},
            "preview":[[title,false]]}),
        );
    };
    let prefix = if q.len() >= 2 && BASE.starts_with(&q) && q != BASE {
        add(BASE.into(), "All flagged Claude replies and edits");
        ""
    } else if let Some(rest) = q.strip_prefix("audit:claude ") {
        rest.trim_start()
    } else {
        return rows;
    };
    for &(rule, hint) in RULES {
        if rule.starts_with(prefix) && rule != prefix {
            add(format!("{BASE} {rule}"), hint);
        }
    }
    rows
}

fn candidates(before: &[String]) -> Vec<&'static str> {
    let rules = || RULES.iter().map(|r| r.0).collect();
    match before {
        [] => vec!["search", "audit", "traces", "completions", "help"],
        [cmd] if cmd == "search" => vec![BASE],
        [cmd, preset] if cmd == "search" && preset.eq_ignore_ascii_case(BASE) => rules(),
        [cmd] if cmd == "completions" => vec!["bash", "zsh"],
        [cmd] if cmd == "audit" => {
            let mut options: Vec<_> = rules();
            options.extend(["--scan", "--all", "--help"]);
            options
        }
        [cmd, ..] if cmd == "traces" => TRACES.to_vec(),
        _ => vec![],
    }
}

pub fn handle(args: &[String]) -> bool {
    match args.first().map(String::as_str) {
        Some("completions") => match args.get(1).map(String::as_str) {
            Some("bash") => print!("{}", include_str!("../completions/findhound.bash")),
            Some("zsh") => print!("{}", include_str!("../completions/_findhound")),
            _ => {
                eprintln!("Usage: findhound completions bash|zsh");
                std::process::exit(2);
            }
        },
        Some("complete") => {
            if let Some((word, before)) = args[1..].split_last() {
                let prefix = word.to_ascii_lowercase();
                for option in candidates(before) {
                    if option.starts_with(&prefix) {
                        println!("{option}");
                    }
                }
            }
        }
        _ => return false,
    }
    true
}

#[test]
fn shortcut_boundaries() {
    assert_eq!(suggestions("AUDIT").len(), 9);
    assert_eq!(suggestions("audit:cl")[0]["title"], BASE);
    assert_eq!(suggestions("audit:claude ").len(), RULES.len());
    assert_eq!(
        suggestions("audit:claude om")[0]["title"],
        "audit:claude omission"
    );
    for q in [
        "",
        "a",
        "audio",
        "about audit",
        "audit:claude",
        "audit:claude omission",
        "audit:claude other",
    ] {
        assert!(suggestions(q).is_empty(), "{q}");
    }
    assert_eq!(
        candidates(&["search".into(), BASE.into()]).len(),
        RULES.len()
    );
}
