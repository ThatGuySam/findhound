use super::{marker::busy, *};
use gpui::{Image, ImageFormat};
use std::sync::Arc;

struct Attachments {
    said: &'static str,
}
pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Attachments {
        said: "Click a picture or a button",
    })
    .into()
}

/// A little landscape, so that the page needs no files.
pub fn picture(sky: &str, hills: &str) -> Arc<Image> {
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 90">
<rect width="120" height="90" fill="{sky}"/><circle cx="84" cy="30" r="11" fill="#fff" opacity=".8"/>
<path d="M0 64 34 36l26 24 18-14 42 30v14H0z" fill="{hills}"/>
<path d="M0 78 40 58l80 26v6H0z" fill="{hills}" opacity=".6"/></svg>"##
    );
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
}

impl Render for Attachments {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use AttachmentState as S;
        let say = |said: &'static str| {
            cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, _, cx| {
                this.said = said;
                cx.notify()
            })
        };
        let x =
            |n: usize| attachment_action(("remove", n), Icon::X, "Remove").on_click(say("Removed"));
        let pictures = [
            (
                "workspace.png",
                "PNG · 820 KB",
                picture("#9fc5e8", "#38618c"),
            ),
            (
                "desk-reference.jpg",
                "JPG · 1.1 MB",
                picture("#f6c89f", "#a4553a"),
            ),
            (
                "office-reference.jpg",
                "JPG · 940 KB",
                picture("#b7d7a8", "#3f6b4f"),
            ),
        ];
        let cards = pictures.clone().into_iter().enumerate();
        let cards = cards.map(|(n, (name, meta, image))| {
            attachment(("picture", n))
                .vertical()
                .image(image)
                .title(name)
                .description(meta)
                .action(x(n))
                .on_open(say("Opened"))
        });
        let column = || div().flex().flex_col().w(px(384.)).gap(px(10.));
        let state = |n: usize, state: S, name: &'static str, note: &'static str| {
            attachment(("state", n))
                .state(state)
                .fill()
                .title(name)
                .description(note)
        };
        let size = |n: usize, size, name: &'static str| {
            attachment(("size", n))
                .size(size)
                .fill()
                .icon(Icon::FileText)
                .title(name)
        };
        let wide = |n: usize, icon: Icon, name: &'static str, meta: &'static str| {
            attachment(("wide", n))
                .width(px(256.))
                .icon(icon)
                .title(name)
                .description(meta)
                .action(x(n + 20))
        };
        let left = div()
            .child(
                part("States", cx).child(
                    column()
                        .child(
                            state(0, S::Idle, "selected-file.pdf", "Ready to upload")
                                .icon(Icon::Clock)
                                .action(x(10)),
                        )
                        .child(
                            state(1, S::Uploading, "design-system.zip", "Uploading · 64%")
                                .media(busy("spin", 16., cx))
                                .action(x(11)),
                        )
                        .child(
                            state(
                                2,
                                S::Processing,
                                "market-research.pdf",
                                "Processing document",
                            )
                            .icon(Icon::FileText)
                            .action(x(12)),
                        )
                        .child(
                            state(
                                3,
                                S::Error,
                                "financial-model.xlsx",
                                "Upload failed. Try again.",
                            )
                            .icon(Icon::TriangleAlert)
                            .action(
                                attachment_action("retry", Icon::RefreshCw, "Retry upload")
                                    .on_click(say("Retried")),
                            )
                            .action(x(13)),
                        )
                        .child(
                            state(4, S::Done, "uploaded-report.pdf", "Uploaded · 1.8 MB")
                                .icon(Icon::Check)
                                .action(x(14)),
                        ),
                ),
            )
            .child(
                part("Sizes", cx).child(
                    column()
                        .child(
                            size(0, AttachmentSize::Default, "Default attachment")
                                .description("PDF · 2.4 MB"),
                        )
                        .child(
                            size(1, AttachmentSize::Sm, "Small attachment")
                                .description("PDF · 2.4 MB"),
                        )
                        .child(size(2, AttachmentSize::Xs, "Extra small attachment")),
                ),
            );
        let right = div()
            .child(
                part("Pictures, each a button", cx)
                    .child(column().child(attachment_group("pictures").children(cards)))
                    .child(self.said),
            )
            .child(
                part("Group", cx).child(
                    column().child(
                        attachment_group("group")
                            .child(wide(
                                0,
                                Icon::FileText,
                                "briefing-notes.pdf",
                                "PDF · 1.4 MB",
                            ))
                            .child(
                                attachment("photo")
                                    .width(px(256.))
                                    .image(pictures[0].2.clone())
                                    .title("workspace.png")
                                    .description("PNG · 820 KB")
                                    .action(x(30)),
                            )
                            .child(wide(1, Icon::Table, "customers.csv", "CSV · 18 KB"))
                            .child(wide(2, Icon::FileCode, "renderer.tsx", "TSX · 12 KB")),
                    ),
                ),
            )
            .child(
                part("Picture alone, uploading and done", cx).child(row([
                    attachment("alone")
                        .vertical()
                        .state(S::Uploading)
                        .image(pictures[1].2.clone())
                        .into_any_element(),
                    attachment("alone2")
                        .vertical()
                        .image(pictures[1].2.clone())
                        .into_any_element(),
                ])),
            );
        div()
            .flex()
            .flex_wrap()
            .gap(px(48.))
            .child(left)
            .child(right)
    }
}
