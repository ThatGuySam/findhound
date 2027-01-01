use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn outline(id: &'static str, label: &'static str) -> Button {
    button(id).label(label).variant(ButtonVariant::Outline)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let header = || {
        popover_header()
            .title("Dimensions")
            .description("Set the dimensions for the layer.")
    };
    let sides = [
        ("Top", PopupSide::Top),
        ("Right", PopupSide::Right),
        ("Bottom", PopupSide::Bottom),
        ("Left", PopupSide::Left),
    ];
    let aligns = [
        ("Start", PopupAlign::Start),
        ("Center", PopupAlign::Center),
        ("End", PopupAlign::End),
    ];
    div()
        .child(
            part("With controls", cx).child(row([popover("demo")
                .trigger(outline("open", "Open popover"))
                .align(PopupAlign::Start)
                .content(move |popover, _, _| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(16.))
                        .child(header())
                        .child(row([
                            outline("reset", "Reset")
                                .size(ButtonSize::Sm)
                                .into_any_element(),
                            button("apply")
                                .label("Apply")
                                .size(ButtonSize::Sm)
                                .on_click(move |_, window, cx| popover.close(window, cx))
                                .into_any_element(),
                        ]))
                })
                .into_any_element()])),
        )
        .child(part("Alignment", cx).child(row(aligns.map(|(name, align)| {
            popover(name)
                .trigger(outline("open", name))
                .align(align)
                .width(px(160.))
                .content(move |_, _, _| format!("Aligned to {}", name.to_lowercase()))
                .into_any_element()
        }))))
        .child(part("Side", cx).child(row(sides.map(|(name, side)| {
            popover(name)
                .trigger(outline("open", name))
                .side(side)
                .width(px(160.))
                .content(move |_, _, _| popover_header().title(name).description("On this side."))
                .into_any_element()
        }))))
        .into_any_element()
}
