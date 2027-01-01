use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let one = |title, field: AnyElement| part(title, cx).child(div().w(px(384.)).child(field));
    let hint = "Type your message here.";
    let long = "It grows with its text.\nThis line is long enough to wrap around at the end of the field.\nAnd one more.";
    div()
        .child(one(
            "Default",
            textarea("basic").placeholder(hint).into_any_element(),
        ))
        .child(one(
            "With text",
            textarea("text").value(long).into_any_element(),
        ))
        .child(one(
            "Up to three lines, then it scrolls",
            textarea("rows")
                .max_rows(3)
                .value(format!("{long}\nAnd another."))
                .into_any_element(),
        ))
        .child(one(
            "With a corner to resize it",
            textarea("resize")
                .resizable(true)
                .placeholder(hint)
                .into_any_element(),
        ))
        .child(one(
            "Invalid",
            textarea("invalid")
                .invalid(true)
                .placeholder(hint)
                .into_any_element(),
        ))
        .child(one(
            "Disabled",
            textarea("off")
                .disabled(true)
                .resizable(true)
                .placeholder(hint)
                .into_any_element(),
        ))
        .child(one(
            "With a button",
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(textarea("button").placeholder(hint))
                .child(button("send").label("Send message"))
                .into_any_element(),
        ))
        .into_any_element()
}
