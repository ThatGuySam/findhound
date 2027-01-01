use super::*;

struct Bubbles {
    open: bool,
    said: &'static str,
}
pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Bubbles {
        open: false,
        said: "Nothing chosen",
    })
    .into()
}

const LONG: &str = "The accessibility review found two focus states that were visually too subtle \
in dark mode.\n\nI checked the dialog, menu, and drawer paths because each one renders focusable \
controls inside a layered surface.\n\nThe dialog and drawer are fine. The menu needs the hover \
and focus tokens split so keyboard focus stays visible when the pointer is not involved.";

impl Render for Bubbles {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use BubbleVariant as V;
        let t = cx.theme().clone();
        let on = |r: Reactions| r.behind(t.color.background);
        let column = |gap: f32| div().flex().flex_col().w(px(384.)).gap(px(gap));
        let muted = |id: &'static str, text: &'static str| bubble(id).variant(V::Muted).text(text);
        let offer = |id: &'static str| {
            bubble(id)
                .variant(V::Tinted)
                .end()
                .text(id)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.said = id;
                    cx.notify()
                }))
        };
        let open = self.open;
        let shown = if open {
            LONG.to_string()
        } else {
            format!("{}…", &LONG[..180])
        };
        let more = button("more")
            .label(if open { "Show less" } else { "Show more" })
            .trailing(if open {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            })
            .variant(ButtonVariant::Link)
            .size(ButtonSize::Xs)
            .on_click(cx.listener(|this, _, _, cx| {
                this.open = !this.open;
                cx.notify()
            }));
        let long = bubble("long").variant(V::Muted).end();
        let left = div()
            .child(
                part("Variants", cx).child(
                    column(32.)
                        .child(bubble("default").text("This is the default primary bubble."))
                        .child(
                            bubble("secondary")
                                .variant(V::Secondary)
                                .end()
                                .text("This is the secondary variant."),
                        )
                        .child(
                            muted(
                                "muted",
                                "This one is muted. It uses a lower emphasis color for the chat \
                                 bubble.",
                            )
                            .reactions(on(reactions()).name("Reaction: thumbs up").child("👍")),
                        )
                        .child(bubble("tinted").variant(V::Tinted).end().text(
                            "This one is tinted. The tint is a softer color derived from the \
                             primary color.",
                        ))
                        .child(
                            bubble("outline")
                                .variant(V::Outline)
                                .text("We can also use an outlined variant."),
                        )
                        .child(
                            bubble("destructive")
                                .variant(V::Destructive)
                                .end()
                                .text("Or a destructive variant with a reaction.")
                                .reactions(on(reactions()).name("Reaction: fire").child("🔥")),
                        )
                        .child(bubble("ghost").variant(V::Ghost).text(
                            "Ghost bubbles work for assistant text and other content that \
                             should not be framed. They take the full width.",
                        )),
                ),
            )
            .child(
                part("Long text", cx)
                    .child(column(20.).child(long.child(shown).child(div().flex().child(more)))),
            );
        let right = div()
            .child(
                part("Reactions", cx).child(
                    column(44.)
                        .child(
                            muted("r1", "I don't need tests, I know my code works.")
                                .end()
                                .reactions(on(reactions()).start().child("👍").child("😮")),
                        )
                        .child(
                            muted(
                                "r2",
                                "Bold. Fine I'll add some tests. I'll let you know when they're \
                                 done.",
                            )
                            .reactions(on(reactions()).child("👀").child("🚀").child("+2")),
                        )
                        .child(
                            bubble("r3")
                                .end()
                                .text(
                                    "Tests passed on the first try. All 142 of them. Looking good!",
                                )
                                .reactions(on(reactions()).top().start().child("🎉").child("👏")),
                        )
                        .child(
                            bubble("r4")
                                .variant(V::Destructive)
                                .text("Are you sure I can run this command?")
                                .reactions(
                                    on(reactions()).bare().child(
                                        button("yes")
                                            .label("Yes, run it")
                                            .variant(ButtonVariant::Ghost)
                                            .size(ButtonSize::Xs),
                                    ),
                                ),
                        ),
                ),
            )
            .child(
                part("Group", cx).child(
                    column(24.)
                        .child(muted("g1", "Can you tell me what's the issue?"))
                        .child(
                            bubble_group()
                                .child(bubble("g2").end().text("You tell me!"))
                                .child(
                                    bubble("g3")
                                        .end()
                                        .text("It worked yesterday. You broke it!"),
                                )
                                .child(
                                    bubble("g4")
                                        .end()
                                        .text("Find the bug and fix it.")
                                        .reactions(on(reactions()).start().child("👀")),
                                ),
                        ),
                ),
            )
            .child(
                part("Buttons", cx)
                    .child(
                        column(20.)
                            .child(muted("b1", "How can I help you today?"))
                            .child(
                                bubble_group()
                                    .child(offer("I forgot my password"))
                                    .child(offer("I need help with my subscription"))
                                    .child(offer("Something else. Talk to a human.")),
                            ),
                    )
                    .child(div().text_color(t.color.muted_foreground).child(self.said)),
            );
        div()
            .flex()
            .flex_wrap()
            .gap(px(48.))
            .child(left)
            .child(right)
    }
}
