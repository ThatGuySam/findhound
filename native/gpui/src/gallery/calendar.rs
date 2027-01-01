use super::*;
use gpui::SharedString;
use jiff::ToSpan;

struct Calendars {
    picked: Vec<Picked>,
    month: Date,
}
pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    let now = today();
    let year = now.year();
    let range =
        |from: Date, days: i64| Picked::Range(Some((from, from.checked_add(days.days()).ok())));
    cx.new(|_| Calendars {
        picked: vec![
            Picked::One(Some(now)),
            range(date(year - 1, 1, 12), 30),
            Picked::Many(vec![date(year, 3, 3), date(year, 3, 4), date(year, 3, 18)]),
            Picked::One(None),
            Picked::One(Some(date(year, 2, 3))),
            Picked::One(Some(date(year, 2, 3))),
            range(date(year, 12, 8), 10),
            Picked::One(Some(date(year, 2, 12))),
            Picked::One(Some(date(year, 3, 10))),
        ],
        month: now,
    })
    .into()
}

impl Render for Calendars {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let year = today().year();
        let cal = |n: usize| {
            let change = cx.listener(move |this: &mut Self, picked: &Picked, _, cx| {
                this.picked[n] = picked.clone();
                cx.notify()
            });
            calendar(("calendar", n))
                .picked(self.picked[n].clone())
                .bordered()
                .on_change(move |picked, window, cx| change(picked, window, cx))
        };
        let booked = move |day: Date| (date(year, 2, 12)..=date(year, 2, 26)).contains(&day);
        let price = |day: Date| -> Option<SharedString> {
            let weekend = matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday);
            Some(if weekend { "$120" } else { "$100" }.into())
        };
        let to = cx.listener(|this, month: &Date, _, cx| {
            this.month = *month;
            cx.notify()
        });
        let presets = [
            ("Today", 0i64),
            ("Tomorrow", 1),
            ("In 3 days", 3),
            ("In a week", 7),
            ("In 2 weeks", 14),
        ]
        .map(|(name, days)| {
            button(name)
                .label(name)
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Sm)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let day = today().saturating_add(days.days());
                    this.picked[7] = Picked::One(Some(day));
                    this.month = day;
                    cx.notify()
                }))
                .into_any_element()
        });
        let pair =
            |a: gpui::Div, b: gpui::Div| div().flex().flex_wrap().gap(px(32.)).child(a).child(b);
        let one =
            |title, calendar: Calendar| part(title, cx).child(row([calendar.into_any_element()]));
        div()
            .child(pair(
                one("Single", cal(0)),
                one("Month and year menus", cal(3).caption(Caption::Dropdowns)),
            ))
            .child(one(
                "Range, two months, nothing after today",
                cal(1).months(2).max(today()),
            ))
            .child(pair(
                one("Several", cal(2)),
                one("Week numbers", cal(4).week_numbers()),
            ))
            .child(pair(
                one("Booked days", cal(5).disabled(booked).struck(booked)),
                one(
                    "ISO weeks, without the days around",
                    cal(8)
                        .first_day(Weekday::Monday)
                        .week_numbers()
                        .outside(false),
                ),
            ))
            .child(one(
                "Prices",
                cal(6)
                    .cell(px(48.))
                    .caption(Caption::Dropdowns)
                    .long_months()
                    .note(price),
            ))
            .child(
                part("Presets", cx)
                    .child(row([cal(7)
                        .month(self.month)
                        .on_month(move |month, window, cx| to(&month, window, cx))
                        .six_weeks()
                        .into_any_element()]))
                    .child(row(presets).w(px(280.)).gap(px(8.))),
            )
    }
}
