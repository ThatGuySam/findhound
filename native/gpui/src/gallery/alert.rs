use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let amber = hex(0xf59e0b, 1.);
    let list = div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child("Please verify your billing information and try again.")
        .children(
            ["Check your card details", "Ensure sufficient funds"]
                .map(|line| div().pl(px(8.)).child(format!("•  {line}"))),
        );
    let boxed = |title| part(title, cx).max_w(px(448.)).gap(px(12.));
    div()
        .child(
            boxed("Default")
                .child(
                    alert("paid")
                        .icon(Icon::CircleCheck)
                        .title("Payment successful")
                        .description("Your payment of $29.99 has been processed. A receipt has been sent to your email address."),
                )
                .child(alert("title").icon(Icon::Info).title("Only a title"))
                .child(
                    alert("plain")
                        .title("Without an icon")
                        .description("You can add components to your app."),
                ),
        )
        .child(
            boxed("Destructive")
                .child(
                    alert("failed")
                        .variant(AlertVariant::Destructive)
                        .icon(Icon::CircleAlert)
                        .title("Unable to process your payment.")
                        .description(list),
                ),
        )
        .child(
            boxed("Action").child(
                alert("action")
                    .title("Dark mode is now available")
                    .description("Enable it in your settings to get started.")
                    .action(button("enable").label("Enable").size(ButtonSize::Xs)),
            ),
        )
        .child(
            boxed("Any color").child(
                alert("amber")
                    .variant(AlertVariant::Tint(amber))
                    .icon(Icon::TriangleAlert)
                    .title("Your subscription will expire in 3 days.")
                    .description("Renew now to avoid service interruption."),
            ),
        )
        .into_any_element()
}
