use super::*;

pub struct Page {
    open: bool,
    last: SharedString,
}
use gpui::SharedString;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page {
        open: false,
        last: "Nothing yet".into(),
    })
    .into()
}

fn suggestions(off: bool) -> [CommandItem; 3] {
    [
        command_item("Calendar").icon(Icon::Calendar),
        command_item("Search Emoji").icon(Icon::Smile),
        command_item("Calculator")
            .icon(Icon::Calculator)
            .disabled(off),
    ]
}
fn settings() -> [CommandItem; 3] {
    [
        command_item("Profile").icon(Icon::User).shortcut("⌘P"),
        command_item("Billing")
            .icon(Icon::CreditCard)
            .shortcut("⌘B")
            .keywords(["money", "invoice"]),
        command_item("Settings").icon(Icon::Settings).shortcut("⌘S"),
    ]
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let note = |items: [CommandItem; 3], names: [&'static str; 3]| {
            let mut names = names.into_iter();
            items.map(|item| {
                let (this, name) = (this.clone(), names.next().unwrap());
                item.on_select(move |_, cx| {
                    this.update(cx, |page, cx| {
                        page.last = name.into();
                        cx.notify()
                    })
                })
            })
        };
        let first = note(
            suggestions(true),
            ["Calendar", "Search Emoji", "Calculator"],
        );
        let second = note(settings(), ["Profile", "Billing", "Settings"]);
        let demo = command("demo")
            .framed()
            .width(px(340.))
            .placeholder("Type a command or search...")
            .group("Suggestions", first)
            .separator()
            .group("Settings", second);
        let busy = command("busy")
            .framed()
            .width(px(240.))
            .filter(false)
            .loading(Some("Loading..."));
        let plain = command_dialog("plain")
            .trigger(
                button("plain-open")
                    .variant(ButtonVariant::Outline)
                    .label("Open Menu"),
            )
            .content(|c, _, _, _| {
                c.placeholder("Type a command or search...")
                    .group("Suggestions", suggestions(false))
                    .separator()
                    .group("Settings", settings())
            });
        let changed = cx.entity();
        let long = command_dialog("long")
            .trigger(
                button("long-open")
                    .variant(ButtonVariant::Outline)
                    .label("Long List"),
            )
            .open(self.open)
            .on_open_change(move |open, _, cx| {
                changed.update(cx, |page, cx| {
                    page.open = open;
                    cx.notify()
                })
            })
            .content(|c, _, _, _| {
                let many = |names: &[&'static str], icon: Icon| {
                    let items = names.iter().map(|name| command_item(*name).icon(icon));
                    items.collect::<Vec<_>>()
                };
                c.looping(true)
                    .placeholder("Type a command or search...")
                    .group(
                        "Navigation",
                        many(&["Home", "Inbox", "Documents", "Folders"], Icon::Folder),
                    )
                    .separator()
                    .group(
                        "Actions",
                        many(
                            &["New File", "New Folder", "Copy", "Cut", "Paste", "Delete"],
                            Icon::Plus,
                        ),
                    )
                    .separator()
                    .group(
                        "View",
                        many(
                            &["Grid View", "List View", "Zoom In", "Zoom Out"],
                            Icon::Search,
                        ),
                    )
            });
        div()
            .child(
                part("Command", cx).child(row([demo.into_any_element(), busy.into_any_element()])),
            )
            .child(format!("Last: {}", self.last))
            .child(
                part("In a dialog", cx)
                    .child(row([plain.into_any_element(), long.into_any_element()])),
            )
    }
}
