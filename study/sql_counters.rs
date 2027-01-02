//! Run after timed work, using the same rusqlite artifact as the profiled engine.
use rusqlite::{types::Value, Connection, OpenFlags, StatementStatus};
use std::io::{self, BufRead};

fn main() -> rusqlite::Result<()> {
    assert_eq!(
        std::fs::read_to_string(".synthetic").unwrap(),
        "findhound-study"
    );
    let open = |name| Connection::open_with_flags(name, OpenFlags::SQLITE_OPEN_READ_ONLY);
    let catalog = open("findhound.sqlite")?;
    let traces = open("traces.sqlite")?;
    let first = |sql| catalog.query_row(sql, [], |r| r.get::<_, Value>(0));
    let quarter = first("SELECT max(id)/4 FROM records")?;
    let example = first("SELECT identity FROM records WHERE id=1")?;
    // The update trigger can consume two sequence numbers per identity.
    let last = first("SELECT n FROM changed ORDER BY n DESC LIMIT 1 OFFSET 3")?;
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (label, sql) = line.split_once('\t').unwrap();
        let db = if label.starts_with("trace_") {
            &traces
        } else {
            &catalog
        };
        let args = match label {
            "winner" => vec![example.clone()],
            "hydrate" => vec![Value::Integer(1)],
            "changes" => vec![last.clone()],
            "refresh" => vec![Value::Text("local:Claude Code".into())],
            "build_worker" => vec![Value::Integer(1), quarter.clone()],
            "trace_fts" => vec![Value::Text("traceneedle".into())],
            _ => vec![],
        };
        let mut plan = db.prepare(&format!("EXPLAIN QUERY PLAN {sql}"))?;
        let mut rows = plan.query(rusqlite::params_from_iter(&args))?;
        let mut details = vec![];
        while let Some(r) = rows.next()? {
            details.push(r.get::<_, String>(3)?);
        }
        let mut stmt = db.prepare(sql)?;
        assert!(stmt.readonly());
        let mut count = 0;
        {
            let mut rows = stmt.query(rusqlite::params_from_iter(&args))?;
            while rows.next()?.is_some() {
                count += 1;
            }
        }
        if label == "changes" {
            assert_eq!(count, 3);
        }
        println!(
            "{}\t{label}\t{count}\t{}\t{}\t{}\t{}",
            rusqlite::version(),
            stmt.get_status(StatementStatus::FullscanStep),
            stmt.get_status(StatementStatus::Sort),
            stmt.get_status(StatementStatus::VmStep),
            details.join(" | ")
        );
    }
    Ok(())
}
