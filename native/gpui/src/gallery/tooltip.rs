use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let outline = |id: &'static str| button(id).variant(ButtonVariant::Outline);
    let icons = [
        ("Clear", Icon::X),
        ("Recent searches", Icon::History),
        ("Settings", Icon::Settings),
    ];
    let sides = [
        ("Left", PopupSide::Left),
        ("Top", PopupSide::Top),
        ("Bottom", PopupSide::Bottom),
        ("Right", PopupSide::Right),
    ];
    let t = cx.theme();
    let key = div().opacity(0.6).text_size(t.text.xs.size).child("⌘S");
    div()
        .child(
            part("Basic", cx).child(row([tooltip("basic", "Add to library")
                .child(outline("hover").label("Hover"))
                .into_any_element()])),
        )
        .child(part("Side", cx).child(row(sides.map(|(name, side)| {
            tooltip(name, "Add to library")
                .side(side)
                .child(outline("side").label(name))
                .into_any_element()
        }))))
        .child(
            part("Next to each other", cx).child(row(icons.map(|(name, icon)| {
                tooltip(name, name)
                    .child(
                        button("icon")
                            .icon(icon)
                            .name(name)
                            .size(ButtonSize::IconSm)
                            .variant(ButtonVariant::Ghost),
                    )
                    .into_any_element()
            }))),
        )
        .child(
            part("With a key, and on a disabled button", cx).child(row([
                tooltip("save", "Save Changes")
                    .extra(key)
                    .child(outline("key").icon(Icon::Save).size(ButtonSize::IconSm))
                    .into_any_element(),
                tooltip("off", "This feature is currently unavailable")
                    .child(outline("disabled").label("Disabled").disabled(true))
                    .into_any_element(),
            ])),
        )
        .into_any_element()
}
