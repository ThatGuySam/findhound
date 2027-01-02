// Release-only instrumentation. Use the same saved catalog and trace deadline as typing.
use super::*;
use std::sync::Arc;

#[cfg(feature = "engine-study")]
#[path = "trace_clock.rs"]
mod trace_clock;
#[cfg(feature = "engine-study")]
pub(crate) use trace_clock::{mark, Step};

#[test]
#[ignore]
fn engine_study() {
    let dir = store::home();
    assert_eq!(
        dir,
        std::path::PathBuf::from(env::var_os("HOME").unwrap()).join("benchmark")
    );
    assert!(dir.join("synthetic-only").is_file());
    let mode = env::var("MODE").unwrap();
    let mut out = File::create(dir.join(format!("{mode}.csv"))).unwrap();
    writeln!(out, "round,query,rank_ns,docs_ns,trace_ns,total_ns,ids").unwrap();
    let start = Instant::now();
    let db = store::open().unwrap();
    if mode == "build" {
        assert!(saved::write(&db).unwrap());
        println!("build_ns={}", start.elapsed().as_nanos());
        return;
    }
    let idx = saved::Saved::open(&db).unwrap();
    assert!(idx.intact());
    let index = store::Catalog::Saved(Arc::new(idx));
    println!("open_ns={}", start.elapsed().as_nanos());
    let mut responses = (env::var("STUDY_RESPONSES").as_deref() == Ok("1")).then(|| {
        io::BufWriter::new(File::create(dir.join(format!("{mode}.responses"))).unwrap())
    });
    let queries = fs::read_to_string(dir.join("queries")).unwrap();
    for round in 0..env::var("ROUNDS").unwrap().parse::<usize>().unwrap() {
        for q in queries.lines() {
            #[cfg(feature = "engine-study")]
            trace_clock::reset();
            let t = Instant::now();
            let (rank, docs, rows) = if let Some(f) = review::filter(q) {
                let mut rows = review::hits(f).unwrap();
                review::name(&mut rows, &index);
                (0, 0, rows)
            } else {
                let ranked = index.ranked(q, 80);
                let rank = t.elapsed().as_nanos();
                let hits = index
                    .docs(ranked.into_iter().map(|x| x.2))
                    .into_iter()
                    .flatten()
                    .collect();
                let docs = t.elapsed().as_nanos();
                #[cfg(feature = "engine-study")]
                mark(Step::Start);
                let rows = traces::add(q, hits, 80, traces::TYPING, |s, u| {
                    index.find(s, u).map(|x| x.1)
                });
                (rank, docs, rows)
            };
            let total = t.elapsed().as_nanos();
            #[cfg(feature = "engine-study")]
            trace_clock::report(&mode, round, q);
            if matches!(q, "calltanzanite" | "resultjasper") {
                assert_eq!(rows.len(), 1);
                let kind = if q == "calltanzanite" { "call" } else { "result" };
                assert_eq!(rows[0]["found"], format!("In a tool {kind}"));
            }
            if q == "hiddenopal" {
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0]["text"], "");
                assert!(!rows[0].to_string().contains("synthetic_private_marker"));
            }
            if q == "helperagate" {
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0]["found"], "In a helper agent's reply");
            }
            if round == 0 {
                if let Some(file) = responses.as_mut() {
                    serde_json::to_writer(&mut *file, &(q, &rows)).unwrap();
                    writeln!(file).unwrap();
                }
            }
            let ids = rows
                .iter()
                .map(|r| {
                    format!(
                        "{}:{}",
                        r["source"].as_str().unwrap(),
                        r["uid"].as_str().unwrap()
                    )
                })
                .collect::<Vec<_>>()
                .join("|");
            let trace = if docs == 0 { 0 } else { total - docs };
            writeln!(
                out,
                "{round},{q},{rank},{},{trace},{total},{ids}",
                docs - rank
            )
            .unwrap();
        }
    }
    if let Some(mut file) = responses {
        file.flush().unwrap();
    }
}
