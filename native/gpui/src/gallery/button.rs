use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    use ButtonSize as S;
    use ButtonVariant as V;
    let variants = [
        ("Default", V::Default),
        ("Outline", V::Outline),
        ("Ghost", V::Ghost),
        ("Destructive", V::Destructive),
        ("Secondary", V::Secondary),
        ("Link", V::Link),
    ];
    let all = |state: &'static str| {
        row(variants.map(|(name, variant)| {
            button((name, state.len()))
                .label(name)
                .variant(variant)
                .disabled(state == "disabled")
                .invalid(state == "invalid")
                .into_any_element()
        }))
    };
    let sizes = [
        ("Extra small", S::Xs, S::IconXs),
        ("Small", S::Sm, S::IconSm),
        ("Default size", S::Default, S::Icon),
        ("Large", S::Lg, S::IconLg),
    ];
    div()
        .child(part("Variants", cx).child(all("")))
        .child(part("Disabled", cx).child(all("disabled")))
        .child(part("Invalid", cx).child(all("invalid")))
        .children(sizes.map(|(name, size, icon)| {
            part(name, cx).child(row([
                button(name).label(name).size(size).into_any_element(),
                button((name, 1usize))
                    .label("Send")
                    .icon(Icon::Send)
                    .size(size)
                    .variant(V::Outline)
                    .into_any_element(),
                button((name, 2usize))
                    .label("Next")
                    .trailing(Icon::ArrowRight)
                    .size(size)
                    .variant(V::Secondary)
                    .into_any_element(),
                button((name, 3usize))
                    .icon(Icon::ArrowUp)
                    .name("Up")
                    .size(icon)
                    .variant(V::Outline)
                    .into_any_element(),
                button((name, 4usize))
                    .icon(Icon::Settings)
                    .name("Settings")
                    .size(icon)
                    .variant(V::Ghost)
                    .into_any_element(),
            ]))
        }))
        .into_any_element()
}
