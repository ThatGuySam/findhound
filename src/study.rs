//! Private line protocol for the disposable engine study.
use super::{review, saved, store, traces};
use serde_json::json;
use std::{
    env,
    io::{self, BufRead, Write},
    sync::Arc,
    time::Instant,
};

pub fn run(mode: &str) -> io::Result<()> {
    let home = store::home();
    assert_eq!(env::var_os("HOME").unwrap(), home.as_os_str());
    assert_eq!(
        std::fs::read_to_string(home.join(".synthetic"))?,
        "findhound-study"
    );
    let start = Instant::now();
    let db = store::open().map_err(io::Error::other)?;
    let index = match mode {
        "build" => {
            assert!(saved::write(&db)?);
            return Ok(());
        }
        "saved" => store::Catalog::Saved(Arc::new(saved::Saved::open(&db).expect("saved index"))),
        "loaded" => store::Live::load(false)?.get(),
        _ => panic!("unknown study mode"),
    };
    println!("{}", start.elapsed().as_nanos());
    io::stdout().flush()?;
    let full = env::var("STUDY_RESPONSES").as_deref() == Ok("1");
    for line in io::stdin().lock().lines() {
        let q = line?;
        let start = Instant::now();
        let (mut rank, mut hydrate) = (0, 0);
        let docs = if let Some(filter) = review::filter(&q) {
            let mut docs = review::hits(filter)?;
            review::name(&mut docs, &index);
            docs
        } else {
            let hits = index.ranked(&q, 80);
            rank = start.elapsed().as_nanos();
            let docs = index.docs(hits.into_iter().map(|hit| hit.2));
            let docs = docs.into_iter().flatten().collect();
            hydrate = start.elapsed().as_nanos() - rank;
            traces::add(&q, docs, 80, traces::TYPING, |s, u| {
                index.find(s, u).map(|x| x.1)
            })
        };
        let elapsed = start.elapsed().as_nanos();
        if full {
            println!("{}", json!(docs));
            io::stdout().flush()?;
            continue;
        }
        let ids: Vec<_> = docs
            .iter()
            .map(|d| json!([d["source"], d["uid"], d["rule"]]))
            .collect();
        println!("{}", json!([rank, hydrate, elapsed, ids]));
        io::stdout().flush()?;
    }
    Ok(())
}
