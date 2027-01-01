use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

const PARTS: [(&str, &str); 6] = [
    (
        "Alert Dialog",
        "A modal dialog that interrupts the user with important content and expects a response.",
    ),
    (
        "Hover Card",
        "For sighted users to preview content available behind a link.",
    ),
    (
        "Progress",
        "Displays an indicator showing the completion progress of a task, typically displayed as a progress bar.",
    ),
    ("Scroll-area", "Visually or semantically separates content."),
    (
        "Tabs",
        "A set of layered sections of content—known as tab panels—that are displayed one at a time.",
    ),
    (
        "Tooltip",
        "A popup that displays information related to an element when the element receives keyboard focus or the mouse hovers over it.",
    ),
];

fn menu(id: &'static str) -> NavigationMenu {
    navigation_menu(id)
        .panel("Getting started", |opening, _, _| {
            let links = [
                (
                    "Introduction",
                    "Re-usable components built with Tailwind CSS.",
                ),
                (
                    "Installation",
                    "How to install dependencies and structure your app.",
                ),
                ("Typography", "Styles for headings, paragraphs, lists...etc"),
            ];
            let links = links.map(|(title, text)| {
                let opening = opening.clone();
                nav_link(title)
                    .title(title)
                    .description(text)
                    .on_click(move |_, window, cx| opening.close(window, cx))
            });
            div().flex().flex_col().w(px(340.)).children(links)
        })
        .panel("Components", |_, _, _| {
            let links = PARTS.map(|(title, text)| {
                div()
                    .w(px(236.))
                    .child(nav_link(title).title(title).description(text))
            });
            div()
                .flex()
                .flex_wrap()
                .w(px(480.))
                .gap(px(8.))
                .children(links)
        })
        .panel("With Icon", |_, _, _| {
            let links = [
                ("Backlog", Icon::CircleHelp),
                ("To Do", Icon::Circle),
                ("Done", Icon::CircleCheck),
            ];
            let links = links.map(|(title, icon)| nav_link(title).title(title).icon(icon));
            div().flex().flex_col().w(px(180.)).children(links)
        })
        .link("Docs", false, |_, _, _| ())
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    div()
        .child(part("One panel for all", cx).child(row([menu("one").into_any_element()])))
        .child(div().h(px(250.)))
        .child(part("A panel under each, with an arrow", cx).child(row([
            menu("each").separate().indicator().into_any_element(),
        ])))
        .into_any_element()
}
