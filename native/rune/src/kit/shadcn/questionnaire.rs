use super::button::{Variant, button};
use super::*;
use rune::{Key, KeyEvent, LiveRegion, Mods, TextEdit, Tx, col, el, row, text, text_input};
use rune_headless as head;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Choice {
    id: String,
    label: String,
    detail: Option<String>,
    disabled: bool,
}
pub fn choice(id: impl Into<String>, label: impl Into<String>) -> Choice {
    Choice { id: id.into(), label: label.into(), detail: None, disabled: false }
}
impl Choice {
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.detail = Some(s.into());
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
}
/// One step. It takes one answer unless you call [`Question::multiple`].
#[derive(Clone, Debug)]
pub struct Question {
    title: String,
    detail: Option<String>,
    choices: Vec<Choice>,
    write: Option<String>,
    many: bool,
    optional: bool,
}
pub fn question(title: impl Into<String>, choices: impl IntoIterator<Item = Choice>) -> Question {
    let choices = choices.into_iter().collect();
    Question { title: title.into(), detail: None, choices, write: None, many: false, optional: false }
}
impl Question {
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.detail = Some(s.into());
        self
    }
    /// Several answers.
    pub fn multiple(mut self) -> Self {
        self.many = true;
        self
    }
    /// Shows a Skip button.
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }
    /// Adds a field for an answer in your own words.
    pub fn freeform(mut self, placeholder: impl Into<String>) -> Self {
        self.write = Some(placeholder.into());
        self
    }
    fn error(&self) -> &'static str {
        if self.optional { "Choose an answer or skip this question." } else { "Choose an answer to continue." }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Answer {
    picked: Vec<String>,
    edit: TextEdit,
    skipped: bool,
    bad: bool,
}
impl Answer {
    /// The ids of the chosen answers.
    pub fn picked(&self) -> &[String] {
        &self.picked
    }
    /// What was typed, without spaces at the ends.
    pub fn written(&self) -> &str {
        self.edit.text.trim()
    }
    pub fn skipped(&self) -> bool {
        self.skipped
    }
    fn given(&self) -> bool {
        !self.picked.is_empty() || !self.written().is_empty()
    }
}
/// The step on screen and the answers so far. Keep one per questionnaire.
#[derive(Clone, Debug)]
pub struct State {
    at: usize,
    answers: Vec<Answer>,
}
/// What a move did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Went {
    To(usize),
    /// An answer is missing.
    Bad,
    Done,
    Nowhere,
}
impl State {
    /// Empty answers for this many questions.
    pub fn new(questions: usize) -> Self {
        Self { at: 0, answers: vec![Answer::default(); questions.max(1)] }
    }
    /// The question on screen, from 0.
    pub fn current(&self) -> usize {
        self.at
    }
    pub fn answers(&self) -> &[Answer] {
        &self.answers
    }
    fn here(&mut self) -> &mut Answer {
        let i = self.at.min(self.answers.len() - 1);
        &mut self.answers[i]
    }
    fn pick(&mut self, q: &Question, id: &str) {
        let a = self.here();
        (a.bad, a.skipped) = (false, false);
        if !q.many {
            a.picked = vec![id.into()];
            a.edit = TextEdit::default();
        } else if let Some(i) = a.picked.iter().position(|x| x == id) {
            a.picked.remove(i);
        } else {
            a.picked.push(id.into());
        }
    }
    fn typed(&mut self, q: &Question) {
        let a = self.here();
        if !a.written().is_empty() {
            (a.bad, a.skipped) = (false, false);
            if !q.many {
                a.picked.clear();
            }
        }
    }
    fn back(&mut self) -> Went {
        if self.at == 0 {
            return Went::Nowhere;
        }
        self.at -= 1;
        Went::To(self.at)
    }
    /// Goes on when this question has an answer. The last one checks them all.
    fn next(&mut self, all: &[Question]) -> Went {
        if !self.here().given() {
            self.here().bad = true;
            return Went::Bad;
        }
        self.advance(all)
    }
    fn skip(&mut self, all: &[Question]) -> Went {
        if !all.get(self.at).is_some_and(|q| q.optional) {
            return Went::Nowhere;
        }
        *self.here() = Answer { skipped: true, ..Answer::default() };
        self.advance(all)
    }
    fn advance(&mut self, all: &[Question]) -> Went {
        if self.at + 1 < all.len() {
            self.at += 1;
            return Went::To(self.at);
        }
        let missing = self.answers.iter().zip(all).position(|(a, q)| !a.given() && !(q.optional && a.skipped));
        match missing {
            Some(i) => {
                self.at = i;
                self.answers[i].bad = true;
                Went::Bad
            }
            None => Went::Done,
        }
    }
}

/// Keys that choose an answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shortcuts {
    #[default]
    None,
    Letters,
    Numbers,
}
impl Shortcuts {
    fn name(self, i: usize) -> Option<String> {
        match self {
            Self::Letters if i < 26 => Some(((b'A' + i as u8) as char).to_string()),
            Self::Numbers if i < 9 => Some((i + 1).to_string()),
            _ => None,
        }
    }
}
type Of<S> = Rc<dyn Fn(&mut S) -> &mut State>;
type Done<S> = Rc<dyn Fn(&mut S, &mut Tx)>;
pub struct Questionnaire<S> {
    key: String,
    state: State,
    all: Rc<Vec<Question>>,
    of: Of<S>,
    keys: Shortcuts,
    progress: bool,
    submit: String,
    done: Option<Done<S>>,
}
/// Questions one at a time. `of` finds the [`State`] in the app.
pub fn questionnaire<S: 'static>(
    key: impl Into<String>, state: &State, questions: impl IntoIterator<Item = Question>,
    of: impl Fn(&mut S) -> &mut State + 'static,
) -> Questionnaire<S> {
    Questionnaire {
        key: key.into(),
        state: state.clone(),
        all: Rc::new(questions.into_iter().collect()),
        of: Rc::new(of),
        keys: Shortcuts::None,
        progress: true,
        submit: "Submit".into(),
        done: None,
    }
}
impl<S: 'static> Questionnaire<S> {
    pub fn shortcuts(mut self, k: Shortcuts) -> Self {
        self.keys = k;
        self
    }
    pub fn progress(mut self, on: bool) -> Self {
        self.progress = on;
        self
    }
    pub fn submit_label(mut self, s: impl Into<String>) -> Self {
        self.submit = s.into();
        self
    }
    /// Runs once every question has an answer or was skipped.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.done = Some(Rc::new(f));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let all = self.all;
        let Some(q) = all.get(self.state.at).cloned() else { return col() };
        let q = Rc::new(q);
        let at = self.state.at;
        let answer = self.state.answers.get(at).cloned().unwrap_or_default();
        let (key, of) = (self.key, self.of);
        let small = text_sm(weight::REGULAR);
        // The keys of the answers on a step, in order. The field comes last.
        let stops = {
            let (all, key) = (all.clone(), key.clone());
            Rc::new(move |at: usize| -> Vec<String> {
                let Some(q) = all.get(at) else { return vec![] };
                let mut v: Vec<_> = q.choices.iter().filter(|c| !c.disabled)
                    .map(|c| format!("{key}-{at}-{}", c.id)).collect();
                v.extend(q.write.as_ref().map(|_| format!("{key}-{at}-write")));
                v
            })
        };
        let land: Rc<dyn Fn(&mut S, Went, &mut Tx)> = {
            let (of, stops, done) = (of.clone(), stops.clone(), self.done);
            Rc::new(move |s, went, tx| {
                let to = match went {
                    Went::To(_) | Went::Bad => of(s).at,
                    Went::Done => {
                        if let Some(f) = &done {
                            f(s, tx);
                        }
                        return;
                    }
                    Went::Nowhere => return,
                };
                // Focus follows to the answer that is chosen, or the first.
                let picked = of(s).answers.get(to).and_then(|a| a.picked.first().cloned());
                let keys = stops(to);
                let first = picked.and_then(|p| keys.iter().find(|k| k.ends_with(&format!("-{p}"))).cloned());
                if let Some(k) = first.or_else(|| keys.first().cloned()) {
                    tx.focus_when_shown(k, tx.by_keys());
                }
            })
        };
        let next = {
            let (of, all, land) = (of.clone(), all.clone(), land.clone());
            Rc::new(move |s: &mut S, tx: &mut Tx| {
                let went = of(s).next(&all);
                land(s, went, tx);
            })
        };

        let chosen_any = !answer.picked.is_empty();
        let choices = q.choices.iter().enumerate().map(|(i, c)| {
            let on = answer.picked.contains(&c.id);
            let line = if answer.bad {
                t.destructive
            } else if on {
                t.primary.alpha(0.4)
            } else {
                t.input
            };
            let fill = match (on, t.dark) {
                (true, _) => t.muted,
                (_, true) => t.input.alpha(t.input.a * 0.2),
                _ => t.muted.alpha(0.),
            };
            let drop = if c.detail.is_some() { 2. } else { 1.8 };
            let mark = row().w(16.).h(16.).mt(drop).center().radius(if q.many { 4. } else { radius::FULL });
            let mark = match (on, q.many) {
                (true, true) => mark.fill(t.primary).child(glyph(&lucide::CHECK, 14., t.primary_foreground)),
                (true, false) => {
                    mark.fill(t.primary).child(el().w(8.).h(8.).radius(radius::FULL).fill(t.primary_foreground))
                }
                _ if t.dark => mark.fill(t.input.alpha(0.045)).border(1., t.input),
                _ => mark.border(1., t.input),
            };
            let mut words = col().grow(1.).min_w(0.).gap(4.).child(
                text(c.label.clone()).font(font(14., 19.25, weight::REGULAR)).color(t.foreground).wrap(),
            );
            if let Some(d) = &c.detail {
                words = words.child(text(d.clone()).font(font(14., 19.25, weight::REGULAR)).color(t.muted_foreground).wrap());
            }
            let mut e = row().w_full().min_h(44.).items_start().gap(12.).px(16.).py(14.).radius(radius::MD)
                .fill(fill).border(1., line).child(mark).child(words);
            if let Some(k) = self.keys.name(i) {
                let style = TextStyle::new(10., weight::MEDIUM).lh(10.).mono();
                e = e.child(shadow_xs(
                    row().w(20.).h(20.).mt(drop).center().radius(radius::MD).fill(t.background).border(1., t.input)
                        .child(text(k).font(style).color(t.muted_foreground)).a11y_hidden(),
                ));
            }
            e = eased(focus_ring(shadow_xs(e).shadow_outside(), t));
            if !on {
                e = e.hover_fill(t.muted.alpha(0.5));
            }
            if c.disabled {
                e = e.opacity(0.5);
            }
            let press = {
                let (of, q, id) = (of.clone(), q.clone(), c.id.clone());
                move |s: &mut S, _: &mut Tx| of(s).pick(&q, &id)
            };
            let k = format!("{key}-{at}-{}", c.id);
            if q.many {
                let b = head::Checkbox::new(on, e).label(c.label.clone()).disabled(c.disabled);
                let mut acts = head::Acts::new();
                acts.press_tx(press);
                b.with_acts(acts).build().key(k)
            } else {
                // Tab stops once at a set of single answers: at the chosen one, or the first.
                let stop = on || (!chosen_any && i == 0);
                head::RadioItem::new(c.id.clone(), c.label.clone()).checked(on).disabled(c.disabled)
                    .press_on_return(false).visual(e).on_select_tx(press).build()
                    .tab_index(if stop { 0 } else { -1 }).key(k)
            }
        });
        let mut list = col().w_full().gap(12.).children(choices);
        if !q.many {
            list = list.role("radiogroup").label(q.title.clone());
        } else {
            list = list.role("group").label(q.title.clone());
        }
        // Up and Down go through the answers, and choose when only one can be.
        let step = {
            let (of, all, stops) = (of.clone(), all.clone(), stops.clone());
            Rc::new(move |s: &mut S, down: bool, tx: &mut Tx| {
                let st = of(s);
                let (at, keys) = (st.at, stops(st.at));
                if keys.is_empty() {
                    return;
                }
                let now = keys.iter().position(|k| tx.focused() == Some(k));
                let to = match now {
                    Some(i) if down => (i + 1) % keys.len(),
                    Some(i) => (i + keys.len() - 1) % keys.len(),
                    None => 0,
                };
                let q = &all[at];
                let open: Vec<_> = q.choices.iter().filter(|c| !c.disabled).collect();
                if let (false, Some(c)) = (q.many, open.get(to)) {
                    st.pick(q, &c.id);
                }
                tx.focus(keys[to].clone(), true);
            })
        };
        if let Some(hint) = &q.write {
            let (edit_of, typed_of, typed_q) = (of.clone(), of.clone(), q.clone());
            let (go, step) = (next.clone(), step.clone());
            let bad = answer.bad && q.choices.is_empty();
            let field = text_input(&answer.edit, small).key(format!("{key}-{at}-write")).label(hint.clone())
                .single_line().grow(1.).min_w(0.).h(20.).color(t.foreground)
                .placeholder(hint.clone(), t.muted_foreground)
                .on_edit(move |s: &mut S| {
                    let st = edit_of(s);
                    let i = at.min(st.answers.len() - 1);
                    &mut st.answers[i].edit
                })
                .on_input_change(move |s: &mut S, _| typed_of(s).typed(&typed_q))
                .on_input_key(move |s: &mut S, k: &KeyEvent, tx| match k.key {
                    Key::Up | Key::Down if k.mods == Mods::default() => {
                        step(s, k.key == Key::Down, tx);
                        true
                    }
                    Key::Enter => {
                        go(s, tx);
                        true
                    }
                    _ => false,
                });
            let mut e = row().w_full().h(36.).px(10.).center_y().radius(radius::MD)
                .border(1., if bad { t.destructive } else { t.input })
                .focus_within_ring(3., 0., t.ring.alpha(0.5)).focus_border(t.ring);
            if t.dark {
                e = e.fill(t.input.alpha(0.045));
            }
            list = list.child(shadow_xs(e).shadow_outside().child(field));
        }

        let title = text(q.title.clone()).font(text_base(weight::SEMIBOLD)).color(t.foreground).wrap();
        let mut heading = col().w_full().gap(4.).child(title.role("heading"));
        if let Some(d) = &q.detail {
            heading = heading.child(text(d.clone()).font(small).color(t.muted_foreground).wrap());
        }
        let mut item = col().key(format!("{key}-item-{at}")).w_full().gap(20.).child(heading).child(list);
        if answer.bad {
            let e = text(q.error()).font(small).color(t.destructive).wrap();
            item = item.child(e.key(format!("{key}-error")).live_region(LiveRegion::Assertive));
        }

        let last = at + 1 >= all.len();
        let mut actions = row().w_full().min_h(36.).gap(8.).center_y();
        if at > 0 {
            let (of, land) = (of.clone(), land.clone());
            actions = actions.child(
                button(format!("{key}-previous"), "Previous").variant(Variant::Outline)
                    .on_press(move |s: &mut S, tx| {
                        let went = of(s).back();
                        land(s, went, tx);
                    }).build(t),
            );
        }
        actions = actions.child(el().grow(1.));
        if q.optional {
            let (of, land, all) = (of.clone(), land.clone(), all.clone());
            actions = actions.child(
                button(format!("{key}-skip"), "Skip").variant(Variant::Outline)
                    .on_press(move |s: &mut S, tx| {
                        let went = of(s).skip(&all);
                        land(s, went, tx);
                    }).build(t),
            );
        }
        let go = next.clone();
        actions = actions.child(
            button(format!("{key}-next"), if last { self.submit } else { "Next".into() })
                .on_press(move |s: &mut S, tx| go(s, tx)).build(t),
        );

        let mut e = col().key(key.clone()).w_full().gap(24.).role("form");
        if self.progress {
            let style = text_xs(weight::MEDIUM).features("'tnum' 1");
            let s = format!("Question {} of {}", at + 1, all.len());
            e = e.child(text(s).font(style).color(t.muted_foreground));
        }
        let keys = self.keys;
        e.child(item).child(actions).on_key(move |s: &mut S, k: &KeyEvent, tx| {
            let st = of(s);
            let Some(q) = all.get(st.at) else { return false };
            let plain = k.mods == Mods::default();
            let mine = stops(st.at);
            let focused = tx.focused().and_then(|f| mine.iter().position(|k| k == f));
            let open: Vec<_> = q.choices.iter().filter(|c| !c.disabled).collect();
            match &k.key {
                Key::Enter if k.mods.cmd || k.mods.ctrl => next(s, tx),
                // Return on an answer chooses it, and goes on when it is already chosen.
                Key::Enter if plain && focused.is_some() => {
                    let c = focused.and_then(|i| open.get(i));
                    match c {
                        Some(c) if !st.here().picked.contains(&c.id) => st.pick(q, &c.id),
                        _ => next(s, tx),
                    }
                }
                Key::Up | Key::Down if plain => step(s, k.key == Key::Down, tx),
                Key::Left if plain && st.at > 0 => {
                    let went = st.back();
                    land(s, went, tx);
                }
                Key::Right if plain && st.at + 1 < all.len() && st.here().given() => next(s, tx),
                Key::Text(c) if plain || k.mods.shift => {
                    let c = c.to_uppercase();
                    let Some(i) = (0..q.choices.len()).find(|&i| keys.name(i).is_some_and(|n| n == c)) else {
                        return false;
                    };
                    let c = &q.choices[i];
                    if c.disabled {
                        return false;
                    }
                    st.pick(q, &c.id);
                    tx.focus(format!("{key}-{}-{}", st.at, c.id), true);
                }
                _ => return false,
            }
            true
        })
    }
}
