use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

/// A checkbox that remembers what it is.
fn own(id: &'static str, on: bool, window: &mut Window, cx: &mut App) -> Checkbox {
    let state = window.use_keyed_state((id, 9usize), cx, |_, _| on);
    checkbox(id)
        .checked(*state.read(cx))
        .on_change(move |on, _, cx| {
            state.update(cx, |state, cx| {
                *state = on;
                cx.notify()
            })
        })
}

fn draw(window: &mut Window, cx: &mut App) -> AnyElement {
    let terms = "Accept terms and conditions";
    let states = row([
        own("off", false, window, cx).into_any_element(),
        own("on", true, window, cx).into_any_element(),
        checkbox("mixed").indeterminate(true).into_any_element(),
        checkbox("bad").invalid(true).into_any_element(),
        checkbox("bad-on")
            .invalid(true)
            .checked(true)
            .into_any_element(),
        checkbox("no").disabled(true).into_any_element(),
        checkbox("no-on")
            .disabled(true)
            .checked(true)
            .into_any_element(),
    ]);
    let basic = window.use_keyed_state("basic", cx, |_, _| false);
    let on = *basic.read(cx);
    let flip = basic.clone();
    let basic = field("basic")
        .horizontal()
        .child(
            checkbox("box")
                .name(terms)
                .checked(on)
                .on_change(move |on, _, cx| {
                    basic.update(cx, |state, cx| {
                        *state = on;
                        cx.notify()
                    })
                }),
        )
        .label(label(terms).on_press(move |_, cx| {
            flip.update(cx, |state, cx| {
                *state = !on;
                cx.notify()
            })
        }));
    let described = field("described")
        .horizontal()
        .child(own("described-box", true, window, cx))
        .content(
            field_content()
                .label(label(terms).id("2"))
                .description("By clicking this checkbox, you agree to the terms."),
        );
    let off = field("disabled")
        .horizontal()
        .disabled(true)
        .child(checkbox("disabled-box").disabled(true))
        .label(label("Enable notifications"));
    let bad = field("invalid")
        .horizontal()
        .invalid(true)
        .child(checkbox("invalid-box").invalid(true))
        .label(label(terms).id("3"));
    let names = ["Recents", "Home", "Applications"];
    let picked = window.use_keyed_state("picked", cx, |_, _| [true, false, true]);
    let now = *picked.read(cx);
    let count = now.iter().filter(|on| **on).count();
    let everyone = picked.clone();
    let all = field("all")
        .horizontal()
        .child(
            checkbox("all-box")
                .name("All")
                .checked(count == 3)
                .indeterminate(count > 0 && count < 3)
                .on_change(move |on, _, cx| {
                    everyone.update(cx, |state, cx| {
                        *state = [on; 3];
                        cx.notify()
                    })
                }),
        )
        .label(label("All"));
    let each = names.into_iter().enumerate().map(|(i, name)| {
        let picked = picked.clone();
        let one = checkbox(("each", i)).name(name).checked(now[i]);
        field(("row", i))
            .horizontal()
            .child(one.on_change(move |on, _, cx| {
                picked.update(cx, |state, cx| {
                    state[i] = on;
                    cx.notify()
                })
            }))
            .label(label(name))
    });
    let set = field_set("Show these items on the desktop")
        .small()
        .tight()
        .description("Select the items you want to show.")
        .child(all)
        .children(each);
    div()
        .child(part("States", cx).child(states))
        .child(part("With a label", cx).child(basic))
        .child(part("With a description", cx).child(described))
        .child(part("Disabled", cx).child(off))
        .child(part("Invalid", cx).child(bad))
        .child(part("Group", cx).child(set))
        .into_any_element()
}
