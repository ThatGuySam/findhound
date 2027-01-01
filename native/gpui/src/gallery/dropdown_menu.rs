use super::*;
use gpui::Entity;

pub struct Page {
    status: bool,
    activity: bool,
    panel: bool,
    position: &'static str,
    payment: &'static str,
    chosen: &'static str,
    actions: Entity<MenuState>,
}

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    let actions = cx.new(|cx| MenuState::new(window, cx));
    cx.new(|_| Page {
        status: true,
        activity: false,
        panel: false,
        position: "bottom",
        payment: "card",
        chosen: "nothing yet",
        actions,
    })
    .into()
}

fn opener(label: &'static str) -> Button {
    button("open").label(label).variant(ButtonVariant::Outline)
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let pick = move |name: &'static str| {
            let this = this.clone();
            menu_item(name).on_select(move |_, cx| {
                this.update(cx, |this, cx| {
                    this.chosen = name;
                    cx.notify()
                })
            })
        };
        let set = |change: fn(&mut Self)| {
            let this = cx.entity();
            move |_: &mut Window, cx: &mut App| {
                this.update(cx, |this, cx| {
                    change(this);
                    cx.notify()
                })
            }
        };
        let demo = {
            let pick = pick.clone();
            dropdown_menu("demo")
                .trigger(opener("Open"))
                .width(px(200.))
                .content(move |menu, _, _| {
                    menu.label("My Account")
                        .item(pick("Profile").shortcut("⇧⌘P"))
                        .item(pick("Billing").shortcut("⌘B"))
                        .item(pick("Settings").shortcut("⌘S"))
                        .separator()
                        .item(pick("Team"))
                        .sub(menu_item("Invite users"), |menu| {
                            menu.item(pick("Email"))
                                .item(pick("Message"))
                                .separator()
                                .sub(menu_item("More"), |menu| {
                                    menu.item(pick("Calendar")).item(pick("Chat"))
                                })
                        })
                        .item(pick("New Team").shortcut("⌘T"))
                        .separator()
                        .item(pick("GitHub"))
                        .item(pick("Support"))
                        .item(pick("API").disabled(true))
                        .separator()
                        .item(pick("Log out").shortcut("⇧⌘Q"))
                })
        };
        let (status, activity, panel) = (self.status, self.activity, self.panel);
        let marks = (
            set(|this| this.status = !this.status),
            set(|this| this.activity = !this.activity),
            set(|this| this.panel = !this.panel),
        );
        let checks = dropdown_menu("checks")
            .trigger(opener("Checkboxes"))
            .content(move |menu, _, _| {
                let item = |name, on| menu_item(name).checked(on);
                menu.label("Appearance")
                    .item(item("Status Bar", status).on_select(marks.0))
                    .item(
                        item("Activity Bar", activity)
                            .disabled(true)
                            .on_select(marks.1),
                    )
                    .item(
                        item("Panel, stays open", panel)
                            .stay_open()
                            .on_select(marks.2),
                    )
            });
        let (position, this) = (self.position, cx.entity());
        let radio = dropdown_menu("radio")
            .trigger(opener("Radio group"))
            .content(move |menu, _, _| {
                let items = [("top", "Top"), ("bottom", "Bottom"), ("right", "Right")];
                let items = items.map(|(value, name)| (value, menu_item(name)));
                menu.label("Panel Position")
                    .radio(&position, items, move |to, _, cx| {
                        let to = *to;
                        this.update(cx, |this, cx| {
                            this.position = to;
                            cx.notify()
                        })
                    })
            });
        let (payment, this) = (self.payment, cx.entity());
        let icons = dropdown_menu("pay")
            .trigger(opener("Radio with icons"))
            .min_width(px(224.))
            .content(move |menu, _, _| {
                let items = [
                    ("card", "Credit Card", Icon::CreditCard),
                    ("wallet", "Wallet", Icon::Wallet),
                    ("bank", "Bank Transfer", Icon::Building2),
                ];
                let items = items.map(|(value, name, icon)| (value, menu_item(name).icon(icon)));
                menu.label("Select Payment Method")
                    .radio(&payment, items, move |to, _, cx| {
                        let to = *to;
                        this.update(cx, |this, cx| {
                            this.payment = to;
                            cx.notify()
                        })
                    })
            });
        let destructive = {
            let pick = pick.clone();
            dropdown_menu("destructive")
                .trigger(opener("Destructive"))
                .content(move |menu, _, _| {
                    menu.item(pick("Edit").icon(Icon::Pencil))
                        .item(pick("Share").icon(Icon::Share))
                        .separator()
                        .item(pick("Delete").icon(Icon::Trash).destructive())
                })
        };
        let long = {
            let pick = pick.clone();
            dropdown_menu("long")
                .trigger(opener("Long"))
                .content(move |menu, _, _| {
                    menu.items((0..60).map(|n| {
                        let name: &'static str = ["Apple", "Banana", "Cherry"][n % 3];
                        pick(name)
                    }))
                })
        };
        let actions = {
            let state = self.actions.clone();
            dropdown_menu("actions")
                .state(&self.actions)
                .numbered()
                .side(PopupSide::Top)
                .align(PopupAlign::End)
                .trigger(move |trigger: Trigger| {
                    button("actions")
                        .label("Actions ⌘K")
                        .size(ButtonSize::Xs)
                        .variant(ButtonVariant::Ghost)
                        .open(trigger.open)
                        .on_click(move |event, window, cx| trigger.press(event, window, cx))
                })
                .content(move |menu, _, _| {
                    let _ = &state;
                    menu.label("Actions")
                        .item(pick("Open in Terminal").icon(Icon::SquareTerminal))
                        .item(pick("Copy link").icon(Icon::Link))
                        .item(pick("Show project").icon(Icon::Folder))
                })
        };
        let (key, right) = (self.actions.clone(), self.actions.clone());
        div()
            .child(part("All together", cx).child(row([demo.into_any_element()])))
            .child(part("Marks", cx).child(row([
                checks.into_any_element(),
                radio.into_any_element(),
                icons.into_any_element(),
            ])))
            .child(
                part("Others", cx).child(row([
                    destructive.into_any_element(),
                    long.into_any_element(),
                    dropdown_menu("off")
                        .trigger(opener("Disabled").disabled(true))
                        .into_any_element(),
                ])),
            )
            .child(
                part(
                    "Opened by its owner: the button, a right click in the box, or from code",
                    cx,
                )
                .child(
                    div()
                        .id("area")
                        .h(px(90.))
                        .p(px(12.))
                        .flex()
                        .items_end()
                        .justify_between()
                        .rounded(px(8.))
                        .border_1()
                        .border_dashed()
                        .border_color(cx.theme().color.border)
                        .on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
                            let at = event.position;
                            right.update(cx, |menu, cx| menu.open_at_point(at, window, cx))
                        })
                        .child(
                            button("code")
                                .label("Open from code")
                                .size(ButtonSize::Xs)
                                .variant(ButtonVariant::Outline)
                                .on_click(move |_, window, cx| {
                                    key.update(cx, |menu, cx| menu.toggle(window, cx))
                                }),
                        )
                        .child(actions),
                ),
            )
            .child(format!("Chosen: {}", self.chosen))
    }
}
