use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(window: &mut Window, cx: &mut App) -> AnyElement {
    let typed = window.use_keyed_state("typed", cx, |_, _| (String::new(), false));
    let (text, done) = typed.read(cx).clone();
    let words = match (&text[..], done) {
        ("", _) => "Enter your one-time password.".into(),
        (text, false) => format!("You entered: {text}"),
        (text, true) => format!("Complete: {text}"),
    };
    let complete = typed.clone();
    let controlled = input_otp("controlled")
        .name("One-time password")
        .digits()
        .on_change(move |text, _, cx| {
            let text = text.to_string();
            typed.update(cx, |typed, cx| {
                *typed = (text, false);
                cx.notify()
            })
        })
        .on_complete(move |_, _, cx| {
            complete.update(cx, |typed, cx| {
                typed.1 = true;
                cx.notify()
            })
        });
    let invalid = input_otp("bad").groups([2, 2, 2]).value("000000");
    let letters = input_otp("letters").groups([3, 3]).value("7F");
    let gray = cx.theme().color.muted_foreground;
    div()
        .child(
            part("Digits only", cx)
                .child(controlled)
                .child(div().text_color(gray).child(words)),
        )
        .child(
            part("Letters and digits, in groups", cx)
                .child(letters.chars(|c| c.is_ascii_alphanumeric())),
        )
        .child(part("Four", cx).child(input_otp("four").groups([4]).digits()))
        .child(part("Invalid", cx).child(invalid.invalid(true)))
        .child(
            part("Disabled", cx)
                .child(input_otp("off").groups([3, 3]).value("1234").disabled(true)),
        )
        .child(part("Large", cx).child(input_otp("large").groups([3, 3]).value("12").large()))
        .into_any_element()
}
