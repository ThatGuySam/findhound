//! shadcn's DropdownMenu and the macOS menu. The list of entries, its keyboard and its
//! submenus are here too, for the context menu, the menu bar and the select.
use super::*;
use gpui::{
    AnyElement, App, Bounds, Context, ElementId, Entity, IntoElement, KeyDownEvent, MouseButton,
    Pixels, Point, RenderOnce, Role, ScrollHandle, SharedString, Subscription, Task, Window, div,
    point, prelude::*, px,
};
use std::{cell::Cell, rc::Rc, time::Duration};

pub(super) type Run = Rc<dyn Fn(&mut Window, &mut App)>;

/// The mark in front of an entry.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MenuMark {
    #[default]
    None,
    Check(bool),
    Radio(bool),
}
impl MenuMark {
    fn on(self) -> bool {
        matches!(self, Self::Check(true) | Self::Radio(true))
    }
}

#[derive(Clone)]
pub struct MenuItem {
    label: SharedString,
    icon: Option<Icon>,
    picture: Option<Rc<dyn Fn() -> AnyElement>>,
    shortcut: Option<SharedString>,
    mark: MenuMark,
    disabled: bool,
    destructive: bool,
    inset: bool,
    stay: bool,
    sub: Option<Rc<Menu>>,
    run: Option<Run>,
}

pub fn menu_item(label: impl Into<SharedString>) -> MenuItem {
    MenuItem {
        label: label.into(),
        icon: None,
        picture: None,
        shortcut: None,
        mark: MenuMark::None,
        disabled: false,
        destructive: false,
        inset: false,
        stay: false,
        sub: None,
        run: None,
    }
}

impl MenuItem {
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// Something else in the place of the icon, such as an app's own.
    pub fn picture<E: IntoElement>(mut self, draw: impl Fn() -> E + 'static) -> Self {
        self.picture = Some(Rc::new(move || draw().into_any_element()));
        self
    }
    /// Only shown. The owner binds the key.
    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }
    pub fn mark(mut self, mark: MenuMark) -> Self {
        self.mark = mark;
        self
    }
    pub fn checked(self, checked: bool) -> Self {
        self.mark(MenuMark::Check(checked))
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }
    /// Starts where the text of checkbox items starts.
    pub fn inset(mut self) -> Self {
        self.inset = true;
        self
    }
    /// The menu stays open after it is chosen.
    pub fn stay_open(mut self) -> Self {
        self.stay = true;
        self
    }
    pub fn on_select(mut self, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.run = Some(Rc::new(run));
        self
    }
}

#[derive(Clone)]
pub(super) enum Entry {
    Item(MenuItem),
    Label(SharedString, bool),
    Separator,
}

/// The entries of a menu, in order.
#[derive(Clone, Default)]
pub struct Menu {
    pub(super) entries: Vec<Entry>,
    /// The entry that is highlighted when it opens.
    pub(super) start: Option<usize>,
}
impl Menu {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(Entry::Item(item));
        self
    }
    pub fn items(mut self, items: impl IntoIterator<Item = MenuItem>) -> Self {
        self.entries.extend(items.into_iter().map(Entry::Item));
        self
    }
    /// An item that opens another menu beside it.
    pub fn sub(self, mut item: MenuItem, build: impl FnOnce(Menu) -> Menu) -> Self {
        item.sub = Some(Rc::new(build(Menu::new())));
        self.item(item)
    }
    /// Items of which one is on. `change` gets the value of the one that was chosen.
    pub fn radio<T: Clone + PartialEq + 'static>(
        self,
        value: &T,
        items: impl IntoIterator<Item = (T, MenuItem)>,
        change: impl Fn(&T, &mut Window, &mut App) + 'static,
    ) -> Self {
        let change = Rc::new(change);
        self.items(items.into_iter().map(|(own, item)| {
            let change = change.clone();
            item.mark(MenuMark::Radio(own == *value))
                .on_select(move |window, cx| change(&own, window, cx))
        }))
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.entries.push(Entry::Label(label.into(), false));
        self
    }
    pub fn inset_label(mut self, label: impl Into<SharedString>) -> Self {
        self.entries.push(Entry::Label(label.into(), true));
        self
    }
    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn get(&self, ix: usize) -> Option<&MenuItem> {
        match self.entries.get(ix) {
            Some(Entry::Item(item)) => Some(item),
            _ => None,
        }
    }
    /// What an item does.
    pub(super) fn action(&self, ix: usize) -> Option<Run> {
        self.get(ix)?.run.clone()
    }
    fn enabled(&self, ix: usize) -> bool {
        self.get(ix).is_some_and(|item| !item.disabled)
    }
    /// The next enabled item in a direction. It stops at the ends, as Radix and macOS do.
    pub(super) fn step(&self, from: Option<usize>, by: isize) -> Option<usize> {
        let mut all = 0..self.entries.len();
        match (from, by > 0) {
            (None, true) => all.find(|ix| self.enabled(*ix)),
            (None, false) => all.rfind(|ix| self.enabled(*ix)),
            (Some(from), true) => all
                .find(|ix| *ix > from && self.enabled(*ix))
                .or(Some(from)),
            (Some(from), false) => all
                .rfind(|ix| *ix < from && self.enabled(*ix))
                .or(Some(from)),
        }
    }
    /// The item that starts with what was typed. One letter again and again goes through
    /// all of its items.
    pub(super) fn typed(&self, text: &str, from: Option<usize>) -> Option<usize> {
        let text = text.to_lowercase();
        let first = text.chars().next()?;
        let again = text.chars().all(|c| c == first);
        let text = if again { first.to_string() } else { text };
        let count = self.entries.len();
        let start = from.map_or(0, |ix| ix + usize::from(again));
        (0..count).map(|i| (start + i) % count).find(|ix| {
            let item = self.get(*ix).filter(|item| !item.disabled);
            item.is_some_and(|item| item.label.to_lowercase().starts_with(&text))
        })
    }
}

#[derive(Default)]
struct Level {
    active: Option<usize>,
    /// The item whose submenu is open. Its level is the next one.
    sub: Option<usize>,
    scroll: ScrollHandle,
    place: Rc<Cell<Bounds<Pixels>>>,
}

/// An open or closed menu. Make one to open it from a key or a right click.
pub struct MenuState {
    open: bool,
    at: Option<Bounds<Pixels>>,
    pub(super) focus: Entity<PopupFocus>,
    shown: Rc<Menu>,
    levels: Vec<Level>,
    /// The level the keyboard is in.
    here: usize,
    /// Just opened, and whether by keyboard.
    fresh: Option<bool>,
    /// Where the press was that opened it. Its release there chooses nothing.
    press: Option<Point<Pixels>>,
    typed: String,
    typed_at: Option<std::time::Instant>,
    /// Where the pointer last was on the item of the open submenu.
    apex: Option<Point<Pixels>>,
    /// An item on the way to the submenu, which only counts if the pointer stays.
    waiting: Option<(usize, usize)>,
    timer: Option<Task<()>>,
    /// Scrolls while the pointer is on a strip.
    rolling: Option<Task<()>>,
    _window: Subscription,
}

enum Act {
    Ignored,
    Used,
    Choose(usize, usize),
    /// Left or right where no submenu opens or closes.
    Edge(isize),
}

impl MenuState {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            at: None,
            focus: cx.new(|cx| PopupFocus::new(cx)),
            shown: Default::default(),
            levels: vec![Level::default()],
            here: 0,
            fresh: None,
            press: None,
            typed: String::new(),
            typed_at: None,
            apex: None,
            waiting: None,
            timer: None,
            rolling: None,
            _window: cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() {
                    this.close(cx)
                }
            }),
        }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    /// Opens it at its trigger, or where the component is if it has none.
    pub fn open(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.show(None, window, cx)
    }
    /// Opens it next to something else.
    pub fn open_at(&mut self, at: Bounds<Pixels>, window: &Window, cx: &mut Context<Self>) {
        self.show(Some(at), window, cx)
    }
    /// Opens it at the pointer.
    pub fn open_at_point(&mut self, at: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        self.show(Some(Bounds::new(at, Default::default())), window, cx)
    }
    pub(super) fn show(
        &mut self,
        at: Option<Bounds<Pixels>>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let keyboard = window.last_input_was_keyboard();
        self.press = (!keyboard).then(|| window.mouse_position());
        self.open = true;
        self.at = at;
        self.levels = vec![Level::default()];
        self.here = 0;
        self.fresh = Some(keyboard);
        self.settle();
        cx.notify()
    }
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            self.settle();
            cx.notify()
        }
    }
    pub fn toggle(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.open {
            self.close(cx)
        } else {
            self.open(window, cx)
        }
    }
    fn settle(&mut self) {
        self.typed.clear();
        self.apex = None;
        self.waiting = None;
        self.timer = None;
        self.rolling = None;
    }

    fn menu(&self, depth: usize) -> Option<Rc<Menu>> {
        let mut menu = self.shown.clone();
        for level in self.levels.iter().take(depth) {
            menu = menu.get(level.sub?)?.sub.clone()?;
        }
        Some(menu)
    }
    fn activate(&mut self, depth: usize, ix: Option<usize>, cx: &mut Context<Self>) {
        self.levels.truncate(depth + 1);
        let Some(level) = self.levels.get_mut(depth) else {
            return;
        };
        level.sub = None;
        level.active = ix;
        self.here = depth;
        self.apex = None;
        self.waiting = None;
        self.timer = None;
        cx.notify()
    }
    fn open_sub(&mut self, depth: usize, ix: usize, keyboard: bool, cx: &mut Context<Self>) {
        self.activate(depth, Some(ix), cx);
        let Some(level) = self.levels.get_mut(depth) else {
            return;
        };
        level.sub = Some(ix);
        self.levels.push(Level::default());
        if keyboard {
            self.here = depth + 1;
            let first = self.menu(depth + 1).and_then(|menu| menu.step(None, 1));
            self.levels[depth + 1].active = first;
        }
    }
    fn later(&mut self, wait: u64, cx: &mut Context<Self>, run: fn(&mut Self, &mut Context<Self>)) {
        let timer = cx.background_executor().timer(Duration::from_millis(wait));
        self.timer = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, run);
        }));
    }
    /// The pointer moved on an item.
    fn hover(&mut self, depth: usize, ix: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(level) = self.levels.get(depth).filter(|_| self.open) else {
            return;
        };
        if level.sub == Some(ix) {
            self.apex = Some(at);
            if self.waiting.take().is_some() {
                self.timer = None;
            }
            return;
        }
        let toward = (self.apex.zip(self.levels.get(depth + 1)))
            .is_some_and(|(apex, sub)| on_the_way(apex, at, sub.place.get()));
        if level.sub.is_some() && toward {
            if self.waiting.replace((depth, ix)).is_none() {
                self.later(300, cx, |this, cx| {
                    if let Some((depth, ix)) = this.waiting {
                        this.enter(depth, ix, cx)
                    }
                })
            }
            return;
        }
        if level.active != Some(ix) || level.sub.is_some() {
            self.enter(depth, ix, cx)
        }
    }
    fn enter(&mut self, depth: usize, ix: usize, cx: &mut Context<Self>) {
        let menu = self.menu(depth);
        let item = menu.as_ref().and_then(|menu| menu.get(ix));
        let on = item.is_some_and(|item| !item.disabled);
        self.activate(depth, on.then_some(ix), cx);
        if on && item.is_some_and(|item| item.sub.is_some()) {
            self.later(100, cx, |this, cx| {
                let depth = this.levels.len() - 1;
                if let Some(ix) = this.levels[depth].active {
                    this.open_sub(depth, ix, false, cx)
                }
            })
        }
    }
    fn leave(&mut self, depth: usize, ix: usize, cx: &mut Context<Self>) {
        let level = self.levels.get(depth);
        if self.open && level.is_some_and(|l| l.active == Some(ix) && l.sub.is_none()) {
            self.activate(depth, None, cx)
        }
    }

    fn key(&mut self, event: &KeyDownEvent, numbered: bool, cx: &mut Context<Self>) -> Act {
        let stroke = &event.keystroke;
        let mods = stroke.modifiers;
        let key = match (&*stroke.key, mods.control) {
            ("n", true) => "down",
            ("p", true) => "up",
            (key, _) => key,
        };
        if mods.platform || mods.alt || mods.control && key == &*stroke.key {
            return Act::Ignored;
        }
        let depth = self.here;
        let Some(menu) = self.menu(depth) else {
            return Act::Ignored;
        };
        let active = self.levels[depth].active;
        let item = active.and_then(|ix| menu.get(ix));
        let sub = item.is_some_and(|item| item.sub.is_some());
        let go = |this: &mut Self, ix: Option<usize>, cx: &mut Context<Self>| {
            this.activate(depth, ix, cx);
            if let Some(ix) = ix {
                reveal(&this.levels[depth].scroll, ix);
            }
            Act::Used
        };
        match key {
            "escape" => return Act::Ignored,
            "down" => return go(self, menu.step(active, 1), cx),
            "up" => return go(self, menu.step(active, -1), cx),
            "home" | "pageup" => return go(self, menu.step(None, 1), cx),
            "end" | "pagedown" => return go(self, menu.step(None, -1), cx),
            "right" if sub => {
                self.open_sub(depth, active.unwrap(), true, cx);
                return Act::Used;
            }
            "left" if depth > 0 => {
                let back = self.levels[depth - 1].active;
                self.activate(depth - 1, back, cx);
                return Act::Used;
            }
            "right" => return Act::Edge(1),
            "left" => return Act::Edge(-1),
            "enter" => return active.map_or(Act::Used, |ix| Act::Choose(depth, ix)),
            _ => {}
        }
        let now = cx.background_executor().now();
        let fresh = (self.typed_at).is_none_or(|at| now - at > Duration::from_secs(1));
        if fresh {
            self.typed.clear();
        }
        if key == "space" && self.typed.is_empty() {
            return active.map_or(Act::Used, |ix| Act::Choose(depth, ix));
        }
        if let (true, Ok(n @ 1..)) = (numbered && depth == 0, key.parse::<usize>()) {
            let nth = (0..menu.entries.len())
                .filter(|ix| menu.get(*ix).is_some())
                .nth(n - 1);
            return match nth.filter(|ix| menu.enabled(*ix)) {
                Some(ix) => Act::Choose(depth, ix),
                None => Act::Used,
            };
        }
        if let Some(text) = stroke.key_char.as_ref().filter(|c| c.chars().count() == 1) {
            self.typed.push_str(text);
            self.typed_at = Some(now);
            if let Some(ix) = menu.typed(&self.typed, active) {
                return go(self, Some(ix), cx);
            }
        }
        Act::Used
    }
}

/// The strip with a chevron at the end of a list that goes on.
const STRIP: Pixels = px(20.);

/// Scrolls so that an item is clear of the strips.
fn reveal(scroll: &ScrollHandle, ix: usize) {
    let (Some(item), view) = (scroll.bounds_for_item(ix), scroll.bounds()) else {
        return scroll.scroll_to_item(ix);
    };
    let (most, offset) = (scroll.max_offset().y, scroll.offset());
    let up = view.top() + STRIP - item.top();
    let down = view.bottom() - STRIP - item.bottom();
    let y = offset.y.max(up).min(down.max(up)).clamp(-most, px(0.));
    scroll.set_offset(point(offset.x, y));
}

/// Whether the pointer is between where it left the item and the near edge of the
/// submenu, so that it can cross other items to get there.
fn on_the_way(apex: Point<Pixels>, at: Point<Pixels>, sub: Bounds<Pixels>) -> bool {
    let right = sub.center().x > apex.x;
    let (edge, back) = if right {
        (sub.left(), px(-5.))
    } else {
        (sub.right(), px(5.))
    };
    let corners = [
        apex + point(back, px(0.)),
        point(edge, sub.top() - px(4.)),
        point(edge, sub.bottom() + px(4.)),
    ];
    let side = |a: Point<Pixels>, b: Point<Pixels>| {
        f32::from(b.x - a.x) * f32::from(at.y - a.y) - f32::from(b.y - a.y) * f32::from(at.x - a.x)
    };
    let turns = [0, 1, 2].map(|i| side(corners[i], corners[(i + 1) % 3]));
    turns.iter().all(|v| *v >= 0.) || turns.iter().all(|v| *v <= 0.)
}

/// How a list of entries looks and behaves where its owners differ.
#[derive(Clone)]
pub(super) struct MenuStyle {
    /// Shows 1 to 9 on the items, which choose them.
    pub numbered: bool,
    /// The check is at the end, as in shadcn's select.
    pub check_last: bool,
    /// Small grey labels, as in shadcn's select.
    pub quiet_labels: bool,
    pub min_width: Pixels,
    pub width: Option<Pixels>,
    /// As wide as the trigger at least.
    pub as_trigger: bool,
    /// List and options instead of menu and items, for screen readers.
    pub listbox: bool,
    /// It opens over its trigger.
    pub covers: bool,
    /// Every item keeps room for a check in front, as macOS does.
    pub check_room: bool,
    /// Left and right at the ends, for a menu bar.
    pub edge: Option<Rc<dyn Fn(isize, &mut Window, &mut App)>>,
    pub change: Option<OnOpen>,
}
impl Default for MenuStyle {
    fn default() -> Self {
        Self {
            numbered: false,
            check_last: false,
            quiet_labels: false,
            min_width: px(128.),
            width: None,
            as_trigger: false,
            listbox: false,
            covers: false,
            check_room: false,
            edge: None,
            change: None,
        }
    }
}

pub(super) fn close_menu(
    state: &Entity<MenuState>,
    change: &Option<OnOpen>,
    window: &mut Window,
    cx: &mut App,
) {
    if !state.read(cx).open {
        return;
    }
    let focus = state.read(cx).focus.clone();
    state.update(cx, |state, cx| state.close(cx));
    PopupFocus::release(&focus, window, cx);
    if let Some(run) = change {
        run(false, window, cx)
    }
}

fn choose(
    state: &Entity<MenuState>,
    style: &MenuStyle,
    depth: usize,
    ix: usize,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(menu) = state.read(cx).menu(depth).filter(|_| state.read(cx).open) else {
        return;
    };
    let Some(item) = menu.get(ix).filter(|item| !item.disabled) else {
        return;
    };
    if item.sub.is_some() {
        let keyboard = window.last_input_was_keyboard();
        if state.read(cx).levels[depth].sub != Some(ix) || keyboard {
            state.update(cx, |state, cx| state.open_sub(depth, ix, keyboard, cx));
        }
        return;
    }
    if !item.stay {
        close_menu(state, &style.change, window, cx);
    }
    if let Some(run) = &item.run {
        run(window, cx)
    }
    if item.stay {
        // The entries read values that just changed.
        state.update(cx, |_, cx| cx.notify())
    }
}

/// The popup of a menu, still to be placed by its owner.
pub(super) fn menu_popup(
    state: &Entity<MenuState>,
    style: MenuStyle,
    build: impl FnOnce(&mut Window, &mut App) -> Menu + 'static,
    cx: &mut App,
) -> Floating {
    let now = state.read(cx);
    let (open, at, focus) = (now.open, now.at, now.focus.clone());
    let swift = cx.theme().swift();
    let (keys, closing, content) = (state.clone(), state.clone(), state.clone());
    let (key_style, change) = (style.clone(), style.change.clone());
    let covers = style.covers;
    floating("menu")
        .open(open)
        .at(at)
        .modal(true)
        .track_focus(&focus)
        .gap(px(4.))
        .slide(px(if swift { 0. } else { 8. }))
        .role(if style.listbox {
            Role::ListBox
        } else {
            Role::Menu
        })
        .on_dismiss(move |_, window, cx| close_menu(&closing, &change, window, cx))
        .on_key(move |event, window, cx| {
            let numbered = key_style.numbered;
            match keys.update(cx, |state, cx| state.key(event, numbered, cx)) {
                Act::Ignored => return false,
                Act::Used => {}
                Act::Choose(depth, ix) => choose(&keys, &key_style, depth, ix, window, cx),
                Act::Edge(by) => {
                    if let Some(run) = &key_style.edge {
                        run(by, window, cx)
                    }
                }
            }
            true
        })
        .content(move |room, window, cx| {
            let menu = Rc::new(build(window, cx));
            content.update(cx, |state, _| {
                state.shown = menu.clone();
                if let Some(keyboard) = state.fresh.take() {
                    let keyboard = keyboard || covers;
                    let first = keyboard.then(|| menu.step(None, 1)).flatten();
                    let start = menu.start.or(first);
                    state.levels[0].active = start;
                    if let (Some(ix), false) = (start, covers) {
                        state.levels[0].scroll.scroll_to_item(ix);
                    }
                    if covers {
                        let skip = point(px(0.), -room.skip);
                        state.levels[0].scroll.set_offset(skip);
                    }
                }
            });
            list(&content, menu, 0, style, room, window, cx)
        })
}

/// CSS letter-spacing, which GPUI's text has not.
pub(super) fn spaced(text: &str, space: Pixels) -> gpui::Div {
    let letters = text.chars().map(|c| div().child(c.to_string()));
    div().flex().flex_none().gap(space).children(letters)
}

/// One level of a menu.
fn list(
    state: &Entity<MenuState>,
    menu: Rc<Menu>,
    depth: usize,
    style: MenuStyle,
    room: PopupRoom,
    _: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let t = cx.theme().clone();
    let now = state.read(cx);
    let level = now.levels.get(depth);
    let scroll = level.map(|l| l.scroll.clone()).unwrap_or_default();
    let items = menu.entries.iter();
    // macOS keeps room for the check in front of every item once one can have it.
    let marks = style.check_room
        || t.swift()
            && items.clone().any(|entry| match entry {
                Entry::Item(item) => item.mark != MenuMark::None,
                _ => false,
            });
    let mut number = 0;
    let rows: Vec<_> = items
        .enumerate()
        .map(|(ix, entry)| match entry {
            Entry::Item(item) => {
                number += 1;
                // One with keys of its own, or more behind it, shows that instead.
                let plain = item.shortcut.is_none() && item.sub.is_none();
                let number =
                    (style.numbered && plain && depth == 0 && number < 10).then_some(number);
                row(state, item, depth, ix, number, marks, &style, &t, cx).into_any_element()
            }
            Entry::Label(text, inset) => label(text.clone(), *inset || marks, &style, &t),
            Entry::Separator => div()
                .flex_none()
                .h(px(1.))
                .my(t.pick(px(5.), px(4.)))
                // Edge to edge inside the border in shadcn, short on macOS.
                .mx(t.pick(px(9.), px(-4.)))
                .bg(t.color.border)
                .into_any_element(),
        })
        .collect();
    let pad = t.pick(px(5.), px(5.));
    let entries = div()
        .id("entries")
        .track_scroll(&scroll)
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .px(pad)
        .min_w(if style.as_trigger {
            style.min_width.max(room.trigger.size.width)
        } else {
            style.min_width
        })
        .when_some(style.width, |el, width| el.w(width))
        .children(rows);
    // macOS marks where a menu goes on, and so does shadcn's select.
    let strips = (t.swift() || style.check_last || style.check_room) && level.is_some();
    let (most, offset) = (scroll.max_offset().y, scroll.offset().y);
    let strip = |up: bool| {
        let (state, handle) = (state.clone(), scroll.clone());
        let icon = if up {
            Icon::ChevronUp
        } else {
            Icon::ChevronDown
        };
        let at = div()
            .id(if up { "up" } else { "down" })
            .absolute()
            .left(px(1.))
            .right(px(1.))
            .h(STRIP)
            .flex()
            .items_center()
            .justify_center()
            .bg(t.color.popover)
            .occlude()
            .on_hover(move |over, _, cx| {
                let handle = handle.clone();
                let over = *over;
                state.update(cx, |state, cx| {
                    state.rolling = over.then(|| roll(handle, up, cx));
                })
            })
            .child(icon.draw(t.pick(px(12.), px(16.)), t.color.popover_foreground));
        if up { at.top(pad) } else { at.bottom(pad) }
    };
    // The space above and below stays, so that scrolled items end before the round corners.
    div()
        .relative()
        .flex()
        .flex_col()
        .min_h_0()
        .py(pad)
        .child(entries)
        .when(strips && offset < px(-1.), |el| el.child(strip(true)))
        .when(strips && offset > px(1.) - most, |el| {
            el.child(strip(false))
        })
}

/// Scrolls for as long as the pointer rests on a strip.
fn roll(scroll: ScrollHandle, up: bool, cx: &mut Context<MenuState>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(16))
                .await;
            let offset = scroll.offset();
            let by = px(if up { 5. } else { -5. });
            let y = (offset.y + by).clamp(-scroll.max_offset().y, px(0.));
            if y == offset.y || this.update(cx, |_, cx| cx.notify()).is_err() {
                return;
            }
            scroll.set_offset(point(offset.x, y));
        }
    })
}

impl Menu {
    /// Where an item is when the menu covers its trigger.
    pub(super) fn cover(&self, ix: usize, style: &MenuStyle, t: &Theme) -> Cover {
        let item = t.pick(24., 32.);
        let height = |entry: &Entry| match entry {
            Entry::Item(_) => item,
            Entry::Separator => t.pick(11., 9.),
            Entry::Label(..) if style.quiet_labels || t.swift() => t.pick(22., 28.),
            Entry::Label(..) => 32.,
        };
        let all: f32 = self.entries.iter().map(height).sum();
        let above: f32 = self.entries.iter().take(ix).map(height).sum();
        Cover {
            middle: px(5. + above + item / 2.),
            height: px(10. + all),
        }
    }
}

fn label(text: SharedString, inset: bool, style: &MenuStyle, t: &Theme) -> AnyElement {
    let small = t.swift() || style.quiet_labels;
    let size = if small { t.text.xs } else { t.text.sm };
    div()
        .flex_none()
        .px(t.pick(px(9.), px(8.)))
        .py(t.pick(px(4.), px(6.)))
        .when(inset, |el| el.pl(t.pick(px(23.), px(32.))))
        .text_size(size.size)
        .line_height(size.line)
        .whitespace_nowrap()
        .when(small, |el| el.text_color(t.color.muted_foreground))
        .font_weight(match (t.swift(), small) {
            (true, _) => SEMIBOLD,
            (_, false) => MEDIUM,
            _ => gpui::FontWeight::NORMAL,
        })
        .child(text)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn row(
    state: &Entity<MenuState>,
    item: &MenuItem,
    depth: usize,
    ix: usize,
    number: Option<usize>,
    marks: bool,
    style: &MenuStyle,
    t: &Theme,
    cx: &App,
) -> impl IntoElement + use<> {
    let now = state.read(cx);
    let level = now.levels.get(depth);
    let active = level.is_some_and(|l| l.active == Some(ix) || l.sub == Some(ix));
    let sub_open = now.open && level.is_some_and(|l| l.sub == Some(ix));
    let (swift, c) = (t.swift(), &t.color);
    let (background, text) = match (active, item.destructive) {
        (false, false) => (clear(), c.popover_foreground),
        (false, true) => (clear(), c.destructive),
        (true, false) => (c.menu, c.menu_foreground),
        (true, true) if swift => (c.destructive, c.menu_foreground),
        (true, true) => (c.destructive.opacity(t.mode(0.1, 0.2)), c.destructive),
    };
    let quiet = if swift && active {
        text
    } else {
        c.muted_foreground
    };
    let has_mark = item.mark != MenuMark::None;
    let glyph = if swift || item.destructive || has_mark && !style.check_last {
        text
    } else {
        quiet
    };
    let front = match (style.check_last && !swift, has_mark || item.inset, marks) {
        (true, ..) => 8.,
        (_, _, true) => t.pick(23., 32.),
        (_, true, _) => t.pick(23., 32.),
        _ => t.pick(9., 8.),
    };
    let check = item.mark.on().then(|| {
        let mark = match item.mark {
            MenuMark::Radio(_) if !swift && !style.check_last => div()
                .size(px(8.))
                .rounded_full()
                .bg(text)
                .into_any_element(),
            _ => {
                let icon = Icon::Check.draw(t.pick(px(12.), px(16.)), text);
                icon.into_any_element()
            }
        };
        let place = div()
            .absolute()
            .top_0()
            .bottom_0()
            .w(t.pick(px(12.), px(14.)))
            .flex()
            .items_center()
            .justify_center();
        let place = if style.check_last && !swift {
            place.right(px(8.))
        } else {
            place.left(t.pick(px(7.), px(8.)))
        };
        place.child(mark)
    });
    let keys = item
        .shortcut
        .clone()
        .or_else(|| number.map(|n| n.to_string().into()));
    let keys = keys.map(|keys| {
        let el = if swift {
            div().flex_none().child(keys)
        } else {
            spaced(&keys, px(1.2))
                .text_size(t.text.xs.size)
                .line_height(t.text.xs.line)
        };
        // A little more air than the gap between icon and text.
        el.ml_auto().pl(t.pick(px(18.), px(8.))).text_color(quiet)
    });
    let sub = item.sub.clone().map(|menu| {
        let (state, style) = (state.clone(), style.clone());
        let place = level_place(now, depth + 1);
        let arrived = state.clone();
        let sub_style = MenuStyle {
            min_width: px(128.),
            width: None,
            as_trigger: false,
            ..style
        };
        floating("sub")
            .open(sub_open)
            .side(PopupSide::Right)
            .align(PopupAlign::Start)
            // macOS lines the first item up with the one it belongs to.
            .gap(t.pick(px(1.), px(0.)))
            .shift(t.pick(px(-5.), px(0.)))
            .shadow(Shadow::Lg)
            .slide(px(if swift { 0. } else { 8. }))
            .without_focus()
            .role(Role::Menu)
            .name(item.label.clone())
            .on_place(move |bounds, _| place.set(bounds))
            .on_hover(move |over, _, cx| {
                if *over {
                    arrived.update(cx, |state, _| {
                        state.waiting = None;
                        state.timer = None;
                    })
                }
            })
            .content(move |room, window, cx| {
                list(&state, menu, depth + 1, sub_style, room, window, cx)
            })
    });
    let role = match (style.listbox, item.mark) {
        (true, _) => Role::ListBoxOption,
        (_, MenuMark::None) => Role::MenuItem,
        (_, MenuMark::Check(_)) => Role::MenuItemCheckBox,
        (_, MenuMark::Radio(_)) => Role::MenuItemRadio,
    };
    let (moving, leaving, picking) = (state.clone(), state.clone(), state.clone());
    let (pressed, pick_style) = (state.clone(), style.clone());
    let size = t.pick(px(14.), px(16.));
    div()
        .id(ix)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(t.pick(px(24.), px(32.)))
        .gap(t.pick(px(6.), px(8.)))
        .pl(px(front))
        .pr(px(if style.check_last && !swift {
            32.
        } else {
            t.pick(9., 8.)
        }))
        .text_color(text)
        .whitespace_nowrap()
        .role(role)
        .aria_label(item.label.clone())
        .when(has_mark && !style.listbox, |el| {
            el.aria_toggled(if item.mark.on() {
                gpui::accesskit::Toggled::True
            } else {
                gpui::accesskit::Toggled::False
            })
        })
        .when(style.listbox, |el| el.aria_selected(item.mark.on()))
        .when(item.sub.is_some(), |el| el.aria_expanded(sub_open))
        .when(active, |el| el.aria_active_descendant())
        .when(item.disabled, |el| el.opacity(t.pick(0.35, 0.5)))
        .on_mouse_move(move |event, _, cx| {
            let at = event.position;
            moving.update(cx, |state, cx| state.hover(depth, ix, at, cx))
        })
        .on_hover(move |over, window, cx| {
            if !over && !window.last_input_was_keyboard() {
                leaving.update(cx, |state, cx| state.leave(depth, ix, cx))
            }
        })
        // On release, so that one press can open the menu, drag to an item and choose it.
        .on_mouse_up(MouseButton::Left, {
            let (state, style) = (picking.clone(), pick_style.clone());
            move |up, window, cx| choose_hovered(&state, &style, depth, ix, up.position, window, cx)
        })
        .on_mouse_up(MouseButton::Right, move |up, window, cx| {
            choose_hovered(&picking, &pick_style, depth, ix, up.position, window, cx)
        })
        .on_any_mouse_down(move |_, _, cx| pressed.update(cx, |state, _| state.press = None))
        .child(plate(t.radius.sm).bg(background))
        .children(check)
        .children(match (&item.picture, item.icon) {
            (Some(draw), _) => Some(div().flex_none().child(draw()).into_any_element()),
            (_, Some(icon)) => Some(icon.draw(size, glyph).into_any_element()),
            _ => None,
        })
        .child(div().flex_none().child(item.label.clone()))
        .children(keys)
        .when(item.sub.is_some(), |el| {
            let arrow = Icon::ChevronRight.draw(t.pick(px(12.), px(16.)), quiet);
            el.child(
                div()
                    .ml_auto()
                    .pl(px(8.))
                    .mr(t.pick(px(-3.), px(0.)))
                    .child(arrow),
            )
        })
        .children(sub)
}

fn level_place(state: &MenuState, depth: usize) -> Rc<Cell<Bounds<Pixels>>> {
    let level = state.levels.get(depth);
    level.map(|l| l.place.clone()).unwrap_or_default()
}

/// A release only counts on an item that the pointer went to. One that appears under a
/// resting pointer is not chosen by the click that opened the menu.
fn choose_hovered(
    state: &Entity<MenuState>,
    style: &MenuStyle,
    depth: usize,
    ix: usize,
    at: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let opened = state.update(cx, |state, _| state.press.take());
    let near = |p: Point<Pixels>| (p.x - at.x).abs() < px(8.) && (p.y - at.y).abs() < px(8.);
    let level = state.read(cx).levels.get(depth);
    if opened.is_some_and(near) {
        return;
    }
    if level.is_some_and(|l| l.active == Some(ix)) {
        choose(state, style, depth, ix, window, cx)
    }
}

type Entries = Box<dyn FnOnce(Menu, &mut Window, &mut App) -> Menu>;

/// A menu that a button opens, or its owner through a [`MenuState`].
#[derive(IntoElement)]
pub struct DropdownMenu {
    id: ElementId,
    trigger: Option<Box<dyn FnOnce(Trigger) -> AnyElement>>,
    state: Option<Entity<MenuState>>,
    side: PopupSide,
    align: PopupAlign,
    gap: Pixels,
    shift: Pixels,
    disabled: bool,
    name: Option<SharedString>,
    style: MenuStyle,
    content: Option<Entries>,
}

pub fn dropdown_menu(id: impl Into<ElementId>) -> DropdownMenu {
    DropdownMenu {
        id: id.into(),
        trigger: None,
        state: None,
        side: PopupSide::Bottom,
        align: PopupAlign::Start,
        gap: px(4.),
        shift: px(0.),
        disabled: false,
        name: None,
        style: Default::default(),
        content: None,
    }
}

impl DropdownMenu {
    /// A [`Button`], or a closure that gets a [`Trigger`] and draws anything.
    pub fn trigger(mut self, trigger: impl Opener + 'static) -> Self {
        self.disabled |= trigger.shut();
        self.trigger = Some(Box::new(|t| trigger.opener(t)));
        self
    }
    /// For an owner that opens it itself, with or without a trigger.
    pub fn state(mut self, state: &Entity<MenuState>) -> Self {
        self.state = Some(state.clone());
        self
    }
    /// The entries. Called each time the open menu is drawn.
    pub fn content(
        mut self,
        build: impl FnOnce(Menu, &mut Window, &mut App) -> Menu + 'static,
    ) -> Self {
        self.content = Some(Box::new(build));
        self
    }
    pub fn side(mut self, side: PopupSide) -> Self {
        self.side = side;
        self
    }
    pub fn align(mut self, align: PopupAlign) -> Self {
        self.align = align;
        self
    }
    pub fn gap(mut self, gap: Pixels) -> Self {
        self.gap = gap;
        self
    }
    pub fn shift(mut self, shift: Pixels) -> Self {
        self.shift = shift;
        self
    }
    pub fn width(mut self, width: Pixels) -> Self {
        self.style.width = Some(width);
        self
    }
    pub fn min_width(mut self, width: Pixels) -> Self {
        self.style.min_width = width;
        self
    }
    /// The keys 1 to 9 choose the first items, and show as their shortcuts.
    pub fn numbered(mut self) -> Self {
        self.style.numbered = true;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled |= disabled;
        self
    }
    /// What screen readers call the menu.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn on_open_change(mut self, run: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.style.change = Some(Rc::new(run));
        self
    }
}

impl RenderOnce for DropdownMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state.unwrap_or_else(|| {
            let key = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "menu".into());
            window.use_keyed_state(key, cx, MenuState::new)
        });
        let change = self.style.change.clone();
        let show = {
            let state = state.clone();
            move |window: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| state.show(None, window, cx));
                if let Some(run) = &change {
                    run(true, window, cx)
                }
            }
        };
        let show = Rc::new(show);
        // The pointer opens it on press, which is handled around the trigger.
        let press = show.clone();
        let at = state.read(cx).at;
        // At the pointer it opens like a context menu.
        let (side, align, gap, shift) = match at {
            Some(at) if at.size == Default::default() => {
                (PopupSide::Right, PopupAlign::Start, px(2.), px(0.))
            }
            _ => (self.side, self.align, self.gap, self.shift),
        };
        let trigger = Trigger::new(
            state.read(cx).open && at.is_none(),
            move |event, window, cx| {
                if event.is_keyboard() {
                    press(window, cx)
                }
            },
        );
        let content = self.content;
        let popup = menu_popup(
            &state,
            self.style,
            move |window, cx| match content {
                Some(build) => build(Menu::new(), window, cx),
                None => Menu::new(),
            },
            cx,
        )
        .side(side)
        .align(align)
        .gap(gap)
        .shift(shift);
        let popup = match self.name {
            Some(name) => popup.name(name),
            None => popup,
        };
        let has_trigger = self.trigger.is_some() && !self.disabled;
        let by_key = show.clone();
        div()
            .id(self.id)
            .relative()
            .flex_none()
            .when(has_trigger, |el| {
                el.on_mouse_down(MouseButton::Left, move |_, window, cx| show(window, cx))
                    .on_key_down(move |event, window, cx| {
                        if event.keystroke.key == "down" && !event.keystroke.modifiers.modified() {
                            cx.stop_propagation();
                            by_key(window, cx)
                        }
                    })
            })
            .children(self.trigger.map(|draw| draw(trigger)))
            .child(popup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn menu() -> Menu {
        Menu::new()
            .label("File")
            .item(menu_item("New"))
            .item(menu_item("Nothing").disabled(true))
            .separator()
            .item(menu_item("Next"))
            .item(menu_item("Save"))
    }

    #[test]
    fn arrows_skip_what_cannot_be_chosen() {
        let menu = menu();
        assert_eq!(menu.step(None, 1), Some(1));
        assert_eq!(menu.step(Some(1), 1), Some(4));
        assert_eq!(menu.step(Some(5), 1), Some(5));
        assert_eq!(menu.step(Some(4), -1), Some(1));
        assert_eq!(menu.step(None, -1), Some(5));
    }
    #[test]
    fn typing_finds_items() {
        let menu = menu();
        assert_eq!(menu.typed("s", None), Some(5));
        assert_eq!(menu.typed("n", Some(1)), Some(4));
        assert_eq!(menu.typed("nn", Some(4)), Some(1));
        assert_eq!(menu.typed("nex", Some(1)), Some(4));
        assert_eq!(menu.typed("x", None), None);
    }
    #[test]
    fn the_way_to_a_submenu_is_a_triangle() {
        let sub = Bounds::new(point(px(200.), px(50.)), size(px(100.), px(200.)));
        let apex = point(px(150.), px(60.));
        assert!(on_the_way(apex, point(px(180.), px(100.)), sub));
        assert!(!on_the_way(apex, point(px(140.), px(100.)), sub));
        assert!(!on_the_way(apex, point(px(155.), px(120.)), sub));
    }
}
