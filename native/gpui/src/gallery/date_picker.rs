use super::*;
use jiff::ToSpan;

struct Dates {
    picked: Vec<Picked>,
    typed: Vec<Option<Date>>,
    time: Time,
}

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    let now = today();
    let year = now.year();
    cx.new(|_| Dates {
        picked: vec![
            Picked::One(None),
            Picked::One(Some(now)),
            Picked::Range(Some((date(year, 1, 20), Some(date(year, 2, 9))))),
            Picked::One(None),
            Picked::Range(Some((now - 6.days(), Some(now)))),
            Picked::One(None),
            Picked::One(Some(now)),
            Picked::One(None),
            Picked::One(Some(now)),
        ],
        typed: vec![Some(date(year, 6, 1)), Some(now + 2.days()), None],
        time: Time::constant(10, 30, 0, 0),
    })
    .into()
}

impl Render for Dates {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let now = today();
        let pick = |n: usize| {
            let change = cx.listener(move |this: &mut Self, picked: &Picked, _, cx| {
                this.picked[n] = picked.clone();
                cx.notify()
            });
            date_picker(("date", n))
                .picked(self.picked[n].clone())
                .on_change(move |picked, window, cx| change(picked, window, cx))
        };
        let typed = |n: usize| {
            let change = cx.listener(move |this: &mut Self, day: &Option<Date>, _, cx| {
                this.typed[n] = *day;
                cx.notify()
            });
            date_input(("typed", n))
                .value(self.typed[n])
                .on_change(move |day, window, cx| change(&day, window, cx))
        };
        let clock = |id: &'static str| {
            let change = cx.listener(|this: &mut Self, time: &Time, _, cx| {
                this.time = *time;
                cx.notify()
            });
            time_input(id)
                .time(self.time)
                .on_change(move |time, window, cx| change(&time, window, cx))
        };
        let line = |list: Vec<AnyElement>| {
            let line = div().flex().flex_wrap().items_start().gap(px(16.));
            line.children(list)
        };
        let wide = |width: f32, field: Field| div().w(px(width)).child(field).into_any_element();
        let soon = |days: i64| Picked::One(Some(now + days.days()));
        let past = |days: i64| Picked::Range(Some((now - days.days(), Some(now))));
        let when = self.typed[1].map(|day| DateStyle::Padded.write(day, &ENGLISH));
        let when = match when {
            Some(day) => format!("Your post will be published on {day}."),
            None => "Your post has no date yet.".into(),
        };
        div()
            .child(part("One day", cx).child(line(vec![
                pick(0).chevron().width(px(212.)).into_any_element(),
                pick(1).into_any_element(),
                pick(3).disabled(true).into_any_element(),
            ])))
            .child(part("Range", cx).child(line(vec![pick(2).into_any_element()])))
            .child(part("With presets", cx).child(line(vec![
                    pick(5)
                        .width(px(212.))
                        .preset("Today", soon(0))
                        .preset("Tomorrow", soon(1))
                        .preset("In 3 days", soon(3))
                        .preset("In a week", soon(7))
                        .preset("In 2 weeks", soon(14))
                        .into_any_element(),
                    pick(4)
                        .preset("Last 7 days", past(6))
                        .preset("Last 30 days", past(29))
                        .preset("Last 90 days", past(89))
                        .calendar(move |calendar| calendar.max(now))
                        .into_any_element(),
                ])))
            .child(part("With a time", cx).child(line(vec![
                    wide(
                        170.,
                        field("day").label(label("Date")).child(
                            pick(6)
                                .chevron()
                                .style(DateStyle::Short)
                                .name("Date")
                                .calendar(|calendar| calendar.caption(Caption::Dropdowns)),
                        ),
                    ),
                    wide(
                        128.,
                        field("time")
                            .label(label("Time"))
                            .child(clock("clock").seconds()),
                    ),
                    wide(
                        128.,
                        field("twelve")
                            .label(label("With AM and PM"))
                            .child(clock("clock-12").twelve_hours()),
                    ),
                    wide(
                        100.,
                        field("off")
                            .label(label("Disabled"))
                            .child(clock("clock-off").disabled(true)),
                    ),
                ])))
            .child(part("Date of birth", cx).child(line(vec![wide(
                    176.,
                    field("birth").label(label("Date of birth")).child(
                        pick(7)
                            .name("Date of birth")
                            .placeholder("Select date")
                            .chevron()
                            .calendar(move |calendar| {
                                calendar
                                    .caption(Caption::Dropdowns)
                                    .min(date(1900, 1, 1))
                                    .max(now)
                            }),
                    ),
                )])))
            .child(part("Typed", cx).child(line(vec![
                    wide(
                        192.,
                        field("subscription")
                            .label(label("Subscription date"))
                            .child(typed(0).name("Subscription date")),
                    ),
                    wide(
                        260.,
                        field("schedule")
                            .label(label("Schedule date"))
                            .child(
                                typed(1)
                                    .spoken()
                                    .text("In 2 days")
                                    .placeholder("Tomorrow or next week")
                                    .name("Schedule date")
                                    .calendar(|calendar| calendar.caption(Caption::Dropdowns)),
                            )
                            .child(
                                div()
                                    .text_color(t.color.muted_foreground)
                                    .child(when),
                            ),
                    ),
                ])))
    }
}
