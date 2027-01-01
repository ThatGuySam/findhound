use super::*;
use gpui::Focusable;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("email", cx, |window, cx| InputState::new(window, cx));
    let focus = state.focus_handle(cx);
    div()
        .child(
            part("Click it to focus the field", cx)
                .w(px(300.))
                .child(label("Your email address").focuses(&focus))
                .child(input("email").state(&state).placeholder("name@example.com")),
        )
        .child(part("Required", cx).child(label("Name").required(true)))
        .child(part("Invalid", cx).child(label("Card number").invalid(true)))
        .child(part("Disabled", cx).child(label("Not now").disabled(true)))
        .into_any_element()
}
