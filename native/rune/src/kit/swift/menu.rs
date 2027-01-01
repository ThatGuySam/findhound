use super::popover::surface;
use super::{super::lucide, *};
use head::menu_aim::MenuAimTracker;
use rune::{Key, KeyEvent, PointerPress, TextStyle, Transition, col, el, text};
use std::{rc::Rc, time::Duration};

#[derive(Clone, Debug, PartialEq)]
enum Place {
    Near { key: String, above: bool },
    Point(f32, f32),
}
/// What one menu remembers. Keep it in the app's state and open the menu by calling
/// `below`, `above` or `at`.
#[derive(Clone, Debug, Default)]
pub struct State {
    place: Option<Place>,
    /// The highlighted row: its id after the ids of the submenus it is in.
    lit: Vec<String>,
    /// The open submenus, outermost first.
    subs: Vec<String>,
    aim: MenuAimTracker,
}
impl State {
    fn show(&mut self, place: Place) {
        *self = Self { place: Some(place), ..Self::default() };
    }
    /// Opens it under the element with this key.
    pub fn below(&mut self, key: impl Into<String>) {
        self.show(Place::Near { key: key.into(), above: false });
    }
    /// Opens it over the element with this key.
    pub fn above(&mut self, key: impl Into<String>) {
        self.show(Place::Near { key: key.into(), above: true });
    }
    /// Opens it as a context menu, where `El::on_secondary_press` says the pointer is.
    pub fn at(&mut self, p: PointerPress) {
        self.show(Place::Point(p.x, p.y));
    }
    pub fn close(&mut self) {
        *self = Self::default();
    }
    pub fn is_open(&self) -> bool {
        self.place.is_some()
    }
}

type Act<S> = Rc<dyn Fn(&mut S, &mut Tx)>;
type Access<S> = Rc<dyn Fn(&mut S) -> &mut State>;

pub struct Item<S> {
    id: String,
    label: String,
    icon: Option<El>,
    keys: Option<String>,
    checked: Option<bool>,
    disabled: bool,
    help: Option<String>,
    sub: Option<Vec<Entry<S>>>,
    act: Option<Act<S>>,
}
enum Entry<S> {
    Item(Item<S>),
    Header(String),
    Line,
}
/// One choice. `id` must be unique in its menu.
pub fn item<S: 'static>(id: impl Into<String>, label: impl Into<String>) -> Item<S> {
    Item {
        id: id.into(),
        label: label.into(),
        icon: None,
        keys: None,
        checked: None,
        disabled: false,
        help: None,
        sub: None,
        act: None,
    }
}
impl<S: 'static> Item<S> {
    /// Before the label, up to 16 high.
    pub fn icon(mut self, e: El) -> Self {
        self.icon = Some(e);
        self
    }
    /// Its key equivalent, such as `⌘1` or `⇧⌘C`. It shows on the right and works while the
    /// menu is open. A number also works without ⌘.
    pub fn keys(mut self, k: impl Into<String>) -> Self {
        self.keys = Some(k.into());
        self
    }
    /// Can be on or off. Every label in the menu then leaves room for the check mark.
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn help(mut self, h: impl Into<String>) -> Self {
        self.help = Some(h.into());
        self
    }
    /// Opens another menu beside it, with the entries of `m`.
    pub fn submenu(mut self, m: Entries<S>) -> Self {
        self.sub = Some(m.0);
        self
    }
    /// Runs after the menu has closed.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.act = Some(Rc::new(f));
        self
    }
}
/// The entries of a submenu.
pub struct Entries<S>(Vec<Entry<S>>);
pub fn entries<S: 'static>() -> Entries<S> {
    Entries(vec![])
}
macro_rules! entry_setters {
    ($($field:tt)+) => {
        pub fn item(mut self, i: Item<S>) -> Self {
            self.$($field)+.push(Entry::Item(i));
            self
        }
        pub fn items(mut self, i: impl IntoIterator<Item = Item<S>>) -> Self {
            self.$($field)+.extend(i.into_iter().map(Entry::Item));
            self
        }
        /// A heading over the items after it.
        pub fn header(mut self, h: impl Into<String>) -> Self {
            self.$($field)+.push(Entry::Header(h.into()));
            self
        }
        pub fn separator(mut self) -> Self {
            self.$($field)+.push(Entry::Line);
            self
        }
    };
}
impl<S: 'static> Entries<S> {
    entry_setters!(0);
}

pub struct Menu<S> {
    key: String,
    label: String,
    state: State,
    access: Access<S>,
    entries: Vec<Entry<S>>,
    min_w: f32,
    leading: bool,
}
/// A macOS menu. Put its [`State`] in the app's state and add the menu to every view: it only
/// draws while its state is open. `access` finds the state again.
pub fn menu<S: 'static>(
    key: impl Into<String>,
    state: &State,
    access: impl Fn(&mut S) -> &mut State + 'static,
) -> Menu<S> {
    Menu {
        key: key.into(),
        label: "Menu".into(),
        state: state.clone(),
        access: Rc::new(access),
        entries: vec![],
        min_w: 0.,
        leading: false,
    }
}
impl<S: 'static> Menu<S> {
    entry_setters!(entries);
    /// What screen readers call it.
    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = l.into();
        self
    }
    pub fn min_width(mut self, w: f32) -> Self {
        self.min_w = w;
        self
    }
    /// Lines up with the left of the element it opens at, instead of the right.
    pub fn leading(mut self) -> Self {
        self.leading = true;
        self
    }
    pub fn build(self, t: &Theme, layer: &mut Vec<El>) {
        let Some(place) = self.state.place.clone() else { return };
        let mut keys = vec![];
        shortcuts(&self.entries, &mut keys);
        let base = Rc::new(Base { state: self.state, access: self.access.clone(), keys });
        let mut subs = vec![];
        let e = panel(&base, self.key.clone(), self.label, vec![], None, self.min_w, self.entries, t, &mut subs);
        let access = self.access;
        let close = head::Dismiss::modal_tx(head::scrim_key(&self.key), move |s: &mut S, _: &mut Tx| {
            access(s).close()
        });
        let e = match place {
            Place::Point(x, y) => head::FloatingPlacement::new(head::Placement::BottomStart)
                .gap(0.)
                .apply_rect(close.mount(e, layer), [x, y, 0., 0.]),
            Place::Near { key, above } => {
                let side = match (above, self.leading) {
                    (true, true) => head::Placement::TopStart,
                    (true, false) => head::Placement::TopEnd,
                    (false, true) => head::Placement::BottomStart,
                    (false, false) => head::Placement::BottomEnd,
                };
                head::FloatingPlacement::new(side).gap(6.).apply(close.mount_anchored(e, &key, layer), &key)
            }
        };
        layer.push(shown(e));
        layer.extend(subs);
    }
}
/// It is there at once and fades out quickly.
fn shown(e: El) -> El {
    e.transition(Transition::opacity()).transition_motion(Curve::Instant, bezier(0.14, 0.4, 0., 1., 1.))
}

struct Base<S> {
    state: State,
    access: Access<S>,
    keys: Vec<(Vec<char>, Act<S>)>,
}
/// The key equivalents of a menu and its submenus.
fn shortcuts<S>(entries: &[Entry<S>], out: &mut Vec<(Vec<char>, Act<S>)>) {
    for e in entries {
        let Entry::Item(i) = e else { continue };
        if i.disabled {
            continue;
        }
        if let (Some(k), Some(act)) = (&i.keys, &i.act) {
            out.push((k.to_lowercase().chars().collect(), act.clone()));
        }
        if let Some(sub) = &i.sub {
            shortcuts(sub, out);
        }
    }
}
fn matches(keys: &[char], e: &KeyEvent) -> bool {
    let Some((key, mods)) = keys.split_last() else { return false };
    let typed = match &e.key {
        Key::Command(c) => *c,
        Key::Text(t) if t.chars().count() == 1 => t.chars().next().unwrap_or_default(),
        Key::Backspace => '⌫',
        Key::Enter => '↩',
        _ => return false,
    };
    if typed.to_ascii_lowercase() != *key {
        return false;
    }
    let m = &e.mods;
    let has = |c| mods.contains(&c);
    (m.cmd, m.alt, m.shift) == (has('⌘'), has('⌥'), has('⇧'))
        || !(m.cmd || m.alt || m.shift || m.ctrl) && key.is_ascii_digit()
}
fn join(path: &[String], id: &str) -> Vec<String> {
    path.iter().cloned().chain([id.to_string()]).collect()
}
/// How long the pointer rests on a row before its submenu opens.
const REST: Duration = Duration::from_millis(120);

/// One level of a menu. `path` holds the ids of the rows it hangs from, `parent` the keys of
/// the menu and the row beside it.
#[allow(clippy::too_many_arguments)]
fn panel<S: 'static>(
    base: &Rc<Base<S>>,
    key: String,
    label: String,
    path: Vec<String>,
    parent: Option<(String, String)>,
    min_w: f32,
    entries: Vec<Entry<S>>,
    t: &Theme,
    layer: &mut Vec<El>,
) -> El {
    let depth = path.len();
    let own = format!("{key}-menu");
    let here = |v: &[String]| v.get(depth).filter(|_| v.starts_with(&path)).cloned();
    let (lit, sub) = (here(&base.state.lit), here(&base.state.subs));
    let marks = entries.iter().any(|e| matches!(e, Entry::Item(i) if i.checked.is_some()));
    let inset = if marks { 21. } else { 9. };

    let mut acts: Vec<(String, Act<S>)> = vec![];
    let mut firsts: Vec<(String, String)> = vec![];
    let mut rows = vec![];
    for e in entries {
        let mut i = match e {
            Entry::Line => {
                rows.push(head::MenuEntry::Separator);
                continue;
            }
            Entry::Header(h) => {
                rows.push(head::MenuEntry::Label(h));
                continue;
            }
            Entry::Item(i) => i,
        };
        let at = format!("{own}-item-{}", i.id);
        let mut hit = head::MenuItem::new(i.id.clone(), i.label.clone()).disabled(i.disabled);
        if let Some(on) = i.checked {
            hit = hit.checked(on);
        }
        if let Some(k) = &i.keys {
            hit = hit.shortcut(k.clone());
        }
        if let Some(h) = i.help.take() {
            hit = hit.help(h);
        }
        if let Some(act) = i.act.take() {
            acts.push((i.id.clone(), act));
        }
        let has_sub = i.sub.is_some();
        if let Some(entries) = i.sub.take() {
            let open = !i.disabled && sub.as_ref() == Some(&i.id);
            hit = hit.has_popup(rune::HasPopup::Menu).expanded(open);
            let first = entries.iter().find_map(|e| match e {
                Entry::Item(i) if !i.disabled => Some(i.id.clone()),
                _ => None,
            });
            firsts.extend(first.map(|f| (i.id.clone(), f)));
            if open {
                let mut deeper = vec![];
                let (up, name) = (Some((own.clone(), at.clone())), i.label.clone());
                let below = join(&path, &i.id);
                let e = panel(base, format!("{at}-sub"), name, below, up, 0., entries, t, &mut deeper);
                // Its first row lines up with the row it hangs from.
                let float = head::FloatingPlacement::new(head::Placement::RightStart).gap(3.);
                layer.push(shown(float.apply(e, &at).offset(0., -5.)));
                layer.extend(deeper);
            }
        }
        let on = !i.disabled && [&lit, &sub].into_iter().any(|l| l.as_ref() == Some(&i.id));
        let (id, disabled) = (i.id.clone(), i.disabled);
        let mut face = face(i, on, has_sub, marks, t);
        if !disabled {
            face = hover(face, base, &own, &path, id, has_sub);
        }
        rows.push(head::MenuEntry::item(hit.visual(face)));
    }

    let heads = t.secondary;
    let line = if t.dark { Color::WHITE.alpha(0.13) } else { Color::BLACK.alpha(0.1) };
    let on_lit = (base.access.clone(), path.clone());
    let on_pick = (base.access.clone(), acts);
    let on_sub = (base.access.clone(), path.clone(), firsts, own.clone());
    let scroll = rune::ScrollSpec { stick_bottom: false };
    let mut list = head::Menu::new(key)
        .label(label)
        .require_active(true)
        .active_id(lit.as_deref())
        .entries(rows)
        // In a low window it scrolls.
        .container(col().min_w(min_w).max_w(420.).px(5.).py(5.).scroll(scroll))
        .render_label(move |h| {
            row().h(22.).pl(inset).pr(9.).center_y().child(text(h).font(HEADING).color(heads).truncate())
        })
        .render_separator(move || col().h(11.).px(9.).justify_center().child(el().h(1.).fill(line)))
        .on_active_id_tx(move |s: &mut S, id, _| {
            let st = on_lit.0(s);
            st.lit = join(&on_lit.1, id);
            st.subs.truncate(depth);
        })
        .on_choose_tx(move |s: &mut S, _, id, tx| {
            on_pick.0(s).close();
            if let Some((_, act)) = on_pick.1.iter().find(|a| a.0 == id) {
                act(s, tx);
            }
        })
        .on_open_submenu_tx(move |s: &mut S, _, id, tx| {
            let (access, path, firsts, own) = &on_sub;
            let st = access(s);
            let below = join(path, id);
            let sub = format!("{own}-item-{id}-sub-menu");
            st.aim.sync_open_submenu(own, Some(&sub));
            st.subs = below.clone();
            st.lit = below;
            // The pointer goes there by itself. Keys start on the first row.
            if tx.press_point().is_none()
                && let Some((_, first)) = firsts.iter().find(|f| f.0 == id)
            {
                st.lit.push(first.clone());
                tx.focus_when_shown(format!("{sub}-item-{first}"), false);
            }
        });
    if let Some((_, at)) = &parent {
        let (access, at, path) = (base.access.clone(), at.clone(), path.clone());
        list = list.on_close_submenu_tx(move |s: &mut S, tx| {
            let st = access(s);
            st.subs.truncate(depth - 1);
            st.lit = path.clone();
            tx.focus(at.clone(), false);
        });
    }

    let access = || base.access.clone();
    let (keys, enter, left, moved, laid) = (base.clone(), access(), access(), access(), access());
    let (own_left, own_moved, own_laid) = (own.clone(), own.clone(), own);
    let above = parent.map(|p| p.0);
    let mut e = surface(list.build(), t, 10.).focusable(true).no_focus_ring();
    if depth == 0 {
        e = e.autofocus();
    }
    // Before the rows, which would take a letter as a search for a label.
    e.chain_on_key_preview(move |s: &mut S, e, tx| {
        if e.key == Key::Escape {
            (keys.access)(s).close();
            return true;
        }
        let Some((_, act)) = keys.keys.iter().find(|k| matches(&k.0, e)) else { return false };
        (keys.access)(s).close();
        act(s, tx);
        true
    })
    // Return with nothing highlighted only closes the menu.
    .chain_on_key(move |s: &mut S, e, _| {
        let done = e.key == Key::Enter || matches!(&e.key, Key::Text(t) if t == " ");
        if done {
            enter(s).close();
        }
        done
    })
    .on_hover_change(move |s: &mut S, inside, tx| {
        let st = left(s);
        if !inside && st.subs.len() <= depth && st.lit.len() > depth {
            st.lit.truncate(depth);
            tx.focus(own_left.clone(), false);
        }
    })
    .on_pointer_move_local(move |s: &mut S, e, tx| {
        let now = tx.clock();
        moved(s).aim.record_pointer_move(&own_moved, above.as_deref(), [e.window_x, e.window_y], now);
    })
    .on_layout(move |s: &mut S, r| laid(s).aim.record_layout(&own_laid, r))
}
/// The pointer highlights a row, and opens its submenu after a moment.
fn hover<S: 'static>(
    e: El,
    base: &Rc<Base<S>>,
    own: &str,
    path: &[String],
    id: String,
    has_sub: bool,
) -> El {
    let (access, own, depth, full) = (base.access.clone(), own.to_string(), path.len(), join(path, &id));
    // Without any delay `defer_hover_enter` would do nothing.
    e.hover_delays(Duration::ZERO, Duration::from_micros(1)).on_hover_change(move |s: &mut S, inside, tx| {
        let st = access(s);
        let open = st.subs.get(depth).cloned();
        if !inside {
            if st.lit == full && open.is_none() {
                st.lit.truncate(depth);
                tx.focus(own.clone(), false);
            }
            return;
        }
        // On its way to the open submenu the pointer may cross other rows.
        if let Some(open) = open.filter(|o| *o != id)
            && let Some(wait) =
                st.aim.remaining_grace(&own, &format!("{own}-item-{open}-sub-menu"), tx.clock())
        {
            tx.defer_hover_enter(wait);
            return;
        }
        let rested = st.lit == full;
        if !st.subs.starts_with(&full) {
            st.subs.truncate(depth);
            let opens = has_sub && rested;
            if opens {
                st.subs = full.clone();
            } else if has_sub {
                tx.defer_hover_enter(REST);
            }
            let sub = format!("{own}-item-{id}-sub-menu");
            st.aim.sync_open_submenu(&own, opens.then_some(sub.as_str()));
        }
        st.lit = full.clone();
        tx.focus(format!("{own}-item-{id}"), false);
    })
}
fn face<S>(i: Item<S>, on: bool, has_sub: bool, marks: bool, t: &Theme) -> El {
    let ink = if on {
        Color::WHITE
    } else if i.disabled {
        t.tertiary
    } else {
        t.primary
    };
    let dim = if on || i.disabled { ink } else { t.tertiary };
    let mut e = soft(row().h(24.).pl(if marks { 6. } else { 9. }).pr(9.).center_y(), 6.)
        .fill(if on { t.accent } else { Color::TRANSPARENT })
        .motion(rune::Spring::NONE);
    if marks {
        let slot = row().w(15.).center_y();
        e = e.child(if i.checked == Some(true) { slot.child(glyph(&lucide::CHECK, 12., ink).icon_stroke_scale(1.4)) } else { slot });
    }
    if let Some(icon) = i.icon {
        e = e.child(row().w(16.).h(16.).mr(6.).center().child(icon));
    }
    e = e.child(text(i.label).font(BODY).color(ink).truncate().shrink()).child(row().grow(1.));
    if let Some(k) = i.keys {
        e = e.child(text(k).font(BODY).color(dim).pl(26.));
    }
    if has_sub {
        e = e.child(row().w(26.).justify_end().child(glyph(&lucide::CHEVRON_RIGHT, 12., ink).icon_stroke_scale(1.2)));
    }
    e
}
/// Text in menus, forms and most controls.
pub const BODY: TextStyle = font(13., 16., 400.);

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Mods, Runtime};

    #[derive(Default)]
    struct App {
        menu: State,
        did: Vec<&'static str>,
    }
    fn view(s: &App, _: &mut Cx<App>) -> El {
        let t = Theme::new(false, Color::BLACK);
        let does = |id: &'static str| move |s: &mut App, _: &mut Tx| s.did.push(id);
        let mut layer = vec![];
        menu("m", &s.menu, |s: &mut App| &mut s.menu)
            .item(item("one", "One").keys("⌘1").on_press(does("one")))
            .item(item("off", "Off").keys("⌘2").disabled(true).on_press(does("off")))
            .separator()
            .item(item("more", "More").submenu(
                entries()
                    .item(item("no", "No").disabled(true))
                    .item(item("a", "A").on_press(does("a")))
                    .item(item("b", "B").keys("⇧⌘B").on_press(does("b"))),
            ))
            .item(item("trash", "Trash").keys("⌘⌫").on_press(does("trash")))
            .build(&t, &mut layer);
        let field = el().key("field").size(40., 20.).focusable(true).autofocus();
        col().size(400., 300.).child(field).children(layer)
    }
    fn app() -> Runtime<App> {
        let mut rt = Runtime::new(App::default(), view, (400., 300.), Env::new(true, 1.));
        rt.frame(0.);
        rt.update(|_, tx| tx.focus("field", false));
        rt.frame(0.02);
        open(&mut rt);
        rt
    }
    fn open(rt: &mut Runtime<App>) {
        rt.update(|s, _| s.menu.below("field"));
        wait(rt, 0.1);
    }
    fn wait(rt: &mut Runtime<App>, secs: f64) {
        for _ in 0..(secs / 0.02) as usize {
            rt.frame(0.02);
        }
    }
    fn press(rt: &mut Runtime<App>, key: Key, mods: Mods) {
        rt.key(KeyEvent { key, mods });
        wait(rt, 0.06);
    }
    fn plain(rt: &mut Runtime<App>, key: Key) {
        press(rt, key, Mods::default());
    }
    fn focused(rt: &Runtime<App>) -> String {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).unwrap_or_default()
    }
    fn over(rt: &mut Runtime<App>, key: &str) {
        let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).expect(key).rect;
        rt.pointer_move(r[0] + r[2] / 2., r[1] + r[3] / 2.);
        rt.frame(0.02);
    }

    #[test]
    fn keys_walk_the_menu_and_skip_disabled_rows() {
        let mut rt = app();
        assert!(rt.state.menu.lit.is_empty());
        plain(&mut rt, Key::Down);
        assert_eq!(rt.state.menu.lit, ["one"]);
        plain(&mut rt, Key::Down);
        assert_eq!(rt.state.menu.lit, ["more"]);
        plain(&mut rt, Key::Up);
        plain(&mut rt, Key::Enter);
        assert_eq!(rt.state.did, ["one"]);
        assert!(!rt.state.menu.is_open());
        wait(&mut rt, 0.4);
        assert_eq!(focused(&rt), "field");
    }
    #[test]
    fn arrows_go_into_a_submenu_and_back() {
        let mut rt = app();
        plain(&mut rt, Key::Down);
        plain(&mut rt, Key::Down);
        plain(&mut rt, Key::Right);
        assert_eq!(rt.state.menu.lit, ["more", "a"]);
        plain(&mut rt, Key::Down);
        assert_eq!(rt.state.menu.lit, ["more", "b"]);
        plain(&mut rt, Key::Left);
        assert_eq!(rt.state.menu.lit, ["more"]);
        assert!(rt.state.menu.subs.is_empty() && rt.state.menu.is_open());
        plain(&mut rt, Key::Right);
        plain(&mut rt, Key::Enter);
        assert_eq!(rt.state.did, ["a"]);
    }
    #[test]
    fn key_equivalents_choose_at_once() {
        let cmd = Mods { cmd: true, ..Mods::default() };
        let all = [
            (Key::Text("1".into()), Mods::default(), vec!["one"]),
            (Key::Command('1'), cmd, vec!["one"]),
            (Key::Command('2'), cmd, vec![]),
            (Key::Command('b'), Mods { shift: true, ..cmd }, vec!["b"]),
            (Key::Command('b'), cmd, vec![]),
            (Key::Backspace, cmd, vec!["trash"]),
            (Key::Escape, Mods::default(), vec![]),
        ];
        for (key, mods, did) in all {
            let mut rt = app();
            let closes = !did.is_empty() || key == Key::Escape;
            press(&mut rt, key, mods);
            assert_eq!(rt.state.did, did);
            assert_eq!(rt.state.menu.is_open(), !closes);
        }
    }
    #[test]
    fn the_pointer_opens_a_submenu_after_a_moment() {
        let mut rt = app();
        over(&mut rt, "m-menu-item-more");
        assert_eq!(rt.state.menu.lit, ["more"]);
        assert!(rt.state.menu.subs.is_empty());
        wait(&mut rt, 0.2);
        assert_eq!(rt.state.menu.subs, ["more"]);
        over(&mut rt, "m-menu-item-more-sub-menu-item-b");
        assert_eq!(rt.state.menu.lit, ["more", "b"]);
        wait(&mut rt, 0.5);
        over(&mut rt, "m-menu-item-one");
        wait(&mut rt, 0.5);
        assert_eq!(rt.state.menu.lit, ["one"]);
        assert!(rt.state.menu.subs.is_empty());
        rt.pointer_move(390., 290.);
        rt.frame(0.02);
        assert!(rt.state.menu.lit.is_empty() && rt.state.menu.is_open());
        rt.pointer_down(390., 290.);
        rt.pointer_up(390., 290.);
        rt.frame(0.02);
        assert!(!rt.state.menu.is_open());
    }
    #[test]
    fn a_click_chooses() {
        let mut rt = app();
        over(&mut rt, "m-menu-item-trash");
        let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("m-menu-item-trash")).unwrap().rect;
        rt.pointer_down(r[0] + 9., r[1] + 9.);
        rt.pointer_up(r[0] + 9., r[1] + 9.);
        rt.frame(0.02);
        assert_eq!(rt.state.did, ["trash"]);
    }
}
