use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    use BadgeVariant as V;
    let variants = [
        ("Badge", V::Default),
        ("Secondary", V::Secondary),
        ("Destructive", V::Destructive),
        ("Outline", V::Outline),
        ("Ghost", V::Ghost),
        ("Link", V::Link),
    ];
    let c = &cx.theme().color;
    let tints = [
        ("Blue", hex(0x3b82f6, 1.)),
        ("Green", c.green),
        ("Sky", hex(0x0ea5e9, 1.)),
        ("Purple", hex(0xa855f7, 1.)),
        ("Red", hex(0xef4444, 1.)),
    ];
    let states = |small: bool| {
        row(
            [("Open in Codex", V::Good), ("File missing", V::Warning)].map(|(name, variant)| {
                let badge = badge(name).variant(variant);
                if small { badge.small() } else { badge }.into_any_element()
            }),
        )
    };
    div()
        .child(part("Variants", cx).child(row(
            variants.map(|(name, v)| badge(name).variant(v).into_any_element()),
        )))
        .child(part("States of a result", cx).child(states(false)))
        .child(part("Small, for a line of details", cx).child(states(true)))
        .child(
            part("With an icon or spinner", cx).child(row([
                badge("Verified")
                    .variant(V::Secondary)
                    .icon(Icon::BadgeCheck)
                    .into_any_element(),
                badge("Bookmark")
                    .variant(V::Outline)
                    .trailing(Icon::Bookmark)
                    .into_any_element(),
                badge("Deleting")
                    .variant(V::Destructive)
                    .lead(spinner().size(px(12.)))
                    .into_any_element(),
                badge("Generating")
                    .variant(V::Secondary)
                    .child(spinner().size(px(12.)))
                    .into_any_element(),
            ])),
        )
        .child(part("Links", cx).child(row(variants.map(|(name, v)| {
            badge(name)
                .variant(v)
                .trailing(Icon::ArrowUpRight)
                .on_click(name, |_, _, _| ())
                .into_any_element()
        }))))
        .child(
            part("Invalid", cx).child(row([badge("Invalid")
                .variant(V::Outline)
                .invalid(true)
                .into_any_element()])),
        )
        .child(part("Any color", cx).child(row(
            tints.map(|(name, color)| badge(name).variant(V::Tint(color)).into_any_element()),
        )))
        .into_any_element()
}
