use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let t = cx.theme();
    let tip = div()
        .relative()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(12.))
        .py(px(6.))
        .text_size(t.text.xs.size)
        .line_height(t.text.xs.line)
        .text_color(t.pick(t.color.foreground, t.color.background))
        .child(
            plate(t.radius.md)
                .bg(t.pick(t.color.popover, t.color.foreground))
                .shadow(t.pick(Shadow::Md, Shadow::None)),
        )
        .child("Save changes")
        .child(kbd("S").in_tooltip(true));
    div()
        .child(
            part("Group", cx).child(row([
                kbd_keys(["⌘", "⇧", "⌥", "⌃"]).into_any_element(),
                kbd_group()
                    .child(kbd("Ctrl"))
                    .child("+")
                    .child(kbd("B"))
                    .into_any_element(),
            ])),
        )
        .child(part("One cap for a shortcut", cx).child(row([
            kbd("⌘K").into_any_element(),
            kbd("Ctrl + B").into_any_element(),
            kbd("Return").icon(Icon::CornerDownLeft).into_any_element(),
            kbd("esc").into_any_element(),
        ])))
        .child(
            part("In a button", cx).child(row([button("accept")
                .label("Accept")
                .variant(ButtonVariant::Outline)
                .child(kbd("⏎"))
                .into_any_element()])),
        )
        .child(part("In a tooltip", cx).child(row([tip.into_any_element()])))
        .into_any_element()
}
