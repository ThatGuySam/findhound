use super::*;
use std::time::Duration;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page {
        expand: false,
        close: false,
    })
    .into()
}

struct Page {
    expand: bool,
    close: bool,
}

fn shows(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    run: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    button(id)
        .label(label)
        .variant(ButtonVariant::Outline)
        .on_click(move |_, window, cx| run(window, cx))
        .into_any_element()
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use ToastKind as K;
        const DATE: &str = "Sunday, December 03, 2023 at 9:00 AM";
        let kinds = [
            ("Default", K::Default, "Event has been created"),
            ("Success", K::Success, "Event has been created"),
            (
                "Info",
                K::Info,
                "Be at the area 10 minutes before the event time",
            ),
            (
                "Warning",
                K::Warning,
                "Event start time cannot be earlier than 8am",
            ),
            ("Error", K::Error, "Event has not been created"),
            ("Loading", K::Loading, "Creating the event"),
        ]
        .map(|(name, kind, words)| {
            shows(name, name, move |window, cx| {
                toast(words).kind(kind).show(window, cx);
            })
        });
        let promise = |id: &'static str, works: bool| {
            shows(id, id, move |window, cx| {
                let wait = cx.background_executor().timer(Duration::from_secs(2));
                let done = move |_| {
                    if works {
                        toast("Event has been created").kind(K::Success)
                    } else {
                        toast("Error").kind(K::Error)
                    }
                };
                toast("Loading...").promise(wait, done, window, cx);
            })
        };
        let more = [
            shows("Description", "Description", |window, cx| {
                toast("Event has been created")
                    .description(DATE)
                    .show(window, cx);
            }),
            shows("Action", "Action", |window, cx| {
                toast("Event has been created")
                    .description(DATE)
                    .action("Undo", |_, _| {})
                    .show(window, cx);
            }),
            shows("Cancel", "Action and cancel", |window, cx| {
                toast("Delete this event?")
                    .kind(K::Warning)
                    .cancel("Keep", |_, _| {})
                    .action("Delete", |_, _| {})
                    .show(window, cx);
            }),
            promise("Promise", true),
            promise("Failing promise", false),
            shows("Custom", "Custom", |window, cx| {
                toast("Custom")
                    .custom(|_, _, cx| {
                        let t = cx.theme();
                        div()
                            .p(px(16.))
                            .rounded(t.radius.lg)
                            .bg(t.color.primary)
                            .text_color(t.color.primary_foreground)
                            .child("Drawn by the caller")
                    })
                    .show(window, cx);
            }),
            shows("Forever", "Stays", |window, cx| {
                toast("Until you close it")
                    .duration(Duration::MAX)
                    .close_button(true)
                    .show(window, cx);
            }),
            shows("All", "Dismiss all", |window, cx| {
                dismiss_toast(None, window, cx)
            }),
        ];
        let names = [
            "Top Left",
            "Top Center",
            "Top Right",
            "Bottom Left",
            "Bottom Center",
            "Bottom Right",
        ];
        let places = ToastPosition::ALL.map(|at| {
            let name = names[at as usize];
            shows(name, name, move |window, cx| {
                toast("Event has been created")
                    .position(at)
                    .show(window, cx);
            })
        });
        let (expand, close) = (self.expand, self.close);
        let options = [
            button("expand")
                .label(if expand {
                    "Stack them"
                } else {
                    "Keep expanded"
                })
                .variant(ButtonVariant::Secondary)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.expand = !this.expand;
                    cx.notify()
                }))
                .into_any_element(),
            button("close-buttons")
                .label(if close {
                    "No close buttons"
                } else {
                    "Close buttons"
                })
                .variant(ButtonVariant::Secondary)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.close = !this.close;
                    cx.notify()
                }))
                .into_any_element(),
        ];
        div()
            .child(part("Types", cx).child(row(kinds)))
            .child(part("More", cx).child(row(more)))
            .child(part("Positions", cx).child(row(places)))
            .child(part("Options", cx).child(row(options)))
            .child(toaster("toaster").expand(expand).close_button(close))
    }
}
