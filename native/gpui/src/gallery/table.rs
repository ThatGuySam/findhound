use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page { picked: 1 }).into()
}

struct Page {
    picked: usize,
}
const INVOICES: [[&str; 4]; 5] = [
    ["INV001", "Paid", "Credit Card", "$250.00"],
    ["INV002", "Pending", "PayPal", "$150.00"],
    ["INV003", "Unpaid", "Bank Transfer", "$350.00"],
    ["INV004", "Paid", "Credit Card", "$450.00"],
    ["INV005", "Paid", "PayPal", "$550.00"],
];

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = [
            column("Invoice").width(px(100.)).strong(),
            column("Status"),
            column("Method"),
            column("Amount").right(),
        ];
        let line = |i: usize| {
            let cells = INVOICES[i].into_iter();
            cells.fold(table_row(("invoice", i)), TableRow::cell)
        };
        let total = table_row("total").span(3, "Total").cell("$1,750.00");
        let products = ["Wireless Mouse", "Mechanical Keyboard", "USB-C Hub"];
        let actions = table(
            "actions",
            [
                column("Product").share(2.).strong(),
                column("Price"),
                column("Actions").right(),
            ],
        )
        .rows(products.iter().enumerate().map(|(i, name)| {
            let more = button(("more", i))
                .icon(Icon::Ellipsis)
                .name("More")
                .size(ButtonSize::IconSm)
                .variant(ButtonVariant::Ghost);
            table_row(*name).cell(*name).cell("$29.99").cell(more)
        }));
        div()
            .child(
                part("Header, footer and caption", cx).child(
                    table("invoices", columns.clone())
                        .rows((0..5).map(line))
                        .footer(total)
                        .caption("A list of your recent invoices."),
                ),
            )
            .child(
                part("Rows to select", cx).child(table("select", columns).rows((0..4).map(|i| {
                    line(i).selected(i == self.picked).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.picked = i;
                            cx.notify()
                        },
                    ))
                }))),
            )
            .child(part("Buttons", cx).child(actions))
    }
}
