use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page { value: 50. }).into()
}

struct Page {
    value: f32,
}
impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let boxed = |title| part(title, cx).max_w(px(384.)).gap(px(12.));
        let step = |name: &'static str, by: f32| {
            button(name)
                .label(name)
                .size(ButtonSize::Sm)
                .variant(ButtonVariant::Outline)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.value = (this.value + by).clamp(0., 100.);
                    cx.notify()
                }))
                .into_any_element()
        };
        let label = div()
            .flex()
            .justify_between()
            .font_weight(t.pick(gpui::FontWeight::NORMAL, MEDIUM))
            .child("Upload progress")
            .child("66%");
        div()
            .child(
                boxed("Values").children(
                    [0., 2., 33., 66., 98., 100.]
                        .map(|value| progress(("value", value as usize), value)),
                ),
            )
            .child(
                boxed("Change it")
                    .child(progress("changing", self.value))
                    .child(row([step("Less", -25.), step("More", 25.)])),
            )
            .child(
                boxed("With a label")
                    .child(label)
                    .child(progress("upload", 66.)),
            )
            .child(boxed("Not known how long").child(progress("unknown", None)))
            .child(
                boxed("Color and height")
                    .child(progress("green", 40.).color(t.color.green).h(px(12.))),
            )
    }
}
