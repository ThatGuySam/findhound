use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("form", cx, |_, _| {
        FormState::new()
            .field("username", "")
            .rule(at_least(2, "Username must be at least 2 characters."))
            .field("bio", "")
            .rule(at_least(10, "Bio must be at least 10 characters."))
            .field("kind", "")
            .rule(required("You need to select a notification type."))
            .field("terms", false)
            .rule(required("Please accept the terms."))
    });
    let sent = window.use_keyed_state("sent", cx, |_, _| String::new());
    let words = sent.read(cx).clone();
    let (send, reset) = (state.clone(), state.clone());
    let buttons = row([
        button("send")
            .label("Submit")
            .on_click(move |_, window, cx| submit_form(&send, window, cx))
            .into_any_element(),
        button("reset")
            .label("Reset")
            .variant(ButtonVariant::Outline)
            .disabled(!state.read(cx).is_dirty())
            .on_click(move |_, window, cx| reset_form(&reset, window, cx))
            .into_any_element(),
    ]);
    let all = form("demo", &state)
        .on_submit(move |form, _, cx| {
            let text = format!("Hello {}", form.read(cx).value("username").text());
            sent.update(cx, |sent, cx| {
                *sent = text;
                cx.notify()
            })
        })
        .child(
            form_field(&state, "username")
                .label("Username")
                .description("This is your public display name.")
                .input(input("username-input").placeholder("shadcn")),
        )
        .child(
            form_field(&state, "bio")
                .label("Bio")
                .textarea(textarea("bio-input").placeholder("Tell us a little bit about yourself")),
        )
        .child(
            form_field(&state, "kind")
                .label("Notify me about...")
                .control(|c| {
                    let items = [
                        "All new messages",
                        "Direct messages and mentions",
                        "Nothing",
                    ];
                    let group = radio_group("kinds")
                        .value(c.value.text())
                        .invalid(c.invalid)
                        .focus(&c.focus);
                    let group = items.into_iter().fold(group, |g, i| g.item(radio_item(i)));
                    group
                        .on_change(move |kind, window, cx| (c.set)(kind.clone().into(), window, cx))
                }),
        )
        .child(
            form_field(&state, "terms")
                .horizontal()
                .label("Accept terms and conditions")
                .description("You agree to our terms of service.")
                .control(|c| {
                    checkbox("terms-box")
                        .checked(c.value.flag())
                        .invalid(c.invalid)
                        .focus(&c.focus)
                        .on_change(move |on, window, cx| (c.set)(on.into(), window, cx))
                }),
        )
        .child(buttons)
        .child(words);
    div().w(px(384.)).child(all).into_any_element()
}
