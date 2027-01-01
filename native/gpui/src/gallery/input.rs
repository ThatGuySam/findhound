use super::*;
use gpui::{Role, TextAlign};

struct Page {
    typed: String,
    key: String,
    files: Vec<std::path::PathBuf>,
    shown: bool,
}

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page {
        typed: String::new(),
        key: String::new(),
        files: vec![],
        shown: false,
    })
    .into()
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let me = cx.entity();
        let one = |title, field: AnyElement, cx: &App| {
            part(title, cx).child(div().w(px(384.)).child(field))
        };
        let typed = me.clone();
        let basic = input("basic")
            .placeholder("Enter text")
            .on_change(move |text, _, cx| {
                typed.update(cx, |page, cx| {
                    page.typed = text.into();
                    cx.notify()
                })
            });
        let chosen = me.clone();
        let file = file_input("file")
            .files(self.files.clone())
            .on_change(move |files, _, cx| {
                chosen.update(cx, |page, cx| {
                    page.files = files;
                    cx.notify()
                })
            });
        let keys = input("keys")
            .placeholder("Press an arrow, Return, Tab or Escape")
            .on_key(move |key, _, cx| {
                me.update(cx, |page, cx| {
                    page.key = format!("{key:?}");
                    cx.notify()
                });
                !matches!(key, InputKey::Tab | InputKey::BackTab)
            });
        let quiet = |text: String| div().text_color(t.color.muted_foreground).child(text);
        let shown = self.shown;
        let rows = [
            one("Basic", basic.into_any_element(), cx)
                .child(quiet(format!("Typed: {}", self.typed))),
            one(
                "With text",
                input("text").value("Jordan Lee").into_any_element(),
                cx,
            ),
            part("Password", cx).child(row([
                div()
                    .w(px(300.))
                    .child(
                        input("password")
                            .password(!shown)
                            .value("correct horse")
                            .placeholder("sk-..."),
                    )
                    .into_any_element(),
                button("show")
                    .variant(ButtonVariant::Outline)
                    .label(if shown { "Hide" } else { "Show" })
                    .on_click(cx.listener(|page, _, _, cx| {
                        page.shown = !page.shown;
                        cx.notify()
                    }))
                    .into_any_element(),
            ])),
            one(
                "Invalid",
                input("invalid")
                    .invalid(true)
                    .role(Role::EmailInput)
                    .placeholder("Error")
                    .into_any_element(),
                cx,
            ),
            one(
                "Disabled",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(input("off").disabled(true).placeholder("Email"))
                    .child(input("off2").disabled(true).value("name@example.com"))
                    .into_any_element(),
                cx,
            ),
            one("File", file.into_any_element(), cx).child(
                div()
                    .w(px(384.))
                    .child(file_input("file-off").multiple(true).disabled(true)),
            ),
            one("Keys first", keys.into_any_element(), cx).child(quiet(self.key.clone())),
            one(
                "Without a box, in another size",
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(52.))
                    .border_b_1()
                    .border_color(t.color.border)
                    .child(Icon::Search.draw(px(20.), t.color.muted_foreground))
                    .child(
                        input("bare")
                            .bare()
                            .text_size(t.pick(px(18.), px(16.)))
                            .placeholder("Search conversations, projects and files"),
                    )
                    .into_any_element(),
                cx,
            ),
            one(
                "Aligned",
                div()
                    .flex()
                    .gap(px(8.))
                    .child(input("center").align(TextAlign::Center).value("Center"))
                    .child(input("right").align(TextAlign::Right).value("Right"))
                    .into_any_element(),
                cx,
            ),
        ];
        div().children(rows)
    }
}
