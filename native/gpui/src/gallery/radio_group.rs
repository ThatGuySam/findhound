use super::*;
use gpui::SharedString;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

/// A group that remembers its choice.
fn own(id: &'static str, first: &'static str, window: &mut Window, cx: &mut App) -> RadioGroup {
    let state = window.use_keyed_state((id, 9usize), cx, |_, _| SharedString::from(first));
    let group = radio_group(id).name(id).value(state.read(cx).clone());
    group.on_change(move |value, _, cx| {
        let value = value.clone();
        state.update(cx, |state, cx| {
            *state = value;
            cx.notify()
        })
    })
}

fn draw(window: &mut Window, cx: &mut App) -> AnyElement {
    let spaces = |group: RadioGroup| {
        group
            .item(radio_item("Default"))
            .item(radio_item("Comfortable"))
            .item(radio_item("Compact"))
    };
    let described = |group: RadioGroup| {
        group
            .item(radio_item("Plus").description("For individuals and small teams."))
            .item(radio_item("Pro").description("For growing businesses."))
            .item(radio_item("Enterprise").description("For large teams and enterprises."))
    };
    let basic = spaces(own("Density", "Comfortable", window, cx));
    let beside = spaces(own("Beside", "Default", window, cx)).horizontal();
    let long = described(own("Plan", "Plus", window, cx));
    let cards = described(own("Cards", "Pro", window, cx)).cards();
    let some = own("Some", "Second", window, cx)
        .item(radio_item("First").disabled(true))
        .item(radio_item("Second"))
        .item(radio_item("Third"));
    let off = spaces(radio_group("Off").value("Default").disabled(true));
    let bad = spaces(radio_group("Bad").value("Default").invalid(true));
    div()
        .w(px(384.))
        .child(part("Default", cx).child(basic))
        .child(part("Horizontal", cx).child(beside))
        .child(part("With descriptions", cx).child(long))
        .child(part("Cards", cx).child(cards))
        .child(part("One disabled", cx).child(some))
        .child(part("Disabled", cx).child(off))
        .child(part("Invalid", cx).child(bad))
        .into_any_element()
}
