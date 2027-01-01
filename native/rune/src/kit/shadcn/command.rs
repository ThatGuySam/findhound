//! A search field over a list of commands: on the page, in a dialog, or in a popover.
use super::menu::{Entry, Item, Kind, Rows, grown, landing, plain_scroll, rows, separator_line, shortcut_text, state_lens};
use super::*;
use head::{ComboboxEvent, ComboboxFilter, ComboboxOption, ComboboxSearchKeyOutcome, ComboboxState};
use rune::{Align, KeyHandler, Key, StateAccess, Tx, TxHandler, col, el, row, text, text_input};
use rune_headless as head;
use std::rc::Rc;

/// What is typed and which row is lit.
#[derive(Clone)]
pub struct State(ComboboxState);
impl Default for State {
    fn default() -> Self {
        let mut s = ComboboxState::default();
        // The list is always open here.
        s.step(ComboboxEvent::Toggle { current: None });
        s.search_mut().focused = false;
        Self(s)
    }
}
impl State {
    pub fn query(&self) -> &str {
        self.0.search().text.as_str()
    }
    /// Starts over, as a dialog does each time it opens.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
pub struct Command<'a> {
    key: String,
    now: &'a State,
    lens: head::Lens<State>,
    placeholder: String,
    empty: String,
    rows: Rows,
    max_h: f32,
    framed: bool,
}
/// `key` must be unique in the window. Rows come from [`menu`](super::menu): labels, items with
/// icons and shortcuts, separators. A checkbox row shows its check at the end.
pub fn command<'a, S: 'static>(
    key: impl Into<String>, now: &'a State, f: impl for<'b> Fn(&'b mut S) -> &'b mut State + 'static,
) -> Command<'a> {
    Command {
        key: key.into(),
        now,
        lens: state_lens(f),
        placeholder: "Type a command or search...".into(),
        empty: "No results found.".into(),
        rows: rows(),
        max_h: 300.,
        framed: false,
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Fit {
    Page,
    Dialog,
}
impl Command<'_> {
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }
    /// Shown when nothing matches.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }
    pub fn rows(mut self, r: Rows) -> Self {
        self.rows = r;
        self
    }
    pub fn max_height(mut self, h: f32) -> Self {
        self.max_h = h;
        self
    }
    /// With a border, large corners and a shadow, for a command list that stands on a page.
    pub fn framed(mut self) -> Self {
        self.framed = true;
        self
    }
    pub fn build(self, t: &Theme) -> El {
        self.body(Fit::Page, None, t)
    }
    /// In the middle of the window, over a dimmed page. Escape, a press outside, the X and a
    /// chosen row all call `close`.
    pub fn dialog<S: 'static>(
        self, open: bool, close: impl Fn(&mut S, &mut Tx) + 'static, t: &Theme, layer: &mut Vec<El>,
    ) {
        if !open {
            return;
        }
        let close = TxHandler::new(close);
        let key = self.key.clone();
        let shut = glyph(&lucide::X, 16., t.foreground);
        let ring = |e: El| e.focus_ring(2., 2., t.ring);
        let shut = ring(row().size(16., 16.).radius(radius::XS).hover_group().child(shut.group_opacity(0.7, 1.)))
            .key(format!("{key}-close"))
            .pin(None, Some(17.), Some(17.), None);
        let mut acts = head::Acts::new();
        acts.press_handler(close.clone());
        let shut = head::Button::new(shut).label("Close").with_acts(acts).build();
        let body = self.body(Fit::Dialog, Some(close.clone()), t).clip_rounded(radius::LG).child(shut);
        let panel = body.w_full().max_w(512.).radius(radius::LG).border(1., t.border);
        let timing = pop_curve(0.2);
        let fade = el().fill(rgb(0).alpha(0.5)).transition(Transition::opacity());
        head::Dialog::new(key)
            .open(true)
            .label("Command Palette")
            .description("Search for a command to run...")
            .content(shadow_lg(panel))
            .scrim(fade.transition_motion(timing, timing))
            .layer_box(
                col()
                    .center()
                    .px(16.)
                    .transition(Transition::scale(0.95))
                    .transition_motion(timing, timing),
            )
            .on_close_handler(close)
            .build(layer);
    }
    /// Below the element `anchor`, as wide as `width`. This and a button make the classic
    /// searchable select.
    pub fn popover<S: 'static>(
        self, open: bool, anchor: &str, width: f32, close: impl Fn(&mut S, &mut Tx) + 'static, t: &Theme,
        layer: &mut Vec<El>,
    ) {
        if !open {
            return;
        }
        let close = TxHandler::new(close);
        let key = self.key.clone();
        let tall = self.max_h + 36.;
        let body = self.body(Fit::Page, Some(close.clone()), t).w(width).border(1., t.border);
        let body = shadow_md(body).key(format!("{key}-popover")).role("dialog").focus_return(anchor);
        let body = head::Dismiss::modal_handler(head::scrim_key(&key), close).mount_anchored(body, anchor, layer);
        let body = head::FloatingPlacement::new(head::Placement::BottomStart).gap(4.).apply(body, anchor);
        let side = landing(Side::Bottom, rune::memo::window_layout(anchor), tall, 4.);
        layer.push(grown(body, side, Align::Start, 0.15));
    }
    fn body(self, fit: Fit, close: Option<TxHandler>, t: &Theme) -> El {
        let key = self.key;
        let big = fit == Fit::Dialog;
        // A group is a heading and the rows after it, up to the next heading or separator.
        let mut groups: Vec<(Option<String>, bool)> = vec![(None, false)];
        let mut items: Vec<(Item, usize)> = vec![];
        for e in self.rows.0 {
            match e {
                Entry::Item(i) => items.push((*i, groups.len() - 1)),
                Entry::Separator => groups.push((None, true)),
                Entry::Label(l, _) => {
                    let last = groups.len() - 1;
                    let line = groups[last].1 && items.last().is_none_or(|i| i.1 != last);
                    groups.push((Some(l), line));
                }
            }
        }
        let options: Rc<[ComboboxOption]> =
            items.iter().map(|(i, _)| ComboboxOption::new(&i.id, &i.label).disabled(i.disabled)).collect();
        let of: Vec<usize> = items.iter().map(|i| i.1).collect();
        // The best match comes first, and brings its group along.
        let filter = ComboboxFilter::custom(move |all, query| {
            let found = head::filter_combobox_options(all, query);
            let mut order = vec![];
            for i in &found {
                if !order.contains(&of[*i]) {
                    order.push(of[*i]);
                }
            }
            order.iter().flat_map(|g| found.iter().copied().filter(|i| of[*i] == *g).collect::<Vec<_>>()).collect()
        });
        let query = self.now.query();
        let shown = filter.apply(&options, query);
        let lit = self.now.0.active_index(&options, &shown);
        let acts: Rc<[(Option<TxHandler>, bool)]> = items.iter().map(|(i, _)| (i.act.clone(), i.keep_open)).collect();
        let run = {
            let options = options.clone();
            move |mut s: StateAccess<'_>, id: &str, tx: &mut Tx| {
                let Some(at) = options.iter().position(|o| o.id == id) else { return };
                let (act, keep) = &acts[at];
                if let Some(act) = act {
                    act.call(s.reborrow(), tx);
                }
                if let (Some(close), false) = (&close, keep) {
                    close.call(s, tx);
                }
            }
        };

        let edit = self.lens.clone();
        let (lens, opts, sieve, at) = (self.lens.clone(), options.clone(), filter.clone(), key.clone());
        let (lens_key, opts_key, at_key, go) = (self.lens.clone(), options.clone(), key.clone(), run.clone());
        let field = text_input(self.now.0.search(), text_sm(weight::REGULAR))
            .key("search")
            .single_line()
            .placeholder(self.placeholder.clone(), t.muted_foreground)
            .color(t.popover_foreground)
            .label(self.placeholder)
            .role("combobox")
            .expanded(true)
            .controls(format!("{key}-list"))
            .grow(1.)
            .min_w(0.)
            .on_edit_handler(rune::EditLens::from_erased(move |s| edit(s).0.search_mut()))
            .on_input_change_handler(TxHandler::from_erased(move |s, tx| {
                head::on_combobox_search_change(&mut lens(s).0, &opts, &sieve, &at, tx);
            }))
            .on_input_key_handler(KeyHandler::from_erased(move |mut s, ev, tx| {
                if ev.key == Key::Escape {
                    return false;
                }
                let config = head::ComboboxSearchKeyConfig { close_on_choose: false, backspace_remove: None };
                let state = &mut lens_key(s.reborrow()).0;
                match head::handle_combobox_search_key_with(state, &opts_key, &filter, &at_key, 8, ev, tx, config) {
                    ComboboxSearchKeyOutcome::Ignored => false,
                    ComboboxSearchKeyOutcome::Choose(id) => {
                        go(s, &id, tx);
                        true
                    }
                    _ => true,
                }
            }));
        let mut field = if let Some(i) = lit {
            field.active_descendant(head::combobox_option_key(&key, &options[i].id))
        } else {
            field
        };
        if big {
            field = field.autofocus();
        }
        let top = row()
            .center_y()
            .gap(8.)
            .h(if big { 47. } else { 35. })
            .px(12.)
            .child(glyph(&lucide::SEARCH, 16., t.popover_foreground).opacity(0.5))
            .child(field);

        let mut list = col().items_stretch();
        let searching = !query.trim().is_empty();
        let pad = if big { 8. } else { 4. };
        let mut drawn: Option<(usize, El)> = None;
        let mut first = true;
        for &i in &shown {
            let (item, group) = &items[i];
            if drawn.as_ref().is_none_or(|d| d.0 != *group) {
                list = list.children(drawn.take().map(|d| d.1));
                let (heading, line) = &groups[*group];
                if *line && !searching && !first {
                    list = list.child(el().h(1.).fill(t.border).role("separator"));
                }
                let mut g = col().key(format!("group{group}")).role("group").items_stretch().px(pad).py(4.);
                if big {
                    // `not([hidden]) ~ [cmdk-group]: pt-0` and no space below.
                    g = g.pt(if first || (*line && !searching) { 4. } else { 0. });
                }
                if let Some(h) = heading {
                    let words = text(h.clone()).font(text_xs(weight::MEDIUM)).color(t.muted_foreground);
                    g = g.label(h.clone()).child(row().px(8.).py(6.).child(words).a11y_hidden());
                }
                drawn = Some((*group, g));
                first = false;
            }
            let (hover, id, choose) = (self.lens.clone(), item.id.clone(), run.clone());
            let on = lit == Some(i);
            let mut e = command_row(item, on, big, t)
                .key(head::combobox_option_key(&key, &item.id))
                .role("option")
                .label(item.label.clone())
                .checked(item.kind == Kind::Checkbox(true))
                .preserve_focus_on_press(true)
                .disabled(item.disabled);
            if !item.disabled {
                let lit_id = id.clone();
                e = e
                    .on_press(TxHandler::from_erased(move |s, tx| choose(s, &id, tx)))
                    .focusable(false)
                    .on_hover_change_handler(rune::BoolHandler::from_erased(move |s, inside, tx| {
                        if !inside || on {
                            return tx.live_only();
                        }
                        let id = lit_id.clone();
                        hover(s).0.step(ComboboxEvent::Highlight { id, reveal: false });
                    }));
            }
            if let Some((g, made)) = drawn.take() {
                drawn = Some((g, made.child(e)));
            }
        }
        list = list.children(drawn.map(|d| d.1));
        if shown.is_empty() {
            let words = text(self.empty).font(text_sm(weight::REGULAR)).color(t.popover_foreground);
            list = list.child(row().center().py(24.).child(words));
        }
        let list = col()
            .key(format!("{key}-list"))
            .role("listbox")
            .items_stretch()
            .shrink()
            .min_h(0.)
            .max_h(self.max_h)
            .scroll(plain_scroll())
            .scroll_margin(4.)
            .child(list);
        let body = col()
            .key(head::content_key(&key))
            .items_stretch()
            .radius(radius::MD)
            .fill(t.popover)
            .child(top)
            .child(el().h(1.).fill(t.border))
            .child(list);
        if self.framed { shadow_md(body.radius(radius::LG).border(1., t.border)) } else { body }
    }
}
/// `gap-2 rounded-sm px-2 py-1.5 text-sm`, and `py-3` in a dialog.
fn command_row(i: &Item, on: bool, big: bool, t: &Theme) -> El {
    let ink = if on { t.accent_foreground } else { t.popover_foreground };
    let size = if big { 20. } else { 16. };
    let words = text(i.label.clone()).font(text_sm(weight::REGULAR)).color(ink).truncate().shrink();
    let lead = row().center_y().gap(8.).shrink().children(i.lead(t.muted_foreground, size)).child(words);
    let mut e = row()
        .center_y()
        .justify_between()
        .gap(8.)
        .radius(radius::SM)
        .px(8.)
        .py(if big { 12. } else { 6. })
        .motion(rune::Spring::NONE)
        .child(lead.a11y_hidden());
    if on {
        e = e.fill(t.accent);
    }
    if let Some(s) = &i.shortcut {
        e = e.child(shortcut_text(s.clone(), t).a11y_hidden());
    }
    if i.kind == Kind::Checkbox(true) {
        e = e.child(glyph(&lucide::CHECK, size, t.muted_foreground));
    }
    if i.disabled { e.opacity(0.5) } else { e }
}

#[cfg(test)]
mod tests {
    use super::super::menu::{self, bench::*};
    use super::*;

    #[derive(Default)]
    struct App {
        now: State,
        open: bool,
        log: Vec<String>,
    }
    fn view(a: &App, _: &mut rune::Cx<App>) -> El {
        let says = |id: &'static str| {
            menu::item(id, id).on_select(move |a: &mut App, _| a.log.push(id.to_owned()))
        };
        let rows = menu::rows()
            .label("One")
            .item(says("calendar"))
            .item(says("calculator").disabled(true))
            .separator()
            .label("Two")
            .item(says("profile"))
            .item(says("billing"));
        let mut layer = vec![];
        command("c", &a.now, |a: &mut App| &mut a.now).rows(rows).dialog(
            a.open,
            |a: &mut App, _| a.open = false,
            &Theme::new(false),
            &mut layer,
        );
        let face = row().key("button").size(80., 32.).on_press(|a: &mut App| {
            a.now.clear();
            a.open = true;
        });
        let page = head::Button::new(face).label("Open").build();
        head::root(col().padding(20.).items_start().size(800., 600.).child(page), layer)
    }
    fn write(w: &mut Window<App>, words: &str) {
        for c in words.chars() {
            press(w, &[Key::Text(c.to_string())]);
        }
    }
    #[test]
    fn typing_narrows_and_keys_choose() {
        let mut w = window(App::default(), view);
        press(&mut w, &[Key::Tab, Key::Enter]);
        assert_eq!(focused(&w), "search");
        press(&mut w, &[Key::Down, Key::Enter]);
        assert_eq!((w.state.log.join(" "), w.state.open), ("profile".into(), false));
        assert_eq!(focused(&w), "button");
        press(&mut w, &[Key::Enter]);
        write(&mut w, "bil");
        assert_eq!(w.state.now.query(), "bil");
        assert!(place(&w, "c-option-profile").is_none());
        press(&mut w, &[Key::Enter, Key::Enter]);
        assert_eq!((w.state.log.join(" "), w.state.now.query()), ("profile billing".into(), ""));
        write(&mut w, "zzz");
        press(&mut w, &[Key::Enter, Key::Escape]);
        assert_eq!((w.state.log.len(), w.state.open), (2, false));
        assert_eq!(focused(&w), "button");
    }
}
