use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn tags(cx: &App) -> gpui::Div {
    let line = cx.theme().color.border;
    div()
        .p(px(16.))
        .child(div().mb(px(12.)).font_weight(MEDIUM).child("Tags"))
        .children((0..50).map(|i| {
            div()
                .py(px(8.))
                .border_b_1()
                .border_color(line)
                .child(format!("v1.2.0-beta.{}", 50 - i))
        }))
}

fn cards(cx: &App) -> gpui::Div {
    let t = cx.theme();
    let card = |i: usize| {
        div()
            .flex_none()
            .child(
                div()
                    .w(px(150.))
                    .h(px(120.))
                    .rounded(t.radius.md)
                    .bg(t.color.chart[i % 3]),
            )
            .child(
                div()
                    .pt(px(8.))
                    .text_size(t.text.xs.size)
                    .text_color(t.color.muted_foreground)
                    .child(format!("Photo {}", i + 1)),
            )
    };
    div()
        .flex()
        .gap(px(16.))
        .p(px(16.))
        .children((0..6).map(card))
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let list = || scroll_area("tags").h(px(220.)).w(px(180.)).bordered(true);
    let always = scroll_area("always")
        .h(px(220.))
        .w(px(180.))
        .bordered(true)
        .bars(ScrollBars::Auto);
    let wide = scroll_area("wide")
        .w(px(384.))
        .axis(ScrollAxis::Horizontal)
        .bordered(true);
    let both = scroll_area("both")
        .size(px(220.))
        .axis(ScrollAxis::Both)
        .bars(ScrollBars::Auto)
        .bordered(true);
    let fade = scroll_area("fade")
        .h(px(220.))
        .w(px(180.))
        .bars(ScrollBars::Never)
        .fade(cx.theme().color.background);
    let big = div().w(px(500.)).child(tags(cx));
    div()
        .child(
            part("Usual bars, always shown, fading ends", cx).child(row([
                list().child(tags(cx)).into_any_element(),
                always.child(tags(cx)).into_any_element(),
                fade.child(tags(cx)).into_any_element(),
            ])),
        )
        .child(part("Sideways and both ways", cx).child(row([
            wide.child(cards(cx)).into_any_element(),
            both.child(big).into_any_element(),
        ])))
        .into_any_element()
}
