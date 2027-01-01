use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

/// A slider that remembers its values.
fn own(id: &'static str, first: &[f32], window: &mut Window, cx: &mut App) -> (Slider, String) {
    let state = window.use_keyed_state((id, 9usize), cx, |_, _| first.to_vec());
    let now = state.read(cx).clone();
    let words: Vec<String> = now.iter().map(f32::to_string).collect();
    let slider = slider(id).name(id).values(now);
    let slider = slider.on_change(move |values, _, cx| {
        let values = values.to_vec();
        state.update(cx, |state, cx| {
            *state = values;
            cx.notify()
        })
    });
    (slider, words.join(", "))
}

fn draw(window: &mut Window, cx: &mut App) -> AnyElement {
    let one = own("One", &[75.], window, cx).0;
    let range = own("Range", &[25., 50.], window, cx).0.step(5.);
    let many = own("Many", &[10., 20., 70.], window, cx)
        .0
        .step(10.)
        .gap(10.);
    let (temperature, words) = own("Temperature", &[0.3, 0.7], window, cx);
    let t = cx.theme().clone();
    let value = div().text_color(t.color.muted_foreground).child(words);
    let head = div().flex().justify_between();
    let controlled = div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(head.child(label("Temperature")).child(value))
        .child(temperature.range(0., 1.).step(0.1));
    let tall = [("A", 50.), ("B", 25.)].map(|(id, value)| {
        let slider = own(id, &[value], window, cx).0.vertical();
        slider.into_any_element()
    });
    div()
        .w(px(320.))
        .child(part("One value", cx).child(one))
        .child(part("Range, in steps of 5", cx).child(range))
        .child(part("Several, at least 10 apart", cx).child(many))
        .child(part("Controlled", cx).child(controlled))
        .child(part("Disabled", cx).child(slider("Off").value(50.).disabled(true)))
        .child(part("Vertical", cx).child(row(tall).gap(px(24.)).h(px(176.))))
        .into_any_element()
}
