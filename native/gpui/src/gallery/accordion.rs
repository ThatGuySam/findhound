use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

const ITEMS: [(&str, &str, &str); 3] = [
    (
        "billing",
        "How does billing work?",
        "We offer monthly and annual subscription plans. Billing is charged at the beginning of \
         each cycle, and you can cancel anytime.",
    ),
    (
        "security",
        "Is my data secure?",
        "Yes. We use end-to-end encryption and regular third-party security audits. All data is \
         encrypted at rest and in transit.",
    ),
    (
        "integration",
        "What integrations do you support?",
        "We integrate with popular tools including Slack, Zapier and HubSpot. You can also \
         build your own with our API and webhooks.",
    ),
];

fn filled(accordion: Accordion, off: Option<usize>) -> Accordion {
    ITEMS
        .iter()
        .enumerate()
        .fold(accordion, |all, (i, (value, title, text))| {
            let item = accordion_item(*value, *title).disabled(off == Some(i));
            all.item(item.child(*text))
        })
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let wide = || div().max_w(px(512.));
    let one = accordion("one")
        .collapsible(true)
        .default_value(["billing"]);
    let many = accordion("many").multiple(true);
    let many = many.default_value(["billing", "security"]);
    let border = accordion("border").collapsible(true).bordered(true);
    let fixed = accordion("fixed").default_value(["security"]);
    div()
        .child(part("Single, collapsible", cx).child(wide().child(filled(one, None))))
        .child(
            part("Border", cx).child(wide().child(filled(border.default_value(["billing"]), None))),
        )
        .child(part("Multiple", cx).child(wide().child(filled(many, None))))
        .child(
            part("One always open, one disabled", cx).child(wide().child(filled(fixed, Some(2)))),
        )
        .into_any_element()
}
