use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page { at: 2 }).into()
}

struct Page {
    at: usize,
}
impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let go = |bar: Pagination| {
            let this = cx.entity();
            bar.on_change(move |page, _, cx| {
                this.update(cx, |this, cx| {
                    this.at = page;
                    cx.notify()
                })
            })
        };
        div()
            .child(part("Few pages", cx).child(go(pagination("few", self.at.min(3), 3))))
            .child(part("Many pages", cx).child(go(pagination("many", self.at, 20))))
            .child(
                part("Only numbers", cx).child(go(pagination("plain", self.at, 5).without_ends())),
            )
            .child(
                part("Only arrows", cx).child(row([
                    go(pagination("ends", self.at, 20).without_numbers()).into_any_element(),
                    go(pagination("icons", self.at, 20)
                        .without_numbers()
                        .icons_only())
                    .into_any_element(),
                ])),
            )
    }
}
