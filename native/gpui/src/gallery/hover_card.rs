use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let sides = [
        ("Left", PopupSide::Left),
        ("Top", PopupSide::Top),
        ("Bottom", PopupSide::Bottom),
        ("Right", PopupSide::Right),
    ];
    div()
        .child(
            part("A profile", cx).child(row([hover_card("demo")
                .delays(10, 100)
                .child(
                    button("link")
                        .label("Hover Here")
                        .variant(ButtonVariant::Link),
                )
                .content(|_, cx| {
                    let t = cx.theme();
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(div().font_weight(SEMIBOLD).child("@nextjs"))
                        .child("The React Framework – created and maintained by @vercel.")
                        .child(
                            div()
                                .mt(px(4.))
                                .text_size(t.text.xs.size)
                                .line_height(t.text.xs.line)
                                .text_color(t.color.muted_foreground)
                                .child("Joined December 2021"),
                        )
                })
                .into_any_element()])),
        )
        .child(part("Sides", cx).child(row(sides.map(|(name, side)| {
            hover_card(name)
                .side(side)
                .delays(100, 100)
                .child(button("side").label(name).variant(ButtonVariant::Outline))
                .content(|_, _| {
                    popover_header()
                        .title("Hover Card")
                        .description("This one opens on the side its button names.")
                })
                .into_any_element()
        }))))
        .into_any_element()
}
