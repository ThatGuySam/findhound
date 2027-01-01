use super::{attachment::picture, *};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

/// The first letter of a name on a circle.
pub fn face(name: &'static str, cx: &App) -> AnyElement {
    let t = cx.theme();
    div()
        .relative()
        .flex()
        .size(t.pick(px(28.), px(32.)))
        .items_center()
        .justify_center()
        .text_color(t.color.muted_foreground)
        .child(plate(px(16.)).bg(t.color.muted))
        .child(name)
        .into_any_element()
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    use BubbleVariant as V;
    let t = cx.theme().clone();
    let column = |gap: f32| div().flex().flex_col().w(px(384.)).gap(px(gap));
    let them = |id: &'static str, text: &'static str| bubble(id).variant(V::Muted).text(text);
    let me = |id: &'static str, text: &'static str| bubble(id).end().text(text);
    let tool = |icon: Icon, name: &'static str| {
        button(name)
            .icon(icon)
            .name(name)
            .variant(ButtonVariant::Ghost)
            .size(t.pick(ButtonSize::IconSm, ButtonSize::Icon))
    };
    let chat = column(24.)
        .child(
            message(1)
                .end()
                .avatar(face("ME", cx))
                .child(me("a", "Deploying to prod real quick.")),
        )
        .child(
            message(2)
                .avatar(face("R", cx))
                .child(them("b", "It's 4:55 PM. On a Friday.")),
        )
        .child(
            message(3)
                .end()
                .avatar(face("ME", cx))
                .footer("Delivered")
                .child(me("c", "It's a one-line change.")),
        )
        .child(
            message(4).avatar(face("R", cx)).child(
                bubble_group()
                    .child(them("d", "It's always a one-line change 😭."))
                    .child(
                        them("e", "Alright, let me take a look.").reactions(
                            reactions()
                                .behind(t.color.background)
                                .name("Reactions: thumbs up")
                                .child("👍"),
                        ),
                    ),
            ),
        )
        .child(
            marker("typing")
                .status()
                .shimmer()
                .text("Oliver is typing…"),
        );
    let actions = column(24.)
        .child(
            message(5)
                .header("Olivia")
                .child(them(
                    "f",
                    "The install failure is coming from the workspace package.",
                ))
                .footer(
                    div()
                        .flex()
                        .child(tool(Icon::Copy, "Copy"))
                        .child(tool(Icon::ThumbsUp, "Like"))
                        .child(tool(Icon::ThumbsDown, "Dislike")),
                ),
        )
        .child(
            message(6)
                .end()
                .child(me("g", "Okay drop me a link. Taking a look…"))
                .footer(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::NORMAL)
                                .text_color(t.color.destructive)
                                .child("Failed to send"),
                        )
                        .child(tool(Icon::RefreshCcw, "Retry").size(ButtonSize::IconXs)),
                ),
        );
    let files = column(24.)
        .child(
            message(7)
                .end()
                .child(
                    attachment("image")
                        .vertical()
                        .image(picture("#9fc5e8", "#38618c")),
                )
                .child(me(
                    "h",
                    "Here's the image. Can you add it to the PDF? Use it for the cover page.",
                )),
        )
        .child(
            message(8)
                .child(them(
                    "i",
                    "Done. Here's the PDF with the image added as the cover page.",
                ))
                .child(
                    attachment("pdf")
                        .icon(Icon::FileText)
                        .title("sales-dashboard.pdf")
                        .description("PDF · 2.4 MB")
                        .action(
                            attachment_action("download", Icon::Download, "Download")
                                .variant(ButtonVariant::Secondary)
                                .size(ButtonSize::IconSm),
                        ),
                ),
        );
    let group = column(24.).child(
        message_group()
            .child(
                message(9)
                    .avatar(div())
                    .child(them("j", "I checked the registry addresses.")),
            )
            .child(message(10).avatar(face("CN", cx)).child(them(
                "k",
                "The component and example JSON now live under the UI registry.",
            ))),
    );
    let plain = column(24.).child(
        message(11).plain().header("Assistant").child(
            bubble("l")
                .variant(V::Ghost)
                .text("Header and footer line up with the text when there is no bubble around it."),
        ),
    );
    let left = div()
        .child(part("A chat", cx).child(chat))
        .child(part("In a row by the same person", cx).child(group));
    let right = div()
        .child(part("Header, footer and buttons", cx).child(actions))
        .child(part("Attachments", cx).child(files))
        .child(part("Without a bubble", cx).child(plain));
    div()
        .flex()
        .flex_wrap()
        .gap(px(48.))
        .child(left)
        .child(right)
        .into_any_element()
}
