use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let menu = button("levels")
        .icon(Icon::Ellipsis)
        .name("More levels")
        .size(ButtonSize::IconSm)
        .variant(ButtonVariant::Ghost);
    let short = |id| {
        breadcrumb(id)
            .link("Home", |_, _, _| ())
            .link("Components", |_, _, _| ())
            .page("Breadcrumb")
    };
    div()
        .child(part("Links", cx).child(short("links")))
        .child(
            part("Ellipsis", cx).child(
                breadcrumb("dots")
                    .link("Home", |_, _, _| ())
                    .ellipsis()
                    .link("Components", |_, _, _| ())
                    .page("Breadcrumb"),
            ),
        )
        .child(
            part("A button for hidden levels", cx).child(
                breadcrumb("button")
                    .link("Home", |_, _, _| ())
                    .child(menu)
                    .link("Components", |_, _, _| ())
                    .page("Breadcrumb"),
            ),
        )
        .child(
            part("Other separators", cx)
                .child(short("dot").separator(Icon::Dot))
                .child(short("slash").separator_text("/")),
        )
        .into_any_element()
}
