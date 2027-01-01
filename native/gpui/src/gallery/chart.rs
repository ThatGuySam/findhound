use super::*;
use ChartKind::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page { late: false }).into()
}

struct Page {
    late: bool,
}

const MONTHS: [&str; 6] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"];
const BROWSERS: [&str; 5] = ["Chrome", "Safari", "Firefox", "Edge", "Other"];
const VISITORS: [f32; 5] = [275., 200., 287., 173., 190.];

fn desktop() -> Series {
    series("Desktop", [186., 305., 237., 73., 209., 214.])
}
fn mobile() -> Series {
    series("Mobile", [80., 200., 120., 190., 130., 140.])
}
fn months(id: &'static str, kind: ChartKind) -> Chart {
    chart(id, kind, MONTHS)
}
fn browsers(id: &'static str, kind: ChartKind) -> Chart {
    chart(id, kind, BROWSERS).series(series("Visitors", VISITORS))
}

/// Each chart in a card, as on the shadcn site.
fn boxed(title: &'static str, chart: Chart) -> AnyElement {
    let round = div().w(px(210.)).mx_auto().child(chart);
    card()
        .small()
        .w(px(270.))
        .header(card_header().title(title))
        .content(round)
        .into_any_element()
}
fn wide(title: &'static str, chart: Chart) -> AnyElement {
    card()
        .small()
        .w(px(360.))
        .header(card_header().title(title))
        .content(chart)
        .into_any_element()
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use LegendPlace::{Bottom, Top};
        let both = |chart: Chart| chart.series(desktop()).series(mobile());
        let gains = [186., 205., -207., 173., -209., 214.];
        let later = [190., 320., 460., 610., 350., 540.];
        let moving = if self.late {
            series("Desktop", later)
        } else {
            desktop()
        };
        let swap = button("swap")
            .label("Other values")
            .size(ButtonSize::Sm)
            .variant(ButtonVariant::Outline)
            .on_click(cx.listener(|this, _, _, cx| {
                this.late = !this.late;
                cx.notify()
            }));
        let trend = |id, curve| {
            let indicator = Indicator::Line;
            months(id, Line)
                .curve(curve)
                .indicator(indicator)
                .series(desktop())
        };
        let total = "1,125";
        div()
            .child(
                part("Area", cx).child(row([
                    wide(
                        "Gradient, stacked, legend",
                        both(months("area", Area))
                            .stacked()
                            .gradient()
                            .legend(Bottom),
                    ),
                    wide(
                        "Shares of the whole, with a scale",
                        both(months("expand", Area))
                            .expand()
                            .scale()
                            .indicator(Indicator::Line),
                    ),
                ])),
            )
            .child(
                part("Bar", cx).child(row([
                    wide(
                        "Side by side, dashed mark",
                        both(months("bar", Bar))
                            .indicator(Indicator::Dashed)
                            .scale(),
                    ),
                    wide(
                        "Stacked",
                        both(months("stacked", Bar)).stacked().legend(Top),
                    ),
                    wide(
                        "Horizontal, with values",
                        months("across", Bar)
                            .horizontal()
                            .values()
                            .grid(false)
                            .series(desktop()),
                    ),
                    wide(
                        "Below zero",
                        months("below", Bar)
                            .values()
                            .names(false)
                            .indicator(Indicator::Dashed)
                            .series(series("Visitors", gains)),
                    ),
                ])),
            )
            .child(part("Line", cx).child(row([
                wide(
                    "Dots and values",
                    trend("line", Curve::Natural).dots().values(),
                ),
                wide(
                    "Two lines",
                    both(months("lines", Line)).curve(Curve::Monotone),
                ),
                wide("Steps", trend("steps", Curve::Step)),
                wide(
                    "New values",
                    months("moving", Line).curve(Curve::Linear).series(moving),
                ),
            ])))
            .child(div().flex().mt(px(-12.)).mb(px(32.)).child(swap))
            .child(
                part("Pie", cx).child(row([
                    boxed(
                        "Values and legend",
                        browsers("pie", Pie).values().legend(Bottom),
                    ),
                    boxed(
                        "Donut with text",
                        browsers("donut", Pie)
                            .inner(0.66)
                            .gap(3.)
                            .lift()
                            .center(total, "Visitors"),
                    ),
                ])),
            )
            .child(
                part("Radar", cx).child(row([
                    boxed("Two series", both(months("radar", Radar)).legend(Bottom)),
                    boxed(
                        "Round grid and dots",
                        months("circles", Radar)
                            .round_grid()
                            .dots()
                            .series(desktop()),
                    ),
                ])),
            )
            .child(
                part("Radial", cx).child(row([
                    boxed("Rings", browsers("rings", Radial).legend(Bottom)),
                    boxed(
                        "Text",
                        chart("one", Radial, ["Safari"])
                            .series(series("Visitors", [1260.]))
                            .max(1800.)
                            .center("1,260", "Visitors"),
                    ),
                    boxed(
                        "Half and stacked",
                        chart("half", Radial, ["January"])
                            .series(series("Mobile", [570.]))
                            .series(series("Desktop", [1260.]))
                            .stacked()
                            .arc(180., 0.)
                            .tooltip_label(true)
                            .center("1,830", "Visitors"),
                    ),
                ])),
            )
    }
}
