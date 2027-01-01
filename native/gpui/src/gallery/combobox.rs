use super::*;

pub struct Page {
    one: Option<&'static str>,
    many: Vec<&'static str>,
    country: Option<&'static str>,
}

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page {
        one: None,
        many: vec!["Next.js"],
        country: None,
    })
    .into()
}

const FRAMEWORKS: [&str; 5] = ["Next.js", "SvelteKit", "Nuxt.js", "Remix", "Astro"];
const ZONES: [(&str, [&str; 4]); 3] = [
    (
        "Americas",
        [
            "(GMT-5) New York",
            "(GMT-8) Los Angeles",
            "(GMT-6) Chicago",
            "(GMT-3) São Paulo",
        ],
    ),
    (
        "Europe",
        [
            "(GMT+0) London",
            "(GMT+1) Paris",
            "(GMT+1) Berlin",
            "(GMT+1) Madrid",
        ],
    ),
    (
        "Asia/Pacific",
        [
            "(GMT+9) Tokyo",
            "(GMT+8) Shanghai",
            "(GMT+4) Dubai",
            "(GMT+11) Sydney",
        ],
    ),
];
const COUNTRIES: [(&str, &str, &str); 6] = [
    ("ar", "Argentina", "South America"),
    ("au", "Australia", "Oceania"),
    ("br", "Brazil", "South America"),
    ("ca", "Canada", "North America"),
    ("de", "Germany", "Europe"),
    ("jp", "Japan", "Asia"),
];

fn frameworks() -> impl Iterator<Item = ComboboxItem<&'static str>> {
    FRAMEWORKS.into_iter().map(|name| combobox_item(name, name))
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let one = |id: &'static str| {
            let this = this.clone();
            combobox(id)
                .value(self.one)
                .width(px(200.))
                .placeholder("Select a framework")
                .on_change(move |to, _, cx| {
                    let to = to.copied();
                    this.update(cx, |page, cx| {
                        page.one = to;
                        cx.notify()
                    })
                })
        };
        let country = |id: &'static str| {
            let this = this.clone();
            combobox(id)
                .value(self.country)
                .width(px(240.))
                .on_change(move |to, _, cx| {
                    let to = to.copied();
                    this.update(cx, |page, cx| {
                        page.country = to;
                        cx.notify()
                    })
                })
        };
        let many = cx.entity();
        let many = combobox("many")
            .many(self.many.clone(), move |to, _, cx| {
                let to = to.to_vec();
                many.update(cx, |page, cx| {
                    page.many = to;
                    cx.notify()
                })
            })
            .auto_highlight()
            .placeholder("Add frameworks")
            .width(px(320.))
            .items(frameworks());
        let mut zones = combobox::<&str>("zones")
            .width(px(240.))
            .placeholder("Select a timezone")
            .empty("No timezones found.")
            .start(addon().icon(Icon::Globe));
        for (ix, (name, items)) in ZONES.into_iter().enumerate() {
            if ix > 0 {
                zones = zones.separator();
            }
            zones = zones.group(name, items.map(|zone| combobox_item(zone, zone)));
        }
        let quiet = cx.theme().color.muted_foreground;
        let custom = COUNTRIES.map(|(code, name, place)| {
            combobox_item(code, name).content(move |on, _, cx| {
                let t = cx.theme();
                let quiet = if on && t.swift() {
                    t.color.menu_foreground
                } else {
                    quiet
                };
                let more = format!("{place} ({code})");
                div().child(div().font_weight(MEDIUM).child(name)).child(
                    div()
                        .text_size(t.text.xs.size)
                        .text_color(quiet)
                        .child(more),
                )
            })
        });
        let plain = COUNTRIES.map(|(code, name, _)| combobox_item(code, name));
        div()
            .child(
                part("One value, and with a clear button", cx).child(row([
                    one("demo").items(frameworks()).into_any_element(),
                    one("clear")
                        .clearable()
                        .auto_highlight()
                        .items(frameworks())
                        .into_any_element(),
                ])),
            )
            .child(part("Many values", cx).child(row([many.into_any_element()])))
            .child(
                part("Groups with an icon, and a button that opens the field", cx).child(row([
                    zones.into_any_element(),
                    country("button")
                        .button()
                        .placeholder("Select country")
                        .items(plain)
                        .into_any_element(),
                ])),
            )
            .child(
                part("Custom items, disabled and invalid", cx).child(row([
                    country("custom")
                        .placeholder("Search countries...")
                        .items(custom)
                        .into_any_element(),
                    one("off")
                        .disabled(true)
                        .items(frameworks())
                        .into_any_element(),
                    one("wrong")
                        .invalid(true)
                        .items(frameworks())
                        .into_any_element(),
                ])),
            )
    }
}
