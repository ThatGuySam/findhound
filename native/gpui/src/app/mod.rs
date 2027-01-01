//! The Findhound window: the search row, the bar at the bottom and the keys. Everything
//! is drawn with the kit, so that both looks share this code. docs/looks.md has the sizes.
mod results;
mod settings;

use crate::{kit::*, search};
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, Pixels, Point, Render, ScrollHandle, SharedString, Styled, Subscription, Task,
    Window, div, img, point, prelude::*, px,
};
use search::{Item, Search, list};

pub const HEADER: f32 = 52.;
pub const FOOTER: f32 = 40.;

/// A right-clicked result, as it was then.
struct Target {
    number: usize,
    row: usize,
    item: Item,
}

pub struct Findhound {
    data: Search,
    icons: std::path::PathBuf,
    field: Entity<InputState>,
    /// The list, and the settings page.
    list: ScrollHandle,
    page: ScrollHandle,
    focus: FocusHandle,
    /// Which reply the list shows, to start at its top when there is a new one.
    shown: usize,
    hovered: Option<usize>,
    /// Whether the mouse moved last, rather than the keys. Only then does hover show.
    pointing: bool,
    actions: Entity<MenuState>,
    recents: Entity<MenuState>,
    earlier: Vec<(String, String)>,
    context: Entity<MenuState>,
    target: Option<Target>,
    waiting: Option<Task<()>>,
    /// Escape hid the app, so the list is from before.
    hidden: bool,
    _active: Subscription,
}

impl Findhound {
    pub fn new(data: Search, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = data.query.clone();
        let field = cx.new(|cx| InputState::new(window, cx).default_value(query));
        field.update(cx, |field, cx| {
            let end = field.text().len();
            field.set_selected_range(end..end, cx)
        });
        let focus = cx.focus_handle();
        if data.settings.is_some() {
            focus.focus(window, cx)
        } else {
            field.update(cx, |field, cx| field.focus(window, cx))
        }
        let _active = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() && std::mem::take(&mut this.hidden) {
                let query = this.data.query.clone();
                this.data.filter(&query);
                cx.notify()
            }
        });
        Self {
            shown: data.number(),
            data,
            icons: search::icon_dir(),
            field,
            list: ScrollHandle::new(),
            page: ScrollHandle::new(),
            focus,
            hovered: None,
            pointing: false,
            actions: cx.new(|cx| MenuState::new(window, cx)),
            recents: cx.new(|cx| MenuState::new(window, cx)),
            earlier: vec![],
            context: cx.new(|cx| MenuState::new(window, cx)),
            target: None,
            waiting: None,
            hidden: false,
            _active,
        }
    }

    /// Something other than typing may have changed the search, such as Show all.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.data.query.clone();
        if *self.field.read(cx).value() != *query {
            self.field.update(cx, |field, cx| {
                field.set_value(query, window, cx);
                let end = field.text().len();
                field.set_selected_range(end..end, cx);
            });
        }
        cx.notify()
    }
    fn search(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.pointing = false;
        self.data.filter(query);
        self.sync(window, cx)
    }
    /// Run something on the results, then show what it did to the search.
    fn act(&mut self, window: &mut Window, cx: &mut Context<Self>, run: impl FnOnce(&mut Search)) {
        run(&mut self.data);
        self.sync(window, cx)
    }
    /// The keys moved the picked row, so bring it into view.
    fn moved(&mut self, cx: &mut Context<Self>) {
        self.pointing = false;
        let view = f32::from(self.list.bounds().size.height);
        let to = (self.data.layout).reveal(self.data.pos, self.data.offset, view);
        self.scroll_to(to);
        cx.notify()
    }
    fn scroll_to(&mut self, y: f32) {
        self.data.offset = y;
        self.list.set_offset(point(px(0.), px(-y)));
    }

    fn field_key(&mut self, key: InputKey, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match key {
            InputKey::Up => self.data.shift(-1),
            InputKey::Down => self.data.shift(1),
            InputKey::PageUp => self.data.page(-8),
            InputKey::PageDown => self.data.page(8),
            InputKey::Top => self.data.page(-1000),
            InputKey::Bottom => self.data.page(1000),
            InputKey::Enter { alt, .. } => {
                self.act(window, cx, |data| data.enter(alt as usize));
                return true;
            }
            InputKey::Tab if self.data.can_complete() => {
                self.act(window, cx, |data| data.enter(0));
                return true;
            }
            InputKey::Escape if self.data.query.is_empty() => {
                if cfg!(target_os = "macos") {
                    self.hidden = true;
                    cx.hide()
                } else {
                    cx.quit()
                }
                return true;
            }
            InputKey::Escape => {
                self.search("", window, cx);
                return true;
            }
            _ => return false,
        }
        self.moved(cx);
        true
    }
    fn shortcut(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (key, m) = (e.keystroke.key.as_str(), e.keystroke.modifiers);
        if !m.secondary(cx) || m.shift || m.alt {
            return;
        }
        let results = self.data.settings.is_none();
        match key {
            "q" => cx.quit(),
            "w" => window.remove_window(),
            "m" => window.minimize_window(),
            "h" => cx.hide(),
            "," if results => self.open_settings(window, cx),
            "," => self.close_settings(window, cx),
            "f" if results => self.field.update(cx, |field, cx| {
                field.focus(window, cx);
                field.select_all(window, cx)
            }),
            "k" if results && self.current().is_some() => {
                self.actions.update(cx, |menu, cx| menu.toggle(window, cx))
            }
            "y" if results => {
                self.earlier = self.data.recents();
                self.recents.update(cx, |menu, cx| menu.toggle(window, cx))
            }
            "1" | "2" | "3" | "4" if results => {
                let action = key.parse::<usize>().unwrap() - 1;
                if self.current().is_some_and(|i| action < i.actions.len()) {
                    self.act(window, cx, |data| data.enter(action))
                }
            }
            _ => return,
        }
        cx.stop_propagation()
    }

    /// The picked result, when there are results.
    fn current(&self) -> Option<&Item> {
        let waiting = self.data.loading.is_some() || self.data.failed;
        self.data.hits.get(self.data.pos).filter(|_| !waiting)
    }

    /// An app icon, or nothing when none was drawn for it.
    fn picture(&self, name: &str) -> Option<std::path::PathBuf> {
        let path = self.icons.join(format!("{name}.png"));
        (!name.is_empty() && path.is_file()).then_some(path)
    }

    /// Ask again while a search waits for other computers.
    fn wait(&mut self, cx: &mut Context<Self>) {
        if self.data.loading.is_none() || self.waiting.is_some() {
            return;
        }
        self.waiting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(search::RETRY).await;
            let _ = this.update(cx, |this, cx| {
                this.waiting = None;
                this.data.retry();
                cx.notify()
            });
        }));
    }

    /// The actions of a result in words, for a menu.
    fn menu(&self, number: usize, row: usize, item: &Item, cx: &Context<Self>) -> Vec<MenuItem> {
        let actions = item.actions.iter().enumerate().map(|(i, label)| {
            let this = cx.entity();
            let entry = menu_item(item.info.title(label, &item.icons[i], &item.names[i]));
            let entry = match (action_icon(&item.icons[i]), self.picture(&item.icons[i])) {
                (Some(icon), _) => entry.icon(icon),
                (_, Some(path)) => entry.picture(move || app_icon(path.clone(), 20., 16.)),
                _ => entry,
            };
            entry.on_select(move |window, cx| {
                this.update(cx, |this, cx| {
                    this.act(window, cx, |data| data.open(number, row, i))
                })
            })
        });
        actions.collect()
    }

    fn header(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let (swift, c) = (t.swift(), &t.color);
        let glass = t.pick(
            Icon::Search.draw(px(17.), c.muted_foreground),
            Icon::Search.draw(px(20.), c.foreground.opacity(0.5)),
        );
        let this = cx.entity();
        let field = input("search")
            .state(&self.field)
            .bare()
            .text_size(px(t.pick(18., 16.)))
            .placeholder("Search conversations, projects and files")
            .name("Search")
            .on_change({
                let this = this.clone();
                move |text, _, cx| {
                    this.update(cx, |this, cx| {
                        if text != this.data.query {
                            this.pointing = false;
                            this.data.filter(text);
                            cx.notify()
                        }
                    })
                }
            })
            .on_key(move |key, window, cx| {
                this.update(cx, |this, cx| this.field_key(key, window, cx))
            });
        let clear = (!self.data.query.is_empty()).then(|| {
            let icon = t.pick(Icon::CircleX, Icon::X);
            let button = icon_button("clear", "Clear the search", icon, &t);
            button.on_click(cx.listener(|this, _, window, cx| {
                this.search("", window, cx);
                this.field.update(cx, |field, cx| field.focus(window, cx))
            }))
        });
        let (rows, this) = (self.earlier.clone(), cx.entity());
        let again = this.clone();
        let recent = dropdown_menu("recents")
            .state(&self.recents)
            .trigger(icon_button("recent", "Recent searches", Icon::History, &t))
            .align(PopupAlign::End)
            .name("Recent searches")
            .on_open_change(move |open, _, cx| {
                if open {
                    again.update(cx, |this, _| this.earlier = this.data.recents())
                }
            })
            .content(move |menu, _, _| {
                let title = match rows.is_empty() {
                    true => "No recent searches",
                    false => "Recent searches",
                };
                menu.label(title)
                    .items(rows.into_iter().map(|(name, query)| {
                        let this = this.clone();
                        menu_item(name).on_select(move |window, cx| {
                            this.update(cx, |this, cx| {
                                this.field.update(cx, |field, cx| field.focus(window, cx));
                                this.search(&query, window, cx)
                            })
                        })
                    }))
            });
        let settings = icon_button("settings", "Settings", Icon::Settings, &t)
            .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx)));
        let keys = |key: &'static str| {
            let keys = [
                t.pick(
                    "⌘",
                    if cfg!(target_os = "macos") {
                        "⌘"
                    } else {
                        "Ctrl"
                    },
                ),
                key,
            ];
            (!swift).then(|| kbd_group().children(keys.map(|k| kbd(k).in_tooltip(true))))
        };
        let named = |id: &'static str, name: &str, key: &'static str| {
            let name = t.pick(format!("{name}  ⌘{key}"), name.into());
            match keys(key) {
                Some(keys) => tooltip(id, name).extra(keys),
                None => tooltip(id, name),
            }
        };
        let buttons = div()
            .flex()
            .flex_none()
            .gap(px(2.))
            .children(clear.map(|button| tooltip("clear-tip", "Clear the search").child(button)))
            .child(
                named("recent-tip", "Recent searches", "Y")
                    .disabled(self.recents.read(cx).is_open())
                    .child(recent),
            )
            .child(named("settings-tip", "Settings", ",").child(settings));
        bar(cx)
            .pr(px(12.))
            .child(div().flex_none().child(glass))
            .child(div().flex_1().min_w_0().child(field))
            .child(buttons)
    }

    /// What the keys do for the picked result.
    fn footer(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let quiet = t.color.quiet;
        let hint = |id: &'static str, text: String, keys: &[&'static str]| {
            let button = button(id)
                .variant(ButtonVariant::Ghost)
                .name(text.clone())
                .quiet();
            let button = if t.swift() {
                let text = Type {
                    size: px(12.),
                    line: px(16.),
                };
                button.fit(text, px(6.), px(14.))
            } else {
                button.size(ButtonSize::Xs)
            };
            let words = div().font_weight(MEDIUM).child(text);
            let words = words.when(t.swift(), |el| el.text_color(quiet).pr(px(2.)));
            button.child(words).child(kbd_keys(keys.iter().copied()))
        };
        let mut hints: Vec<AnyElement> = vec![];
        if let Some(item) = self.current() {
            for (i, label) in item.actions.iter().take(2).enumerate() {
                let (id, keys): (_, &[_]) = match i {
                    0 => ("first", &["↩"]),
                    _ => ("second", &["⌥", "↩"]),
                };
                let text = item.info.short(label, &item.icons[i]);
                let run = cx.listener(move |this, _, window, cx| {
                    this.act(window, cx, |data| data.enter(i))
                });
                hints.push(hint(id, text, keys).on_click(run).into_any_element());
            }
            let items = self.menu(self.data.number(), self.data.pos, item, cx);
            let menu = dropdown_menu("actions")
                .state(&self.actions)
                .trigger(hint("actions-button", "Actions".into(), &["⌘", "K"]))
                .side(PopupSide::Top)
                .align(PopupAlign::End)
                .gap(px(6.))
                .numbered()
                .name("Actions")
                .content(move |menu, _, cx| {
                    let menu = match cx.theme().swift() {
                        true => menu,
                        false => menu.label("Actions"),
                    };
                    menu.items(items)
                });
            hints.push(menu.into_any_element());
        }
        let (small, line) = t.pick((12., 16.), (12., 16.));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(t.pick(14., 8.)))
            .h(px(FOOTER))
            .pl(px(18.))
            .pr(px(10.))
            .text_size(px(small))
            .line_height(px(line))
            .text_color(quiet)
            .child(div().flex_1().min_w_0().truncate().child(self.data.count()))
            .children(hints)
    }
}

/// The top row, which also moves the window. The window's own buttons are at its left.
fn bar(cx: &App) -> gpui::Div {
    let t = cx.theme();
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .h(px(HEADER))
        .pl(px(90.))
        .text_color(t.color.foreground)
        .on_mouse_down(MouseButton::Left, |event, window, _| {
            // Controls keep their own presses.
            if window.default_prevented() {
            } else if event.click_count == 2 {
                window.titlebar_double_click()
            } else {
                window.start_window_move()
            }
        })
}

/// An icon button of the search row or a result.
fn icon_button(id: impl Into<gpui::ElementId>, name: &str, icon: Icon, t: &Theme) -> Button {
    let name: SharedString = name.to_string().into();
    square(id, t).icon(icon).name(name).quiet()
}
/// 30 × 28 in the Swift look and 32 × 32 in shadcn's.
fn square(id: impl Into<gpui::ElementId>, t: &Theme) -> Button {
    let button = button(id).variant(ButtonVariant::Ghost);
    if t.swift() {
        button.fit(t.text.sm, px(7.5), px(15.))
    } else {
        button.size(ButtonSize::IconSm)
    }
}

/// Actions that belong to no app have a symbol instead.
fn action_icon(name: &str) -> Option<Icon> {
    Some(match name {
        "act-details" => Icon::Info,
        "act-folder" => Icon::Folder,
        "act-copy" => Icon::Copy,
        "act-show" => Icon::List,
        _ => return None,
    })
}
fn app_icon(path: std::path::PathBuf, width: f32, height: f32) -> gpui::Img {
    img(path)
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .object_fit(gpui::ObjectFit::Contain)
}

impl Render for Findhound {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.wait(cx);
        let t = cx.theme().clone();
        let line = || separator();
        if self.shown != self.data.number() {
            self.shown = self.data.number();
            self.scroll_to(0.);
        }
        let page = div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(t.color.background)
            .text_color(t.color.foreground)
            .font_family(t.font.clone())
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .capture_key_down(cx.listener(Self::shortcut));
        if self.data.settings.is_some() {
            return page.child(self.settings_page(window, cx));
        }
        let menu = self.target.as_ref().map(|target| {
            let items = self.menu(target.number, target.row, &target.item, cx);
            dropdown_menu("context")
                .state(&self.context)
                .name("Actions")
                .content(move |menu, _, _| menu.items(items))
        });
        page.capture_any_mouse_down(cx.listener(|this, e: &gpui::MouseDownEvent, _, _| {
            if e.button == MouseButton::Left {
                let y = e.position.y - this.list.bounds().top();
                this.data.press_at(f32::from(y))
            }
        }))
        .capture_any_mouse_up(cx.listener(|this, e: &gpui::MouseUpEvent, _, _| {
            if e.button == MouseButton::Left {
                this.data.press_changed(false)
            }
        }))
        .on_mouse_move(cx.listener(|this, _, _, cx| {
            if !this.pointing {
                this.pointing = true;
                cx.notify()
            }
        }))
        .child(self.header(cx))
        .child(line())
        .child(self.results(window, cx))
        .child(line())
        .child(self.footer(cx))
        .child(div().absolute().top_0().left_0().children(menu))
    }
}

/// Where a right click was.
type At = Point<Pixels>;
