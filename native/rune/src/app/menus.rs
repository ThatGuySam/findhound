//! The menu that is open, drawn over everything else.
use super::{ask::Spot, *};
use rune::{Align, Side};

/// What a menu shows, before either kit draws it.
enum Line {
    Item(Entry),
    Rule,
}
struct Entry {
    id: String,
    name: String,
    symbol: Option<&'static Icon>,
    picture: Option<El>,
    /// A number works as a key, too.
    key: Option<usize>,
    checked: Option<bool>,
    rows: Vec<Line>,
    run: Box<dyn Fn(&mut Model, &mut Tx)>,
}
fn entry(id: impl Into<String>, name: impl Into<String>, run: impl Fn(&mut Model, &mut Tx) + 'static) -> Entry {
    Entry {
        id: id.into(),
        name: name.into(),
        symbol: None,
        picture: None,
        key: None,
        checked: None,
        rows: vec![],
        run: Box::new(run),
    }
}

impl Model {
    /// What can be done with a result.
    fn about(&self, number: usize, row: usize, item: &Item, menu: Menu, t: &Skin) -> Vec<Line> {
        let action = |(i, label): (usize, &String)| {
            let name = item.info.title(label, &item.icons[i], &item.names[i]);
            let run = move |s: &mut Model, _: &mut Tx| s.act(|data| data.open(number, row, i));
            Line::Item(Entry {
                symbol: symbol(&item.icons[i]),
                picture: self.picture(&item.icons[i]),
                key: (menu == Menu::Actions).then_some(i + 1),
                ..entry(format!("action{i}"), name, run)
            })
        };
        let mut all: Vec<_> = item.actions.iter().enumerate().map(action).collect();
        let web = matches!(t, Shadcn(_));
        // The Swift look's ⌘K has only the actions, as in the Swift app.
        if !item.readable() || !web && menu == Menu::Actions {
            return all;
        }
        let mut preview = Some(Line::Item(entry("preview", "Preview", move |s, _| s.show(number, row))));
        if !web {
            all.splice(0..0, preview.take().into_iter().chain([Line::Rule]));
        }
        if !self.apps.is_empty() {
            let name = t.pick("New Chat About This In", "New chat about this in");
            let rows = self.chats(&Background::one(number, row), |app| app.name.clone());
            all.extend([Line::Rule, Line::Item(Entry { rows, ..entry("chat", name, |_, _| ()) })]);
        }
        if let Some(preview) = preview.filter(|_| self.preview.is_none()) {
            all.extend([Line::Rule, preview]);
        }
        all
    }
    fn chats(&self, with: &Background, name: impl Fn(&ChatApp) -> String) -> Vec<Line> {
        let one = |app: &ChatApp| {
            let (chat, with) = (app.clone(), with.clone());
            let run = move |s: &mut Model, _: &mut Tx| s.start(&chat, &with);
            Line::Item(Entry { picture: self.picture(&app.icon), ..entry(app.id.clone(), name(app), run) })
        };
        self.apps.iter().map(one).collect()
    }
    /// Every app, and which one is always first.
    fn more_apps(&self, with: &Background) -> Vec<Line> {
        let mut all = self.chats(with, ChatApp::entry);
        let pin = |app: &ChatApp| {
            let first = app.clone();
            let run = move |s: &mut Model, _: &mut Tx| s.pin(&first);
            Line::Item(Entry { checked: Some(app.pinned), ..entry(format!("pin-{}", app.id), app.name.clone(), run) })
        };
        let rows = self.apps.iter().map(pin).collect();
        all.extend([Line::Rule, Line::Item(Entry { rows, ..entry("first", "Always First", |_, _| ()) })]);
        all
    }

    pub(super) fn menus(&self, t: &Skin, layer: &mut Vec<El>) {
        let Some(menu) = self.menu else { return };
        let (title, lines) = match menu {
            Menu::Actions => {
                let Some(item) = self.current() else { return };
                ("Actions".into(), self.about(self.search.number(), self.search.pos, item, menu, t))
            }
            Menu::Context => {
                let Some(at) = &self.target else { return };
                ("Actions".into(), self.about(at.number, at.row, &at.item, menu, t))
            }
            Menu::Chats(_) => {
                let Some(with) = &self.asked else { return };
                (format!("New chat with {}", with.words()), self.more_apps(with))
            }
            Menu::Recents => {
                let one = |(i, (name, query)): (usize, &(String, String))| {
                    let query = query.clone();
                    Line::Item(entry(format!("search{i}"), name, move |s, tx| s.find(&query, tx)))
                };
                let all: Vec<_> = self.earlier.iter().enumerate().map(one).collect();
                (if all.is_empty() { "No recent searches" } else { "Recent searches" }.to_string(), all)
            }
        };
        match t {
            Swift(t) => {
                let list = swift::menu::menu("menu", &self.mac, |s: &mut Model| &mut s.mac).label(title.clone());
                let titled = matches!(menu, Menu::Recents | Menu::Chats(_));
                let list = if titled { list.header(title) } else { list };
                let list = lines.into_iter().fold(list, |list, line| match line {
                    Line::Item(e) => list.item(mac_item(e, t)),
                    Line::Rule => list.separator(),
                });
                list.build(t, layer)
            }
            Shadcn(t) => {
                let rows = web_rows(lines);
                if menu == Menu::Context {
                    let at = self.target.as_ref().map(|t| t.at);
                    return shadcn::context_menu::context_menu("menu", at)
                        .state(&self.web, |s: &mut Model| &mut s.web)
                        .label(title)
                        .focus_return(FIELD)
                        .on_close(|s: &mut Model, _| s.close_menu())
                        .rows(rows)
                        .build(t, layer);
                }
                // Where it opens, which end lines up, the gap and the least width.
                let (key, side, align, gap, wide) = match menu {
                    Menu::Chats(spot) => {
                        let side = if spot == Spot::Footer { Side::Top } else { Side::Bottom };
                        (spot.more(), side, Align::Start, 6., 240.)
                    }
                    Menu::Recents => ("recent".into(), Side::Bottom, Align::End, 4., 180.),
                    _ => ("actions".into(), Side::Top, Align::End, 6., 200.),
                };
                let titled = shadcn::menu::rows().label(title.clone());
                let list = shadcn::dropdown_menu::dropdown_menu("menu")
                    .anchor(key)
                    .side(side)
                    .align(align)
                    .gap(gap)
                    .min_width(wide)
                    .focus_return(FIELD)
                    .label(title)
                    .state(&self.web, |s: &mut Model| &mut s.web)
                    .on_open_change(|s: &mut Model, on, _| {
                        if !on {
                            s.close_menu()
                        }
                    })
                    .rows(titled.and(rows));
                let list = if menu == Menu::Actions { list.number_keys() } else { list };
                list.build(t, layer);
            }
        }
    }
}

fn mac_item(e: Entry, t: &swift::Theme) -> swift::menu::Item<Model> {
    let run = e.run;
    let mut item = swift::menu::item(e.id, e.name);
    if let Some(n) = e.key.filter(|n| *n < 5) {
        item = item.keys(format!("⌘{n}"));
    }
    if let Some(on) = e.checked {
        item = item.checked(on);
    }
    item = match (e.symbol, e.picture) {
        (Some(i), _) => item.icon(row().w(24.).center().child(glyph(i, 15., t.primary))),
        (_, Some(e)) => item.icon(e),
        _ => item,
    };
    if e.rows.is_empty() {
        return item.on_press(move |s: &mut Model, tx| {
            s.menu = None;
            run(s, tx)
        });
    }
    item.submenu(e.rows.into_iter().fold(swift::menu::entries(), |list, line| match line {
        Line::Item(e) => list.item(mac_item(e, t)),
        Line::Rule => list.separator(),
    }))
}

fn web_rows(lines: Vec<Line>) -> shadcn::menu::Rows {
    lines.into_iter().fold(shadcn::menu::rows(), |rows, line| match line {
        Line::Item(e) => rows.item(web_item(e)),
        Line::Rule => rows.separator(),
    })
}
fn web_item(e: Entry) -> shadcn::menu::Item {
    use shadcn::menu::{checkbox, item, sub};
    let made = match e.checked {
        Some(on) => checkbox(e.id, e.name, on),
        None if !e.rows.is_empty() => sub(e.id, e.name, web_rows(e.rows)),
        None => item(e.id, e.name),
    };
    let made = match (e.symbol, e.picture) {
        (Some(i), _) => made.icon(i),
        (_, Some(e)) => made.picture(e),
        _ => made,
    };
    made.on_select(e.run)
}
