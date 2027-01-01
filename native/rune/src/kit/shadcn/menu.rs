//! The rows that dropdown menus, context menus and menubars share, and the surface they sit on.
//! Build them with [`rows`], then give them to one of those menus.
use super::*;
use head::MenuState;
use rune::{Align, BoolHandler, Key, KeyHandler, StateAccess, Tx, TxHandler, col, el, row, spacer, text};
use rune_headless as head;
use std::rc::Rc;
use std::time::Duration;

/// From the edge of a menu to its rows: `p-1` inside a 1 point border.
pub(super) const PAD: f32 = 5.;
const SUB_DELAY: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Plain,
    Checkbox(bool),
    Radio(bool),
}
/// One row. Make it with [`item`], [`checkbox`], [`radio`] or [`sub`].
pub struct Item {
    pub(super) id: String,
    pub(super) label: String,
    lead: Option<Lead>,
    pub(super) shortcut: Option<String>,
    pub(super) kind: Kind,
    destructive: bool,
    inset: bool,
    pub(super) disabled: bool,
    pub(super) keep_open: bool,
    pub(super) act: Option<TxHandler>,
    sub: Option<Rows>,
}
enum Lead {
    Icon(&'static Icon),
    El(El),
}
/// A row that does something. `id` must be unique in its menu.
pub fn item(id: impl Into<String>, label: impl Into<String>) -> Item {
    Item {
        id: id.into(),
        label: label.into(),
        lead: None,
        shortcut: None,
        kind: Kind::Plain,
        destructive: false,
        inset: false,
        disabled: false,
        keep_open: false,
        act: None,
        sub: None,
    }
}
/// A row with a check mark while `on`.
pub fn checkbox(id: impl Into<String>, label: impl Into<String>, on: bool) -> Item {
    Item { kind: Kind::Checkbox(on), ..item(id, label) }
}
/// A row with a dot while `on`: one of several choices.
pub fn radio(id: impl Into<String>, label: impl Into<String>, on: bool) -> Item {
    Item { kind: Kind::Radio(on), ..item(id, label) }
}
/// A row that opens more rows beside it. The menu needs `state` for this.
pub fn sub(id: impl Into<String>, label: impl Into<String>, rows: Rows) -> Item {
    Item { sub: Some(rows), ..item(id, label) }
}
impl Item {
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.lead = Some(Lead::Icon(i));
        self
    }
    /// Any element in the icon's place, such as an app icon.
    pub fn picture(mut self, e: El) -> Self {
        self.lead = Some(Lead::El(e));
        self
    }
    /// Shown at the end of the row. The app still has to handle the keys.
    pub fn shortcut(mut self, keys: impl Into<String>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }
    /// Starts where the labels of checkbox and radio rows start.
    pub fn inset(mut self) -> Self {
        self.inset = true;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// The menu stays open after a press.
    pub fn keep_open(mut self) -> Self {
        self.keep_open = true;
        self
    }
    /// The icon, drawn in `ink` unless it is the app's own element.
    pub(super) fn lead(&self, ink: Color, size: f32) -> Option<El> {
        Some(match self.lead.as_ref()? {
            Lead::Icon(icon) => glyph(icon, size, ink),
            Lead::El(e) => e.clone().a11y_hidden(),
        })
    }
    pub fn on_select<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.act = Some(TxHandler::new(f));
        self
    }
}
pub(super) enum Entry {
    Item(Box<Item>),
    Label(String, bool),
    Separator,
}
/// What a menu shows, from top to bottom.
#[derive(Default)]
pub struct Rows(pub(super) Vec<Entry>);
pub fn rows() -> Rows {
    Rows::default()
}
impl Rows {
    pub fn item(mut self, i: Item) -> Self {
        self.0.push(Entry::Item(Box::new(i)));
        self
    }
    pub fn items(mut self, all: impl IntoIterator<Item = Item>) -> Self {
        self.0.extend(all.into_iter().map(|i| Entry::Item(Box::new(i))));
        self
    }
    /// The rows of both, one after the other.
    pub fn and(mut self, more: Rows) -> Self {
        self.0.extend(more.0);
        self
    }
    /// A heading. The rows after it form its group.
    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.0.push(Entry::Label(text.into(), false));
        self
    }
    pub fn inset_label(mut self, text: impl Into<String>) -> Self {
        self.0.push(Entry::Label(text.into(), true));
        self
    }
    pub fn separator(mut self) -> Self {
        self.0.push(Entry::Separator);
        self
    }
    /// One radio row for each `(id, label)`. `f` gets the id that was picked.
    pub fn radios<S: 'static>(
        self, current: &str, all: &[(&str, &str)], f: impl Fn(&mut S, &str) + Clone + 'static,
    ) -> Self {
        let made: Vec<_> = all
            .iter()
            .map(|(id, label)| {
                let (f, id) = (f.clone(), id.to_string());
                radio(id.clone(), *label, id == current).on_select(move |s: &mut S, _| f(s, &id))
            })
            .collect();
        self.items(made)
    }
    fn height(&self) -> f32 {
        let one = |e: &Entry| if matches!(e, Entry::Separator) { 9. } else { 32. };
        self.0.iter().map(one).sum::<f32>() + 2. * PAD
    }
}

/// What differs between the menus that share these rows.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Style {
    Dropdown,
    Context,
    Menubar,
}
pub(super) enum At {
    Key(String),
    Point(f32, f32),
}
pub(super) type StateLens = head::Lens<MenuState>;
/// Reaches into the app's state for the part that a component keeps there.
pub(super) fn state_lens<S: 'static, T: 'static>(
    f: impl for<'a> Fn(&'a mut S) -> &'a mut T + 'static,
) -> head::Lens<T> {
    pinned(move |s| f(s.downcast::<S>()))
}
pub(super) fn pinned<T: 'static>(
    f: impl for<'a> Fn(StateAccess<'a>) -> &'a mut T + 'static,
) -> head::Lens<T> {
    Rc::new(f)
}
/// An open menu, ready to go on the window's top layer.
pub(super) struct Mount {
    pub key: String,
    pub rows: Rows,
    pub style: Style,
    pub at: At,
    pub side: Side,
    pub align: Align,
    pub gap: f32,
    pub shift: f32,
    pub min_w: f32,
    pub width: Option<f32>,
    pub name: Option<String>,
    pub numbers: bool,
    pub state: Option<(Vec<String>, StateLens)>,
    pub close: TxHandler,
    pub return_to: Option<String>,
    /// What is around the menu still reacts to the pointer.
    pub passive: bool,
    /// Runs when an arrow leaves the menu sideways. A menubar moves on to its neighbour.
    pub sideways: Option<BoolHandler>,
}
/// The key of the surface of the menu `key`. Its rows are `{key}-menu-item-{id}`.
pub(super) fn surface_key(key: &str) -> String {
    format!("{key}-menu")
}

struct Ctx<'a> {
    t: &'a Theme,
    style: Style,
    close: TxHandler,
    lens: Option<StateLens>,
    open: Vec<String>,
}

/// Puts the menu and its open submenus on `layer`.
pub(super) fn mount(m: Mount, t: &Theme, layer: &mut Vec<El>) {
    let (open, lens) = m.state.map_or((vec![], None), |(o, l)| (o, Some(l)));
    let cx = Ctx { t, style: m.style, close: m.close.clone(), lens, open };
    let mut subs = vec![];
    let tall = m.rows.height();
    let mut e = surface(&cx, &m.key, None, m.rows, m.numbers, m.sideways, &mut subs);
    e = shadow_md(e).min_w(m.min_w);
    if let Some(w) = m.width {
        e = e.w(w);
    }
    if let Some(name) = m.name {
        e = e.label(name);
    }
    let scope = match &m.at {
        At::Key(k) => k.clone(),
        At::Point(..) => surface_key(&m.key),
    };
    let back = m.return_to.or_else(|| match &m.at {
        At::Key(k) => Some(k.clone()),
        At::Point(..) => None,
    });
    if let Some(k) = &back {
        e = e.focus_return(k.as_str());
    }
    let scrim = head::scrim_key(&m.key);
    e = if m.passive {
        let shield = head::scrim_handler(scrim, m.close.clone()).hover_passes_below();
        layer.push(shield.anchored_backdrop(scope.as_str()));
        solid(e).chain_on_escape_handler(m.close)
    } else {
        head::Dismiss::modal_handler(scrim, m.close).mount_anchored(e, &scope, layer)
    };
    let place = head::FloatingPlacement::new(head::Placement::from_parts(m.side, m.align)).gap(m.gap);
    e = match &m.at {
        At::Key(k) => match (m.shift != 0.).then(|| rune::memo::window_layout(k)).flatten() {
            Some([x, y, w, h]) => place.scope(k.as_str()).apply_rect(e, [x + m.shift, y, w, h]),
            None => place.apply(e, k),
        },
        At::Point(x, y) => place.apply_rect(e, [*x, *y, 0., 0.]),
    };
    let from = match &m.at {
        At::Key(k) => rune::memo::window_layout(k),
        At::Point(x, y) => Some([*x, *y, 0., 0.]),
    };
    layer.push(grown(e, landing(m.side, from, tall, m.gap), m.align, 0.15));
    for s in subs {
        let s = if m.passive { solid(s) } else { s };
        layer.push(match &back {
            Some(k) => s.focus_return(k.as_str()),
            None => s,
        });
    }
}
/// Takes the presses that land between its rows, and keeps the focus where it is.
pub(super) fn solid(e: El) -> El {
    e.hit().on_press(TxHandler::any(|tx| tx.live_only())).preserve_focus_on_press(true)
}
/// The side that a surface `tall` points high ends up on: the other one when it doesn't fit.
pub(super) fn landing(side: Side, from: Option<[f32; 4]>, tall: f32, gap: f32) -> Side {
    let (Some([_, y, _, h]), Some((_, window))) = (from, rune::memo::window_size()) else {
        return side;
    };
    let (above, below) = (y - gap, window - y - h - gap);
    match side {
        Side::Bottom if tall > below && above > below => Side::Top,
        Side::Top if tall > above && below > above => Side::Bottom,
        s => s,
    }
}
/// [`popped`], growing from the corner that the surface is aligned to, as Radix does.
pub(super) fn grown(e: El, side: Side, align: Align, secs: f32) -> El {
    let along = match align {
        Align::Start => 0.,
        Align::End => 1.,
        _ => 0.5,
    };
    let (anchor, offset) = match side {
        Side::Top => (Vec2::new(along, 1.), Vec2::new(0., 8.)),
        Side::Bottom => (Vec2::new(along, 0.), Vec2::new(0., -8.)),
        Side::Left => (Vec2::new(1., along), Vec2::new(8., 0.)),
        Side::Right => (Vec2::new(0., along), Vec2::new(-8., 0.)),
    };
    let mut open = Transition::scale_anchor(0.95, anchor);
    open.insertion.offset = offset;
    e.transition(open).transition_motion(pop_curve(secs), pop_curve(secs))
}
/// The box that menus, selects and comboboxes open: popover color, border and radius.
pub(super) fn panel(t: &Theme) -> El {
    col().items_stretch().radius(radius::MD).border(1., t.border).fill(t.popover)
}
/// `-mx-1 my-1 h-px bg-border`.
pub(super) fn separator_line(t: &Theme) -> El {
    el().h(1.).mx(-4.).my(4.).fill(t.border)
}
/// `text-xs tracking-widest text-muted-foreground`.
pub(super) fn shortcut_text(keys: String, t: &Theme) -> El {
    text(keys).font(text_xs(weight::REGULAR).tracking(1.2)).color(t.muted_foreground)
}

type Closer = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;
/// One menu surface. `path` leads to it when it is a submenu; its own submenus land in `subs`.
fn surface(
    cx: &Ctx, key: &str, path: Option<&[String]>, rows: Rows, numbers: bool,
    sideways: Option<BoolHandler>, subs: &mut Vec<El>,
) -> El {
    let t = cx.t;
    let list = surface_key(key);
    let path = path.unwrap_or(&[]).to_vec();
    let mut acts: Vec<(String, Option<TxHandler>, bool)> = vec![];
    let mut inset_labels = vec![];
    let mut open_sub = None;
    let mut has_sub = false;
    for e in &rows.0 {
        match e {
            Entry::Item(i) => {
                if !i.disabled && i.sub.is_none() {
                    acts.push((i.id.clone(), i.act.clone(), i.keep_open));
                }
                has_sub |= i.sub.is_some();
                if i.sub.is_some() && !i.disabled && cx.open.get(path.len()) == Some(&i.id) {
                    open_sub = Some(i.id.clone());
                }
            }
            Entry::Label(l, true) => inset_labels.push(l.clone()),
            _ => {}
        }
    }
    let row_key = |id: &str| format!("{list}-item-{id}");
    let sub_key = |id: &str| format!("{list}-sub-{id}");
    let digits: Vec<String> = acts.iter().map(|a| a.0.clone()).collect();
    let close = cx.close.clone();
    let choose: Closer = Rc::new(move |mut s, id, tx| {
        let Some((_, act, keep)) = acts.iter().find(|a| a.0 == id) else { return };
        if let Some(act) = act {
            act.call(s.reborrow(), tx);
        }
        if !keep {
            close.call(s, tx);
        }
    });
    let aim = has_sub.then(|| {
        let aim = rune::runtime_slot(head::MenuAimTracker::default, None);
        let open = open_sub.as_deref().map(|id| surface_key(&sub_key(id)));
        aim.borrow_mut().sync_open_submenu(&list, open.as_deref());
        aim
    });
    let mut menu = head::Menu::new(key).container(panel(t).padding(PAD).scroll(plain_scroll()));
    for entry in rows.0 {
        match entry {
            Entry::Separator => menu = menu.separator(),
            Entry::Label(l, _) => menu = menu.group_label(l),
            Entry::Item(mut i) => {
                let is_open = open_sub.as_deref() == Some(i.id.as_str());
                let digit = numbers.then(|| digits.iter().position(|d| *d == i.id)).flatten();
                if let (None, Some(n @ 0..9)) = (&i.shortcut, digit) {
                    i.shortcut = Some((n + 1).to_string());
                }
                let mut made = head::MenuItem::new(&i.id, &i.label).disabled(i.disabled);
                made = match i.kind {
                    Kind::Plain => made,
                    Kind::Checkbox(on) => made.checked(on),
                    Kind::Radio(on) => made.radio(on),
                };
                if let Some(s) = &i.shortcut {
                    made = made.shortcut(s);
                }
                let inner = i.sub.take();
                if inner.is_some() {
                    made = made.has_popup(rune::HasPopup::Menu).expanded(is_open);
                }
                let mut face = face(cx, &i, inner.is_some(), is_open);
                if let (Some(lens), Some(aim)) = (&cx.lens, &aim) {
                    let opens = (inner.is_some() && !i.disabled && !is_open).then(|| i.id.clone());
                    let other = open_sub.clone().filter(|id| *id != i.id);
                    if opens.is_some() || other.is_some() {
                        let (lens, aim, list, path) = (lens.clone(), aim.clone(), list.clone(), path.clone());
                        let other = other.map(|id| (surface_key(&sub_key(&id)), id));
                        face = face.hover_delays(SUB_DELAY, Duration::ZERO).on_hover_change_handler(
                            BoolHandler::from_erased(move |s, inside, tx| {
                                if !inside {
                                    return tx.live_only();
                                }
                                if let Some((key, _)) = &other {
                                    let wait = aim.borrow_mut().remaining_grace(&list, key, tx.clock());
                                    if let Some(wait) = wait {
                                        tx.defer_hover_enter(wait);
                                        return tx.live_only();
                                    }
                                }
                                let state = lens(s);
                                if let Some((_, id)) = &other {
                                    state.set_submenu_open(&joined(&path, id), false);
                                }
                                if let Some(id) = &opens {
                                    state.set_submenu_open(&joined(&path, id), true);
                                }
                            }),
                        );
                    }
                }
                menu = menu.item(made.visual(face));
                if let (Some(inner), true) = (inner, is_open) {
                    let (key, from) = (sub_key(&i.id), row_key(&i.id));
                    let mut deeper = vec![];
                    let at = joined(&path, &i.id);
                    let e = surface(cx, &key, Some(&at), inner, false, sideways.clone(), &mut deeper);
                    let e = shadow_lg(e).min_w(128.).label(i.label.clone());
                    let place = head::FloatingPlacement::new(head::Placement::RightStart);
                    let from_left = rune::memo::anchor_placement(&surface_key(&key))
                        .is_some_and(|(side, _)| side == Side::Left);
                    let side = if from_left { Side::Left } else { Side::Right };
                    subs.push(grown(place.apply(e, &from), side, Align::Start, 0.15));
                    subs.append(&mut deeper);
                }
            }
        }
    }
    let theme = *t;
    let pick = choose.clone();
    menu = menu
        .render_separator(move || separator_line(&theme))
        .render_label(move |l| {
            let left = if inset_labels.iter().any(|x| x == l) { 32. } else { 8. };
            let label = text(l).font(text_sm(weight::MEDIUM)).color(theme.popover_foreground);
            row().pl(left).pr(8.).py(6.).child(label).a11y_hidden()
        })
        .on_choose_handler(Rc::new(move |s, _, id, tx| pick(s, id, tx)));
    if let Some(lens) = &cx.lens {
        let (opened, at) = (lens.clone(), path.clone());
        let keys = list.clone();
        menu = menu.on_open_submenu_handler(Rc::new(move |s, _, id, tx| {
            if tx.by_keys() {
                tx.focus_when_shown(format!("{keys}-sub-{id}-menu"), true);
            }
            opened(s).set_submenu_open(&joined(&at, id), true);
        }));
        if let Some((last, parents)) = path.split_last() {
            let (lens, at) = (lens.clone(), path.clone());
            let back = format!("{}-item-{last}", list.strip_suffix(&format!("-sub-{last}-menu")).unwrap_or(&list));
            debug_assert_eq!(parents.len() + 1, at.len());
            menu = menu.on_close_submenu_handler(TxHandler::from_erased(move |s, tx| {
                lens(s).set_submenu_open(&at, false);
                tx.focus(back.clone(), true);
            }));
        }
    }
    let is_sub = !path.is_empty();
    let close = cx.close.clone();
    let mut e = menu.build().chain_on_key_preview_handler(KeyHandler::from_erased(move |s, ev, tx| {
        if ev.mods != rune::Mods::default() {
            return false;
        }
        match &ev.key {
            Key::Escape if is_sub => close.call(s, tx),
            Key::Tab => {}
            Key::Text(n) if numbers => {
                let at = n.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
                let Some(id) = at.and_then(|n| digits.get(n)) else { return false };
                choose(s, id, tx);
            }
            _ => return false,
        }
        true
    }));
    if let Some(go) = sideways {
        // Only the arrows that no submenu took.
        e = e.chain_on_key_handler(KeyHandler::from_erased(move |s, ev, tx| {
            let (on, back) = head::submenu_arrows(tx.key_direction());
            if ev.mods != rune::Mods::default() || (ev.key != on && ev.key != back) {
                return false;
            }
            go.call(s, ev.key == on, tx);
            true
        }));
    }
    if aim.is_some() || is_sub {
        let aim = aim.unwrap_or_else(|| rune::runtime_slot(head::MenuAimTracker::default, None));
        let parent = path.last().and_then(|id| list.strip_suffix(&format!("-sub-{id}-menu"))).map(str::to_owned);
        let (seen, here) = (aim.clone(), list.clone());
        e = e
            .on_layout_any(move |rect, tx| {
                seen.borrow_mut().record_layout(&here, rect);
                tx.live_only();
            })
            .on_pointer_move_any(move |p, tx| {
                let at = [p.window_x, p.window_y];
                aim.borrow_mut().record_pointer_move(&list, parent.as_deref(), at, tx.clock());
                tx.live_only();
            });
    }
    e
}
fn joined(path: &[String], id: &str) -> Vec<String> {
    path.iter().cloned().chain([id.to_owned()]).collect()
}
pub(super) fn plain_scroll() -> rune::ScrollSpec {
    rune::ScrollSpec { stick_bottom: false }
}

/// How a row looks: `gap-2 rounded-sm px-2 py-1.5 text-sm`.
fn face(cx: &Ctx, i: &Item, is_sub: bool, is_open: bool) -> El {
    let t = cx.t;
    let marked = i.kind != Kind::Plain;
    let (ink, lit, over) = if i.destructive {
        let over = t.destructive.alpha(if t.dark { 0.2 } else { 0.1 });
        (t.destructive, t.destructive, over)
    } else {
        (t.popover_foreground, t.accent_foreground, t.accent)
    };
    // Only plain rows mute their icons.
    let quiet = if i.destructive || marked { ink } else { t.muted_foreground };
    let round = if marked && cx.style == Style::Menubar { radius::XS } else { radius::SM };
    let gap = if is_sub && cx.style != Style::Dropdown { 0. } else { 8. };
    let mut lead = row().center_y().gap(gap).children(i.lead(quiet, 16.));
    let ink = if is_open { lit } else { ink };
    lead = lead.child(text(i.label.clone()).font(text_sm(weight::REGULAR)).color(ink).group_color(lit).a11y_hidden());
    let mut e = row()
        .center_y()
        .justify_between()
        .gap(8.)
        .radius(round)
        .pl(if i.inset || marked { 32. } else { 8. })
        .pr(8.)
        .py(6.)
        .hover_group()
        .child(lead);
    e = if is_open { e.fill(over) } else { e.focus_highlight(over) };
    let mark = match i.kind {
        Kind::Checkbox(true) => Some(glyph(&lucide::CHECK, 16., ink).group_color(lit)),
        Kind::Radio(true) => Some(el().size(8., 8.).radius(radius::FULL).fill(ink).group_fill(lit)),
        _ => None,
    };
    if let Some(mark) = mark {
        let slot = row().size(14., 14.).center().child(mark).a11y_hidden();
        e = e.child(slot.pin(Some(8.), Some(9.), None, None));
    }
    if let Some(s) = &i.shortcut {
        e = e.child(shortcut_text(s.clone(), t).a11y_hidden());
    }
    if is_sub {
        let ink = if cx.style == Style::Menubar { ink } else { t.muted_foreground };
        e = e.child(glyph(&lucide::CHEVRON_RIGHT, 16., ink).mirror_in_rtl());
    }
    if i.disabled { e.opacity(0.5) } else { e }
}

/// A small window for the tests of this group: the view of `S`, drawn and driven by hand.
#[cfg(test)]
pub(super) mod bench {
    use super::*;
    pub type Window<S> = rune::Runtime<S>;
    pub fn window<S: 'static>(state: S, view: fn(&S, &mut rune::Cx<S>) -> El) -> Window<S> {
        let mut w = rune::Runtime::new(state, view, (800., 600.), rune::Env::new(false, 1.));
        settle(&mut w);
        w
    }
    /// Long enough for every animation here.
    pub fn settle<S: 'static>(w: &mut Window<S>) {
        for _ in 0..12 {
            w.frame(0.05);
        }
    }
    pub fn press<S: 'static>(w: &mut Window<S>, keys: &[Key]) {
        for key in keys {
            w.key(rune::KeyEvent { key: key.clone(), mods: rune::Mods::default() });
            settle(w);
        }
    }
    pub fn tap<S: 'static>(w: &mut Window<S>, key: &str) {
        let [x, y] = middle(w, key);
        w.pointer_move(x, y);
        w.pointer_down(x, y);
        w.pointer_up(x, y);
        settle(w);
    }
    pub fn middle<S: 'static>(w: &Window<S>, key: &str) -> [f32; 2] {
        let [x, y, wide, high] = place(w, key).unwrap_or_else(|| panic!("no {key}"));
        [x + wide / 2., y + high / 2.]
    }
    pub fn place<S: 'static>(w: &Window<S>, key: &str) -> Option<[f32; 4]> {
        w.elements().iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect)
    }
    pub fn focused<S: 'static>(w: &Window<S>) -> String {
        w.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone()).unwrap_or_default().to_string()
    }
}
#[cfg(test)]
mod tests {
    use super::bench::*;
    use super::*;
    use crate::kit::shadcn::{context_menu::context_menu, dropdown_menu::dropdown_menu};

    #[derive(Default)]
    struct App {
        menu: MenuState,
        plain: bool,
        at: Option<(f32, f32)>,
        on: bool,
        log: Vec<String>,
    }
    fn says(id: &str) -> Item {
        let what = id.to_owned();
        item(id, id).on_select(move |a: &mut App, _| a.log.push(what.clone()))
    }
    fn view(a: &App, _: &mut rune::Cx<App>) -> El {
        let t = Theme::new(false);
        let mut layer = vec![];
        let more = rows().item(says("deep")).item(says("deeper"));
        let more = rows().item(says("one")).item(sub("far", "far", more));
        let full = rows()
            .label("Group")
            .item(says("first"))
            .item(says("off").disabled(true))
            .item(checkbox("check", "check", a.on).keep_open().on_select(|a: &mut App, _| a.on = !a.on))
            .item(sub("more", "more", more))
            .item(says("last"));
        let trigger = dropdown_menu("m")
            .trigger(row().size(80., 32.).focusable(true))
            .state(&a.menu, |a: &mut App| &mut a.menu)
            .rows(full)
            .build(&t, &mut layer);
        dropdown_menu("p")
            .anchor("spot")
            .side(Side::Top)
            .open(a.plain)
            .on_open_change(|a: &mut App, on, _| a.plain = on)
            .number_keys()
            .rows(rows().label("Open in").items(["a", "b", "c", "d"].map(says)))
            .build(&t, &mut layer);
        context_menu("c", a.at)
            .on_close(|a: &mut App, _| a.at = None)
            .focus_return("field")
            .rows(rows().item(says("cut")).item(says("copy")))
            .build(&t, &mut layer);
        let page = col()
            .pt(300.)
            .gap(20.)
            .items_start()
            .child(row().key("field").size(80., 32.).focusable(true).on_key(|a: &mut App, ev, _| {
                a.plain |= ev.key == Key::Text("o".into());
                a.plain
            }))
            .child(row().key("spot").size(80., 32.))
            .child(trigger);
        head::root(page.size(800., 600.), layer)
    }
    #[test]
    fn the_trigger_gives_the_menu_focus_and_gets_it_back() {
        let mut w = window(App::default(), view);
        tap(&mut w, "m-trigger");
        assert!(w.state.menu.is_open());
        assert_eq!(focused(&w), "m-menu-item-first");
        // The arrows skip a disabled row.
        press(&mut w, &[Key::Down]);
        assert_eq!(focused(&w), "m-menu-item-check");
        press(&mut w, &[Key::Enter]);
        assert!(w.state.on && w.state.menu.is_open());
        press(&mut w, &[Key::Escape]);
        assert!(!w.state.menu.is_open());
        assert_eq!(focused(&w), "m-trigger");
        press(&mut w, &[Key::Down]);
        assert!(w.state.menu.is_open());
        w.pointer_move(700., 500.);
        w.pointer_down(700., 500.);
        w.pointer_up(700., 500.);
        settle(&mut w);
        assert!(!w.state.menu.is_open() && w.state.log.is_empty());
    }
    #[test]
    fn submenus_follow_the_arrows_and_the_pointer() {
        let mut w = window(App::default(), view);
        tap(&mut w, "m-trigger");
        press(&mut w, &[Key::Down, Key::Down, Key::Right]);
        assert_eq!(focused(&w), "m-menu-sub-more-menu-item-one");
        press(&mut w, &[Key::Down, Key::Right]);
        assert_eq!(focused(&w), "m-menu-sub-more-menu-sub-far-menu-item-deep");
        press(&mut w, &[Key::Left]);
        assert_eq!(focused(&w), "m-menu-sub-more-menu-item-far");
        press(&mut w, &[Key::Left]);
        assert_eq!(focused(&w), "m-menu-item-more");
        assert!(w.state.menu.open_submenu_path().is_empty());
        let [x, y] = middle(&w, "m-menu-item-more");
        w.pointer_move(x + 4., y);
        settle(&mut w);
        press(&mut w, &[Key::Right, Key::Enter]);
        assert_eq!((w.state.log.clone(), w.state.menu.is_open()), (vec!["one".to_string()], false));
        assert_eq!(focused(&w), "m-trigger");
        tap(&mut w, "m-trigger");
        for (key, deep) in [("m-menu-item-more", 1), ("m-menu-item-last", 0)] {
            let [x, y] = middle(&w, key);
            w.pointer_move(x, y);
            settle(&mut w);
            assert_eq!(w.state.menu.open_submenu_path().len(), deep);
        }
        press(&mut w, &[Key::Up, Key::Right, Key::Escape]);
        assert!(!w.state.menu.is_open());
    }
    #[test]
    fn the_app_opens_a_menu_above_an_element_and_numbers_pick() {
        let mut w = window(App::default(), view);
        tap(&mut w, "field");
        press(&mut w, &[Key::Text("o".into())]);
        assert_eq!(focused(&w), "p-menu-item-a");
        let (menu, spot) = (place(&w, "p-menu").unwrap(), place(&w, "spot").unwrap());
        assert_eq!(menu[1] + menu[3] + 4., spot[1]);
        press(&mut w, &[Key::Down, Key::Enter]);
        assert_eq!((w.state.log.clone(), w.state.plain), (vec!["b".to_string()], false));
        assert_eq!(focused(&w), "field");
        press(&mut w, &[Key::Text("o".into())]);
        press(&mut w, &[Key::Text("4".into())]);
        assert_eq!((w.state.log[1].as_str(), w.state.plain), ("d", false));
        assert_eq!(focused(&w), "field");
    }
    #[test]
    fn a_context_menu_opens_at_its_point() {
        let mut w = window(App { at: Some((200., 100.)), ..Default::default() }, view);
        assert_eq!(place(&w, "c-menu").map(|r| [r[0], r[1]]), Some([202., 100.]));
        press(&mut w, &[Key::Down, Key::Enter]);
        assert_eq!((w.state.log.clone(), w.state.at), (vec!["copy".to_string()], None));
        assert_eq!(focused(&w), "field");
    }
}
