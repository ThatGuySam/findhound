use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let t = cx.theme();
    let line = |name: &'static str, w: f32, h: f32| skeleton(name).line().w(px(w)).h(px(h));
    let lines = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(line("name", 250., t.pick(10., 16.)))
        .child(line("mail", 200., t.pick(10., 16.)));
    let person = div()
        .flex()
        .items_center()
        .gap(px(16.))
        .child(skeleton("face").round().size(px(48.)))
        .child(lines);
    let form = div()
        .flex()
        .flex_col()
        .w(px(280.))
        .gap(px(12.))
        .child(line("label", 80., t.pick(9., 16.)))
        .child(skeleton("field").w_full().h(t.height.md))
        .child(skeleton("button").w(px(96.)).h(t.height.md));
    let in_card = card()
        .w(px(280.))
        .header(
            card_header()
                .title(line("title", 160., t.pick(10., 16.)))
                .description(line("text", 120., t.pick(8., 16.)).mt(px(t.pick(6., 0.)))),
        )
        .content(skeleton("picture").w_full().h(px(120.)));
    div()
        .child(part("Result list", cx).children((0..6).map(skeleton_row)))
        .child(part("Avatar", cx).child(person))
        .child(part("Form", cx).child(form))
        .child(part("Card", cx).child(row([in_card.into_any_element()])))
        .into_any_element()
}
