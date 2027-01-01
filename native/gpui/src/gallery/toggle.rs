use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

/// A toggle that remembers what it is.
fn own(id: &'static str, on: bool, window: &mut Window, cx: &mut App) -> Toggle {
    let state = window.use_keyed_state((id, 9usize), cx, |_, _| on);
    let now = *state.read(cx);
    toggle(id)
        .name(id)
        .pressed(now)
        .on_change(move |on, _, cx| {
            state.update(cx, |state, cx| {
                *state = on;
                cx.notify()
            })
        })
}

fn draw(window: &mut Window, cx: &mut App) -> AnyElement {
    use ToggleSize::*;
    let mut own = |id, on| own(id, on, window, cx);
    let saved = |toggle: Toggle| toggle.icon(Icon::Bookmark).icon_on(Icon::BookmarkFilled);
    let demo = [
        saved(own("Bookmark", false))
            .label("Bookmark")
            .size(Sm)
            .outline(),
        saved(own("Bookmarked", true))
            .label("Bookmark")
            .size(Sm)
            .outline(),
    ];
    let plain = [
        own("Bold", false).icon(Icon::Bold),
        own("Italic", true).icon(Icon::Italic),
        own("Underlined", false)
            .icon(Icon::Underline)
            .label("Underline"),
    ];
    let sizes = [
        own("Small", false).label("Small").size(Sm).outline(),
        own("Default", true).label("Default").outline(),
        own("Large", false).label("Large").size(Lg).outline(),
    ];
    let off = [
        own("No", false).label("Disabled").disabled(true),
        own("No, on", true).label("Disabled").disabled(true),
        own("No, outline", false)
            .label("Disabled")
            .disabled(true)
            .outline(),
        own("Bad", false).label("Invalid").invalid(true).outline(),
    ];
    div()
        .child(part("Outline, with an icon", cx).child(row(demo.map(|el| el.into_any_element()))))
        .child(part("Default", cx).child(row(plain.map(|el| el.into_any_element()))))
        .child(part("Sizes", cx).child(row(sizes.map(|el| el.into_any_element()))))
        .child(part("Disabled and invalid", cx).child(row(off.map(|el| el.into_any_element()))))
        .into_any_element()
}
