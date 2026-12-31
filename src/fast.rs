//! Prototype. An index stored on disk in its in-memory layout and opened with mmap.
//! ranked() must equal Index::ranked. Not for shipping as is: see the checks in the memo.
use super::{age_days, exact_word, tags, words, Value, PLACES};
use rusqlite::{Connection, OpenFlags};
use std::{collections::{BTreeMap, HashMap}, hash::{BuildHasherDefault, Hasher}, io::Write, path::Path, time::Instant};

#[derive(Default, Clone, Copy)]
pub struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 { self.0 ^ (self.0 >> 29) }
    fn write(&mut self, b: &[u8]) {
        let mut c = b.chunks_exact(8);
        for x in &mut c { self.0 = (self.0.rotate_left(5) ^ u64::from_le_bytes(x.try_into().unwrap())).wrapping_mul(0x517cc1b727220a95) }
        let mut t = [0u8; 8]; let r = c.remainder(); t[..r.len()].copy_from_slice(r);
        self.0 = (self.0.rotate_left(5) ^ u64::from_le_bytes(t) ^ ((r.len() as u64) << 56)).wrapping_mul(0x517cc1b727220a95)
    }
    fn write_u8(&mut self, _: u8) {}
}
type Map<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;

const T1: u8 = 1; const T2: u8 = 2; const B1: u8 = 4; const B2: u8 = 8;
/// Points one term adds to one record: title first, then body, plus 42 per matched word and 12 if whole.
const POINTS: [u8; 16] = { let mut a = [0; 16]; let mut i = 0; while i < 16 {
    let f = i as u8; a[i] = if f & T2 > 0 { 80 } else if f & T1 > 0 { 60 } else if f & B2 > 0 { 74 } else if f & B1 > 0 { 54 } else { 0 }; i += 1 } a };

/// Lowercase like str::to_lowercase, but ASCII runs stay fast after a non-ASCII letter.
fn lower_into(s: &str, out: &mut String) {
    if s.contains('Σ') { out.push_str(&s.to_lowercase()); return }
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
    const W: [bool; 256] = { let mut t = [false; 256]; let mut i = 0; while i < 128 { t[i] = (i as u8).is_ascii_alphanumeric(); i += 1 } t };
    let b = s.as_bytes();
    let (mut i, mut start) = (0, usize::MAX);
    while i < b.len() {
        let (w, n) = if b[i] < 128 { (W[b[i] as usize], 1) } else { let c = s[i..].chars().next().unwrap(); (c.is_alphanumeric(), c.len_utf8()) };
        if w { if start == usize::MAX { start = i } } else if start != usize::MAX { f(&b[start..i]); start = usize::MAX }
        i += n;
    }
    if start != usize::MAX { f(&b[start..]) }
}

#[derive(Default)]
struct Part {
    vocab: Map<Box<[u8]>, u32>, last: Vec<(u32, u32)>, // word -> last record, position of its entry
    lists: Vec<(u32, u32)>, // word, record<<2|title|body<<1
    titles: String, tend: Vec<u32>, bodies: String, bend: Vec<u32>, updated: Vec<i64>, kind: Vec<u8>, ids: Vec<i64>,
    facets: BTreeMap<(u8, String), Vec<u32>>,
}
impl Part {
    fn tokens(&mut self, i: u32, from: usize, title: bool) {
        let s = std::mem::take(if title { &mut self.titles } else { &mut self.bodies });
        let bit = if title { 1 } else { 2 };
        each_word(&s[from..], |w| {
            let id = match self.vocab.get(w) { Some(&x) => x, None => { let x = self.last.len() as u32; self.vocab.insert(w.into(), x); self.last.push((u32::MAX, 0)); x } };
            let l = &mut self.last[id as usize];
            if l.0 == i { self.lists[l.1 as usize].1 |= bit } else { *l = (i, self.lists.len() as u32); self.lists.push((id, i << 2 | bit)) }
        });
        *(if title { &mut self.titles } else { &mut self.bodies }) = s;
    }
}
fn pod<T>(v: &[T]) -> &[u8] { unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) } }

/// Build from recall.sqlite. missing: catalog positions to penalise (the caller knows which files are gone).
pub fn build(store: &Path, out: &Path, threads: usize, aliases: &[(String, String)], missing: &(dyn Fn(usize) -> bool + Sync)) -> std::io::Result<()> {
    let t = Instant::now();
    let open = || Connection::open_with_flags(store, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).unwrap();
    let db = open();
    let order: Vec<i64> = db.prepare("SELECT id FROM catalog ORDER BY rank,snapshot,id").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    let t_order = t.elapsed();
    let n = order.len();
    let place: HashMap<i64, u32> = order.iter().enumerate().map(|(i, id)| (*id, i as u32)).collect();
    // Records are contiguous by position. A worker takes one range of positions.
    let parts: Vec<Part> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads).map(|w| {
            let (order, place) = (&order, &place);
            s.spawn(move || {
                let mut p = Part::default();
                let range = w * n / threads..(w + 1) * n / threads;
                let ids = &order[range.clone()];
                let (lo, hi) = (ids.iter().min().copied().unwrap_or(0), ids.iter().max().copied().unwrap_or(-1));
                let db = open();
                let mut q = db.prepare("SELECT id,host,source,uid,title,updated,tags,text FROM catalog WHERE id BETWEEN ? AND ? ORDER BY rank,snapshot,id").unwrap();
                let mut rows = q.query([lo, hi]).unwrap();
                while let Some(r) = rows.next().unwrap() {
                    let id: i64 = r.get(0).unwrap();
                    let Some(&i) = place.get(&id) else { continue };
                    if !range.contains(&(i as usize)) { continue }
                    let s = |c: usize| r.get_ref(c).unwrap().as_str().unwrap();
                    let (host, source, uid, heading, raw, text) = (s(1), s(2), s(3), s(4), s(6), s(7));
                    let updated: i64 = r.get(5).unwrap();
                    let cut = source != "Files" && heading.chars().count() == 180 && text.starts_with(heading);
                    let (tf, bf) = (p.titles.len(), p.bodies.len());
                    if cut { let h: String = text.chars().take(320).collect(); lower_into(&h, &mut p.titles) } else { lower_into(heading, &mut p.titles) }
                    for part in [source, " ", uid, " ", host, " ", text] { lower_into(part, &mut p.bodies) }
                    let has = |x: &str| exact_word(&p.bodies[bf..], x) || exact_word(&p.titles[tf..], x);
                    // One scan for the letters every variant shares, before the five phrase checks.
                    let boxy = |t: &str| memchr::memmem::find(t.as_bytes(), b"box").is_some();
                    let post = (boxy(&p.bodies[bf..]) || boxy(&p.titles[tf..])) && ["po box", "p.o. box", "post office box", "mail box", "mailbox"].iter().any(|x| has(x));
                    let spoken: Vec<_> = aliases.iter().filter(|(h, _)| has(h)).map(|(_, m)| m.clone()).collect();
                    if post { p.bodies.push_str(" mailbox po box") }
                    for m in spoken { p.bodies.push(' '); p.bodies.push_str(&m) }
                    let mut facet = |k: u8, v: String| { let l = p.facets.entry((k, v)).or_default(); if l.last() != Some(&i) { l.push(i) } };
                    facet(5, source.to_lowercase()); facet(6, host.to_lowercase());
                    if raw != "{}" {
                        let m = serde_json::json!({ "tags": serde_json::from_str::<Value>(raw).unwrap_or_default() });
                        for (k, key) in tags::KEYS.iter().enumerate() {
                            for v in tags::values(&m, key) {
                                let v = v.to_lowercase();
                                if *key != "status" && source != "Sites" { p.bodies.push(' '); p.bodies.push_str(&v) }
                                facet(k as u8, v);
                            }
                        }
                    }
                    p.tokens(i, tf, true); p.tokens(i, bf, false);
                    p.tend.push(p.titles.len() as u32); p.bend.push(p.bodies.len() as u32);
                    p.updated.push(updated); p.ids.push(id);
                    let pl = PLACES.contains(&source);
                    p.kind.push((source != "Files") as u8 | (pl as u8) << 1 | (missing(i as usize) as u8) << 2 );
                }
                // Word lists grouped by word, still in record order.
                let mut at = vec![0u32; p.last.len() + 1];
                for (w, _) in &p.lists { at[*w as usize + 1] += 1 }
                for i in 1..at.len() { at[i] += at[i - 1] }
                let mut sorted = vec![0u32; p.lists.len()];
                let mut next = at.clone();
                for (w, e) in &p.lists { let x = &mut next[*w as usize]; sorted[*x as usize] = *e; *x += 1 }
                p.lists = vec![];
                let mut names: Vec<(Box<[u8]>, u32)> = std::mem::take(&mut p.vocab).into_iter().collect();
                names.sort_unstable();
                (p, names, at, sorted)
            })
        }).collect();
        let done: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect();
        let t_parts = t.elapsed();
        // Merge the sorted vocabularies.
        let mut f = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(out)?);
        let mut heads = vec![0usize; done.len()];
        let (mut text, mut wend, mut entries, mut eend) = (Vec::<u8>::new(), vec![0u32], Vec::<u32>::new(), vec![0u32]);
        entries.reserve(done.iter().map(|d| d.3.len()).sum());
        loop {
            let Some(w) = done.iter().zip(&heads).filter_map(|(d, h)| d.1.get(*h)).map(|x| &x.0).min() else { break };
            text.extend_from_slice(w);
            for (d, h) in done.iter().zip(&mut heads) {
                if let Some((x, id)) = d.1.get(*h) { if x == w { entries.extend_from_slice(&d.3[d.2[*id as usize] as usize..d.2[*id as usize + 1] as usize]); *h += 1 } }
            }
            wend.push(text.len() as u32); eend.push(entries.len() as u32);
        }
        let t_merge = t.elapsed();
        // A ready answer for every word beginning found in many records.
        let limit = (n / 6).max(64);
        let word = |i: usize| &text[wend[i] as usize..wend[i + 1] as usize];
        let vocab = wend.len() - 1;
        let mut heavy: Vec<(Vec<u8>, usize, usize)> = vec![];
        let mut stack = vec![(Vec::<u8>::new(), 0usize, vocab)];
        while let Some((p, a, b)) = stack.pop() {
            if !p.is_empty() && std::str::from_utf8(&p).is_ok() { heavy.push((p.clone(), a, b)) }
            let mut i = a; if i < b && word(i).len() == p.len() { i += 1 }
            while i < b {
                let c = word(i)[p.len()];
                let e = i + (i..b).collect::<Vec<_>>().partition_point(|&j| word(j)[p.len()] <= c);
                if (eend[e] - eend[i]) as usize > limit { let mut q = p.clone(); q.push(c); stack.push((q, i, e)) }
                i = e;
            }
        }
        heavy.sort_unstable();
        let rowlen = n.next_multiple_of(64);
        let mut rows = vec![0u8; heavy.len() * rowlen];
        let next = std::sync::atomic::AtomicUsize::new(0);
        let slots: Vec<_> = rows.chunks_mut(rowlen).map(std::sync::Mutex::new).collect();
        std::thread::scope(|s| for _ in 0..threads { s.spawn(|| loop {
            let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Some((p, a, b)) = heavy.get(k) else { break };
            let mut row = slots[k].lock().unwrap();
            fill(&mut row, p.len() == word(*a).len(), &entries, &eend, *a, *b);
            for x in row.iter_mut() { *x = POINTS[*x as usize] }
        }); });
        drop(slots);
        let t_rows = t.elapsed();
        let (mut hp, mut hend) = (Vec::<u8>::new(), vec![0u32]);
        for (p, _, _) in &heavy { hp.extend_from_slice(p); hend.push(hp.len() as u32) }
        // Fixed columns.
        let cat = |g: &dyn Fn(&Part) -> &str| { let mut o = String::new(); for d in &done { o.push_str(g(&d.0)) } o };
        let ends = |g: &dyn Fn(&Part) -> &Vec<u32>| { let mut o = vec![0u32]; let mut base = 0; for d in &done { o.extend(g(&d.0).iter().map(|x| x + base)); base = *o.last().unwrap() } o };
        let (titles, tend, bodies, bend) = (cat(&|p| &p.titles), ends(&|p| &p.tend), cat(&|p| &p.bodies), ends(&|p| &p.bend));
        let updated: Vec<i64> = done.iter().flat_map(|d| d.0.updated.iter().copied()).collect();
        let ids: Vec<i64> = done.iter().flat_map(|d| d.0.ids.iter().copied()).collect();
        assert_eq!(ids, order);
        let kind: Vec<u8> = done.iter().flat_map(|d| d.0.kind.iter().copied()).collect();
        let fixed: Vec<u8> = (0..n).map(|i| if kind[i] & 1 > 0 { 12 + 6usize.saturating_sub((bend[i + 1] - bend[i]) as usize / 200) as u8 } else { 0 }).collect();
        let mut recent: Vec<u32> = (0..n as u32).collect();
        recent.sort_unstable_by_key(|&i| std::cmp::Reverse((updated[i as usize], i)));
        let mut turn: Vec<u32> = (0..n as u32).collect();
        turn.sort_by_key(|&i| secs(updated[i as usize]).rem_euclid(86400));
        let mut all: BTreeMap<(u8, String), Vec<u32>> = BTreeMap::new();
        for d in &done { for (k, v) in &d.0.facets { all.entry(k.clone()).or_default().extend(v) } }
        let (mut fname, mut fend, mut fkey, mut flist, mut flend) = (String::new(), vec![0u32], vec![], Vec::<u32>::new(), vec![0u32]);
        for ((k, v), l) in &all { fname.push_str(v); fend.push(fname.len() as u32); fkey.push(*k); flist.extend(l); flend.push(flist.len() as u32) }
        let count = [n as u64];
        let sections: [&[u8]; 23] = [pod(&count), &text, pod(&wend), pod(&entries), pod(&eend), &hp, pod(&hend), &rows, titles.as_bytes(), pod(&tend), bodies.as_bytes(), pod(&bend), pod(&updated), &kind, &fixed, pod(&recent), pod(&turn), fname.as_bytes(), pod(&fend), &fkey, pod(&flist), pod(&flend), pod(&ids)];
        let mut at = 4096u64; let mut head = vec![0x3145524f43455231u64];
        for s in &sections { head.push(at); head.push(s.len() as u64); at = (at + s.len() as u64).next_multiple_of(4096) }
        f.write_all(pod(&head))?;
        let mut pos = head.len() as u64 * 8; let zero = [0u8; 4096];
        for (k, s) in sections.iter().enumerate() { f.write_all(&zero[..(head[1 + 2 * k] - pos) as usize])?; f.write_all(s)?; pos = head[1 + 2 * k] + s.len() as u64 }
        f.flush()?;
        eprintln!("build {threads}t: order {t_order:?} parts {t_parts:?} merge {t_merge:?} rows {t_rows:?} written {:?} | words {vocab} entries {} heavy {} rowsMB {} fileMB {}", t.elapsed(), entries.len(), heavy.len(), rows.len() >> 20, at >> 20);
        std::io::Result::Ok(vec![])
    })?;
    drop(parts);
    Ok(())
}
fn secs(u: i64) -> i64 { if u > 100000000000 { u / 1000 } else { u } }
fn recency(u: i64) -> u8 { let a = age_days(u); if a > 400 { 0 } else { (32.0 * (-(a as f64) / 60.0).exp2()).round() as u8 } }
/// Mark which records hold words a..b. whole: word a is the term itself.
fn fill(row: &mut [u8], whole: bool, entries: &[u32], eend: &[u32], a: usize, b: usize) {
    let mut a = a;
    if whole { for &e in &entries[eend[a] as usize..eend[a + 1] as usize] { row[(e >> 2) as usize] |= (e & 1) as u8 * (T1 | T2) | (e >> 1 & 1) as u8 * (B1 | B2) } a += 1 }
    for &e in &entries[eend[a] as usize..eend[b] as usize] { row[(e >> 2) as usize] |= (e & 1) as u8 * T1 | (e >> 1 & 1) as u8 * B1 }
}

pub struct Fast { map: memmap2::Mmap, at: Vec<(usize, usize)>, pub n: usize, stat: Vec<u8>, clock: i64, cursor: usize, score: Vec<u16>, hit: Vec<u8>, flags: Vec<u8>, pub trace: [u32; 5], pub dead: Option<Vec<u8>> }
fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 }
impl Fast {
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let map = unsafe { memmap2::Mmap::map(&std::fs::File::open(path)?)? };
        let word = |i: usize| u64::from_le_bytes(map[i * 8..i * 8 + 8].try_into().unwrap());
        if map.len() < 4096 || word(0) != 0x3145524f43455231 { return Err(std::io::Error::other("Rebuild the index")) }
        let at: Vec<_> = (0..23).map(|k| (word(1 + 2 * k) as usize, word(2 + 2 * k) as usize)).collect();
        if at.iter().any(|(a, l)| a + l > map.len()) { return Err(std::io::Error::other("Rebuild the index")) }
        let n = u64::from_le_bytes(map[at[0].0..at[0].0 + 8].try_into().unwrap()) as usize;
        Ok(Self { map, at, n, stat: vec![], clock: 0, cursor: 0, score: vec![0; n], hit: vec![0; n], flags: vec![0; n], trace: [0; 5], dead: None })
    }
    fn raw(&self, k: usize) -> &'static [u8] { let (a, l) = self.at[k]; unsafe { std::slice::from_raw_parts(self.map.as_ptr().add(a), l) } }
    fn col<T>(&self, k: usize) -> &'static [T] { let r = self.raw(k); unsafe { std::slice::from_raw_parts(r.as_ptr().cast(), r.len() / std::mem::size_of::<T>()) } }
    fn text(&self, k: usize, i: usize) -> &'static str { let e: &[u32] = self.col(k + 1); unsafe { std::str::from_utf8_unchecked(&self.raw(k)[e[i] as usize..e[i + 1] as usize]) } }
    pub fn id(&self, i: usize) -> i64 { self.col::<i64>(22)[i] }
    /// Ages move by one day at a different second for each record. Only touch those that moved.
    fn tick(&mut self) {
        let (updated, fixed, kind, turn): (&[i64], &[u8], &[u8], &[u32]) = (self.col(12), self.raw(14), self.raw(13), self.col(16));
        let t = now();
        let value = |i: usize| fixed[i] + if kind[i] & 1 > 0 { recency(updated[i]) } else { 0 };
        let phase = |i: usize| secs(updated[turn[i] as usize]).rem_euclid(86400);
        if self.stat.is_empty() || t - self.clock > 3600 || t < self.clock {
            // Most records share an age, so the curve is evaluated once per day of age.
            let curve: Vec<u8> = (0..=400).map(|a| (32.0 * (-(a as f64) / 60.0).exp2()).round() as u8).collect();
            self.stat = (0..self.n).map(|i| fixed[i] + if kind[i] & 1 > 0 && updated[i] > 0 { curve[((t - secs(updated[i])).max(0) / 86400).min(400) as usize] } else { 0 }).collect();
            self.clock = t; let d = t.rem_euclid(86400);
            self.cursor = (0..self.n).collect::<Vec<_>>().partition_point(|&i| phase(i) <= d);
        }
        while self.clock < t {
            self.clock += 1; let d = self.clock.rem_euclid(86400);
            if d == 0 { self.cursor = 0 }
            while self.cursor < self.n && phase(self.cursor) <= d { let i = turn[self.cursor] as usize; self.stat[i] = value(i); self.cursor += 1 }
        }
    }
    fn find(&self, end: usize, blob: usize, w: &[u8]) -> usize {
        let e: &[u32] = self.col(end); let b = self.raw(blob);
        let (mut lo, mut hi) = (0, e.len() - 1);
        while lo < hi { let m = (lo + hi) / 2; if &b[e[m] as usize..e[m + 1] as usize] < w { lo = m + 1 } else { hi = m } }
        lo
    }
    /// The words that begin with t, and whether the first is t itself.
    fn range(&self, t: &[u8]) -> (usize, usize, bool) {
        let e: &[u32] = self.col(2); let b = self.raw(1); let word = |i: usize| &b[e[i] as usize..e[i + 1] as usize];
        let a = self.find(2, 1, t);
        let mut past = t.to_vec(); past.push(0xff); let z = self.find(2, 1, &past);
        (a, z, a < z && word(a) == t)
    }
    fn row(&self, t: &[u8]) -> Option<&'static [u8]> {
        let e: &[u32] = self.col(6); let k = self.find(6, 5, t);
        if k + 1 >= e.len() || &self.raw(5)[e[k] as usize..e[k + 1] as usize] != t { return None }
        let len = self.n.next_multiple_of(64); Some(&self.raw(7)[k * len..k * len + self.n])
    }
    pub fn ranked(&mut self, query: &str, limit: usize) -> Vec<(usize, i64, usize)> {
        let (q, filters) = tags::parse(query);
        let q = q.trim().to_lowercase();
        let terms: Vec<&str> = words(&q).take(16).collect();
        let (n, kind, updated): (usize, &[u8], &[i64]) = (self.n, self.raw(13), self.col(12));
        let mut mask: Option<Vec<u8>> = None;
        for f in &filters {
            let keep = mask.get_or_insert_with(|| vec![1; n]);
            let mut m = vec![0u8; n];
            let (lists, lend, fkey): (&[u32], &[u32], &[u8]) = (self.col(20), self.col(21), self.raw(19));
            for v in 0..fkey.len() {
                let name = tags::KEYS.get(fkey[v] as usize).copied().unwrap_or(if fkey[v] == 5 { "source" } else { "device" });
                if f.matches(name, self.text(17, v)) { for &d in &lists[lend[v] as usize..lend[v + 1] as usize] { m[d as usize] = 1 } }
            }
            for (k, m) in keep.iter_mut().zip(&m) { *k &= m ^ f.excludes() as u8 }
        }
        if terms.is_empty() {
            if !q.is_empty() { return vec![] }
            let recent: &[u32] = self.col(15);
            return recent.iter().map(|&i| i as usize).filter(|&i| self.dead.as_ref().is_none_or(|d| d[i] == 1) && mask.as_ref().map_or(kind[i] & 2 == 0, |m| m[i] == 1)).take(limit).map(|i| (0, updated[i], i)).collect();
        }
        let t0 = Instant::now(); self.tick();
        if let Some(d) = &self.dead { match &mut mask { Some(m) => for (m, d) in m.iter_mut().zip(d) { *m &= d }, None => mask = Some(d.clone()) } }
        let short = terms.len() == 1 && terms[0].chars().count() < 4;
        let long = |t: &str| t.chars().count() >= 4;
        let all = terms.len() as u8;
        let (mut score, mut hit, mut flags) = (std::mem::take(&mut self.score), std::mem::take(&mut self.hit), std::mem::take(&mut self.flags));
        score.fill(0); hit.fill(0);
        let entries: &[u32] = self.col(3); let eend: &[u32] = self.col(4);
        let mut touched: Vec<u32> = vec![];
        let mut dense = false;
        let sparse = |this: &Self, t: &[u8], flags: &mut [u8], touched: &mut Vec<u32>| {
            let (a, b, whole) = this.range(t);
            if a < b { fill(flags, whole, entries, eend, a, b); touched.extend(entries[eend[a] as usize..eend[b] as usize].iter().map(|e| e >> 2)) }
        };
        for t in &terms {
            if let Some(row) = self.row(t.as_bytes()) {
                dense = true;
                for ((s, h), r) in score.iter_mut().zip(&mut hit).zip(row) { *s += *r as u16; *h += (*r != 0) as u8 }
            } else {
                let from = touched.len();
                sparse(self, t.as_bytes(), &mut flags, &mut touched);
                for &d in &touched[from..] { let d = d as usize; let f = std::mem::take(&mut flags[d]); if f != 0 { score[d] += POINTS[f as usize] as u16; hit[d] += 1 } }
            }
        }
        let dense = dense || touched.len() > n / 64;
        // A chat found only through short words also needs a word that begins like a long one.
        let mut admit: Option<Vec<u8>> = None;
        if terms.iter().any(|t| long(t)) && terms.iter().any(|t| !long(t)) {
            let mut ok = vec![0u8; n];
            for t in terms.iter().filter(|t| long(t)) {
                let p = super::prefix(t).as_bytes();
                if let Some(row) = self.row(p) { for (o, r) in ok.iter_mut().zip(row) { *o |= (*r != 0) as u8 } }
                else { let (a, b, _) = self.range(p); for e in &entries[eend[a] as usize..eend[b] as usize] { ok[(e >> 2) as usize] = 1 } }
            }
            admit = Some(ok);
        }
        let t1 = t0.elapsed().as_nanos() as u32; let checks = std::cell::Cell::new(0u32);
        let stat = &self.stat;
        // Best possible total for each record. Phrase bonuses are settled below, for the leaders only.
        let phrase = if all > 1 && std::env::var_os("BREAK").is_none() { 24u16 } else { 0 };
        let every = 80 * all as u16;
        let mut best = vec![0u16; if dense { n } else { 0 }];
        let tend: &[u32] = self.col(9);
        #[inline(always)]
        fn total(s: u16, h: u8, st: u8, k: u8, all: u8, phrase: u16, short: bool) -> u16 {
            let full = h == all;
            let strict = (k & 1 == 0) | (k & 2 != 0);
            let ok = (h != 0) & (!strict | full) & (!short | (s == 60) | (s == 80));
            let full = (full as u16).wrapping_neg();
            let chat = ((k & 1) as u16).wrapping_neg();
            let gone = ((k >> 2 & 1) as u16).wrapping_neg();
            s.wrapping_add(st as u16).wrapping_add(full & (10 + (chat & phrase))).wrapping_sub(gone & 40) & (ok as u16).wrapping_neg()
        }
        // The title can hold the whole search only if it holds every word. Its length says how much that may add.
        let titled = |i: usize| { let l = (tend[i + 1] - tend[i]) as usize; if l == q.len() { 60 } else if l > q.len() { 12 } else { 0 } };
        let bound = |i: usize, s: u16, h: u8| { let b = total(s, h, stat[i], kind[i], all, phrase, short); if b > 0 && s == every { b + titled(i) } else { b } };
        let mut pool: Vec<(u16, i64, u32)> = vec![];
        if dense {
            for ((((b, &s), &h), &st), &k) in best.iter_mut().zip(&score).zip(&hit).zip(stat).zip(kind) { *b = total(s, h, st, k, all, phrase, short) }
            for (c, chunk) in score.chunks(64).enumerate() {
                if chunk.iter().fold(false, |a, &s| a | (s == every)) {
                    for (j, &s) in chunk.iter().enumerate() { let i = c * 64 + j; if s == every && best[i] > 0 { best[i] += titled(i) } }
                }
            }
            if let Some(m) = &admit { for (b, m) in best.iter_mut().zip(m) { *b *= *m as u16 } }
            if let Some(m) = &mask { for (b, m) in best.iter_mut().zip(m) { *b *= *m as u16 } }
        } else { touched.sort_unstable(); touched.dedup();
            pool.extend(touched.iter().filter(|&&d| mask.as_ref().is_none_or(|m| m[d as usize] == 1) && admit.as_ref().is_none_or(|m| m[d as usize] == 1)).map(|&d| (bound(d as usize, score[d as usize], hit[d as usize]), updated[d as usize], d)).filter(|x| x.0 > 0));
        }
        let t2 = t0.elapsed().as_nanos() as u32;
        let needle = memchr::memmem::Finder::new(q.as_bytes());
        let holds = |text: &str| needle.find_iter(text.as_bytes()).any(|i| !text[..i].ends_with(char::is_alphanumeric) && !text[i + q.len()..].starts_with(char::is_alphanumeric));
        let exact = |i: usize| -> usize { checks.set(checks.get() + 1);
            let k = kind[i]; let title = self.text(8, i);
            let mut s = score[i] as usize + stat[i] as usize;
            if hit[i] == all { s += 10; if k & 1 > 0 && all > 1 && holds(self.text(10, i)) { s += 24 } }
            if title == q { s += 60 } else if exact_word(title, &q) { s += if title.starts_with(&q) { 12 } else { 8 } }
            if k & 4 > 0 { s = s.saturating_sub(40) }
            s
        };
        // Take records by best possible total until none left can enter the list.
        let mut out: Vec<(usize, i64, usize)> = vec![];
        let mut floor = u16::MAX;
        loop {
            // Lower the floor until enough records are above it, 8 counts at a time.
            if dense {
                let top = best.iter().filter(|&&b| b < floor).fold(0, |a, &b| a.max(b));
                if top == 0 { break }
                let low = top.saturating_sub(24).max(1);
                pool.clear();
                for (c, chunk) in best.chunks(64).enumerate() {
                    if chunk.iter().fold(false, |a, &b| a | ((b >= low) & (b < floor))) {
                        for (j, &b) in chunk.iter().enumerate() { if b >= low && b < floor { let d = c * 64 + j; pool.push((b, updated[d], d as u32)) } }
                    }
                }
                floor = low;
            }
            pool.sort_unstable_by(|a, b| b.cmp(a));
            // kth holds the worst total still in the list.
            for &(b, u, d) in &pool {
                if out.len() >= limit && (b as usize, u, d as usize) < out[limit - 1] { break }
                let s = (exact(d as usize), u, d as usize);
                let at = out.partition_point(|x| *x > s);
                if at < limit { out.insert(at, s); out.truncate(limit) }
            }
            if !dense || (out.len() >= limit && out[limit - 1].0 >= floor as usize) { break }
        }
        let trace = [t1 / 1000, (t2 - t1) / 1000, (t0.elapsed().as_nanos() as u32 - t2) / 1000, checks.get(), pool.len() as u32];
        (self.score, self.hit, self.flags) = (score, hit, flags); self.trace = trace;
        out
    }
}
