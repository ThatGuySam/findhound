use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let sizes = [12., 16., 24., 32.].map(|s| {
        spinner()
            .id(("size", s as usize))
            .size(px(s))
            .into_any_element()
    });
    let buttons = [
        ("Loading...", ButtonVariant::Default),
        ("Please wait", ButtonVariant::Outline),
        ("Processing", ButtonVariant::Secondary),
    ]
    .map(|(name, variant)| {
        button(name)
            .variant(variant)
            .size(ButtonSize::Sm)
            .disabled(true)
            .child(spinner())
            .child(name)
            .into_any_element()
    });
    let payment = item("payment")
        .variant(ItemVariant::Muted)
        .w(px(320.))
        .media(item_media(spinner()))
        .title("Processing payment...")
        .action("$100.00");
    let waiting = empty()
        .child(
            empty_header()
                .child(empty_media(spinner().size(px(24.))))
                .child(empty_title("Processing your request"))
                .child(empty_description(
                    "Please wait while we process your request. Do not refresh the page.",
                )),
        )
        .child(
            empty_content().child(
                button("cancel")
                    .label("Cancel")
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Sm),
            ),
        );
    div()
        .child(part("Sizes", cx).child(row(sizes)))
        .child(
            part("Color", cx).child(row([spinner()
                .size(px(24.))
                .color(cx.theme().color.green)
                .into_any_element()])),
        )
        .child(part("In buttons", cx).child(row(buttons)))
        .child(part("In an item", cx).child(row([payment.into_any_element()])))
        .child(part("In an empty page", cx).child(waiting))
        .into_any_element()
}
