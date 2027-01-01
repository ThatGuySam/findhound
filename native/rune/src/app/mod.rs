//! The Findhound window in both looks: the search row, the bar at the bottom, the menus and
//! the keys. docs/looks.md has the sizes. Each look draws with its own kit.
mod results;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    gallery,
    kit::{self, Look, font, glyph, lucide, shadcn, swift},
    search::{self, Item, Search},
};
use rune::{
    Align, Color, Cx, El, Icon, Key, KeyEvent, Pixels, PointerPress, Side, TextEdit, Tx, col, el, row,
    text, text_input,
};
use std::collections::HashMap;

pub const HEADER: f32 = 52.;
pub const FOOTER: f32 = 40.;
/// Where the list starts, below the search row and its line.
const TOP: f32 = HEADER + 1.;
/// The scroll view that holds the results.
const LIST: &str = "results";
const FIELD: &str = "query";

/// Which menu is open.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Menu {
    Actions,
    Recents,
    Context,
}
/// A right-clicked result, as it was then.
struct Target {
    number: usize,
    row: usize,
    item: Item,
    at: (f32, f32),
}
/// Drawn by native/icons.swift, 24 by 20 points at 3x.
struct AppIcon {
    whole: Pixels,
    /// Only the app, 20 by 20, without the shape that says where it opens.
    app: Pixels,
}
pub struct Model {
    edit: TextEdit,
    pub search: Search,
    icons: HashMap<String, AppIcon>,
    look: Look,
    /// The page with every component, instead of the app.
    showcase: bool,
    pub gallery: gallery::State,
    /// Which reply the list shows, to start at its top when there is a new one.
    shown: usize,
    /// How far below the list's top the pointer is. None while the keys are in use, so that
    /// rows which move under a resting pointer don't light up.
    pointer: Option<f32>,
    hovered: Option<usize>,
    /// The height of the list on screen.
    room: f32,
    menu: Option<Menu>,
    /// What the Swift look's menu remembers. Open exactly while `menu` is set.
    mac: swift::menu::State,
    target: Option<Target>,
    earlier: Vec<(String, String)>,
    /// The setting whose pop-up menu is open.
    picker: Option<usize>,
    /// Escape hid the app, so the list is from before.
    hidden: bool,
}

/// The colors and styles of the look in use.
#[derive(Clone, Copy)]
pub enum Skin {
    Swift(swift::Theme),
    Shadcn(shadcn::Theme),
}
use Skin::{Shadcn, Swift};
impl Skin {
    fn new(look: Look, cx: &Cx<Model>) -> Self {
        match look {
            Look::Swift => Swift(swift::Theme::new(is_dark(cx), cx.accent())),
            Look::Shadcn => Shadcn(shadcn::Theme::new(is_dark(cx))),
        }
    }
    /// One value for each look.
    fn pick<T>(&self, mac: T, web: T) -> T {
        if let Swift(_) = self { mac } else { web }
    }
    fn paper(&self) -> Color {
        match self {
            Swift(t) => t.window,
            Shadcn(t) => t.background,
        }
    }
    fn ink(&self) -> Color {
        match self {
            Swift(t) => t.primary,
            Shadcn(t) => t.foreground,
        }
    }
    /// Details and dates.
    fn quiet(&self) -> Color {
        match self {
            Swift(t) => t.quiet,
            Shadcn(t) => t.muted_foreground,
        }
    }
    fn line(&self) -> El {
        match self {
            Swift(t) => swift::divider::divider(t),
            Shadcn(t) => shadcn::separator::separator().build(t),
        }
    }
}

/// The system's appearance, or the one FINDHOUND_LOOK asks for.
fn is_dark(cx: &Cx<Model>) -> bool {
    match std::env::var("FINDHOUND_LOOK").as_deref() {
        Ok("light") => false,
        Ok("dark") => true,
        _ => cx.system_dark(),
    }
}

/// One RGBA sheet with a row of pixels after the other, and a list of names.
fn icons(index: &str, sheet: &str) -> Vec<(String, AppIcon)> {
    const WIDE: usize = 72;
    const HIGH: usize = 60;
    let dir = search::icon_dir();
    let names = std::fs::read_to_string(dir.join(index)).unwrap_or_default();
    let sheet = std::fs::read(dir.join(sheet)).unwrap_or_default();
    let icon = |rgba: &[u8]| {
        let lines = rgba.chunks_exact(WIDE * 4);
        let app = lines.flat_map(|line| &line[6 * 4..66 * 4]).copied().collect();
        AppIcon {
            whole: Pixels::from_rgba(WIDE as u32, HIGH as u32, rgba.to_vec()),
            app: Pixels::from_rgba(60, HIGH as u32, app),
        }
    };
    let drawn = sheet.chunks_exact(WIDE * HIGH * 4);
    names.lines().zip(drawn).map(|(name, rgba)| (name.into(), icon(rgba))).collect()
}

impl Model {
    pub fn new() -> Self {
        let mut search = Search::load();
        let mut edit = TextEdit::new(&search.query);
        edit.focused = search.settings.is_none();
        let look = Look::named(&search.kit());
        let mut s = Self {
            edit,
            shown: search.number(),
            search,
            icons: icons("index.txt", "sheet.rgba").into_iter().collect(),
            look,
            showcase: std::env::var("FINDHOUND_VIEW").as_deref() == Ok("kit"),
            gallery: Default::default(),
            pointer: None,
            hovered: None,
            room: 0.,
            menu: None,
            mac: Default::default(),
            target: None,
            earlier: vec![],
            picker: None,
            hidden: false,
        };
        s.settings_changed();
        s
    }

    /// The picked result, when there are results.
    fn current(&self) -> Option<&Item> {
        let waiting = self.search.loading.is_some() || self.search.failed;
        self.search.hits.get(self.search.pos).filter(|_| !waiting)
    }

    /// Run something on the results, then show what it did to the search. Show all, for one,
    /// writes a search of its own.
    fn act(&mut self, run: impl FnOnce(&mut Search)) {
        run(&mut self.search);
        if self.search.query != self.edit.text {
            self.edit = TextEdit::new(&self.search.query);
            self.edit.focused = self.search.settings.is_none();
        }
    }
    fn find(&mut self, query: &str, tx: &mut Tx) {
        self.act(|data| data.filter(query));
        self.edit.focused = true;
        tx.focus(FIELD, false);
    }
    /// The keys moved the picked row, so bring it into view.
    fn moved(&mut self, tx: &mut Tx) {
        self.pointer = None;
        self.hovered = None;
        let data = &mut self.search;
        data.offset = data.layout.reveal(data.pos, data.offset, self.room);
        tx.scroll_to_instant(LIST, 0., data.offset);
    }
    /// Which row the pointer is on now. True when that changed.
    fn point(&mut self) -> bool {
        let data = &self.search;
        let rows = data.hits.len();
        let found = self.pointer.and_then(|y| data.layout.row_at(y + data.offset));
        let found = found.filter(|i| *i < rows && self.menu.is_none());
        std::mem::replace(&mut self.hovered, found) != found
    }
    /// The mouse button went down or up on a row or one of its buttons.
    fn pressing(&mut self, row: usize, down: bool) {
        if !down {
            return self.search.press_changed(false);
        }
        // A press without a pointer, as from a screen reader, is in the middle of its row.
        let y = self.pointer.unwrap_or_else(|| {
            let mut top = search::list::INSET - self.search.offset;
            for entry in &self.search.layout.entries {
                if *entry == search::list::Entry::Row(row) {
                    break;
                }
                top += entry.height();
            }
            top + search::list::ROW / 2.
        });
        self.search.press_at(y)
    }

    fn open_menu(&mut self, menu: Menu) {
        self.hovered = None;
        match menu {
            Menu::Actions => self.mac.above("actions"),
            Menu::Recents => {
                self.earlier = self.search.recents();
                self.mac.below("recent")
            }
            Menu::Context => {
                let (x, y) = self.target.as_ref().map_or((0., 0.), |t| t.at);
                self.mac.at(PointerPress { x, y })
            }
        }
        self.menu = Some(menu);
    }
    fn close_menu(&mut self) {
        self.menu = None;
        self.mac.close();
    }
    fn toggle_menu(&mut self, menu: Menu) {
        if self.menu == Some(menu) { self.close_menu() } else { self.open_menu(menu) }
    }
    fn open_context(&mut self, row: usize, at: PointerPress) {
        let Some(item) = self.search.hits.get(row).filter(|i| !i.actions.is_empty()) else {
            return;
        };
        let (item, number) = (item.clone(), self.search.number());
        self.target = Some(Target { number, row, item, at: (at.x, at.y) });
        self.open_menu(Menu::Context);
    }

    /// The keys of the results, in the search box and while a button has the focus.
    fn browse(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let m = e.mods;
        let plain = m == Default::default();
        match e.key {
            Key::Tab if plain && self.edit.focused && self.search.can_complete() => {
                self.act(|data| data.enter(0));
                return true;
            }
            Key::Up if m.cmd => self.search.page(-1000),
            Key::Down if m.cmd => self.search.page(1000),
            Key::Up if plain => self.search.shift(-1),
            Key::Down if plain => self.search.shift(1),
            Key::PageUp => self.search.page(-8),
            Key::PageDown => self.search.page(8),
            Key::Escape if !self.search.query.is_empty() => {
                self.find("", tx);
                return true;
            }
            Key::Escape => {
                if cfg!(target_os = "macos") {
                    self.hidden = true;
                    tx.hide_app()
                } else {
                    tx.close_window()
                }
                return true;
            }
            // Return alone is the search box's submit, or a press of the focused button.
            Key::Enter if m.alt => {
                self.act(|data| data.enter(1));
                return true;
            }
            _ => return self.shortcut(e, tx),
        }
        self.moved(tx);
        true
    }
    fn shortcut(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let Key::Command(c) = e.key else { return false };
        if e.mods.shift || e.mods.alt {
            return false;
        }
        match c {
            ',' => self.open_settings(),
            'f' => {
                self.edit.set_selection(0, self.edit.text.len());
                self.edit.focused = true;
                tx.focus(FIELD, false)
            }
            'k' if self.current().is_some() => self.toggle_menu(Menu::Actions),
            'y' => self.toggle_menu(Menu::Recents),
            '1'..='4' => {
                let action = c as usize - '1' as usize;
                if self.current().is_some_and(|i| action < i.actions.len()) {
                    self.act(|data| data.enter(action))
                }
            }
            _ => return false,
        }
        true
    }

    /// An icon of 24 by 20, or nothing when none was drawn for it.
    fn picture(&self, name: &str) -> Option<El> {
        self.icons.get(name).map(|i| el().size(24., 20.).pixels(&i.whole).a11y_hidden())
    }
    /// Only the app, in a square.
    fn app_icon(&self, name: &str, size: f32) -> Option<El> {
        self.icons.get(name).map(|i| el().size(size, size).pixels(&i.app).a11y_hidden())
    }

    fn header(&self, t: &Skin) -> El {
        let style = t.pick(swift::SEARCH, shadcn::text_base(400.));
        let (faint, caret, marked) = match t {
            Swift(t) => (t.tertiary, t.accent, t.accent.alpha(0.35)),
            Shadcn(t) => (t.muted_foreground, t.foreground, t.foreground.alpha(0.15)),
        };
        let glass = match t {
            Swift(t) => glyph(&lucide::SEARCH, 17., t.secondary),
            Shadcn(t) => glyph(&lucide::SEARCH, 20., t.foreground.alpha(0.5)),
        };
        let field = text_input(&self.edit, style)
            .key(FIELD)
            .label("Search")
            .single_line()
            .grow(1.)
            .min_w(0.)
            .color(t.ink())
            .caret(caret, marked)
            .placeholder("Search conversations, projects and files", faint)
            .on_edit(|s: &mut Model| &mut s.edit)
            .on_input_key(Model::browse)
            .on_submit(|s: &mut Model, _: &mut Tx| s.act(|data| data.enter(0)));
        let mut buttons = row().gap(2.);
        if !self.edit.text.is_empty() {
            let icon = t.pick(&lucide::CIRCLE_X, &lucide::X);
            let clear = |s: &mut Model, tx: &mut Tx| s.find("", tx);
            buttons = buttons.child(icon_button("clear", icon, "Clear the search", "", false, t, clear));
        }
        let open = self.menu == Some(Menu::Recents);
        let recent = |s: &mut Model, _: &mut Tx| s.toggle_menu(Menu::Recents);
        let settings = |s: &mut Model, _: &mut Tx| s.open_settings();
        buttons = buttons
            .child(icon_button("recent", &lucide::HISTORY, "Recent searches", "⌘Y", open, t, recent))
            .child(icon_button("settings", &lucide::SETTINGS, "Settings", "⌘,", false, t, settings));
        bar().pr(12.).child(glass).child(field).child(buttons)
    }

    /// What the keys do for the picked result.
    fn footer(&self, t: &Skin) -> El {
        let count = text(self.search.count()).font(font(12., 16., 400.)).color(t.quiet());
        let mut e = row()
            .w_full()
            .h(FOOTER)
            .pl(18.)
            .pr(10.)
            .gap(t.pick(14., 8.))
            .center_y()
            .child(count.truncate().grow(1.).min_w(0.));
        let Some(item) = self.current() else { return e };
        for (i, label) in item.actions.iter().take(2).enumerate() {
            let (key, caps): (_, &[&str]) = [("first", &["↩"][..]), ("second", &["⌥", "↩"])][i];
            let name = item.info.short(label, &item.icons[i]);
            let run = move |s: &mut Model, _: &mut Tx| s.act(|data| data.enter(i));
            e = e.child(hint(key, &name, caps, false, t, run));
        }
        let open = self.menu == Some(Menu::Actions);
        let menu = |s: &mut Model, _: &mut Tx| s.toggle_menu(Menu::Actions);
        e.child(hint("actions", "Actions", &["⌘", "K"], open, t, menu))
    }

    /// The menu that is open, drawn over everything else.
    fn menus(&self, t: &Skin, layer: &mut Vec<El>) {
        let Some(menu) = self.menu else { return };
        struct Entry {
            id: String,
            name: String,
            symbol: Option<&'static Icon>,
            picture: Option<El>,
            run: Box<dyn Fn(&mut Model, &mut Tx)>,
        }
        let actions = |number: usize, row: usize, item: &Item| -> Vec<Entry> {
            let entry = |(i, label): (usize, &String)| Entry {
                id: format!("action{i}"),
                name: item.info.title(label, &item.icons[i], &item.names[i]),
                symbol: symbol(&item.icons[i]),
                picture: self.picture(&item.icons[i]),
                run: Box::new(move |s, _| s.act(|data| data.open(number, row, i))),
            };
            item.actions.iter().enumerate().map(entry).collect()
        };
        let (title, entries) = match menu {
            Menu::Actions => {
                let Some(item) = self.current() else { return };
                ("Actions", actions(self.search.number(), self.search.pos, item))
            }
            Menu::Context => {
                let Some(t) = &self.target else { return };
                ("Actions", actions(t.number, t.row, &t.item))
            }
            Menu::Recents => {
                let entry = |(i, (name, query)): (usize, &(String, String))| {
                    let query = query.clone();
                    Entry {
                        id: format!("search{i}"),
                        name: name.clone(),
                        symbol: None,
                        picture: None,
                        run: Box::new(move |s: &mut Model, tx: &mut Tx| s.find(&query, tx)),
                    }
                };
                let all: Vec<_> = self.earlier.iter().enumerate().map(entry).collect();
                (if all.is_empty() { "No recent searches" } else { "Recent searches" }, all)
            }
        };
        match t {
            Swift(t) => {
                let items = entries.into_iter().enumerate().map(|(i, e)| {
                    let run = e.run;
                    let mut item = swift::menu::item(e.id, e.name).on_press(move |s: &mut Model, tx| {
                        s.menu = None;
                        run(s, tx)
                    });
                    if menu == Menu::Actions && i < 4 {
                        item = item.keys(format!("⌘{}", i + 1));
                    }
                    match (e.symbol, e.picture) {
                        (Some(i), _) => item.icon(row().w(24.).center().child(glyph(i, 15., t.primary))),
                        (_, Some(e)) => item.icon(e),
                        _ => item,
                    }
                });
                let mut list = swift::menu::menu("menu", &self.mac, |s: &mut Model| &mut s.mac).label(title);
                if menu == Menu::Recents {
                    list = list.header(title);
                }
                list.items(items).build(t, layer)
            }
            Shadcn(t) => {
                let items = entries.into_iter().map(|e| {
                    let item = shadcn::menu::item(e.id, e.name);
                    let item = match (e.symbol, e.picture) {
                        (Some(i), _) => item.icon(i),
                        (_, Some(e)) => item.picture(e),
                        _ => item,
                    };
                    item.on_select(e.run)
                });
                let rows = shadcn::menu::rows();
                if menu == Menu::Context {
                    let at = self.target.as_ref().map(|t| t.at);
                    return shadcn::context_menu::context_menu("menu", at)
                        .label(title)
                        .focus_return(FIELD)
                        .on_close(|s: &mut Model, _| s.close_menu())
                        .rows(rows.items(items))
                        .build(t, layer);
                }
                let up = menu == Menu::Actions;
                let list = shadcn::dropdown_menu::dropdown_menu("menu")
                    .anchor(if up { "actions" } else { "recent" })
                    .side(if up { Side::Top } else { Side::Bottom })
                    .align(Align::End)
                    .gap(if up { 6. } else { 4. })
                    .min_width(if up { 200. } else { 180. })
                    .focus_return(FIELD)
                    .label(title)
                    .open(true)
                    .on_open_change(|s: &mut Model, on, _| {
                        if !on {
                            s.close_menu()
                        }
                    })
                    .rows(rows.label(title).items(items));
                let list = if up { list.number_keys() } else { list };
                list.build(t, layer);
            }
        }
    }
}

/// The top row, which also moves the window. The window's own buttons are at its left.
fn bar() -> El {
    row().w_full().h(HEADER).pl(90.).gap(10.).center_y().window_drag()
}

/// An icon button of the search row. `lit` while its menu is open.
fn icon_button(
    key: &str, icon: &'static Icon, name: &str, keys: &str, lit: bool, t: &Skin,
    press: impl Fn(&mut Model, &mut Tx) + 'static,
) -> El {
    let help = if keys.is_empty() { name.into() } else { format!("{name}  {keys}") };
    let button = match t {
        Swift(t) => {
            let e = swift::icon_button(key, glyph(icon, 15., t.secondary), name, t, press);
            if lit { e.fill(t.control) } else { e }
        }
        Shadcn(t) => shadcn::button::icon_button(key, icon, name)
            .variant(shadcn::button::Variant::Ghost)
            .size(shadcn::button::Size::IconSm)
            .ink(t.muted_foreground)
            .hover_ink(t.accent_foreground)
            .lit(lit)
            .on_press(press)
            .build(t),
    };
    if lit { button } else { button.help(help) }
}

/// A button of the bottom bar, which names the keys that do the same.
fn hint(
    key: &str, name: &str, caps: &[&str], lit: bool, t: &Skin,
    press: impl Fn(&mut Model, &mut Tx) + 'static,
) -> El {
    match t {
        Swift(t) => {
            let e = swift::button::bar_button(key, name, caps, t, press);
            if lit { e.fill(t.control) } else { e }
        }
        Shadcn(t) => shadcn::button::button(key, name)
            .variant(shadcn::button::Variant::Ghost)
            .size(shadcn::button::Size::Xs)
            .ink(t.muted_foreground)
            .hover_ink(t.accent_foreground)
            .lit(lit)
            .child(shadcn::kbd::kbd_group(caps.iter().copied()).build(t))
            .on_press(press)
            .build(t),
    }
}

/// Actions that belong to no app have a symbol instead.
fn symbol(name: &str) -> Option<&'static Icon> {
    Some(match name {
        "act-details" => &lucide::INFO,
        "act-folder" => &lucide::FOLDER,
        "act-copy" => &lucide::COPY,
        "act-show" => &lucide::LIST,
        _ => return None,
    })
}

pub fn on_key(s: &mut Model, e: &KeyEvent, tx: &mut Tx) -> bool {
    if s.showcase {
        return false;
    }
    if s.search.settings.is_some() { s.settings_key(e, tx) } else { s.browse(e, tx) }
}

/// Runs before every drawing: follow the search box, and ask again while a search waits.
pub fn poll(s: &mut Model, _: f64, tx: &mut Tx) -> bool {
    if s.showcase {
        return false;
    }
    // The Swift menu closes by itself.
    if s.look == Look::Swift && s.menu.is_some() && !s.mac.is_open() {
        s.menu = None;
    }
    let before = (s.search.number(), s.search.loading);
    if s.search.query != s.edit.text && s.search.settings.is_none() {
        s.pointer = None;
        s.search.filter(&s.edit.text);
    }
    s.search.retry();
    if s.search.loading.is_some() {
        tx.wake_after(search::RETRY);
    }
    if s.shown != s.search.number() {
        s.shown = s.search.number();
        // Placeholders and their results have the same places.
        tx.scroll_to_instant(LIST, 0., 0.);
        s.hovered = None;
        s.point();
        if s.menu == Some(Menu::Actions) {
            s.close_menu();
        }
    }
    before != (s.search.number(), s.search.loading)
}

/// The app is in front again after Escape hid it, so look for what is new.
pub fn on_focus(s: &mut Model, on: bool, _: &mut Tx) {
    if on && std::mem::take(&mut s.hidden) {
        let query = s.search.query.clone();
        s.search.filter(&query);
    }
}

pub fn view(s: &Model, cx: &mut Cx<Model>) -> El {
    let mut layer = vec![];
    if s.showcase {
        let page = gallery::page(&s.gallery, s.look, is_dark(cx), cx, &mut layer);
        return rune_headless::root(page, layer);
    }
    let t = Skin::new(s.look, cx);
    cx.foreground(t.ink());
    cx.help_look(match &t {
        Swift(t) => swift::popover::tooltip(t),
        Shadcn(t) => shadcn::tooltip::help_look(t),
    });
    // Each look has its own key, so that switching draws the new one at once.
    let page = col().w_full().h_full().fill(t.paper());
    let page = if s.search.settings.is_some() {
        page.key(t.pick("settings-swift", "settings-shadcn")).child(s.settings_page(&t, &mut layer))
    } else {
        s.menus(&t, &mut layer);
        page.key(t.pick("search-swift", "search-shadcn"))
            .child(s.header(&t))
            .child(t.line())
            .child(s.results(&t))
            .child(t.line())
            .child(s.footer(&t))
    };
    rune_headless::root(shadcn::accordion::unfaded(page), layer)
}
