use super::*;
use gpui::{FontWeight, SharedString};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

/// A group that remembers what is on.
fn own(id: &'static str, on: &[&'static str], window: &mut Window, cx: &mut App) -> ToggleGroup {
    let state = window.use_keyed_state((id, 9usize), cx, |_, _| {
        on.iter()
            .map(|v| SharedString::from(*v))
            .collect::<Vec<_>>()
    });
    let now = state.read(cx).clone();
    toggle_group(id)
        .name(id)
        .values(now)
        .on_change(move |on, _, cx| {
            let on = on.to_vec();
            state.update(cx, |state, cx| {
                *state = on;
                cx.notify()
            })
        })
}
fn sides(group: ToggleGroup) -> ToggleGroup {
    let all = ["Top", "Bottom", "Left", "Right"];
    all.into_iter().fold(group, |group, side| {
        group.item(toggle_item(side).label(side))
    })
}
fn marks(group: ToggleGroup) -> ToggleGroup {
    group
        .item(toggle_item("Bold").icon(Icon::Bold))
        .item(toggle_item("Italic").icon(Icon::Italic))
        .item(toggle_item("Underline").icon(Icon::Underline))
}

fn draw(window: &mut Window, cx: &mut App) -> AnyElement {
    let several = [
        marks(own("Style", &["Italic"], window, cx).multiple().outline()),
        marks(own("Plain style", &["Bold", "Italic"], window, cx).multiple()),
    ];
    let one = sides(own("Side", &["Top"], window, cx).outline());
    let small = sides(own("Small side", &["Bottom"], window, cx).size(ToggleSize::Sm)).required();
    let apart = sides(
        own("Apart", &["Top"], window, cx)
            .outline()
            .spacing(2.)
            .size(ToggleSize::Sm),
    );
    let tall = [
        marks(
            own("Tall", &["Bold", "Italic"], window, cx)
                .multiple()
                .vertical()
                .spacing(1.),
        ),
        marks(
            own("Tall, joined", &["Bold"], window, cx)
                .multiple()
                .vertical()
                .outline(),
        ),
        marks(own("Tall, one", &["Bold"], window, cx).vertical()),
    ];
    let off = [
        marks(own("Off", &["Bold"], window, cx).outline().disabled(true)),
        marks(own("Off too", &[], window, cx).multiple().outline())
            .item(toggle_item("Star").icon(Icon::Star).disabled(true)),
    ];
    let mut weight = own("Font weight", &["Normal"], window, cx)
        .outline()
        .spacing(2.)
        .required();
    for (name, value) in [
        ("Light", FontWeight::LIGHT),
        ("Normal", FontWeight::NORMAL),
        ("Medium", FontWeight::MEDIUM),
        ("Bold", FontWeight::BOLD),
    ] {
        let big = div()
            .text_size(px(24.))
            .line_height(px(24.))
            .font_weight(value);
        let small = div()
            .text_size(px(12.))
            .line_height(px(16.))
            .opacity(0.6);
        let both = div().relative().flex().flex_col().items_center();
        let both = both.child(big.child("Aa")).child(small.child(name));
        weight = weight.item(toggle_item(name).tile(px(64.), both));
    }
    div()
        .child(part("Several", cx).child(row(several.map(|el| el.into_any_element()))))
        .child(part("One", cx).child(one))
        .child(part("Small, always one", cx).child(small))
        .child(part("Apart", cx).child(apart))
        .child(part("Vertical", cx).child(row(tall.map(|el| el.into_any_element())).items_start()))
        .child(part("Disabled", cx).child(row(off.map(|el| el.into_any_element()))))
        .child(part("Tiles", cx).child(weight))
        .into_any_element()
}
