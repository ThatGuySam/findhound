use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

/// A checkbox with its label that remembers what it is.
fn tick(text: &'static str, on: bool, window: &mut Window, cx: &mut App) -> Field {
    let state = window.use_keyed_state((text, 9usize), cx, |_, _| on);
    let now = *state.read(cx);
    let set = move |on: bool, cx: &mut App| {
        state.update(cx, |state, cx| {
            *state = on;
            cx.notify()
        })
    };
    let press = set.clone();
    field(text)
        .horizontal()
        .child(
            checkbox((text, 1usize))
                .name(text)
                .checked(now)
                .on_change(move |on, _, cx| set(on, cx)),
        )
        .label(
            label(text)
                .id((text, 2usize))
                .on_press(move |_, cx| press(!now, cx)),
        )
}

fn draw(window: &mut Window, cx: &mut App) -> AnyElement {
    let card = field_set("Payment Method")
        .description("All transactions are secure and encrypted")
        .child(
            field_group(cx)
                .child(
                    field("name")
                        .label(label("Name on Card"))
                        .child(input("name-input").placeholder("Jordan Lee")),
                )
                .child(
                    field("number")
                        .label(label("Card Number"))
                        .child(input("number-input").placeholder("1234 5678 9012 3456"))
                        .description("Enter your 16-digit card number"),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(16.))
                        .child(div().flex_1().child(short("Month", "MM")))
                        .child(div().flex_1().child(short("Year", "YYYY")))
                        .child(div().flex_1().child(short("CVV", "123"))),
                ),
        );
    let address = field_set("Billing Address")
        .description("The billing address associated with your payment method")
        .child(tick("Same as shipping address", true, window, cx));
    let desktop = field_set("Show these items on the desktop")
        .small()
        .tight()
        .description("Select the items you want to show on the desktop.")
        .child(tick("Hard disks", true, window, cx))
        .child(tick("External disks", false, window, cx))
        .child(tick("Connected servers", false, window, cx));
    let errors = [
        "Choose another name.",
        "Use at least 3 letters.",
        "Choose another name.",
    ];
    let prices = window.use_keyed_state("prices", cx, |_, _| vec![200., 800.]);
    let now = prices.read(cx).clone();
    let price = field("price")
        .title("Price Range")
        .description(format!(
            "Set your budget range (${} - ${}).",
            now[0], now[1]
        ))
        .child(
            slider("price-slider")
                .name("Price Range")
                .range(0., 1000.)
                .step(10.)
                .values(now)
                .on_change(move |to, _, cx| {
                    let to = to.to_vec();
                    prices.update(cx, |prices, cx| {
                        *prices = to;
                        cx.notify()
                    })
                }),
        );
    let wide = |id: &'static str| {
        field(id)
            .layout(FieldLayout::Responsive)
            .content(
                field_content()
                    .label(label("Name"))
                    .description("Provide your full name for identification"),
            )
            .child(
                div()
                    .min_w(px(200.))
                    .child(input((id, 1usize)).placeholder("Jordan Lee")),
            )
    };
    let back = cx.theme().color.background;
    div()
        .w(px(384.))
        .child(
            field_group(cx)
                .mb(px(32.))
                .child(card)
                .child(field_separator(None, None, cx))
                .child(address)
                .child(field_separator(Some("Or".into()), Some(back), cx))
                .child(desktop),
        )
        .child(
            part("Invalid, with several messages", cx).child(
                field("wrong")
                    .invalid(true)
                    .label(label("Username"))
                    .child(input("wrong-input").value("x").invalid(true))
                    .error(field_error(errors)),
            ),
        )
        .child(part("Title and slider", cx).child(price))
        .child(part("Responsive, narrow", cx).child(wide("narrow")))
        .child(part("Responsive, wide", cx).child(div().w(px(512.)).child(wide("wide"))))
        .into_any_element()
}

fn short(name: &'static str, hint: &'static str) -> Field {
    field(name)
        .label(label(name))
        .child(input((name, 1usize)).placeholder(hint))
}
