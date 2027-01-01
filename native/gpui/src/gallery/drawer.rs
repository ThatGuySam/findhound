use super::sheet::{EDGES, buttons, text};
use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page { goal: 350 }).into()
}

struct Page {
    goal: i32,
}
impl Page {
    fn goal(&self, view: gpui::Entity<Self>) -> Drawer {
        let goal = self.goal;
        drawer("goal")
            .column(px(384.))
            .trigger(opener("goal", "Open Drawer"))
            .title("Move Goal")
            .description("Set your daily activity goal.")
            .content(move |_, _, cx| {
                let t = cx.theme().clone();
                let step = |name: &'static str, icon: Icon, by: i32| {
                    let view = view.clone();
                    button(name)
                        .icon(icon)
                        .name(name)
                        .size(ButtonSize::IconSm)
                        .variant(ButtonVariant::Outline)
                        .disabled(!(200..=400).contains(&(goal + by)))
                        .on_click(move |_, _, cx| {
                            view.update(cx, |this, cx| {
                                this.goal += by;
                                cx.notify()
                            })
                        })
                };
                let number = div()
                    .flex_1()
                    .text_center()
                    .child(
                        div()
                            .text_size(px(72.))
                            .line_height(px(72.))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(goal.to_string()),
                    )
                    .child(
                        div()
                            .text_size(px(11.2))
                            .text_color(t.color.muted_foreground)
                            .child("CALORIES/DAY"),
                    );
                let data = [
                    400, 300, 200, 300, 200, 278, 189, 239, 300, 200, 278, 189, 349,
                ];
                let bars = data.map(|n| {
                    div()
                        .flex_1()
                        .h(px(n as f32 * 0.3))
                        .bg(t.color.chart[0])
                });
                div()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .pt(px(16.))
                            .child(step("Decrease", Icon::Minus, -10))
                            .child(number)
                            .child(step("Increase", Icon::Plus, 10)),
                    )
                    .child(
                        div()
                            .mt(px(12.))
                            .h(px(120.))
                            .flex()
                            .items_end()
                            .gap(px(3.))
                            .children(bars),
                    )
            })
            .footer(|door, _, _| buttons(door, "Submit"))
    }
}

fn opener(id: &'static str, label: &'static str) -> impl FnOnce(Door) -> Button {
    move |door| {
        button((id, 0usize))
            .label(label)
            .variant(ButtonVariant::Outline)
            .on_click(door.opens())
    }
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let half = window.viewport_size().height / 2.;
        let sides = EDGES.map(|(name, edge)| {
            drawer(name)
                .side(edge)
                .max_height(half)
                .trigger(opener(name, name))
                .title("Move Goal")
                .description("Set your daily activity goal.")
                .content(|_, _, cx| text(cx))
                .footer(|door, _, _| buttons(door, "Submit"))
                .into_any_element()
        });
        let held = drawer("held")
            .handle_only(true)
            .dismissible(false)
            .trigger(opener("held", "Only its buttons close it"))
            .title("Not dismissible")
            .description("Pull it by its grip and it comes back.")
            .footer(|door, _, _| buttons(door, "Done"));
        let goal = self.goal(cx.entity());
        div()
            .child(part("Drawer", cx).child(row([goal.into_any_element(), held.into_any_element()])))
            .child(part("Sides", cx).child(row(sides)))
    }
}
