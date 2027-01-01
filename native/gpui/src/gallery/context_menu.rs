use super::*;

pub struct Page {
    bookmarks: bool,
    urls: bool,
    person: &'static str,
}

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page {
        bookmarks: true,
        urls: false,
        person: "pedro",
    })
    .into()
}

fn area(id: &'static str, text: &'static str, cx: &App) -> ContextMenu {
    context_menu(id)
        .w(px(320.))
        .h(px(150.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(14.))
        .border_1()
        .border_dashed()
        .border_color(cx.theme().color.border)
        .child(text)
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (bookmarks, urls, person) = (self.bookmarks, self.urls, self.person);
        let this = cx.entity();
        let set = move |change: fn(&mut Self)| {
            let this = this.clone();
            move |_: &mut Window, cx: &mut App| {
                this.update(cx, |this, cx| {
                    change(this);
                    cx.notify()
                })
            }
        };
        let this = cx.entity();
        let demo = area("demo", "Right click here", cx)
            .width(px(208.))
            .content(move |menu, _, _| {
                let people = [("pedro", "Pedro Duarte"), ("colm", "Colm Tuite")];
                let people = people.map(|(value, name)| (value, menu_item(name)));
                menu.item(menu_item("Back").inset().shortcut("⌘["))
                    .item(menu_item("Forward").inset().shortcut("⌘]").disabled(true))
                    .item(menu_item("Reload").inset().shortcut("⌘R"))
                    .sub(menu_item("More Tools").inset(), |menu| {
                        menu.item(menu_item("Save Page..."))
                            .item(menu_item("Create Shortcut..."))
                            .item(menu_item("Name Window..."))
                            .separator()
                            .item(menu_item("Developer Tools"))
                            .separator()
                            .item(menu_item("Delete").destructive())
                    })
                    .separator()
                    .item(
                        menu_item("Show Bookmarks")
                            .checked(bookmarks)
                            .on_select(set(|this| this.bookmarks = !this.bookmarks)),
                    )
                    .item(
                        menu_item("Show Full URLs")
                            .checked(urls)
                            .on_select(set(|this| this.urls = !this.urls)),
                    )
                    .separator()
                    .inset_label("People")
                    .radio(&person, people, move |to, _, cx| {
                        let to = *to;
                        this.update(cx, |this, cx| {
                            this.person = to;
                            cx.notify()
                        })
                    })
            });
        let icons = area("icons", "With icons", cx).content(|menu, _, _| {
            menu.item(menu_item("Copy").icon(Icon::Copy).shortcut("⌘C"))
                .item(menu_item("Cut").icon(Icon::Scissors).shortcut("⌘X"))
                .separator()
                .item(menu_item("Delete").icon(Icon::Trash).destructive())
        });
        div()
            .child(part("Right click, and again elsewhere in the box", cx).child(demo))
            .child(part("Icons", cx).child(icons))
    }
}
