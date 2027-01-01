use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let quiet = cx.theme().color.muted_foreground;
    let words = div()
        .child(
            div()
                .font_weight(MEDIUM)
                .child("The foundation for your design system"),
        )
        .child(
            div()
                .text_color(quiet)
                .child("Components that you can customize, extend and build on."),
        );
    let links = div()
        .flex()
        .items_center()
        .h(px(20.))
        .gap(px(16.))
        .child("Blog")
        .child(separator_vertical())
        .child("Docs")
        .child(separator_vertical())
        .child("Source");
    let about = |name: &'static str, text: &'static str| {
        div()
            .child(div().font_weight(MEDIUM).child(name))
            .child(div().text_color(quiet).child(text))
    };
    let menu = div()
        .flex()
        .gap(px(16.))
        .child(about("Settings", "Manage preferences"))
        .child(separator_vertical().spoken("line"))
        .child(about("Account", "Profile and security"))
        .child(separator_vertical())
        .child(about("Help", "Support and docs"));
    let pair = |name: &'static str, value: &'static str| {
        div()
            .flex()
            .justify_between()
            .child(name)
            .child(div().text_color(quiet).child(value))
    };
    let list = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .max_w(px(320.))
        .child(pair("Item 1", "Value 1"))
        .child(separator())
        .child(pair("Item 2", "Value 2"))
        .child(separator())
        .child(pair("Item 3", "Value 3"));
    div()
        .child(
            part("Both ways", cx)
                .max_w(px(384.))
                .gap(px(16.))
                .child(words)
                .child(separator())
                .child(links),
        )
        .child(part("Between columns", cx).child(menu))
        .child(part("List", cx).child(list))
        .into_any_element()
}
