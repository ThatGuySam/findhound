use super::*;
use gpui::{ObjectFit, StyledImage, img};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let t = cx.theme();
    let wide = || div().flex().flex_col().w_full().gap(px(8.));
    let button = |name: &'static str, place: usize| button((name, place)).label(name);
    let login = |card: Card, place: usize| {
        card.w(px(340.))
            .header(
                card_header()
                    .title("Login to your account")
                    .description("Enter your email below to login to your account")
                    .action(button("Sign Up", place).variant(ButtonVariant::Link)),
            )
            .content("Any content, such as the fields of a form.")
            .footer(
                wide()
                    .child(button("Login", place))
                    .child(button("Login with Google", place).variant(ButtonVariant::Outline)),
            )
    };
    let terms = card()
        .w(px(340.))
        .header(
            card_header()
                .title("Terms of Service")
                .description("Review the terms before accepting the agreement.")
                .line(),
        )
        .content("These terms govern your use of the workspace, including access to shared documents, project files and collaboration tools.")
        .footer_below_line(
            div()
                .flex()
                .w_full()
                .justify_end()
                .gap(px(8.))
                .child(button("Decline", 0).variant(ButtonVariant::Outline))
                .child(button("Accept", 0)),
        );
    let radius = card_radius(t) - px(1.);
    let picture = card()
        .w(px(340.))
        .flush_top()
        .bleed(
            aspect_ratio(16. / 9.).child(
                img(super::avatar::scene(2))
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .rounded_t(radius),
            ),
        )
        .header(
            card_header()
                .title("Design systems meetup")
                .description(
                    "A practical talk on component APIs, accessibility and shipping faster.",
                )
                .action(badge("Featured").variant(BadgeVariant::Secondary)),
        )
        .footer(wide().child(button("View Event", 0)));
    div()
        .child(part("Header, action, content and footer", cx).child(row([
            login(card(), 0).into_any_element(),
            login(card().small(), 1).into_any_element(),
        ])))
        .child(
            part("Lines and a picture", cx)
                .child(row([terms.into_any_element(), picture.into_any_element()]).items_start()),
        )
        .into_any_element()
}
