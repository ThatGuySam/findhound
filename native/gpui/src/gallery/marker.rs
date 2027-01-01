use super::*;
use gpui::{Animation, AnimationExt, ElementId, Transformation, percentage};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

/// A turning circle for work in progress.
pub fn busy(id: impl Into<ElementId>, size: f32, cx: &App) -> AnyElement {
    let t = cx.theme();
    let turn = Animation::new(std::time::Duration::from_secs(1)).repeat();
    Icon::LoaderCircle
        .draw(px(size), t.color.muted_foreground)
        .with_animation(id, turn, |el, now| {
            el.with_transformation(Transformation::rotate(percentage(now)))
        })
        .into_any_element()
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    use MarkerVariant as V;
    let list = |title, markers: Vec<Marker>| {
        part(title, cx).child(
            div()
                .flex()
                .flex_col()
                .w(px(384.))
                .gap(px(20.))
                .children(markers),
        )
    };
    let spin = |id: &'static str| busy(id, 16., cx);
    div()
        .child(list(
            "Variants",
            vec![
                marker(1).text("A default marker for inline notes."),
                marker(2).variant(V::Separator).text("A separator marker"),
                marker(3)
                    .variant(V::Border)
                    .text("A border marker for row boundaries."),
            ],
        ))
        .child(list(
            "Icons",
            vec![
                marker(4)
                    .icon(Icon::GitBranch)
                    .text("Switched to a new branch"),
                marker(5)
                    .variant(V::Separator)
                    .icon(Icon::Search)
                    .text("Explored 4 files"),
                marker(6)
                    .icon(Icon::MailCheck)
                    .stacked()
                    .text("Syncing completed"),
            ],
        ))
        .child(list(
            "Status",
            vec![
                marker(7)
                    .status()
                    .media(spin("a"))
                    .text("Compacting conversation"),
                marker(8)
                    .status()
                    .variant(V::Separator)
                    .media(spin("b"))
                    .text("Running tests"),
                marker(9).status().shimmer().text("Thinking…"),
                marker(10)
                    .status()
                    .shimmer()
                    .variant(V::Separator)
                    .text("Reading 4 files"),
            ],
        ))
        .child(list(
            "Link and button",
            vec![
                marker(11)
                    .icon(Icon::GitBranch)
                    .link()
                    .text("View the pull request")
                    .on_click(|_, _, _| {}),
                marker(12)
                    .icon(Icon::RotateCcw)
                    .text("Revert this change")
                    .on_click(|_, _, _| {}),
            ],
        ))
        .child(list(
            "Border",
            vec![
                marker(13)
                    .variant(V::Border)
                    .icon(Icon::GitBranch)
                    .text("Switched to release-candidate"),
                marker(14)
                    .variant(V::Border)
                    .icon(Icon::Search)
                    .text("Reviewed 8 related files"),
            ],
        ))
        .into_any_element()
}
