use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

pub const EDGES: [(&str, Edge); 4] = [
    ("Top", Edge::Top),
    ("Right", Edge::Right),
    ("Bottom", Edge::Bottom),
    ("Left", Edge::Left),
];
pub fn buttons(door: Door, yes: &'static str) -> Vec<AnyElement> {
    vec![
        button("yes")
            .label(yes)
            .on_click(door.closes())
            .into_any_element(),
        button("no")
            .label("Cancel")
            .variant(ButtonVariant::Outline)
            .on_click(door.closes())
            .into_any_element(),
    ]
}
pub fn text(cx: &App) -> gpui::Div {
    let words = (0..10).map(|_| super::dialog::words(cx));
    div().flex().flex_col().gap(px(12.)).children(words)
}

fn draw(window: &mut Window, cx: &mut App) -> AnyElement {
    let half = window.viewport_size().height / 2.;
    let sides = EDGES.map(|(name, edge)| {
        sheet(name)
            .side(edge)
            .max_height(half)
            .trigger(move |door| {
                button((name, 0usize))
                    .label(name)
                    .variant(ButtonVariant::Outline)
                    .on_click(door.opens())
            })
            .title("Edit profile")
            .description("Make changes to your profile here. Click save when you’re done.")
            .content(|_, _, cx| text(cx))
            .footer(|door, _, _| buttons(door, "Save changes"))
            .into_any_element()
    });
    let bare = sheet("bare")
        .close_button(false)
        .trigger(|door| {
            button("open-bare")
                .label("Open Sheet")
                .variant(ButtonVariant::Outline)
                .on_click(door.opens())
        })
        .title("No Close Button")
        .description("This sheet doesn’t have a close button in the top-right corner.");
    div()
        .child(part("Sides", cx).child(row(sides)))
        .child(part("No close button", cx).child(row([bare.into_any_element()])))
        .into_any_element()
}
