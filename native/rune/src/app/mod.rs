//! The Findhound window in both looks: the search row, the bar at the bottom, the menus and
//! the keys. docs/looks.md has the sizes. Each look draws with its own kit.
mod ask;
mod menus;
mod pane;
mod results;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    gallery,
    kit::{self, Look, font, glyph, lucide, shadcn, swift},
    search::{
        self, Item, Search,
        preview::{Background, ChatApp, FOLLOW, Preview, Prose, Task},
    },
};
use rune::{
    Color, Cx, El, Icon, Key, KeyEvent, Pixels, PointerPress, TextEdit, TextStyle, Tx, Waker, col, el,
    row, text, text_input,
};
use std::{collections::HashMap, time::Duration};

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
    /// The apps that can start a chat, above or below the buttons for them.
    Chats(ask::Spot),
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
    /// The same for the shadcn look.
    web: rune_headless::MenuState,
    target: Option<Target>,
    earlier: Vec<(String, String)>,
    /// The setting whose pop-up menu is open.
    picker: Option<usize>,
    /// Escape hid the app, so the list is from before.
    hidden: bool,

    /// What is shown beside the list, its messages as text, and how often that changed.
    preview: Option<Preview>,
    prose: Vec<Prose>,
    panes: usize,
    /// Which of the preview's requests to scroll was the last one.
    revealed: usize,
    /// When to show the picked row, while the arrow keys move.
    follow: Option<f64>,
    double: Option<pane::Click>,

    /// Where a new chat can start, in the order to show them.
    apps: Vec<ChatApp>,
    asking: Option<Task<Option<Vec<ChatApp>>>>,
    /// The app that is being opened with a new chat.
    starting: Option<(String, Task<Option<Vec<ChatApp>>>)>,
    /// What the buttons under the pointer would hand over.
    reaching: Option<Background>,
    /// The same for the open menu.
    asked: Option<Background>,
    wake: Option<Waker>,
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
    fn upright(&self) -> El {
        match self {
            Swift(t) => swift::divider::vertical(t),
            Shadcn(t) => shadcn::separator::separator().vertical().build(t),
        }
    }
    /// The color of a line.
    fn rule(&self) -> Color {
        match self {
            Swift(t) => t.line,
            Shadcn(t) => t.border,
        }
    }
    /// Small text.
    fn detail(&self) -> TextStyle {
        self.pick(swift::DETAIL, shadcn::text_xs(400.))
    }
    /// What a message or a row stands out with.
    fn bar(&self) -> Color {
        match self {
            Swift(t) => t.accent,
            Shadcn(t) => t.primary,
        }
    }
    fn hover(&self) -> Color {
        match self {
            Swift(t) => t.hover,
            Shadcn(t) => t.accent.alpha(0.5),
        }
    }
    fn spinner(&self) -> El {
        match self {
            Swift(t) => swift::progress::spinner(swift::button::Size::Small, t),
            Shadcn(t) => shadcn::spinner::spinner().build(t),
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
            web: Default::default(),
            target: None,
            earlier: vec![],
            picker: None,
            hidden: false,
            preview: None,
            prose: vec![],
            panes: 0,
            revealed: 0,
            follow: None,
            double: None,
            apps: ChatApp::saved(),
            asking: None,
            starting: None,
            reaching: None,
            asked: None,
            wake: None,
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
    fn act<T>(&mut self, run: impl FnOnce(&mut Search) -> T) -> T {
        let found = run(&mut self.search);
        if self.search.query != self.edit.text {
            self.edit = TextEdit::new(&self.search.query);
            self.edit.focused = self.search.settings.is_none();
        }
        found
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
        self.follow(tx);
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
            let (top, height) = self.search.layout.place(row);
            top + height / 2. - self.search.offset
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
            Menu::Chats(ask::Spot::Footer) => self.mac.above(ask::Spot::Footer.more()),
            Menu::Chats(spot) => self.mac.below(spot.more()),
        }
        self.web.open();
        self.menu = Some(menu);
    }
    fn close_menu(&mut self) {
        self.menu = None;
        self.mac.close();
        self.web.close();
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
            Key::Right if plain && self.edit.focused && self.preview.is_none() => {
                // At the end of the words there is nothing to move over.
                let end = self.edit.text.len();
                return (self.edit.anchor, self.edit.focus) == (end, end) && self.show_picked();
            }
            Key::Escape if self.preview.is_some() => {
                self.close_preview();
                self.edit.focused = true;
                tx.focus(FIELD, false);
                return true;
            }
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
        if c.eq_ignore_ascii_case(&'g') && !e.mods.alt && self.preview.is_some() {
            self.step(if e.mods.shift { -1 } else { 1 });
            return true;
        }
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
            'p' if self.preview.is_some() => self.close_preview(),
            'p' => return self.show_picked(),
            'n' => {
                let (Some(app), Some(with)) = (self.apps.first().cloned(), self.search.background()) else {
                    return false;
                };
                self.start(&app, &with)
            }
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

    /// The count, the new chats, and what the keys do for the picked result.
    fn footer(&self, t: &Skin, window: f32) -> El {
        let count = self.search.count();
        let mut room = window - 28. - 6.5 * count.len() as f32;
        let gap = t.pick(14., 8.);
        let count = text(count).font(font(12., 16., 400.)).color(t.quiet());
        let mut e = row().w_full().h(FOOTER).pl(18.).pr(10.).gap(gap).center_y().child(count);
        if let Some(ask) = self.search.background().and_then(|b| self.ask_buttons(ask::Spot::Footer, &b, t)) {
            let buttons = self.apps.len().min(search::preview::BUTTONS) + 1;
            room -= 14. + 30. + buttons as f32 * t.pick(31., 33.);
            e = e.child(ask.pl(t.pick(0., 6.)));
        }
        e = e.child(el().grow(1.));
        let Some(item) = self.current() else { return e };
        // A narrow window leaves out the second one, and then the first.
        room -= 100. + gap;
        for (i, label) in item.actions.iter().take(2).enumerate() {
            let (key, caps): (_, &[&str]) = [("first", &["↩"][..]), ("second", &["⌥", "↩"])][i];
            let name = item.info.short(label, &item.icons[i]);
            room -= 19. + 6.6 * name.len() as f32 + 24. * caps.len() as f32 + gap;
            if room < 0. {
                break;
            }
            let run = move |s: &mut Model, _: &mut Tx| s.act(|data| data.enter(i));
            e = e.child(hint(key, &name, caps, false, t, run));
        }
        let open = self.menu == Some(Menu::Actions);
        let menu = |s: &mut Model, _: &mut Tx| s.toggle_menu(Menu::Actions);
        e.child(hint("actions", "Actions", &["⌘", "K"], open, t, menu))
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

/// A button with any small picture, as wide as the icon buttons.
fn face_button(
    key: &str, face: El, name: &str, lit: bool, disabled: bool, t: &Skin,
    press: impl Fn(&mut Model, &mut Tx) + 'static,
) -> El {
    match t {
        Swift(t) => {
            let e = swift::quiet_button(row().center().w(30.).h(28.).child(face), t);
            let e = if lit { e.fill(t.control) } else { e };
            let e = if disabled { e.layer_opacity(0.5) } else { e };
            let e = swift::button::focus_ring(e, t).keyboard_focus_only();
            rune_headless::Button::new(e).label(name).disabled(disabled).on_press(press).build().key(key.to_string())
        }
        Shadcn(t) => shadcn::button::button(key, "")
            .name(name)
            .variant(shadcn::button::Variant::Ghost)
            .size(shadcn::button::Size::IconSm)
            .child(face)
            .lit(lit)
            .disabled(disabled)
            .on_press(press)
            .build(t),
    }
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

/// Runs once, when there is a window to wake.
pub fn setup(s: &mut Model, wake: Waker) {
    s.wake = Some(wake);
    s.load_chat_apps();
}

pub fn on_key(s: &mut Model, e: &KeyEvent, tx: &mut Tx) -> bool {
    if s.showcase {
        return false;
    }
    if s.search.settings.is_some() { s.settings_key(e, tx) } else { s.browse(e, tx) }
}

/// Runs before every drawing: follow the search box, and ask again while a search waits.
pub fn poll(s: &mut Model, clock: f64, tx: &mut Tx) -> bool {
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
        s.follow(tx);
    }
    let chats = s.poll_chats();
    s.poll_preview(clock, tx) | chats | (before != (s.search.number(), s.search.loading))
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
        let (wide, _) = cx.window_size();
        let list = s.results(&t);
        let body = match &s.preview {
            None => list,
            Some(p) => {
                let list = list.grow(0.).w(s.list_width(wide)).h_full();
                row().w_full().grow(1.).min_h(0.).child(list).child(t.upright()).child(s.pane(p, &t))
            }
        };
        page.key(t.pick("search-swift", "search-shadcn"))
            .child(s.header(&t))
            .child(t.line())
            .child(body)
            .child(t.line())
            .child(s.footer(&t, wide))
    };
    rune_headless::root(shadcn::accordion::unfaded(page), layer)
}
