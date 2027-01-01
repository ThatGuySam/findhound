//! Buttons that start a new chat with what was found: the pinned app, the three used last,
//! and all of them in a menu. native/handoff.py writes the message and never sends it.
use super::*;
use gpui::{ElementId, Role};
use search::preview::{BUTTONS, Background, ChatApp, Task};

/// Which of the places with these buttons this is. Each has its own menu.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Place {
    Bar,
    Preview,
}

impl Findhound {
    /// Ask for the apps, or hand something over, without holding up the window.
    fn hand_over(
        &mut self,
        cx: &mut Context<Self>,
        run: impl FnOnce(&mut Search, Box<dyn FnOnce() + Send>) -> Task<Option<Vec<ChatApp>>>,
    ) {
        let (wake, woken) = signal();
        let task = run(&mut self.data, wake);
        cx.spawn(async move |this, cx| {
            woken.await;
            let apps = task.poll().flatten();
            let _ = this.update(cx, |this, cx| {
                this.starting = None;
                if let Some(apps) = apps {
                    this.apps = apps
                }
                cx.notify()
            });
        })
        .detach()
    }
    pub(super) fn load_apps(&mut self, cx: &mut Context<Self>) {
        self.hand_over(cx, |_, wake| ChatApp::load(wake))
    }
    /// Open an app with a new chat that has these conversations in it. Nothing is sent.
    pub(super) fn start(&mut self, app: &ChatApp, with: &Background, cx: &mut Context<Self>) {
        if self.starting.is_none() {
            self.starting = Some(app.id.clone());
            self.hand_over(cx, |data, wake| data.start_chat(app, with, wake));
            cx.notify()
        }
    }

    pub(super) fn ask(
        &self,
        place: Place,
        label: &'static str,
        with: Background,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.apps.is_empty() {
            return None;
        }
        let t = cx.theme().clone();
        let bar = place == Place::Bar;
        let id = |what: &'static str, n: usize| ElementId::from((what, 2 * n + bar as usize));
        let menu = if bar { &self.asks } else { &self.asks_preview };
        let buttons = self.apps.iter().take(BUTTONS).enumerate().map(|(n, app)| {
            let name = with.title(app);
            let busy = self.starting.as_ref() == Some(&app.id);
            let icon = match busy {
                true => spinner().into_any_element(),
                false => self.app_face(app, &t),
            };
            let button = square(id("ask", n), &t).name(name.clone()).child(icon);
            let button = match t.swift() {
                true => button.fit(t.text.sm, px(3.), px(15.)),
                false => button,
            };
            let (app, with) = (app.clone(), with.clone());
            let button = button
                .disabled(self.starting.is_some() && !busy)
                .on_click(cx.listener(move |this, _, _, cx| this.start(&app, &with, cx)));
            let key = bar && n == 0;
            let tip = match t.swift() {
                true if key => tooltip(id("ask-tip", n), format!("{name}  ⌘N")),
                false if key => tooltip(id("ask-tip", n), name)
                    .extra(kbd_group().children([COMMAND, "N"].map(|k| kbd(k).in_tooltip(true)))),
                _ => tooltip(id("ask-tip", n), name),
            };
            tip.child(button).into_any_element()
        });
        let buttons: Vec<_> = buttons.collect();
        let entries: Vec<_> = self.app_items(&with, true, cx).collect();
        let first: Vec<_> = (self.apps.iter())
            .map(|app| {
                let (this, chosen) = (cx.entity(), app.clone());
                menu_item(app.name.clone())
                    .checked(app.pinned)
                    .on_select(move |_, cx| {
                        let chosen = chosen.clone();
                        this.update(cx, |this, cx| {
                            this.hand_over(cx, move |_, wake| chosen.pin(wake))
                        })
                    })
            })
            .collect();
        let title = format!("New chat with {}", with.words());
        let heading = title.clone();
        let more = dropdown_menu(id("ask-menu", 0))
            .state(menu)
            .trigger(icon_button(
                id("ask-more", 0),
                "More apps",
                Icon::ChevronDown,
                &t,
            ))
            .side(if bar {
                PopupSide::Top
            } else {
                PopupSide::Bottom
            })
            .gap(px(6.))
            .name(title.clone())
            .content(move |menu, _, _| {
                let menu = menu.label(heading).items(entries).separator();
                menu.sub(menu_item("Always First"), |menu| menu.items(first))
            });
        let more = tooltip(id("ask-more-tip", 0), "More apps")
            .disabled(menu.read(cx).is_open())
            .child(more);
        let (small, line) = (t.pick(11.5, 12.), 16.);
        let row = div()
            .id(id("ask-row", 0))
            .role(Role::Group)
            .aria_label(title)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(1.))
            // The rows that go along light up, so it is clear what is handed over.
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                this.reaching = over.then(|| with.clone());
                cx.notify()
            }))
            .child(
                div()
                    .flex_none()
                    .pr(px(4.))
                    .text_size(px(small))
                    .line_height(px(line))
                    .text_color(t.color.quiet)
                    .child(label),
            )
            .children(buttons)
            .child(more);
        Some(row.into_any_element())
    }

    /// Every app that can start a chat, for a menu.
    pub(super) fn app_items(
        &self,
        with: &Background,
        explain: bool,
        cx: &Context<Self>,
    ) -> impl Iterator<Item = MenuItem> {
        self.apps.iter().map(move |app| {
            let (this, with, chosen) = (cx.entity(), with.clone(), app.clone());
            let name = if explain {
                app.entry()
            } else {
                app.name.clone()
            };
            let entry = menu_item(name)
                .on_select(move |_, cx| this.update(cx, |this, cx| this.start(&chosen, &with, cx)));
            match self.picture(&app.icon) {
                Some(path) => entry.picture(move || app_icon(path.clone(), 20., 16.)),
                None => entry,
            }
        })
    }

    /// The icon of an app. Two sides of one app share it, so the one for code gets a mark.
    fn app_face(&self, app: &ChatApp, t: &Theme) -> AnyElement {
        let face = match self.picture(&app.icon) {
            Some(path) => app_icon(path, 24., 20.).into_any_element(),
            None => div()
                .text_size(px(t.pick(11., 12.)))
                .font_weight(t.pick(SEMIBOLD, MEDIUM))
                .text_color(t.color.muted_foreground)
                .child(app.name.chars().take(1).collect::<String>())
                .into_any_element(),
        };
        let mark = app.code().then(|| {
            div()
                .absolute()
                .right(px(-1.))
                .bottom(px(-1.))
                .flex()
                .items_center()
                .justify_center()
                .w(px(13.))
                .h(px(9.))
                .rounded(px(3.))
                .bg(gpui::black().opacity(0.75))
                .child(Icon::Code.draw(px(8.), gpui::white()))
        });
        div()
            .relative()
            .flex()
            .flex_none()
            .w(px(24.))
            .h(px(20.))
            .items_center()
            .justify_center()
            .child(face)
            .children(mark)
            .into_any_element()
    }
}
