// What is open right now. native/live.py lists it and nothing here is stored,
// because it changes by the second and a closed tab must not linger in results.
use super::{
    store::{python, Catalog},
    Index,
};
use serde_json::{json, Value};
use std::{
    collections::{hash_map::Entry, HashMap},
    env,
    process::Command,
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant},
};

const FRESH: Duration = Duration::from_secs(2);
// After a pause the marks on hand are old. A search that lists what is open first waits
// this long for new ones, and any other goes without.
const OLD: Duration = Duration::from_secs(10);
const WAIT: Duration = Duration::from_millis(1500);

#[derive(Default)]
struct State {
    items: Arc<Vec<Value>>,
    checked: Option<Instant>,
    busy: bool,
}

#[derive(Clone, Default)]
pub struct Open(Arc<(Mutex<State>, Condvar)>);

impl Open {
    #[cfg(test)]
    fn fixed(items: Vec<Value>) -> Self {
        let open = Self::default();
        open.0 .0.lock().unwrap().items = Arc::new(items);
        open
    }
    /// Look again in the background, so typing does not wait for another app.
    /// With `wait`, hold on for the answer if there is none yet or it is old.
    pub fn refresh(&self, wait: bool) {
        // Sample data and result comparisons leave out what is really open.
        let off = |key: &str, value: &str| env::var(key).as_deref() == Ok(value);
        if !cfg!(target_os = "macos") || off("FINDHOUND_LIVE", "0") || off("FINDHOUND_DEMO", "1") {
            return;
        }
        let mut state = self.0 .0.lock().unwrap();
        if !state.busy && state.checked.is_none_or(|t| t.elapsed() > FRESH) {
            state.busy = true;
            let target = self.clone();
            thread::spawn(move || target.check());
        }
        if wait && state.busy && state.checked.is_none_or(|t| t.elapsed() > OLD) {
            let _ = self.0 .1.wait_timeout_while(state, WAIT, |s| s.busy);
        }
    }
    fn check(&self) {
        let found = Command::new(python())
            .arg("native/live.py")
            .output()
            .ok()
            .filter(|r| r.status.success())
            .and_then(|r| serde_json::from_slice::<Vec<Value>>(&r.stdout).ok());
        let mut state = self.0 .0.lock().unwrap();
        // An unanswered check says nothing is known to be open. A stale mark misleads.
        state.items = Arc::new(found.unwrap_or_default());
        state.checked = Some(Instant::now());
        state.busy = false;
        self.0 .1.notify_all();
    }
    /// Search the store and open tabs together. Open results carry an `open` target.
    pub fn search(&self, index: &Catalog, query: &str, limit: usize) -> Vec<Value> {
        self.search_and(index, query, limit, |docs| docs)
    }
    /// The same, where `more` can add conversations before open ones are marked.
    pub fn search_and(
        &self,
        index: &Catalog,
        query: &str,
        limit: usize,
        more: impl FnOnce(Vec<Value>) -> Vec<Value>,
    ) -> Vec<Value> {
        let items = {
            let state = self.0 .0.lock().unwrap();
            // Old marks could be wrong. The next search has new ones.
            match state.checked {
                Some(t) if t.elapsed() > OLD => Arc::default(),
                _ => state.items.clone(),
            }
        };
        let mut targets = HashMap::new();
        let mut tabs = Index::default();
        for item in items.iter() {
            let get = |k: &str| item[k].as_str().unwrap_or("");
            let (source, uid) = (get("source"), get("uid"));
            if source.is_empty() || uid.is_empty() || get("open").is_empty() {
                continue;
            }
            // The first one wins when a conversation is open in two places.
            if let Entry::Vacant(slot) = targets.entry((source, uid)) {
                slot.insert((get("open"), item["said"].as_i64().unwrap_or(0)));
                let mut doc = item.clone();
                doc["key"] = json!(format!("open:{source}:{uid}"));
                tabs.add(doc);
            }
        }
        // The slot of a record, or None for a tab that no record stands for.
        let ranked = index.ranked(query, limit);
        let docs = index.docs(ranked.iter().map(|hit| hit.2));
        let mut hits: Vec<_> = ranked
            .into_iter()
            .zip(docs)
            .filter_map(|((score, updated, slot), doc)| Some((score, updated, Some(slot), doc?)))
            .collect();
        for (score, updated, tab) in tabs.ranked(query, "", limit) {
            // A tab showing a known conversation is that conversation, whichever name matched.
            let known = index.find(
                tab["source"].as_str().unwrap_or(""),
                tab["uid"].as_str().unwrap_or(""),
            );
            let Some((slot, doc)) = known else {
                // An app can name a conversation kept elsewhere, without a title.
                if tab["title"] == "" {
                    continue;
                }
                hits.push((score, updated, None, tab.clone()));
                continue;
            };
            match hits.iter_mut().find(|h| h.2 == Some(slot)) {
                Some(hit) => hit.0 = hit.0.max(score),
                None => {
                    let updated = doc["updated"].as_i64().unwrap_or(0);
                    hits.push((score, updated, Some(slot), doc));
                }
            }
        }
        let get = |doc: &Value, k: &str| doc[k].as_str().unwrap_or("").to_owned();
        if query.trim().is_empty() {
            // Before typing, show what is open first.
            for hit in &mut hits {
                if hit.3["source"] == super::missing::NOTICE {
                    hit.0 = 2; // Something Findhound needs from the person.
                    continue;
                }
                let id = (get(&hit.3, "source"), get(&hit.3, "uid"));
                let open = targets.get(&(id.0.as_str(), id.1.as_str()));
                hit.0 = usize::from(open.is_some());
                // The chat its user wrote in last comes first. A tab that shows no chat
                // has no such time.
                hit.1 = match open {
                    Some(_) if id.0 == "Rex" => 0,
                    Some((_, said)) => hit.1.max(*said),
                    None => hit.1,
                };
            }
        }
        hits.sort_by_key(|h| std::cmp::Reverse((h.0, h.1)));
        hits.truncate(limit);
        more(hits.into_iter().map(|hit| hit.3).collect())
            .into_iter()
            .map(|mut doc| {
                let id = (get(&doc, "source"), get(&doc, "uid"));
                if let Some((target, said)) = targets.get(&(id.0.as_str(), id.1.as_str())) {
                    doc["open"] = json!(target);
                    doc["updated"] = json!(doc["updated"].as_i64().unwrap_or(0).max(*said));
                }
                doc
            })
            .collect()
    }
}

#[test]
fn open_items_merge_with_conversations() {
    let mut index = Index::default();
    for (uid, title, updated) in [("a", "Calendar plan", 5), ("b", "Garden notes", 9)] {
        index.add(json!({"source":"Codex","uid":uid,"title":title,"updated":updated,"text":""}));
    }
    let index = Catalog::Loaded(Arc::new(index));
    let open = Open::fixed(vec![
        json!({"source":"Codex","uid":"a","title":"Tab name","open":"rex:1","text":""}),
        json!({"source":"Rex","uid":"w","title":"Calendar server","open":"rex:2","text":""}),
        json!({"source":"Codex","uid":"a","title":"Second","open":"codex-app","text":""}),
        json!({"source":"Codex","uid":"new","title":"Fresh","open":"rex:3","text":""}),
    ]);
    let ids = |q: &str| {
        open.search(&index, q, 8)
            .iter()
            .map(|d| d["uid"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let hits = open.search(&index, "calendar", 8);
    assert_eq!(hits.len(), 2);
    let plan = hits.iter().find(|d| d["uid"] == "a").unwrap();
    assert_eq!(
        (&plan["title"], &plan["open"]),
        (&json!("Calendar plan"), &json!("rex:1"))
    );
    assert_eq!(ids("fresh"), ["new"]);
    assert_eq!(ids("tab name"), ["a"]);
    assert_eq!(ids("garden"), ["b"]);
    assert_eq!(ids("").last().unwrap(), "b"); // The newest record, but not open.
    let open = Open::fixed(vec![
        json!({"source":"Rex","uid":"w","title":"Server","open":"rex:2","text":"","updated":99}),
        json!({"source":"Codex","uid":"a","title":"Tab","open":"rex:1","text":"","updated":99}),
        json!({"source":"Codex","uid":"b","title":"Tab","open":"rex:3","text":"","updated":99,"said":4}),
        json!({"source":"Codex","uid":"new","title":"New","open":"rex:4","text":"","said":7,"updated":1}),
    ]);
    // By when the user last wrote, as far as anyone knows. Opening a tab is not writing.
    let order: Vec<_> = open.search(&index, "", 8);
    let order: Vec<_> = order.iter().map(|d| d["uid"].as_str().unwrap()).collect();
    assert_eq!(order, ["b", "new", "a", "w"]);
    assert_eq!(ids("").len(), 4);
}
