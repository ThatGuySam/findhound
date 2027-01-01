//! The Findhound window: the search row, the bar at the bottom and the keys. Everything
//! is drawn with the kit, so that both looks share this code. docs/looks.md has the sizes.
mod ask;
mod preview;
mod results;
mod settings;
mod words;

use crate::{kit::*, search};
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Pixels, Point, Render, ScrollHandle, SharedString, Styled,
    Subscription, Task, Window, div, img, point, prelude::*, px,
};
use search::{
    Item, Search, list,
    preview::{Background, ChatApp},
};

pub const HEADER: f32 = 52.;
pub const FOOTER: f32 = 40.;
/// What the Command key is called in a shadcn tooltip.
const COMMAND: &str = if cfg!(target_os = "macos") {
    "⌘"
} else {
    "Ctrl"
};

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
    /// What is shown next to the list, and the wait before it follows the picked row.
    pane: Option<preview::Pane>,
    following: Option<Task<()>>,
    /// The click that opened the preview. A second one there opens the result, although the
    /// row may have become too narrow to be under it.
    clicked: Option<(At, usize, usize)>,
    /// Where a new chat can start, in the order to show them, and the app being opened.
    apps: Vec<ChatApp>,
    starting: Option<String>,
    /// What the button under the pointer would hand over.
    reaching: Option<Background>,
    asks: Entity<MenuState>,
    asks_preview: Entity<MenuState>,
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
        let mut this = Self {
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
            pane: None,
            following: None,
            clicked: None,
            apps: ChatApp::saved(),
            starting: None,
            reaching: None,
            asks: cx.new(|cx| MenuState::new(window, cx)),
            asks_preview: cx.new(|cx| MenuState::new(window, cx)),
            hidden: false,
            _active,
        };
        this.load_apps(cx);
        this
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
    fn moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pointing = false;
        let view = f32::from(self.list.bounds().size.height);
        let to = (self.data.layout).reveal(self.data.pos, self.data.offset, view);
        self.scroll_to(to);
        self.follow(window, cx);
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
            InputKey::Escape if self.pane.is_some() => {
                self.close_preview(cx);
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
        self.moved(window, cx);
        true
    }
    fn shortcut(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (key, m) = (e.keystroke.key.as_str(), e.keystroke.modifiers);
        let results = self.data.settings.is_none();
        // At the end of the words there is nothing to move over.
        if key == "right" && !m.modified() && results && self.pane.is_none() {
            let field = self.field.read(cx);
            let end = field.text().len();
            let focused = field.focus_handle(cx).is_focused(window);
            if focused && field.selected_range() == (end..end) {
                self.show_picked(window, cx);
                cx.stop_propagation()
            }
            return;
        }
        if !m.secondary(cx) || m.alt || m.shift && key != "g" {
            return;
        }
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
            "n" if results => {
                let app = self.apps.first().cloned();
                if let (Some(app), Some(with)) = (app, self.data.background()) {
                    self.start(&app, &with, cx)
                }
            }
            "p" if results && self.pane.is_some() => self.close_preview(cx),
            "p" if results => self.show_picked(window, cx),
            "g" if results => self.step(if m.shift { -1 } else { 1 }, window, cx),
            "c" if results && gpui_base::TextSelection::has_selection(window, cx) => {
                let text = gpui_base::TextSelection::selected_text(window, cx);
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text))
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

    /// The result to open when this is the second click of two at the same place.
    fn second_click(&self, at: At, count: usize) -> Option<(usize, usize)> {
        let (first, number, row) = self.clicked.filter(|_| count == 2)?;
        let near = |a: Pixels, b: Pixels| (a - b).abs() < px(5.);
        (near(first.x, at.x) && near(first.y, at.y)).then_some((number, row))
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

    /// What can be done with a result, for ⌘K and a right click.
    fn menu(
        &self,
        number: usize,
        row: usize,
        item: &Item,
        context: bool,
        cx: &Context<Self>,
    ) -> impl FnOnce(Menu, &App) -> Menu + use<> {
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
        let actions: Vec<_> = actions.collect();
        let with = Background::one(number, row);
        let apps: Vec<_> = match item.readable() {
            true => self.app_items(&with, false, cx).collect(),
            false => vec![],
        };
        let this = cx.entity();
        let preview = (item.readable() && self.pane.is_none()).then(|| {
            menu_item("Preview")
                .shortcut("⌘P")
                .on_select(move |window, cx| {
                    this.update(cx, |this, cx| this.show(number, row, window, cx))
                })
        });
        move |menu, cx| {
            let swift = cx.theme().swift();
            let (first, last) = if swift && context {
                (preview, None)
            } else {
                (None, preview)
            };
            let menu = match first {
                Some(preview) => menu.item(preview).separator(),
                None if swift || context => menu,
                None => menu.label("Actions"),
            };
            let menu = menu.items(actions);
            let ask = ["New chat about this in", "New Chat About This In"][swift as usize];
            let menu = match apps.is_empty() {
                true => menu,
                false => menu
                    .separator()
                    .sub(menu_item(ask), |menu| menu.items(apps)),
            };
            match last {
                Some(preview) => menu.separator().item(preview),
                None => menu,
            }
        }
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
            let keys = [COMMAND, key];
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
        let mut actions = None;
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
            let items = self.menu(self.data.number(), self.data.pos, item, false, cx);
            let menu = dropdown_menu("actions")
                .state(&self.actions)
                .trigger(hint("actions-button", "Actions".into(), &["⌘", "K"]))
                .side(PopupSide::Top)
                .align(PopupAlign::End)
                .gap(px(6.))
                .numbered()
                .name("Actions")
                .content(move |menu, _, cx| items(menu, cx));
            actions = Some(menu);
        }
        let ask =
            (self.data.background()).and_then(|with| self.ask(ask::Place::Bar, "Ask", with, cx));
        let (small, line, gap) = (12., 16., t.pick(14., 8.));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(gap))
            .h(px(FOOTER))
            .pl(px(18.))
            .pr(px(10.))
            .text_size(px(small))
            .line_height(px(line))
            .text_color(quiet)
            .child(div().flex_none().child(self.data.count()))
            .children(ask)
            // What doesn't fit goes on a second line, which is out of sight. So a narrow
            // window leaves out the second hint, and then the first.
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .content_start()
                    .justify_end()
                    .h_full()
                    .overflow_hidden()
                    .child(div().h_full())
                    .children(hints.into_iter().map(|hint| {
                        let place = div().flex().flex_none().h_full().items_center();
                        place.pl(px(gap)).child(hint)
                    })),
            )
            .children(actions)
    }
}

/// Something for another thread to call, and a wait for that. It also ends when the other
/// side is gone.
fn signal() -> (Box<dyn FnOnce() + Send>, impl Future<Output = ()>) {
    let (wake, woken) = futures_channel::oneshot::channel::<()>();
    // Tests allow no other threads. Their sample data is there without a wait.
    let (wake, woken): (Box<dyn FnOnce() + Send>, _) = if cfg!(test) {
        (Box::new(|| ()), None)
    } else {
        let wake = move || {
            let _ = wake.send(());
        };
        (Box::new(wake), Some(woken))
    };
    let wait = async move {
        if let Some(woken) = woken {
            let _ = woken.await;
        }
    };
    (wake, wait)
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
            self.follow(window, cx)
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
            let items = self.menu(target.number, target.row, &target.item, true, cx);
            dropdown_menu("context")
                .state(&self.context)
                .name("Actions")
                .content(move |menu, _, cx| items(menu, cx))
        });
        let pane = self.preview_pane(window, cx);
        let content = div().flex().flex_1().min_h_0();
        let content = match pane {
            Some(pane) => {
                let width = preview::list_width(f32::from(window.viewport_size().width));
                let list = div().flex().flex_col().flex_none().w(px(width));
                content
                    .child(list.child(self.results(window, cx)))
                    .child(separator_vertical())
                    .child(pane)
            }
            None => content.flex_col().child(self.results(window, cx)),
        };
        page.capture_any_mouse_down(cx.listener(|this, e: &gpui::MouseDownEvent, _, cx| {
            if this.second_click(e.position, e.click_count).is_some() {
                // Not for what the preview has there now.
                return cx.stop_propagation();
            }
            if e.button == MouseButton::Left {
                this.clicked = None;
                let y = e.position.y - this.list.bounds().top();
                this.data.press_at(f32::from(y))
            }
        }))
        .capture_any_mouse_up(cx.listener(|this, e: &gpui::MouseUpEvent, window, cx| {
            if let Some((number, row)) = this.second_click(e.position, e.click_count) {
                this.clicked = None;
                this.act(window, cx, |data| data.open(number, row, 0));
                return cx.stop_propagation();
            }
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
        .child(content)
        .child(line())
        .child(self.footer(cx))
        .child(div().absolute().top_0().left_0().children(menu))
    }
}

/// Where a right click was.
type At = Point<Pixels>;

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, MouseDownEvent, MouseUpEvent, TestAppContext, VisualTestContext, size};

    fn open(cx: &mut TestAppContext) -> Option<(Entity<Findhound>, &mut VisualTestContext)> {
        // Only the sample results are always the same.
        if std::env::var("FINDHOUND_DEMO").as_deref() != Ok("1")
            || std::env::var_os("FINDHOUND_SLOW").is_some()
        {
            return None;
        }
        cx.update(|cx| {
            gpui_base::init(cx);
            set(Kit::Swift, true, cx)
        });
        let mut view = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let mut data = Search::load();
            data.filter("conference");
            let app = cx.new(|cx| Findhound::new(data, window, cx));
            view = Some(app.clone());
            gpui_base::Root::new(app, window, cx)
        });
        cx.simulate_resize(size(px(760.), px(600.)));
        // A press just after the list appeared counts for what was there before.
        std::thread::sleep(std::time::Duration::from_millis(250));
        Some((view.unwrap(), cx))
    }
    fn click(cx: &mut VisualTestContext, at: At, click_count: usize) {
        let (button, modifiers) = (MouseButton::Left, Modifiers::default());
        cx.simulate_event(MouseDownEvent {
            position: at,
            button,
            modifiers,
            click_count,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            position: at,
            button,
            modifiers,
            click_count,
        });
    }
    fn shown(app: &Entity<Findhound>, cx: &mut VisualTestContext) -> Option<(usize, usize)> {
        app.read_with(cx, |app, _| {
            app.pane.as_ref().map(|p| (p.data.row, p.data.at))
        })
    }

    #[gpui::test]
    fn clicks_and_keys(cx: &mut TestAppContext) {
        let Some((app, cx)) = open(cx) else { return };
        // To the right of where the list ends once the preview is there.
        let at = point(px(560.), px(180.));
        click(cx, at, 1);
        let first = shown(&app, cx).unwrap();
        assert_eq!(first.0, 2);
        assert!(app.read_with(cx, |app, _| app.clicked.is_some()));
        // A second click would open the row, although the preview is under the pointer. It
        // is not made here, as that really opens an app.
        let second = app.read_with(cx, |app, _| app.second_click(at, 2));
        assert_eq!(second.map(|(_, row)| row), Some(2));
        click(cx, point(px(560.), px(60.)), 1);
        assert!(app.read_with(cx, |app, _| app.clicked.is_none()));

        cx.simulate_keystrokes("secondary-g");
        let next = shown(&app, cx).unwrap();
        assert_ne!(next, first);
        cx.simulate_keystrokes("secondary-shift-g");
        assert_eq!(shown(&app, cx), Some(first));

        // The preview follows once the keys rest.
        cx.simulate_keystrokes("down down");
        assert_eq!(shown(&app, cx), Some(first));
        cx.executor().advance_clock(search::preview::FOLLOW);
        cx.run_until_parked();
        assert_eq!(shown(&app, cx).unwrap().0, 4);

        // The next frame scrolls to the match.
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        // Words that were selected are copied, and typing still searches.
        let text = app.read_with(cx, |app, _| app.pane.as_ref().unwrap().last_line());
        click(cx, text, 1);
        click(cx, text, 2);
        cx.simulate_keystrokes("secondary-c");
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        let word = copied.expect("something to copy");
        assert!(!word.is_empty() && !word.contains(' '), "{word}");
        cx.simulate_input("s");
        assert_eq!(
            app.read_with(cx, |app, _| app.data.query.clone()),
            "conferences"
        );

        // Escape closes the preview first, and then clears the search.
        cx.simulate_keystrokes("escape");
        assert_eq!(shown(&app, cx), None);
        assert!(app.read_with(cx, |app, _| !app.data.query.is_empty()));
        cx.simulate_keystrokes("escape");
        assert!(app.read_with(cx, |app, _| app.data.query.is_empty()));
        cx.simulate_keystrokes("right");
        assert!(shown(&app, cx).is_some());
        cx.simulate_keystrokes("secondary-p");
        assert_eq!(shown(&app, cx), None);
    }
}
