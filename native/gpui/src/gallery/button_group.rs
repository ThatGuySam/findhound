use super::*;
use ButtonVariant::{Default as Filled, Outline, Secondary};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn named(name: &'static str, variant: ButtonVariant) -> Button {
    button(name).label(name).variant(variant)
}
fn only(icon: Icon, name: &'static str, variant: ButtonVariant) -> Button {
    button(name)
        .icon(icon)
        .name(name)
        .variant(variant)
        .size(ButtonSize::Icon)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let nested = button_group("nested")
        .group(button_group("back").button(only(Icon::ArrowLeft, "Back", Outline)))
        .group(
            button_group("mail")
                .button(named("Archive", Outline))
                .button(named("Report", Outline)),
        )
        .group(
            button_group("later")
                .button(named("Snooze", Outline))
                .button(only(Icon::Ellipsis, "More", Outline)),
        );
    let sizes = [
        ("Small", ButtonSize::Sm),
        ("Default", ButtonSize::Default),
        ("Large", ButtonSize::Lg),
    ];
    let size = |(name, size): (&'static str, ButtonSize)| {
        button_group(name)
            .size(size)
            .button(named(name, Outline))
            .button(named("Button", Outline))
            .button(named("Group", Outline))
            .button(only(Icon::Plus, "Add", Outline))
            .into_any_element()
    };
    let pages = button_group("pages")
        .group((1..=5).fold(button_group("numbers"), |group, n| {
            group.button(
                button(("number", n as usize))
                    .label(n.to_string())
                    .variant(Outline),
            )
        }))
        .group(
            button_group("arrows")
                .button(only(Icon::ArrowLeft, "Previous", Outline))
                .button(only(Icon::ArrowRight, "Next", Outline)),
        );
    div()
        .child(part("Nested", cx).child(nested))
        .child(part("Sizes", cx).children(sizes.map(size)))
        .child(part("Numbers", cx).child(pages))
        .child(
            part("Vertical", cx).child(
                row([
                    button_group("zoom")
                        .vertical()
                        .button(only(Icon::Plus, "Zoom in", Outline))
                        .button(only(Icon::Minus, "Zoom out", Outline))
                        .into_any_element(),
                    button_group("words")
                        .vertical()
                        .button(named("Top", Secondary))
                        .separator()
                        .button(named("Bottom of it", Secondary))
                        .into_any_element(),
                ])
                .items_start(),
            ),
        )
        .child(
            part("Split, with a separator", cx).child(row([
                button_group("copy")
                    .button(named("Copy", Secondary))
                    .separator()
                    .button(only(Icon::ChevronDown, "More ways to copy", Secondary))
                    .into_any_element(),
                button_group("merge")
                    .button(named("Merge", Filled))
                    .separator()
                    .button(only(Icon::ChevronDown, "More ways to merge", Filled))
                    .into_any_element(),
            ])),
        )
        .child(
            part("Text", cx).child(row([button_group("site")
                .text("https://")
                .button(named("example.com", Outline))
                .text(Icon::Globe.draw(px(16.), cx.theme().color.foreground))
                .into_any_element()])),
        )
        .into_any_element()
}
