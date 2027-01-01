use super::{message::face, *};

const ARABIC: DateWords = DateWords {
    months: [
        "يناير",
        "فبراير",
        "مارس",
        "أبريل",
        "مايو",
        "يونيو",
        "يوليو",
        "أغسطس",
        "سبتمبر",
        "أكتوبر",
        "نوفمبر",
        "ديسمبر",
    ],
    short_months: [
        "يناير",
        "فبراير",
        "مارس",
        "أبريل",
        "مايو",
        "يونيو",
        "يوليو",
        "أغسطس",
        "سبتمبر",
        "أكتوبر",
        "نوفمبر",
        "ديسمبر",
    ],
    weekdays: [
        "الأحد",
        "الاثنين",
        "الثلاثاء",
        "الأربعاء",
        "الخميس",
        "الجمعة",
        "السبت",
    ],
    short_weekdays: ["ح", "ن", "ث", "ر", "خ", "ج", "س"],
    digits: ['٠', '١', '٢', '٣', '٤', '٥', '٦', '٧', '٨', '٩'],
};

struct Sides {
    range: Picked,
    day: Picked,
    typed: Option<Date>,
}

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    let year = today().year();
    cx.new(|_| Sides {
        range: Picked::Range(Some((date(year, 3, 9), Some(date(year, 3, 18))))),
        day: Picked::One(Some(date(year, 3, 9))),
        typed: Some(date(year, 6, 1)),
    })
    .into()
}

impl Render for Sides {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chat = |rtl: bool, cx: &App| {
            let (ask, answer, note) = if rtl {
                ("هل وصلت الرسالة؟", "نعم، وصلت قبل قليل.", "اليوم")
            } else {
                ("Did the message arrive?", "Yes, a moment ago.", "Today")
            };
            let (sent, file) = if rtl {
                ("تم التسليم", "التقرير.pdf")
            } else {
                ("Delivered", "report.pdf")
            };
            div()
                .w(px(290.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(marker("day").variant(MarkerVariant::Separator).text(note))
                .child(
                    message(1)
                        .end()
                        .footer(sent)
                        .child(bubble("ask").end().text(ask)),
                )
                .child(
                    message(2)
                        .avatar(face(if rtl { "ل" } else { "R" }, cx))
                        .child(bubble("answer").variant(BubbleVariant::Muted).text(answer)),
                )
                .child(
                    attachment("file")
                        .icon(Icon::FileText)
                        .title(file)
                        .description("PDF · 2 MB")
                        .action(attachment_action("remove", Icon::X, "Remove")),
                )
        };
        let range = cx.listener(|this: &mut Self, picked: &Picked, _, cx| {
            this.range = picked.clone();
            cx.notify()
        });
        let day = cx.listener(|this: &mut Self, picked: &Picked, _, cx| {
            this.day = picked.clone();
            cx.notify()
        });
        let typed = cx.listener(|this: &mut Self, day: &Option<Date>, _, cx| {
            this.typed = *day;
            cx.notify()
        });

        div()
            .child(
                part("The same chat in both directions", cx).child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(32.))
                        .child(direction(LayoutDirection::Ltr).child(chat(false, cx)))
                        .child(direction(LayoutDirection::Rtl).child(chat(true, cx))),
                ),
            )
            .child(
                part("Dates", cx).child(
                    direction(LayoutDirection::Rtl)
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(16.))
                        .child(
                            div()
                                .flex()
                                .gap(px(16.))
                                .child(
                                    date_picker("day")
                                        .picked(self.day.clone())
                                        .words(ARABIC)
                                        .width(px(212.))
                                        .chevron()
                                        .placeholder("اختر تاريخًا")
                                        .on_change(move |p, window, cx| day(p, window, cx)),
                                )
                                .child(
                                    div().w(px(192.)).child(
                                        date_input("typed")
                                            .value(self.typed)
                                            .words(ARABIC)
                                            .on_change(move |d, window, cx| typed(&d, window, cx)),
                                    ),
                                ),
                        )
                        .child(
                            calendar("range")
                                .picked(self.range.clone())
                                .words(ARABIC)
                                .months(2)
                                .bordered()
                                .on_change(move |p, window, cx| range(p, window, cx)),
                        ),
                ),
            )
    }
}
