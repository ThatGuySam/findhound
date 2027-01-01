//! A text field that narrows a list of choices. Pick one, or several that turn into chips.
//! For a button that opens a searchable list, use [`super::command`] with `popover`.
use super::menu::{PAD, grown, landing, panel, plain_scroll, separator_line, solid, state_lens};
use super::select::Choice;
use super::*;
use head::{ComboboxFilter, ComboboxOption, ComboboxSearchKeyOutcome, ComboboxState};
use rune::{Align, BoolHandler, Key, KeyHandler, StateAccess, TextEdit, Tx, TxHandler, col, el, row, text, text_input};
use rune_headless as head;
use std::collections::HashMap;
use std::rc::Rc;

/// What is typed, which row is lit, and whether the list is open.
#[derive(Clone, Default)]
pub struct State {
    inner: ComboboxState,
    /// Typing narrows the list. The label of the current choice does not.
    typed: bool,
}
impl State {
    /// `label` is the text of the current choice, or nothing.
    pub fn new(label: &str) -> Self {
        let mut s = Self::default();
        s.write(label);
        s
    }
    pub fn is_open(&self) -> bool {
        self.inner.is_open()
    }
    fn write(&mut self, label: &str) {
        let focused = self.inner.search().focused;
        let mut edit = TextEdit::new(label);
        edit.focused = focused;
        *self.inner.search_mut() = edit;
        self.typed = false;
    }
    fn open(&mut self, current: Option<&str>, key: &str, tx: &mut Tx) {
        if !self.is_open() {
            let edit = self.inner.search().clone();
            head::toggle_combobox(&mut self.inner, current, key, tx);
            *self.inner.search_mut() = edit;
            self.inner.search_mut().focused = true;
        }
    }
    /// The field keeps the focus and shows `label` again.
    fn close(&mut self, label: &str) {
        let focused = self.inner.search().focused;
        self.inner.close();
        self.inner.search_mut().focused = focused;
        if self.inner.search().text.as_str() != label {
            self.write(label);
        }
        self.typed = false;
    }
}
type Pick = Rc<dyn Fn(StateAccess<'_>, Option<&str>, &mut Tx)>;
pub struct Combobox<'a> {
    key: String,
    name: String,
    now: &'a State,
    lens: head::Lens<State>,
    placeholder: String,
    empty: String,
    choices: Vec<(Choice, usize)>,
    groups: Vec<(Option<String>, bool)>,
    value: Option<String>,
    chips: Option<Vec<String>>,
    width: f32,
    clears: bool,
    disabled: bool,
    invalid: bool,
    pick: Option<Pick>,
    toggle: Option<Pick>,
}
/// `key` must be unique in the window, `name` is what screen readers say.
pub fn combobox<'a, S: 'static>(
    key: impl Into<String>, name: impl Into<String>, now: &'a State,
    f: impl for<'b> Fn(&'b mut S) -> &'b mut State + 'static,
) -> Combobox<'a> {
    Combobox {
        key: key.into(),
        name: name.into(),
        now,
        lens: state_lens(f),
        placeholder: String::new(),
        empty: "No items found.".into(),
        choices: vec![],
        groups: vec![(None, false)],
        value: None,
        chips: None,
        width: 240.,
        clears: false,
        disabled: false,
        invalid: false,
        pick: None,
        toggle: None,
    }
}
impl Combobox<'_> {
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }
    /// Shown when nothing matches.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }
    /// The same choices that a select takes.
    pub fn choices(mut self, all: impl IntoIterator<Item = Choice>) -> Self {
        let group = self.groups.len() - 1;
        self.choices.extend(all.into_iter().map(|c| (c, group)));
        self
    }
    /// A heading for the choices that follow.
    pub fn group(mut self, label: impl Into<String>) -> Self {
        let last = self.groups.len() - 1;
        let line = self.groups[last].1 && self.choices.last().is_none_or(|c| c.1 != last);
        self.groups.push((Some(label.into()), line));
        self
    }
    /// A line above the next group.
    pub fn separator(mut self) -> Self {
        self.groups.push((None, true));
        self
    }
    /// One choice at a time. `f` gets its id, or nothing when the field is emptied.
    pub fn value<S: 'static>(
        mut self, id: Option<&str>, f: impl Fn(&mut S, Option<&str>, &mut Tx) + 'static,
    ) -> Self {
        self.value = id.map(str::to_owned);
        self.pick = Some(Rc::new(move |s: StateAccess<'_>, id: Option<&str>, tx: &mut Tx| f(s.downcast::<S>(), id, tx)));
        self
    }
    /// Several choices, as chips in the field. `f` gets an id to add or to take out.
    pub fn values<S: 'static>(mut self, ids: &[String], f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.chips = Some(ids.to_vec());
        self.toggle = Some(Rc::new(move |s: StateAccess<'_>, id: Option<&str>, tx: &mut Tx| {
            f(s.downcast::<S>(), id.unwrap_or_default(), tx)
        }));
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    /// An X that empties the field takes the arrow's place while there is a choice.
    pub fn clearable(mut self) -> Self {
        self.clears = true;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }
    /// The field. The open list goes on `layer`.
    pub fn build(self, t: &Theme, layer: &mut Vec<El>) -> El {
        let t = *t;
        let (key, lens, now) = (self.key, self.lens, self.now);
        let open = now.is_open() && !self.disabled;
        let many = self.chips.is_some();
        let chips = self.chips.unwrap_or_default();
        let options: Rc<[ComboboxOption]> =
            self.choices.iter().map(|(c, _)| ComboboxOption::new(&c.id, &c.label).disabled(c.disabled)).collect();
        let named: HashMap<String, String> = self.choices.iter().map(|(c, _)| (c.id.clone(), c.label.clone())).collect();
        let label = self.value.as_ref().and_then(|v| named.get(v)).cloned().unwrap_or_default();
        let filter = match now.typed {
            true => ComboboxFilter::predicate(|o, query| {
                o.label.to_lowercase().contains(&query.trim().to_lowercase())
            }),
            false => ComboboxFilter::External,
        };
        let shown = filter.apply(&options, now.inner.search().text.as_str());
        let lit = now.inner.active().and_then(|id| shown.iter().copied().find(|i| options[*i].id == id));
        // Picks `id`. One choice closes the list, several leave it open for the next.
        let choose = {
            let (lens, named) = (lens.clone(), named.clone());
            let (pick, toggle) = (self.pick.clone(), self.toggle.clone());
            move |mut s: StateAccess<'_>, id: &str, tx: &mut Tx| {
                if let Some(f) = &toggle {
                    lens(s.reborrow()).write("");
                    return f(s, Some(id), tx);
                }
                lens(s.reborrow()).close(named.get(id).map_or("", String::as_str));
                if let Some(f) = &pick {
                    f(s, Some(id), tx);
                }
            }
        };

        let field = {
            let (edit, change, keys, blur, press) = (lens.clone(), lens.clone(), lens.clone(), lens.clone(), lens.clone());
            let (key_in, key_at, value) = (key.clone(), key.clone(), self.value.clone());
            let (value_at, value_on) = (self.value.clone(), self.value.clone());
            let (all, go, emptied) = (options.clone(), choose.clone(), self.pick.clone());
            let (shut, back) = (label.clone(), label.clone());
            let (take, last) = (self.toggle.clone(), chips.last().cloned());
            let (key_press, selected) = (key.clone(), chips.clone());
            let mut field = text_input(now.inner.search(), text_sm(weight::REGULAR))
                .key("search")
                .single_line()
                .color(t.foreground)
                .label(self.name.clone())
                .role("combobox")
                .has_popup(rune::HasPopup::Listbox)
                .expanded(open)
                .controls(format!("{key}-popup"))
                .disabled(self.disabled)
                .grow(1.)
                .min_w(if many { 64. } else { 0. })
                .on_edit_handler(rune::EditLens::from_erased(move |s| edit(s).inner.search_mut()))
                .on_input_change_handler(TxHandler::from_erased(move |mut s, tx| {
                    let state = change(s.reborrow());
                    state.open(None, &key_in, tx);
                    state.typed = true;
                    state.inner.step(head::ComboboxEvent::Edited);
                    let empty = state.inner.search().text.is_empty();
                    if let (true, true, Some(f)) = (empty, value.is_some(), &emptied) {
                        f(s, None, tx);
                    }
                }))
                .on_input_press_handler(rune::InputPressHandler::from_erased(move |s, _, tx| {
                    press(s).open(value_on.as_deref(), &key_press, tx);
                    false
                }))
                .on_focus_change_handler(BoolHandler::from_erased(move |s, on, tx| {
                    let state = blur(s);
                    if on || !state.is_open() {
                        return tx.live_only();
                    }
                    state.inner.search_mut().focused = false;
                    state.close(&shut);
                }))
                .on_input_key_handler(KeyHandler::from_erased(move |mut s, ev, tx| {
                    let state = keys(s.reborrow());
                    let plain = ev.mods == rune::Mods::default();
                    if many && head::handle_combobox_search_preview_key(
                        &mut state.inner, &key_at, &selected, false, rune::Direction::Ltr, ev, tx,
                    ) {
                        return true;
                    }
                    let erase = ev.key == Key::Backspace && plain && state.inner.search().text.is_empty();
                    if let (true, Some(f), Some(id)) = (erase, &take, &last) {
                        f(s, Some(id), tx);
                        return true;
                    }
                    if !state.is_open() {
                        let arrow = plain && matches!(ev.key, Key::Down | Key::Up);
                        if arrow {
                            state.open(value_at.as_deref(), &key_at, tx);
                        }
                        return arrow;
                    }
                    if ev.key == Key::Escape {
                        state.close(&back);
                        return true;
                    }
                    if ev.key == Key::Enter && state.inner.active().is_none() {
                        return true;
                    }
                    let config = head::ComboboxSearchKeyConfig { close_on_choose: false, backspace_remove: None };
                    match head::handle_combobox_search_key_with(
                        &mut state.inner, &all, &filter, &key_at, 8, ev, tx, config,
                    ) {
                        ComboboxSearchKeyOutcome::Ignored => false,
                        ComboboxSearchKeyOutcome::Choose(id) => {
                            go(s, &id, tx);
                            true
                        }
                        _ => true,
                    }
                }));
            if !many || chips.is_empty() {
                field = field.placeholder(self.placeholder, t.muted_foreground);
            }
            match lit {
                Some(i) => field.active_descendant(head::combobox_option_key(&key, &options[i].id)),
                None => field,
            }
        };

        // A ghost `icon-xs` button that never takes the focus from the field.
        let small = |id: &str, name: &str, icon: &'static Icon, size: f32, ink: Color| {
            let over = if t.dark { t.accent.alpha(0.5) } else { t.accent };
            let e = row().key(format!("{key}-{id}")).size(24., 24.).center().radius(5.).hover_fill(over);
            let icon = glyph(icon, size, ink);
            // The one on a chip is faint until the pointer is over it.
            let icon = if id == "x" { icon.group_opacity(0.5, 1.) } else { icon };
            let e = eased(e).hover_group().child(icon).role("button").label(name.to_owned());
            e.focusable(false).preserve_focus_on_press(true).disabled(self.disabled)
        };
        let anchor = format!("{key}-field");
        let mut frame = row().key(anchor.clone()).w(self.width).center_y().radius(radius::MD).border(1., t.input);
        frame = match t.dark {
            true => frame.fill(t.input.alpha(0.045)),
            false => frame.fill(t.background),
        };
        frame = shadow_xs(frame);
        // Like any field, it shows its ring for the pointer too.
        let ring = |e: El, ink: Color, a: f32| e.focus_within_ring(3., 0., ink.alpha(a));
        let inside = tx_focused(now);
        frame = if self.invalid {
            let edge = if many && t.dark { t.destructive.alpha(0.5) } else { t.destructive };
            ring(frame.border(1., edge), t.destructive, if t.dark { 0.4 } else { 0.2 })
        } else if inside {
            ring(frame.border(1., t.ring), t.ring, 0.5)
        } else {
            ring(frame, t.ring, 0.5)
        };
        if many {
            let side = if chips.is_empty() { 11. } else { 7. };
            frame = frame.flex_wrap().min_h(36.).gap(6.).px(side).py(6.);
            for id in &chips {
                let words = named.get(id).cloned().unwrap_or_else(|| id.clone());
                let drop = {
                    let (f, id) = (self.toggle.clone(), id.clone());
                    TxHandler::from_erased(move |s, tx| {
                        if let Some(f) = &f {
                            f(s, Some(&id), tx);
                        }
                    })
                };
                let remove = small("x", "", &lucide::X, 12., t.foreground).ml(-4.);
                let remove = head::ComboboxChipRemove::new(
                    &key, id, format!("Remove {words}"), None, self.disabled, Some(drop.clone()),
                ).bind(remove);
                let keys = {
                    let (lens, key, all, id) = (lens.clone(), key.clone(), chips.clone(), id.clone());
                    let words = words.clone();
                    KeyHandler::from_erased(move |mut s, ev, tx| {
                        let at = all.iter().position(|c| *c == id).unwrap_or(0);
                        let labels = head::ComboboxLabels::new();
                        let state = &mut lens(s.reborrow()).inner;
                        match head::handle_combobox_chip_key(state, &key, &all, at, &words, &labels, ev, tx) {
                            head::ComboboxChipKeyOutcome::Ignored => false,
                            head::ComboboxChipKeyOutcome::Remove(_) => {
                                drop.call(s, tx);
                                true
                            }
                            _ => true,
                        }
                    })
                };
                let chip = row()
                    .key(head::combobox_chip_key(&key, id))
                    .h(22.)
                    .center_y()
                    .gap(4.)
                    .pl(6.)
                    .radius(radius::SM)
                    .fill(t.muted)
                    .focusable(!self.disabled)
                    .label(words.clone())
                    .focus_ring(3., 0., t.ring.alpha(0.5))
                    .on_key_handler(keys)
                    .child(text(words).font(text_xs(weight::MEDIUM)).color(t.foreground))
                    .child(remove);
                frame = frame.child(chip);
            }
            frame = frame.child(field);
        } else {
            let x = self.clears && self.value.is_some();
            let end = if x {
                let (lens, f) = (lens.clone(), self.pick.clone());
                small("clear", "Clear", &lucide::X, 16., t.muted_foreground).on_press(TxHandler::from_erased(
                    move |mut s, tx| {
                        lens(s.reborrow()).write("");
                        if let Some(f) = &f {
                            f(s, None, tx);
                        }
                    },
                ))
            } else {
                let (lens, back, value, at) = (lens.clone(), label.clone(), self.value.clone(), key.clone());
                small("arrow", "Show choices", &lucide::CHEVRON_DOWN, 16., t.muted_foreground).on_press(
                    TxHandler::from_erased(move |s, tx| {
                        let state = lens(s);
                        if state.is_open() {
                            return state.close(&back);
                        }
                        state.open(value.as_deref(), &at, tx);
                        tx.focus_in(head::content_key(&at), "search", false);
                    }),
                )
            };
            frame = frame.h(36.).pl(13.).pr(6.).gap(8.).child(field).child(end);
        }
        if self.disabled {
            frame = frame.opacity(0.5);
        }
        if open {
            let mut list = col().items_stretch().padding(if shown.is_empty() { 0. } else { PAD });
            let mut group = 0;
            let mut tall = 2. * PAD;
            for (place, &i) in shown.iter().enumerate() {
                let (c, g) = &self.choices[i];
                if *g != group {
                    group = *g;
                    let (heading, line) = &self.groups[group];
                    if *line && place > 0 {
                        list = list.child(separator_line(&t));
                        tall += 9.;
                    }
                    if let Some(h) = heading {
                        let words = text(h.clone()).font(text_xs(weight::REGULAR)).color(t.muted_foreground);
                        list = list.child(row().px(8.).py(6.).child(words));
                        tall += 28.;
                    }
                }
                tall += 32.;
                let on = lit == Some(i);
                let picked = self.value.as_ref() == Some(&c.id) || chips.contains(&c.id);
                let (hover, go, id, lit_id) = (lens.clone(), choose.clone(), c.id.clone(), c.id.clone());
                let mut e = option(c, picked, &t)
                    .key(head::combobox_option_key(&key, &c.id))
                    .role("option")
                    .label(c.label.clone())
                    .checked(picked)
                    .preserve_focus_on_press(true)
                    .disabled(c.disabled)
                    .motion(rune::Spring::NONE);
                if on {
                    e = e.fill(t.accent);
                }
                if c.disabled {
                    e = e.opacity(0.5);
                } else {
                    e = e
                        .on_press(TxHandler::from_erased(move |s, tx| go(s, &id, tx)))
                        .focusable(false)
                        .on_hover_change_handler(BoolHandler::from_erased(move |s, inside, tx| {
                            if !inside || on {
                                return tx.live_only();
                            }
                            let id = lit_id.clone();
                            hover(s).inner.step(head::ComboboxEvent::Highlight { id, reveal: false });
                        }));
                }
                list = list.child(e);
            }
            if shown.is_empty() {
                let words = text(self.empty).font(text_sm(weight::REGULAR)).color(t.muted_foreground);
                list = list.child(row().center().py(8.).child(words));
            }
            let wide = if many { self.width } else { self.width + 28. };
            // A ring, not a border: it lies outside the box.
            let ring = Shadow { spread: 1., color: t.foreground.alpha(0.1), ..shade(0., 0., 1., 0.1) };
            let list = col().items_stretch().shrink().min_h(0.).max_h(252.).scroll(plain_scroll()).scroll_margin(4.).child(list);
            let side = landing(Side::Bottom, rune::memo::window_layout(&anchor), tall.min(252.), 6.);
            let e = shadow_md(panel(&t).border(0., t.popover).box_shadow(ring))
                .key(format!("{key}-popup"))
                .role("listbox")
                .label(self.name)
                .w(wide)
                .child(list);
            let place = head::FloatingPlacement::new(head::Placement::BottomStart).gap(6.);
            layer.push(grown(place.apply(solid(e), &anchor), side, Align::Start, 0.1));
        }
        // The headless helpers look for the field here.
        el().key(head::content_key(&key)).w(self.width).child(frame)
    }
}
fn tx_focused(now: &State) -> bool {
    now.inner.search().focused
}
fn option(c: &Choice, on: bool, t: &Theme) -> El {
    let words = text(c.label.clone()).font(text_sm(weight::REGULAR)).color(t.popover_foreground);
    let e = row()
        .center_y()
        .gap(8.)
        .radius(radius::SM)
        .pl(8.)
        .pr(32.)
        .py(6.)
        .children(c.lead.clone().map(|l| l.a11y_hidden()))
        .child(words.truncate().shrink().a11y_hidden());
    if !on {
        return e;
    }
    let check = glyph(&lucide::CHECK, 16., t.popover_foreground);
    e.child(row().size(16., 16.).center().child(check).pin(None, Some(8.), Some(8.), None))
}

#[cfg(test)]
mod tests {
    use super::super::{menu::bench::*, select::choice};
    use super::*;

    #[derive(Default)]
    struct App {
        one: State,
        many: State,
        value: Option<String>,
        picks: Vec<String>,
    }
    fn view(a: &App, _: &mut rune::Cx<App>) -> El {
        let t = Theme::new(false);
        let all = || ["Apple", "Banana", "Cherry"].map(|f| choice(f, f));
        let mut layer = vec![];
        let one = combobox("one", "Fruit", &a.one, |a: &mut App| &mut a.one)
            .choices(all())
            .value(a.value.as_deref(), |a: &mut App, id, _| a.value = id.map(Into::into))
            .build(&t, &mut layer);
        let many = combobox("many", "Fruits", &a.many, |a: &mut App| &mut a.many)
            .choices(all())
            .values(&a.picks, |a: &mut App, id, _| match a.picks.iter().position(|p| p == id) {
                Some(at) => drop(a.picks.remove(at)),
                None => a.picks.push(id.into()),
            })
            .build(&t, &mut layer);
        let page = col().padding(20.).gap(200.).items_start().size(800., 600.).child(one).child(many);
        head::root(page, layer)
    }
    fn at(w: &mut Window<App>, [x, y]: [f32; 2]) {
        w.pointer_move(x, y);
        w.pointer_down(x, y);
        w.pointer_up(x, y);
        settle(w);
    }
    #[test]
    fn one_choice_fills_the_field() {
        let mut w = window(App::default(), view);
        tap(&mut w, "one-field");
        assert!(w.state.one.is_open());
        press(&mut w, &[Key::Text("a".into()), Key::Text("n".into())]);
        assert!(place(&w, "one-option-Banana").is_some() && place(&w, "one-option-Cherry").is_none());
        press(&mut w, &[Key::Down, Key::Enter]);
        assert_eq!((w.state.value.as_deref(), w.state.one.is_open()), (Some("Banana"), false));
        assert_eq!(w.state.one.inner.search().text.as_str(), "Banana");
        // Opening again shows everything, and leaving puts the label back.
        press(&mut w, &[Key::Down]);
        assert!(place(&w, "one-option-Cherry").is_some());
        press(&mut w, &[Key::Backspace]);
        at(&mut w, [700., 560.]);
        assert!(!w.state.one.is_open());
        assert_eq!(w.state.one.inner.search().text.as_str(), "Banana");
        tap(&mut w, "one-arrow");
        assert!(w.state.one.is_open());
        tap(&mut w, "one-option-Cherry");
        assert_eq!((w.state.value.as_deref(), w.state.one.is_open()), (Some("Cherry"), false));
    }
    #[test]
    fn several_choices_become_chips() {
        let mut w = window(App::default(), view);
        tap(&mut w, "many-field");
        tap(&mut w, "many-option-Apple");
        tap(&mut w, "many-option-Cherry");
        assert!(w.state.many.is_open());
        assert_eq!(w.state.picks, ["Apple", "Cherry"]);
        tap(&mut w, &head::combobox_chip_remove_key("many", "Apple"));
        assert_eq!(w.state.picks, ["Cherry"]);
        press(&mut w, &[Key::Backspace]);
        assert!(w.state.picks.is_empty());
        press(&mut w, &[Key::Escape]);
        assert!(!w.state.many.is_open());
    }
}
