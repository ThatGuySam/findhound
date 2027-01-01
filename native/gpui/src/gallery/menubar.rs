use super::*;

pub struct Page {
    bookmarks: bool,
    urls: bool,
    profile: &'static str,
}

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page {
        bookmarks: false,
        urls: true,
        profile: "benoit",
    })
    .into()
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (bookmarks, urls, profile) = (self.bookmarks, self.urls, self.profile);
        let (one, two, three) = (cx.entity(), cx.entity(), cx.entity());
        let bar =
            menubar("bar")
                .menu("File", |menu, _, _| {
                    menu.item(menu_item("New Tab").shortcut("⌘T"))
                        .item(menu_item("New Window").shortcut("⌘N"))
                        .item(menu_item("New Incognito Window").disabled(true))
                        .separator()
                        .sub(menu_item("Share"), |menu| {
                            menu.item(menu_item("Email link"))
                                .item(menu_item("Messages"))
                                .item(menu_item("Notes"))
                        })
                        .separator()
                        .item(menu_item("Print...").shortcut("⌘P"))
                })
                .menu("Edit", |menu, _, _| {
                    menu.item(menu_item("Undo").shortcut("⌘Z"))
                        .item(menu_item("Redo").shortcut("⇧⌘Z"))
                        .separator()
                        .sub(menu_item("Find"), |menu| {
                            menu.item(menu_item("Search the web"))
                                .separator()
                                .item(menu_item("Find..."))
                                .item(menu_item("Find Next"))
                                .item(menu_item("Find Previous"))
                        })
                        .separator()
                        .items(["Cut", "Copy", "Paste"].map(menu_item))
                })
                .menu("View", move |menu, _, _| {
                    menu.item(menu_item("Bookmarks Bar").checked(bookmarks).on_select(
                        move |_, cx| {
                            one.update(cx, |this, cx| {
                                this.bookmarks = !this.bookmarks;
                                cx.notify()
                            })
                        },
                    ))
                    .item(
                        menu_item("Full URLs")
                            .checked(urls)
                            .on_select(move |_, cx| {
                                two.update(cx, |this, cx| {
                                    this.urls = !this.urls;
                                    cx.notify()
                                })
                            }),
                    )
                    .separator()
                    .item(menu_item("Reload").inset().shortcut("⌘R"))
                    .item(
                        menu_item("Force Reload")
                            .inset()
                            .shortcut("⇧⌘R")
                            .disabled(true),
                    )
                    .separator()
                    .item(menu_item("Toggle Fullscreen").inset())
                    .separator()
                    .item(menu_item("Hide Sidebar").inset())
                })
                .menu("Profiles", move |menu, _, _| {
                    let people = [("andy", "Andy"), ("benoit", "Benoit"), ("luis", "Luis")];
                    let people = people.map(|(value, name)| (value, menu_item(name)));
                    menu.radio(&profile, people, move |to, _, cx| {
                        let to = *to;
                        three.update(cx, |this, cx| {
                            this.profile = to;
                            cx.notify()
                        })
                    })
                    .separator()
                    .item(menu_item("Edit...").inset())
                    .separator()
                    .item(menu_item("Add Profile...").inset())
                })
                .width(px(288.));
        div().child(part("Menubar", cx).child(row([bar.into_any_element()])))
    }
}
