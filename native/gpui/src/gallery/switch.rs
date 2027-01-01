use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

/// A switch that remembers what it is.
fn own(id: &'static str, on: bool, window: &mut Window, cx: &mut App) -> Switch {
    let state = window.use_keyed_state((id, 9usize), cx, |_, _| on);
    let now = *state.read(cx);
    switch(id)
        .name(id)
        .checked(now)
        .on_change(move |on, _, cx| {
            state.update(cx, |state, cx| {
                *state = on;
                cx.notify()
            })
        })
}

fn draw(window: &mut Window, cx: &mut App) -> AnyElement {
    let sizes = row([
        own("Off", false, window, cx).into_any_element(),
        own("On", true, window, cx).into_any_element(),
        own("Small", false, window, cx).small().into_any_element(),
        own("Small on", true, window, cx).small().into_any_element(),
    ]);
    let off = row([
        switch("no").disabled(true).into_any_element(),
        switch("no-on")
            .checked(true)
            .disabled(true)
            .into_any_element(),
        switch("bad").invalid(true).into_any_element(),
        switch("bad-on")
            .checked(true)
            .invalid(true)
            .into_any_element(),
    ]);
    let text = || {
        field_content()
            .label(label("Share across devices"))
            .description("Focus is shared across devices, and turns off when you leave the app.")
    };
    let named = field("named")
        .horizontal()
        .child(own("Airplane", false, window, cx))
        .label(label("Airplane Mode"));
    let described = field("described")
        .horizontal()
        .content(text())
        .child(own("Share", true, window, cx));
    let state = window.use_keyed_state("card", cx, |_, _| true);
    let on = *state.read(cx);
    let card = field_card(
        "card-box",
        field("card-row")
            .horizontal()
            .content(text())
            .child(switch("card-switch").name("Share").checked(on)),
    )
    .checked(on)
    .on_press(move |_, cx| {
        state.update(cx, |state, cx| {
            *state = !on;
            cx.notify()
        })
    });
    div()
        .w(px(384.))
        .child(part("Sizes", cx).child(sizes))
        .child(part("Disabled and invalid", cx).child(off))
        .child(part("With a label", cx).child(named))
        .child(part("With a description", cx).child(described))
        .child(part("Card", cx).child(card))
        .into_any_element()
}
