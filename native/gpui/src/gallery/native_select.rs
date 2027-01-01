use super::*;

pub struct Page(Option<&'static str>);

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page(Some("backend"))).into()
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let status = |id: &'static str| {
            let this = this.clone();
            native_select(id)
                .value(self.0)
                .placeholder("Select department")
                .group(
                    "Engineering",
                    [
                        ("frontend", "Frontend"),
                        ("backend", "Backend"),
                        ("devops", "DevOps"),
                    ],
                )
                .group(
                    "Sales",
                    [("rep", "Sales Rep"), ("manager", "Account Manager")],
                )
                .on_change(move |to: &&'static str, _, cx| {
                    let to = *to;
                    this.update(cx, |this, cx| {
                        this.0 = Some(to);
                        cx.notify()
                    })
                })
        };
        div()
            .child(part("Default and small", cx).child(row([
                status("demo").into_any_element(),
                status("small").size(SelectSize::Sm).into_any_element(),
            ])))
            .child(part("Disabled and invalid", cx).child(row([
                status("off").disabled(true).into_any_element(),
                status("bad").invalid(true).into_any_element(),
            ])))
    }
}
