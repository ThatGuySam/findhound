use super::*;

pub struct Page {
    fruit: Option<&'static str>,
    theme: &'static str,
    zone: usize,
}

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page {
        fruit: None,
        theme: "system",
        zone: 20,
    })
    .into()
}

const FRUITS: [(&str, &str); 5] = [
    ("apple", "Apple"),
    ("banana", "Banana"),
    ("blueberry", "Blueberry"),
    ("grapes", "Grapes"),
    ("pineapple", "Pineapple"),
];
const ZONES: [&str; 6] = ["Lisbon", "London", "Madrid", "Nairobi", "New York", "Tokyo"];

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let fruit = |id: &'static str| {
            let this = this.clone();
            select(id)
                .value(self.fruit)
                .placeholder("Select a fruit")
                .width(px(192.))
                .on_change(move |to: &&'static str, _, cx| {
                    let to = *to;
                    this.update(cx, |this, cx| {
                        this.fruit = Some(to);
                        cx.notify()
                    })
                })
        };
        let theme = cx.entity();
        let zone = cx.entity();
        let themes = [
            select_option("light", "Light").icon(Icon::Sun),
            select_option("dark", "Dark").icon(Icon::Moon),
            select_option("system", "System").icon(Icon::Monitor),
        ];
        div()
            .child(part("One group, and under the button", cx).child(row([
                fruit("demo").group("Fruits", FRUITS).into_any_element(),
                fruit("below").below().options(FRUITS).into_any_element(),
            ])))
            .child(
                part("Groups, small with icons, and long", cx).child(row([
                    fruit("groups")
                        .group("Fruits", FRUITS)
                        .separator()
                        .option(select_option("none", "Out of stock").disabled(true))
                        .group(
                            "Vegetables",
                            [("carrot", "Carrot"), ("broccoli", "Broccoli")],
                        )
                        .into_any_element(),
                    select("theme")
                        .value(self.theme)
                        .size(SelectSize::Sm)
                        .options(themes)
                        .on_change(move |to: &&'static str, _, cx| {
                            let to = *to;
                            theme.update(cx, |this, cx| {
                                this.theme = to;
                                cx.notify()
                            })
                        })
                        .into_any_element(),
                    select("zone")
                        .value(self.zone)
                        .width(px(140.))
                        .options((0..40).map(|n| select_option(n, format!("{} {n}", ZONES[n % 6]))))
                        .on_change(move |to: &usize, _, cx| {
                            let to = *to;
                            zone.update(cx, |this, cx| {
                                this.zone = to;
                                cx.notify()
                            })
                        })
                        .into_any_element(),
                ])),
            )
            .child(
                part("Disabled and invalid", cx).child(row([
                    fruit("off")
                        .options(FRUITS)
                        .disabled(true)
                        .into_any_element(),
                    fruit("bad")
                        .options(FRUITS)
                        .invalid(true)
                        .into_any_element(),
                ])),
            )
    }
}
