//! The saved search index: one file in the layout that searches use, opened with mmap.
//! Fast::ranked must return what Index::ranked returns. `finder same` compares the two.
use super::{age_days, exact_word, missing, store, tags, words, Value, PLACES};
use rusqlite::{Connection, OpenFlags};
use serde_json::json;
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    hash::{BuildHasherDefault, Hasher},
    io::{self, Write},
    os::unix::fs::FileExt,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
    sync::Mutex,
};

/// A quick hash whose values stay the same between runs, because some are saved.
#[derive(Default, Clone, Copy)]
pub struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 29)
    }
    fn write(&mut self, bytes: &[u8]) {
        let mut add = |x: u64| {
            self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x517cc1b727220a95);
        };
        let mut chunks = bytes.chunks_exact(8);
        for x in &mut chunks {
            add(u64::from_le_bytes(x.try_into().unwrap()))
        }
        let rest = chunks.remainder();
        let mut last = [0u8; 8];
        last[..rest.len()].copy_from_slice(rest);
        add(u64::from_le_bytes(last) ^ ((rest.len() as u64) << 56));
    }
    fn write_u8(&mut self, _: u8) {}
}
type Map<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;
pub fn hash(bytes: &[u8]) -> u64 {
    let mut h = Fx::default();
    h.write(bytes);
    h.finish()
}

/// A checksum that can be fed piece by piece. Pieces end on 8 bytes, except the last.
struct Sum(u64);
impl Sum {
    fn add(&mut self, piece: &[u8]) {
        for x in piece.chunks(8) {
            let mut word = [0u8; 8];
            word[..x.len()].copy_from_slice(x);
            // Each step can be undone, so one changed word always changes the end.
            self.0 = (self.0.rotate_left(5) ^ u64::from_le_bytes(word)).wrapping_mul(FACTOR);
        }
    }
}
const FACTOR: u64 = 0x517cc1b727220a95;

const MAGIC: u64 = 0x3258444e494c4352;
const T1: u8 = 1;
const T2: u8 = 2;
const B1: u8 = 4;
const B2: u8 = 8;
/// Points one term adds to one record: title first, then body, plus 42 per matched word and 12 if whole.
const POINTS: [u8; 16] = {
    let mut a = [0; 16];
    let mut i = 0;
    while i < 16 {
        let f = i as u8;
        a[i] = if f & T2 > 0 {
            80
        } else if f & T1 > 0 {
            60
        } else if f & B2 > 0 {
            74
        } else if f & B1 > 0 {
            54
        } else {
            0
        };
        i += 1
    }
    a
};

/// Lowercase like str::to_lowercase, but ASCII runs stay fast after a non-ASCII letter.
fn lower_into(s: &str, out: &mut String) {
    if s.contains('Σ') {
        out.push_str(&s.to_lowercase());
        return;
    }
    let mut rest = s;
    while !rest.is_empty() {
        let n = rest.bytes().position(|b| b >= 128).unwrap_or(rest.len());
        let at = out.len();
        out.push_str(&rest[..n]);
        out[at..].make_ascii_lowercase();
        rest = &rest[n..];
        let m = rest.bytes().position(|b| b < 128).unwrap_or(rest.len());
        out.extend(rest[..m].chars().flat_map(char::to_lowercase));
        rest = &rest[m..];
    }
}
/// Same tokens as words(), with a byte loop for ASCII.
fn each_word<'a>(s: &'a str, mut f: impl FnMut(&'a [u8])) {
    const W: [bool; 256] = {
        let mut t = [false; 256];
        let mut i = 0;
        while i < 128 {
            t[i] = (i as u8).is_ascii_alphanumeric();
            i += 1
        }
        t
    };
    let b = s.as_bytes();
    let (mut i, mut start) = (0, usize::MAX);
    while i < b.len() {
        let (w, n) = if b[i] < 128 {
            (W[b[i] as usize], 1)
        } else {
            let c = s[i..].chars().next().unwrap();
            (c.is_alphanumeric(), c.len_utf8())
        };
        if w {
            if start == usize::MAX {
                start = i
            }
        } else if start != usize::MAX {
            f(&b[start..i]);
            start = usize::MAX
        }
        i += n;
    }
    if start != usize::MAX {
        f(&b[start..])
    }
}

#[derive(Default)]
struct Part {
    vocab: Map<Box<[u8]>, u32>,
    last: Vec<(u32, u32)>,  // word -> last record, position of its entry
    lists: Vec<(u32, u32)>, // word, record<<2|title|body<<1
    titles: String,
    tend: Vec<u32>,
    bodies: String,
    bend: Vec<u32>,
    updated: Vec<i64>,
    kind: Vec<u8>,
    ids: Vec<i64>,
    uids: Vec<u64>,
    why: Vec<u8>,
    facets: BTreeMap<(u8, String), Vec<u32>>,
}
impl Part {
    fn tokens(&mut self, i: u32, from: usize, title: bool) {
        let s = std::mem::take(if title {
            &mut self.titles
        } else {
            &mut self.bodies
        });
        let bit = if title { 1 } else { 2 };
        each_word(&s[from..], |w| {
            let id = match self.vocab.get(w) {
                Some(&x) => x,
                None => {
                    let x = self.last.len() as u32;
                    self.vocab.insert(w.into(), x);
                    self.last.push((u32::MAX, 0));
                    x
                }
            };
            let l = &mut self.last[id as usize];
            if l.0 == i {
                self.lists[l.1 as usize].1 |= bit
            } else {
                *l = (i, self.lists.len() as u32);
                self.lists.push((id, i << 2 | bit))
            }
        });
        *(if title {
            &mut self.titles
        } else {
            &mut self.bodies
        }) = s;
    }
}
fn pod<T>(v: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}

/// Where records of one snapshot begin. They are in the order of store::read.
#[derive(Clone, PartialEq, Debug)]
pub struct Group {
    pub start: usize,
    pub away: bool,
    pub rank: i64,
    pub snapshot: String,
}

fn bad(why: &str) -> io::Error {
    io::Error::other(why.to_owned())
}
/// Open the store for reading. The transaction keeps what it sees from changing.
fn view(store: &Path) -> rusqlite::Result<(Connection, i64)> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(store, flags)?;
    db.busy_timeout(std::time::Duration::from_secs(30))?;
    db.pragma_update(None, "query_only", true)?;
    db.execute_batch("BEGIN")?;
    let version = store::generation(&db)?;
    Ok((db, version))
}

type Built = (Part, Vec<(Box<[u8]>, u32)>, Vec<u32>, Vec<u32>);

/// Write the index of a store. `stamp` is kept in the file, with the version of the
/// store and the number of its last change.
pub fn build(
    store: &Path,
    out: &File,
    threads: usize,
    aliases: &[(String, String)],
    seen: &missing::Seen,
    mut stamp: Value,
) -> io::Result<()> {
    let sql = io::Error::other;
    // Each thread reads through its own connection. All must see the same moment.
    let mut views = vec![];
    for _ in 0..threads {
        views.push(view(store).map_err(sql)?);
    }
    let version = views[0].1;
    if views.iter().any(|v| v.1 != version) {
        return Err(bad("The store changed while it was read"));
    }
    let db = &views[0].0;
    stamp["generation"] = json!(version);
    stamp["changed"] = json!(store::last_change(db).map_err(sql)?);
    let lost = store::lost(db);
    let mut order: Vec<i64> = vec![];
    let mut groups: Vec<Group> = vec![];
    let list = || -> rusqlite::Result<()> {
        let mut all = db.prepare(&format!(
            "SELECT id,{0},rank,snapshot FROM catalog ORDER BY {0},rank,snapshot,id",
            store::away("snapshot")
        ))?;
        let mut rows = all.query([])?;
        while let Some(r) = rows.next()? {
            let (away, rank) = (r.get(1)?, r.get(2)?);
            let snapshot = r.get_ref(3)?.as_str()?;
            let same = |g: &Group| g.away == away && g.rank == rank && g.snapshot == snapshot;
            if !groups.last().is_some_and(same) {
                groups.push(Group {
                    start: order.len(),
                    away,
                    rank,
                    snapshot: snapshot.into(),
                });
            }
            order.push(r.get(0)?);
        }
        Ok(())
    };
    {
        let mut list = list;
        list().map_err(sql)?;
    }
    let identity: HashMap<i64, u64> = {
        let mut all = db.prepare("SELECT id,identity FROM records").map_err(sql)?;
        let rows = all.query_map([], |r| {
            Ok((r.get(0)?, hash(r.get_ref(1)?.as_str()?.as_bytes())))
        });
        rows.and_then(Iterator::collect).map_err(sql)?
    };
    let n = order.len();
    let place: HashMap<i64, u32> = order
        .iter()
        .enumerate()
        .map(|(i, id)| (*id, i as u32))
        .collect();
    // Records are contiguous by position. A worker takes one range of positions.
    let done: Vec<Built> = std::thread::scope(|s| {
        let work: Vec<_> = views
            .into_iter()
            .enumerate()
            .map(|(w, (db, _))| {
                let (order, place, lost) = (&order, &place, &lost);
                let range = w * n / threads..(w + 1) * n / threads;
                s.spawn(move || read(&db, order, place, range, aliases, seen, lost))
            })
            .collect();
        work.into_iter()
            .map(|w| {
                w.join()
                    .map_err(|_| bad("Could not read the store"))?
                    .map_err(sql)
            })
            .collect::<io::Result<_>>()
    })?;
    let long = |g: &dyn Fn(&Part) -> usize| {
        done.iter().map(|d| g(&d.0)).sum::<usize>() > u32::MAX as usize
    };
    if long(&|p| p.titles.len())
        || long(&|p| p.bodies.len())
        || n > 1 << 30
        || done.iter().map(|d| d.3.len()).sum::<usize>() > u32::MAX as usize
    {
        return Err(bad("Too much text for the saved index"));
    }
    // Merge the sorted vocabularies.
    let mut heads = vec![0usize; done.len()];
    let (mut text, mut wend, mut entries, mut eend) =
        (Vec::<u8>::new(), vec![0u32], Vec::<u32>::new(), vec![0u32]);
    entries.reserve(done.iter().map(|d| d.3.len()).sum());
    loop {
        let Some(w) = done
            .iter()
            .zip(&heads)
            .filter_map(|(d, h)| d.1.get(*h))
            .map(|x| &x.0)
            .min()
        else {
            break;
        };
        text.extend_from_slice(w);
        for (d, h) in done.iter().zip(&mut heads) {
            if let Some((x, id)) = d.1.get(*h) {
                if x == w {
                    entries.extend_from_slice(
                        &d.3[d.2[*id as usize] as usize..d.2[*id as usize + 1] as usize],
                    );
                    *h += 1
                }
            }
        }
        wend.push(text.len() as u32);
        eend.push(entries.len() as u32);
    }
    // A ready answer for every word beginning found in many records.
    let limit = (n / 6).max(64);
    let word = |i: usize| &text[wend[i] as usize..wend[i + 1] as usize];
    let vocab = wend.len() - 1;
    let mut heavy: Vec<(Vec<u8>, usize, usize)> = vec![];
    let mut stack = vec![(Vec::<u8>::new(), 0usize, vocab)];
    while let Some((p, a, b)) = stack.pop() {
        if !p.is_empty() && std::str::from_utf8(&p).is_ok() {
            heavy.push((p.clone(), a, b))
        }
        let mut i = a;
        if i < b && word(i).len() == p.len() {
            i += 1
        }
        while i < b {
            let c = word(i)[p.len()];
            let e = i
                + (i..b)
                    .collect::<Vec<_>>()
                    .partition_point(|&j| word(j)[p.len()] <= c);
            if (eend[e] - eend[i]) as usize > limit {
                let mut q = p.clone();
                q.push(c);
                stack.push((q, i, e))
            }
            i = e;
        }
    }
    heavy.sort_unstable();
    let rowlen = n.next_multiple_of(64).max(64);
    let mut rows = vec![0u8; heavy.len() * rowlen];
    let next = AtomicUsize::new(0);
    let slots: Vec<_> = rows.chunks_mut(rowlen).map(Mutex::new).collect();
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                let Some((p, a, b)) = heavy.get(k) else { break };
                let mut row = slots[k].lock().unwrap();
                fill(&mut row, p.len() == word(*a).len(), &entries, &eend, *a, *b);
                for x in row.iter_mut() {
                    *x = POINTS[*x as usize]
                }
            });
        }
    });
    drop(slots);
    let (mut hp, mut hend) = (Vec::<u8>::new(), vec![0u32]);
    for (p, _, _) in &heavy {
        hp.extend_from_slice(p);
        hend.push(hp.len() as u32)
    }
    // Fixed columns.
    let cat = |g: &dyn Fn(&Part) -> &str| {
        let mut o = String::new();
        for d in &done {
            o.push_str(g(&d.0))
        }
        o
    };
    let ends = |g: &dyn Fn(&Part) -> &Vec<u32>| {
        let mut o = vec![0u32];
        let mut base = 0;
        for d in &done {
            o.extend(g(&d.0).iter().map(|x| x + base));
            base = *o.last().unwrap()
        }
        o
    };
    let (titles, tend, bodies, bend) = (
        cat(&|p| &p.titles),
        ends(&|p| &p.tend),
        cat(&|p| &p.bodies),
        ends(&|p| &p.bend),
    );
    let updated: Vec<i64> = done
        .iter()
        .flat_map(|d| d.0.updated.iter().copied())
        .collect();
    let ids: Vec<i64> = done.iter().flat_map(|d| d.0.ids.iter().copied()).collect();
    if ids != order {
        return Err(bad("The records came in another order"));
    }
    let kind: Vec<u8> = done.iter().flat_map(|d| d.0.kind.iter().copied()).collect();
    let fixed: Vec<u8> = (0..n)
        .map(|i| {
            if kind[i] & 1 > 0 {
                12 + 6usize.saturating_sub((bend[i + 1] - bend[i]) as usize / 200) as u8
            } else {
                0
            }
        })
        .collect();
    let mut recent: Vec<u32> = (0..n as u32).collect();
    recent.sort_unstable_by_key(|&i| std::cmp::Reverse((updated[i as usize], i)));
    let mut turn: Vec<u32> = (0..n as u32).collect();
    turn.sort_by_key(|&i| secs(updated[i as usize]).rem_euclid(86400));
    let mut all: BTreeMap<(u8, String), Vec<u32>> = BTreeMap::new();
    for d in &done {
        for (k, v) in &d.0.facets {
            all.entry(k.clone()).or_default().extend(v)
        }
    }
    let (mut fname, mut fend, mut fkey, mut flist, mut flend) = (
        String::new(),
        vec![0u32],
        vec![],
        Vec::<u32>::new(),
        vec![0u32],
    );
    for ((k, v), l) in &all {
        fname.push_str(v);
        fend.push(fname.len() as u32);
        fkey.push(*k);
        flist.extend(l);
        flend.push(flist.len() as u32)
    }

    let who: Vec<u64> = order
        .iter()
        .map(|id| identity.get(id).copied().unwrap_or(0))
        .collect();
    let uid: Vec<u64> = done.iter().flat_map(|d| d.0.uids.iter().copied()).collect();
    let by = |hashes: &[u64]| {
        let mut o: Vec<u32> = (0..n as u32).collect();
        o.sort_unstable_by_key(|&i| (hashes[i as usize], i));
        o
    };
    let (by_who, by_uid) = (by(&who), by(&uid));
    let why: Vec<u8> = done.iter().flat_map(|d| d.0.why.iter().copied()).collect();
    stamp["groups"] = groups
        .iter()
        .map(|g| json!([g.start, g.away, g.rank, g.snapshot]))
        .collect();
    let stamp = stamp.to_string();
    let count = [n as u64];
    let sections: [&[u8]; SECTIONS] = [
        pod(&count),
        &text,
        pod(&wend),
        pod(&entries),
        pod(&eend),
        &hp,
        pod(&hend),
        &rows,
        titles.as_bytes(),
        pod(&tend),
        bodies.as_bytes(),
        pod(&bend),
        pod(&updated),
        &kind,
        &fixed,
        pod(&recent),
        pod(&turn),
        fname.as_bytes(),
        pod(&fend),
        &fkey,
        pod(&flist),
        pod(&flend),
        pod(&ids),
        stamp.as_bytes(),
        pod(&who),
        pod(&by_who),
        pod(&uid),
        pod(&by_uid),
        &why,
    ];
    let mut at = 4096u64;
    let mut head = vec![MAGIC, 0];
    for s in &sections {
        head.push(at);
        head.push(s.len() as u64);
        at = (at + s.len() as u64).next_multiple_of(4096)
    }
    // The whole length, so that a cut file is noticed.
    head[1] = at;
    let mut sum = Sum(0);
    sum.add(pod(&head));
    for s in &sections {
        sum.add(s);
    }
    head.push(sum.0);
    let mut f = io::BufWriter::with_capacity(1 << 20, out);
    let zero = [0u8; 4096];
    f.write_all(pod(&head))?;
    let mut pos = head.len() as u64 * 8;
    for s in &sections {
        f.write_all(&zero[..(pos.next_multiple_of(4096) - pos) as usize])?;
        f.write_all(s)?;
        pos = pos.next_multiple_of(4096) + s.len() as u64;
    }
    f.write_all(&zero[..(at - pos) as usize])?;
    f.flush()
}
const SECTIONS: usize = 29;

/// Index the records at some positions.
fn read(
    db: &Connection,
    order: &[i64],
    place: &HashMap<i64, u32>,
    range: std::ops::Range<usize>,
    aliases: &[(String, String)],
    seen: &missing::Seen,
    lost: &HashMap<i64, i64>,
) -> rusqlite::Result<Built> {
    let mut p = Part::default();
    let mut found: Vec<u32> = vec![];
    let ids = &order[range.clone()];
    let (lo, hi) = (
        ids.iter().min().copied().unwrap_or(0),
        ids.iter().max().copied().unwrap_or(-1),
    );
    let mut q = db.prepare(&format!("SELECT id,host,source,uid,title,updated,tags,text,snapshot,links FROM catalog WHERE id BETWEEN ? AND ? ORDER BY {},rank,snapshot,id", store::away("snapshot")))?;
    let mut rows = q.query([lo, hi])?;
    while let Some(r) = rows.next()? {
        let id: i64 = r.get(0)?;
        let Some(&i) = place.get(&id) else { continue };
        if !range.contains(&(i as usize)) {
            continue;
        }
        let s = |c: usize| -> rusqlite::Result<&str> { Ok(r.get_ref(c)?.as_str()?) };
        let (source, uid, heading, raw, text) = (s(2)?, s(3)?, s(4)?, s(6)?, s(7)?);
        let from = store::other_computer(s(8)?);
        let host = match from {
            Some(name) => name,
            None => s(1)?,
        };
        found.push(i);
        let updated: i64 = r.get(5)?;
        let cut = source != "Files" && heading.chars().count() == 180 && text.starts_with(heading);
        let (tf, bf) = (p.titles.len(), p.bodies.len());
        if cut {
            let h: String = text.chars().take(320).collect();
            lower_into(&h, &mut p.titles)
        } else {
            lower_into(heading, &mut p.titles)
        }
        for part in [source, " ", uid, " ", host, " ", text] {
            lower_into(part, &mut p.bodies)
        }
        let has = |x: &str| exact_word(&p.bodies[bf..], x) || exact_word(&p.titles[tf..], x);
        // One scan for the letters every variant shares, before the five phrase checks.
        let boxy = |t: &str| memchr::memmem::find(t.as_bytes(), b"box").is_some();
        let post = (boxy(&p.bodies[bf..]) || boxy(&p.titles[tf..]))
            && [
                "po box",
                "p.o. box",
                "post office box",
                "mail box",
                "mailbox",
            ]
            .iter()
            .any(|x| has(x));
        let spoken: Vec<_> = aliases
            .iter()
            .filter(|(h, _)| has(h))
            .map(|(_, m)| m.clone())
            .collect();
        if post {
            p.bodies.push_str(" mailbox po box")
        }
        for m in spoken {
            p.bodies.push(' ');
            p.bodies.push_str(&m)
        }
        let mut facet = |k: u8, v: String| {
            let l = p.facets.entry((k, v)).or_default();
            if l.last() != Some(&i) {
                l.push(i)
            }
        };
        facet(5, source.to_lowercase());
        facet(6, host.to_lowercase());
        if raw != "{}" {
            let m = serde_json::json!({ "tags": serde_json::from_str::<Value>(raw).unwrap_or_default() });
            for (k, key) in tags::KEYS.iter().enumerate() {
                for v in tags::values(&m, key) {
                    let v = v.to_lowercase();
                    if *key != "status" && source != "Sites" {
                        p.bodies.push(' ');
                        p.bodies.push_str(&v)
                    }
                    facet(k as u8, v);
                }
            }
        }
        p.tokens(i, tf, true);
        p.tokens(i, bf, false);
        p.tend.push(p.titles.len() as u32);
        p.bend.push(p.bodies.len() as u32);
        p.updated.push(updated);
        p.ids.push(id);
        let pl = PLACES.contains(&source);
        p.kind.push((source != "Files") as u8 | (pl as u8) << 1);
        p.uids.push(hash(uid.to_ascii_lowercase().as_bytes()));
        let gone = lost.get(&id).copied().unwrap_or(0);
        p.why.push(if missing::possible(source) || gone > 0 {
                        let links: Value = serde_json::from_str(s(9)?).unwrap_or_default();
                        seen.why(&json!({"source": source, "uid": uid, "links": links, "away": from.is_some(), "lost": gone}))
                    } else { 0 });
    }
    debug_assert!(found.is_sorted());
    if found.len() != range.len() {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    // Word lists grouped by word, still in record order.
    let mut at = vec![0u32; p.last.len() + 1];
    for (w, _) in &p.lists {
        at[*w as usize + 1] += 1
    }
    for i in 1..at.len() {
        at[i] += at[i - 1]
    }
    let mut sorted = vec![0u32; p.lists.len()];
    let mut next = at.clone();
    for (w, e) in &p.lists {
        let x = &mut next[*w as usize];
        sorted[*x as usize] = *e;
        *x += 1
    }
    p.lists = vec![];
    let mut names: Vec<(Box<[u8]>, u32)> = std::mem::take(&mut p.vocab).into_iter().collect();
    names.sort_unstable();
    Ok((p, names, at, sorted))
}
fn secs(u: i64) -> i64 {
    if u > 100000000000 {
        u / 1000
    } else {
        u
    }
}
fn recency(u: i64) -> u8 {
    let a = age_days(u);
    if a > 400 {
        0
    } else {
        (32.0 * (-(a as f64) / 60.0).exp2()).round() as u8
    }
}
/// Mark which records hold words a..b. whole: word a is the term itself.
fn fill(row: &mut [u8], whole: bool, entries: &[u32], eend: &[u32], a: usize, b: usize) {
    let mut a = a;
    if whole {
        for &e in &entries[eend[a] as usize..eend[a + 1] as usize] {
            row[(e >> 2) as usize] |= ((e & 1) as u8 * (T1 | T2)) | ((e >> 1 & 1) as u8 * (B1 | B2))
        }
        a += 1
    }
    for &e in &entries[eend[a] as usize..eend[b] as usize] {
        row[(e >> 2) as usize] |= ((e & 1) as u8 * T1) | ((e >> 1 & 1) as u8 * B1)
    }
}

/// The open file. It never changes, so searches from several threads can share it.
pub struct Fast {
    file: File,
    map: memmap2::Mmap,
    at: Vec<(usize, usize)>,
    pub n: usize,
    pub stamp: Value,
    pub groups: Vec<Group>,
    /// Position of the first record of another computer.
    pub first_away: usize,
}
/// Working memory that one search leaves for the next.
#[derive(Default)]
pub struct Scratch {
    stat: Vec<u8>,
    clock: i64,
    cursor: usize,
    score: Vec<u16>,
    hit: Vec<u8>,
    flags: Vec<u8>,
}
/// What has changed since the file was written.
pub struct Now<'a> {
    /// 1 for each record that still counts, 0 for one that was changed or deleted.
    pub alive: Option<&'a [u8]>,
    /// Why a record can't be opened. See missing::apply.
    pub why: &'a [u8],
}
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
impl Fast {
    pub fn open(path: &Path) -> io::Result<Self> {
        // Safe as long as nothing writes to the file. A new one takes its name instead.
        let file = File::open(path)?;
        let map = unsafe { memmap2::Mmap::map(&file)? };
        let word = |i: usize| u64::from_le_bytes(map[i * 8..i * 8 + 8].try_into().unwrap());
        if map.len() < 4096 || word(0) != MAGIC || word(1) != map.len() as u64 {
            return Err(bad("Not a saved index"));
        }
        let at: Vec<_> = (0..SECTIONS)
            .map(|k| (word(2 + 2 * k) as usize, word(3 + 2 * k) as usize))
            .collect();
        if at
            .iter()
            .any(|(a, l)| a % 4096 != 0 || a.checked_add(*l).is_none_or(|end| end > map.len()))
            || at[0].1 != 8
        {
            return Err(bad("Not a saved index"));
        }
        let n = word(at[0].0 / 8) as usize;
        let mut fast = Self {
            file,
            map,
            at,
            n,
            stamp: Value::Null,
            groups: vec![],
            first_away: n,
        };
        // Every column has one value for each record, or one more for ends.
        let columns = [
            (9, 4, 1),
            (11, 4, 1),
            (12, 8, 0),
            (13, 1, 0),
            (14, 1, 0),
            (15, 4, 0),
            (16, 4, 0),
            (22, 8, 0),
            (24, 8, 0),
            (25, 4, 0),
            (26, 8, 0),
            (27, 4, 0),
            (28, 1, 0),
        ];
        if n > 1 << 30
            || columns
                .iter()
                .any(|(k, size, more)| fast.at[*k].1 != (n + more) * size)
        {
            return Err(bad("Not a saved index"));
        }
        fast.stamp = serde_json::from_slice(fast.raw(23)).map_err(io::Error::other)?;
        for g in fast.stamp["groups"].as_array().into_iter().flatten() {
            let (Some(start), Some(away), Some(rank), Some(snapshot)) =
                (g[0].as_u64(), g[1].as_bool(), g[2].as_i64(), g[3].as_str())
            else {
                return Err(bad("Not a saved index"));
            };
            fast.groups.push(Group {
                start: start as usize,
                away,
                rank,
                snapshot: snapshot.into(),
            });
        }
        fast.first_away = fast.groups.iter().find(|g| g.away).map_or(n, |g| g.start);
        Ok(fast)
    }
    /// Whether the contents are what was written. This reads the whole file, so it runs
    /// after the first searches. It reads apart from the map, which would keep it all in
    /// memory.
    pub fn intact(&self) -> io::Result<bool> {
        const HEAD: usize = 16 + 16 * SECTIONS;
        let mut buffer = vec![0u8; 1 << 20];
        self.file.read_exact_at(&mut buffer[..HEAD + 8], 0)?;
        let mut sum = Sum(0);
        sum.add(&buffer[..HEAD]);
        let wanted = u64::from_le_bytes(buffer[HEAD..HEAD + 8].try_into().unwrap());
        for (from, len) in &self.at {
            let mut done = 0;
            while done < *len {
                let piece = (len - done).min(buffer.len());
                self.file
                    .read_exact_at(&mut buffer[..piece], (from + done) as u64)?;
                sum.add(&buffer[..piece]);
                done += piece;
            }
        }
        Ok(sum.0 == wanted)
    }
    /// Row IDs in the store, by position.
    pub fn ids(&self) -> &[i64] {
        self.col(22)
    }
    pub fn updated(&self) -> &[i64] {
        self.col(12)
    }
    pub fn why(&self) -> &[u8] {
        self.raw(28)
    }
    /// Hash of the identity of each record. See identity in store.py.
    pub fn who(&self) -> &[u64] {
        self.col(24)
    }
    fn among<'a>(
        &'a self,
        hashes: &'a [u64],
        order: &'a [u32],
        wanted: u64,
    ) -> impl Iterator<Item = usize> + 'a {
        let from = order.partition_point(|&i| hashes[i as usize] < wanted);
        order[from..]
            .iter()
            .map(|&i| i as usize)
            .take_while(move |&i| hashes[i] == wanted)
    }
    /// Positions of the records with an identity.
    pub fn of(&self, identity: &str) -> impl Iterator<Item = usize> + '_ {
        self.among(self.who(), self.col(25), hash(identity.as_bytes()))
    }
    /// Positions of the records whose ID may be this one in any letter case, in order.
    pub fn with_uid(&self, uid: &str) -> impl Iterator<Item = usize> + '_ {
        self.among(
            self.col(26),
            self.col(27),
            hash(uid.to_ascii_lowercase().as_bytes()),
        )
    }
    fn raw(&self, k: usize) -> &[u8] {
        let (a, l) = self.at[k];
        &self.map[a..a + l]
    }
    /// T is a number type, and open() checked that sections start on a page.
    fn col<T: Copy>(&self, k: usize) -> &[T] {
        let r = self.raw(k);
        unsafe { std::slice::from_raw_parts(r.as_ptr().cast(), r.len() / std::mem::size_of::<T>()) }
    }
    fn text(&self, k: usize, i: usize) -> &str {
        let e: &[u32] = self.col(k + 1);
        std::str::from_utf8(&self.raw(k)[e[i] as usize..e[i + 1] as usize]).unwrap_or("")
    }
    /// Ages move by one day at a different second for each record. Only touch those that moved.
    fn tick(&self, x: &mut Scratch) {
        let (updated, fixed, kind, turn): (&[i64], &[u8], &[u8], &[u32]) =
            (self.col(12), self.raw(14), self.raw(13), self.col(16));
        let t = now();
        let value = |i: usize| {
            fixed[i]
                + if kind[i] & 1 > 0 {
                    recency(updated[i])
                } else {
                    0
                }
        };
        let phase = |i: usize| secs(updated[turn[i] as usize]).rem_euclid(86400);
        if x.stat.len() != self.n || t - x.clock > 3600 || t < x.clock {
            // Most records share an age, so the curve is evaluated once per day of age.
            let curve: Vec<u8> = (0..=400)
                .map(|a| (32.0 * (-(a as f64) / 60.0).exp2()).round() as u8)
                .collect();
            x.stat = (0..self.n)
                .map(|i| {
                    fixed[i]
                        + if kind[i] & 1 > 0 && updated[i] > 0 {
                            curve[((t - secs(updated[i])).max(0) / 86400).min(400) as usize]
                        } else {
                            0
                        }
                })
                .collect();
            x.clock = t;
            let d = t.rem_euclid(86400);
            x.cursor = (0..self.n)
                .collect::<Vec<_>>()
                .partition_point(|&i| phase(i) <= d);
        }
        while x.clock < t {
            x.clock += 1;
            let d = x.clock.rem_euclid(86400);
            if d == 0 {
                x.cursor = 0
            }
            while x.cursor < self.n && phase(x.cursor) <= d {
                let i = turn[x.cursor] as usize;
                x.stat[i] = value(i);
                x.cursor += 1
            }
        }
    }
    fn find(&self, end: usize, blob: usize, w: &[u8]) -> usize {
        let e: &[u32] = self.col(end);
        let b = self.raw(blob);
        let (mut lo, mut hi) = (0, e.len() - 1);
        while lo < hi {
            let m = (lo + hi) / 2;
            if &b[e[m] as usize..e[m + 1] as usize] < w {
                lo = m + 1
            } else {
                hi = m
            }
        }
        lo
    }
    /// The words that begin with t, and whether the first is t itself.
    fn range(&self, t: &[u8]) -> (usize, usize, bool) {
        let e: &[u32] = self.col(2);
        let b = self.raw(1);
        let word = |i: usize| &b[e[i] as usize..e[i + 1] as usize];
        let a = self.find(2, 1, t);
        let mut past = t.to_vec();
        past.push(0xff);
        let z = self.find(2, 1, &past);
        (a, z, a < z && word(a) == t)
    }
    fn row(&self, t: &[u8]) -> Option<&[u8]> {
        let e: &[u32] = self.col(6);
        let k = self.find(6, 5, t);
        if k + 1 >= e.len() || &self.raw(5)[e[k] as usize..e[k + 1] as usize] != t {
            return None;
        }
        let len = self.n.next_multiple_of(64);
        Some(&self.raw(7)[k * len..k * len + self.n])
    }
    /// Score, time and position, best first, as from Index::ranked.
    pub fn ranked(
        &self,
        x: &mut Scratch,
        now: &Now,
        query: &str,
        limit: usize,
    ) -> Vec<(usize, i64, usize)> {
        let (q, filters) = tags::parse(query);
        let q = q.trim().to_lowercase();
        let terms: Vec<&str> = words(&q).take(16).collect();
        let (n, kind, updated): (usize, &[u8], &[i64]) = (self.n, self.raw(13), self.col(12));
        let mut mask: Option<Vec<u8>> = None;
        for f in &filters {
            let keep = mask.get_or_insert_with(|| vec![1; n]);
            let mut m = vec![0u8; n];
            if f.this_device() {
                m[..self.first_away].fill(1)
            }
            let (lists, lend, fkey): (&[u32], &[u32], &[u8]) =
                (self.col(20), self.col(21), self.raw(19));
            for v in 0..fkey.len() {
                let name = tags::KEYS
                    .get(fkey[v] as usize)
                    .copied()
                    .unwrap_or(if fkey[v] == 5 { "source" } else { "device" });
                if !f.this_device() && f.matches(name, self.text(17, v)) {
                    for &d in &lists[lend[v] as usize..lend[v + 1] as usize] {
                        m[d as usize] = 1
                    }
                }
            }
            for (k, m) in keep.iter_mut().zip(&m) {
                *k &= m ^ f.excludes() as u8
            }
        }
        if terms.is_empty() {
            if !q.is_empty() {
                return vec![];
            }
            let recent: &[u32] = self.col(15);
            return recent
                .iter()
                .map(|&i| i as usize)
                .filter(|&i| {
                    now.alive.is_none_or(|d| d[i] == 1)
                        && mask.as_ref().map_or(kind[i] & 2 == 0, |m| m[i] == 1)
                })
                .take(limit)
                .map(|i| (0, updated[i], i))
                .collect();
        }
        self.tick(x);
        x.score.resize(n, 0);
        x.hit.resize(n, 0);
        x.flags.resize(n, 0);
        let why = now.why;
        if let Some(d) = now.alive {
            match &mut mask {
                Some(m) => {
                    for (m, d) in m.iter_mut().zip(d) {
                        *m &= d
                    }
                }
                None => mask = Some(d.to_vec()),
            }
        }
        let short = terms.len() == 1 && terms[0].chars().count() < 4;
        let long = |t: &str| t.chars().count() >= 4;
        let all = terms.len() as u8;
        let Scratch {
            stat,
            score,
            hit,
            flags,
            ..
        } = x;
        let stat = &*stat;
        score.fill(0);
        hit.fill(0);
        let entries: &[u32] = self.col(3);
        let eend: &[u32] = self.col(4);
        let mut touched: Vec<u32> = vec![];
        let mut dense = false;
        let sparse = |this: &Self, t: &[u8], flags: &mut [u8], touched: &mut Vec<u32>| {
            let (a, b, whole) = this.range(t);
            if a < b {
                fill(flags, whole, entries, eend, a, b);
                touched.extend(
                    entries[eend[a] as usize..eend[b] as usize]
                        .iter()
                        .map(|e| e >> 2),
                )
            }
        };
        for t in &terms {
            if let Some(row) = self.row(t.as_bytes()) {
                dense = true;
                for ((s, h), r) in score.iter_mut().zip(hit.iter_mut()).zip(row) {
                    *s += *r as u16;
                    *h += (*r != 0) as u8
                }
            } else {
                let from = touched.len();
                sparse(self, t.as_bytes(), flags, &mut touched);
                for &d in &touched[from..] {
                    let d = d as usize;
                    let f = std::mem::take(&mut flags[d]);
                    if f != 0 {
                        score[d] += POINTS[f as usize] as u16;
                        hit[d] += 1
                    }
                }
            }
        }
        let dense = dense || touched.len() > n / 64;
        // A chat found only through short words also needs a word that begins like a long one.
        let mut admit: Option<Vec<u8>> = None;
        if terms.iter().any(|t| long(t)) && terms.iter().any(|t| !long(t)) {
            let mut ok = vec![0u8; n];
            for t in terms.iter().filter(|t| long(t)) {
                let p = super::prefix(t).as_bytes();
                if let Some(row) = self.row(p) {
                    for (o, r) in ok.iter_mut().zip(row) {
                        *o |= (*r != 0) as u8
                    }
                } else {
                    let (a, b, _) = self.range(p);
                    for e in &entries[eend[a] as usize..eend[b] as usize] {
                        ok[(e >> 2) as usize] = 1
                    }
                }
            }
            admit = Some(ok);
        }
        // Best possible total for each record. Phrase bonuses are settled below, for the leaders only.
        let phrase = if all > 1 { 24u16 } else { 0 };
        let every = 80 * all as u16;
        let mut best = vec![0u16; if dense { n } else { 0 }];
        let tend: &[u32] = self.col(9);
        #[inline(always)]
        #[allow(clippy::too_many_arguments)]
        fn total(s: u16, h: u8, st: u8, k: u8, w: u8, all: u8, phrase: u16, short: bool) -> u16 {
            let full = h == all;
            let strict = (k & 1 == 0) | (k & 2 != 0);
            let ok = (h != 0) & (!strict | full) & (!short | (s == 60) | (s == 80));
            let full = (full as u16).wrapping_neg();
            let chat = ((k & 1) as u16).wrapping_neg();
            let gone = ((w != 0) as u16).wrapping_neg();
            s.wrapping_add(st as u16)
                .wrapping_add(full & (10 + (chat & phrase)))
                .wrapping_sub(gone & 40)
                & (ok as u16).wrapping_neg()
        }
        // The title can hold the whole search only if it holds every word. Its length says how much that may add.
        let titled = |i: usize| {
            let l = (tend[i + 1] - tend[i]) as usize;
            if l == q.len() {
                60
            } else if l > q.len() {
                12
            } else {
                0
            }
        };
        let bound = |i: usize, s: u16, h: u8| {
            let b = total(s, h, stat[i], kind[i], why[i], all, phrase, short);
            if b > 0 && s == every {
                b + titled(i)
            } else {
                b
            }
        };
        let mut pool: Vec<(u16, i64, u32)> = vec![];
        if dense {
            for (((((b, &s), &h), &st), &k), &w) in best
                .iter_mut()
                .zip(&*score)
                .zip(&*hit)
                .zip(stat)
                .zip(kind)
                .zip(why)
            {
                *b = total(s, h, st, k, w, all, phrase, short)
            }
            for (c, chunk) in score.chunks(64).enumerate() {
                if chunk.iter().fold(false, |a, &s| a | (s == every)) {
                    for (j, &s) in chunk.iter().enumerate() {
                        let i = c * 64 + j;
                        if s == every && best[i] > 0 {
                            best[i] += titled(i)
                        }
                    }
                }
            }
            if let Some(m) = &admit {
                for (b, m) in best.iter_mut().zip(m) {
                    *b *= *m as u16
                }
            }
            if let Some(m) = &mask {
                for (b, m) in best.iter_mut().zip(m) {
                    *b *= *m as u16
                }
            }
        } else {
            touched.sort_unstable();
            touched.dedup();
            pool.extend(
                touched
                    .iter()
                    .filter(|&&d| {
                        mask.as_ref().is_none_or(|m| m[d as usize] == 1)
                            && admit.as_ref().is_none_or(|m| m[d as usize] == 1)
                    })
                    .map(|&d| {
                        (
                            bound(d as usize, score[d as usize], hit[d as usize]),
                            updated[d as usize],
                            d,
                        )
                    })
                    .filter(|x| x.0 > 0),
            );
        }
        let needle = memchr::memmem::Finder::new(q.as_bytes());
        let holds = |text: &str| {
            needle.find_iter(text.as_bytes()).any(|i| {
                !text[..i].ends_with(char::is_alphanumeric)
                    && !text[i + q.len()..].starts_with(char::is_alphanumeric)
            })
        };
        let exact = |i: usize| -> usize {
            let k = kind[i];
            let title = self.text(8, i);
            let mut s = score[i] as usize + stat[i] as usize;
            if hit[i] == all {
                s += 10;
                if k & 1 > 0 && all > 1 && holds(self.text(10, i)) {
                    s += 24
                }
            }
            if title == q {
                s += 60
            } else if exact_word(title, &q) {
                s += if title.starts_with(&q) { 12 } else { 8 }
            }
            if why[i] != 0 {
                s = s.saturating_sub(missing::PENALTY)
            }
            s
        };
        // Take records by best possible total until none left can enter the list.
        let mut out: Vec<(usize, i64, usize)> = vec![];
        let mut floor = u16::MAX;
        loop {
            // Lower the floor until enough records are above it, 8 counts at a time.
            if dense {
                let top = best
                    .iter()
                    .filter(|&&b| b < floor)
                    .fold(0, |a, &b| a.max(b));
                if top == 0 {
                    break;
                }
                let low = top.saturating_sub(24).max(1);
                pool.clear();
                for (c, chunk) in best.chunks(64).enumerate() {
                    if chunk
                        .iter()
                        .fold(false, |a, &b| a | ((b >= low) & (b < floor)))
                    {
                        for (j, &b) in chunk.iter().enumerate() {
                            if b >= low && b < floor {
                                let d = c * 64 + j;
                                pool.push((b, updated[d], d as u32))
                            }
                        }
                    }
                }
                floor = low;
            }
            pool.sort_unstable_by(|a, b| b.cmp(a));
            // kth holds the worst total still in the list.
            for &(b, u, d) in &pool {
                if out.len() >= limit && (b as usize, u, d as usize) < out[limit - 1] {
                    break;
                }
                let s = (exact(d as usize), u, d as usize);
                let at = out.partition_point(|x| *x > s);
                if at < limit {
                    out.insert(at, s);
                    out.truncate(limit)
                }
            }
            if !dense || (out.len() >= limit && out[limit - 1].0 >= floor as usize) {
                break;
            }
        }
        out
    }
}
