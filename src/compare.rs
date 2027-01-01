//! `finder same [COUNT]` runs the same searches with all records in memory and with the
//! saved index, and prints counts and times only. No search or title is shown.
use super::{
    saved,
    store::{self, Catalog},
    words, Index,
};
use std::{
    env, io,
    sync::Arc,
    time::{Duration, Instant},
};

/// Searches made from random records, often cut as if someone is still typing.
fn queries(index: &Index, count: usize) -> Vec<String> {
    let seed = env::var("FINDHOUND_SEED").ok().and_then(|v| v.parse().ok());
    let mut x = 88172645463325252u64 ^ seed.unwrap_or(0u64).wrapping_mul(0x9e3779b97f4a7c15);
    let mut pick = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n.max(1) as u64) as usize
    };
    let mut out: Vec<String> = [
        "",
        "r",
        "e",
        "the",
        "search my",
        "my the",
        "!!!",
        "status:active",
        "source:files",
        "-source:files a",
        "mailbox",
        "po box",
        "日本",
        "é",
        "a a",
        "i\u{307}",
        "ΟΔΟΣ",
        "device:this",
        "-device:this",
        "device:this the",
        "claude claude claude code",
    ]
    .map(String::from)
    .into();
    while out.len() < count {
        let doc = &index.docs[pick(index.docs.len())];
        let body: String = doc.body.chars().take(3000).collect();
        let s = if pick(3) == 0 { &doc.title } else { &body };
        let all: Vec<&str> = s.split_whitespace().collect();
        if all.is_empty() {
            continue;
        }
        let (from, n) = (pick(all.len()), 1 + pick(6));
        let mut q = match pick(8) {
            0 => (0..n)
                .map(|_| all[pick(all.len())])
                .collect::<Vec<_>>()
                .join(" "),
            1 => words(s).nth(from).unwrap_or("a").to_owned(),
            2 => doc.title.clone(),
            _ => all[from..(from + n).min(all.len())].join(" "),
        };
        if pick(2) == 0 {
            q = q.chars().take(1 + pick(q.chars().count())).collect()
        }
        match pick(20) {
            0 => q.push_str(" -status:arch"),
            1 => q.push_str(" source:files"),
            2 => q.push_str(" device:this"),
            3 => q.push_str(" my"),
            4 => q = q.to_uppercase(),
            5 => {
                if let Some(name) = index.facets.get("project").and_then(|f| f.keys().next()) {
                    q.push_str(&format!(
                        " project:{}",
                        name.split(' ').next().unwrap_or("")
                    ))
                }
            }
            _ => {}
        }
        out.push(q);
    }
    out
}

pub fn run(index: &Arc<Index>, count: Option<usize>) -> io::Result<()> {
    let db = store::ready()?;
    let t = Instant::now();
    let saved = saved::Saved::open(&db).ok_or(io::Error::other("Run finder index first"))?;
    let opened = t.elapsed();
    // Read again which files are missing, as the window does right after it opens.
    let saved = saved.marked(&db).map_err(io::Error::other)?;
    println!("records {} changed {}", index.docs.len(), saved.changes);
    let t = Instant::now();
    println!("file intact {} in {:?}", saved.intact(), t.elapsed());
    println!(
        "counts agree {:?}",
        saved.agrees(&db).map_err(io::Error::other)?
    );
    let (old, new) = (
        Catalog::Loaded(index.clone()),
        Catalog::Saved(Arc::new(saved)),
    );
    let full = |c: &Catalog, q: &str| {
        let t = Instant::now();
        let hits = c.ranked(q, 80);
        let ranked = t.elapsed();
        let docs = c.docs(hits.iter().map(|hit| hit.2));
        let docs: Vec<_> = hits.iter().map(|h| (h.0, h.1)).zip(docs).collect();
        (docs, ranked, t.elapsed())
    };
    let (mut different, mut times) = (0, [vec![], vec![], vec![]]);
    let all = queries(index, count.unwrap_or(1000));
    for q in &all {
        let (a, before, _) = full(&old, q);
        let (b, ranked, whole) = full(&new, q);
        if a != b {
            different += 1;
            if env::var_os("FINDHOUND_SHOW").is_some() {
                let at = a.iter().zip(&b).position(|(a, b)| a != b);
                println!(
                    "{q:?} {} {} {:?}",
                    a.len(),
                    b.len(),
                    at.map(|i| (&a[i], &b[i]))
                );
            }
        }
        for (list, t) in times.iter_mut().zip([before, ranked, whole]) {
            list.push(t);
        }
    }
    println!("searches {} different {different}", all.len());
    let mut wrong = 0;
    for doc in index.docs.iter().step_by(index.docs.len() / 500 + 1) {
        let get = |k: &str| doc.meta[k].as_str().unwrap_or("");
        let (source, uid) = (get("source"), get("uid"));
        let find = |c: &Catalog| c.find(source, uid).map(|(_, doc)| doc);
        let any = |c: &Catalog| c.with_uid(&uid.to_uppercase(), |_| true);
        wrong += usize::from(find(&old) != find(&new) || any(&old) != any(&new));
    }
    println!("records found by ID, different {wrong}");
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    println!("open ms {:.2}", ms(opened));
    for (name, mut list) in ["in memory", "saved", "saved with rows"].iter().zip(times) {
        list.sort();
        let at = |p: usize| ms(list[(list.len() * p / 100).min(list.len() - 1)]);
        println!(
            "{name}: ms median {:.2} p99 {:.2} worst {:.2}",
            at(50),
            at(99),
            at(100)
        );
    }
    if different + wrong > 0 {
        return Err(io::Error::other("The saved index gives other results"));
    }
    Ok(())
}
