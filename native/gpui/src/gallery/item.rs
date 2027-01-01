use super::avatar::{face, scene};
use super::*;
use gpui::{ObjectFit, StyledImage, img};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    use ItemSize as S;
    use ItemVariant as V;
    let t = cx.theme();
    let column = |title, gap: f32| part(title, cx).max_w(px(448.)).gap(px(gap));
    let small = |name: &'static str| {
        button(name)
            .label(name)
            .size(ButtonSize::Sm)
            .variant(ButtonVariant::Outline)
    };
    let quiet = t.color.muted_foreground;
    let variants = [
        (
            "Default Variant",
            "No background and no border.",
            V::Default,
        ),
        ("Outline Variant", "A visible border.", V::Outline),
        ("Muted Variant", "A muted background.", V::Muted),
    ];
    let sizes = [
        ("Default Size", "For most places.", S::Default),
        ("Small Size", "For dense layouts.", S::Sm),
        ("Extra Small Size", "The most compact one.", S::Xs),
    ];
    let people = ["shadcn", "maxleiter", "evilrabbit"];
    let models = [
        ("v0-1.5-sm", "Everyday tasks and UI generation."),
        ("v0-1.5-lg", "Advanced thinking or reasoning."),
        ("v0-2.0-mini", "Open Source model for everyone."),
    ];
    let group = item_group("people").children(people.iter().enumerate().flat_map(|(i, name)| {
        let line = (i > 0).then(|| item_separator().into_any_element());
        let person = item(*name)
            .media(item_media(avatar(*name).image(face(i))))
            .title(*name)
            .description(format!("{name}@example.com"))
            .action(
                button((*name, 1usize))
                    .icon(Icon::Plus)
                    .name("Add")
                    .size(ButtonSize::Icon)
                    .variant(ButtonVariant::Ghost),
            );
        line.into_iter().chain([person.into_any_element()])
    }));
    let songs = ["Midnight City Lights", "Coffee Shop Conversations"];
    div()
        .child(
            column("Actions and links", 12.)
                .child(
                    item("basic")
                        .variant(V::Outline)
                        .title("Basic Item")
                        .description("A simple item with title and description.")
                        .action(small("Action")),
                )
                .child(
                    item("verified")
                        .variant(V::Outline)
                        .size(S::Sm)
                        .media(item_media(
                            Icon::BadgeCheck.draw(px(20.), t.color.foreground),
                        ))
                        .title("Your profile has been verified.")
                        .action(Icon::ChevronRight.draw(px(16.), t.color.foreground))
                        .on_click(|_, _, _| ()),
                )
                .child(
                    item("docs")
                        .title("Visit our documentation")
                        .description("Learn how to get started with our components.")
                        .action(Icon::ChevronRight.draw(px(16.), t.color.foreground))
                        .on_click(|_, _, _| ()),
                )
                .child(
                    item("picked")
                        .title("Selected")
                        .description("The picked row of a list.")
                        .selected(true)
                        .on_click(|_, _, _| ()),
                ),
        )
        .child(
            column("Variants", 12.).children(variants.map(|(title, text, variant)| {
                item(title)
                    .variant(variant)
                    .media(item_icon(Icon::Inbox))
                    .title(title)
                    .description(text)
            })),
        )
        .child(
            column("Sizes", 12.).children(sizes.map(|(title, text, size)| {
                item(title)
                    .variant(V::Outline)
                    .size(size)
                    .media(item_icon(Icon::Inbox))
                    .title(title)
                    .description(text)
            })),
        )
        .child(column("Group", 10.).child(group))
        .child(
            column("Pictures", 12.).children(songs.iter().enumerate().map(|(i, song)| {
                item(*song)
                    .variant(V::Outline)
                    .media(item_image(scene(i)))
                    .title(*song)
                    .description("Neon Dreams")
                    .child(
                        item_content()
                            .flex_none()
                            .child(item_description(["3:45", "4:05"][i])),
                    )
                    .on_click(|_, _, _| ())
            })),
        )
        .child(
            part("Header and footer", cx).child(
                row(models.iter().enumerate().map(|(i, (name, text))| {
                    let picture = img(scene(i))
                        .w_full()
                        .h(px(130.))
                        .object_fit(ObjectFit::Cover)
                        .rounded(t.radius.sm);
                    item(*name)
                        .variant(V::Outline)
                        .w(px(170.))
                        .header(picture)
                        .title(*name)
                        .description(*text)
                        .footer(div().text_color(quiet).child("Footer"))
                        .into_any_element()
                }))
                .items_start(),
            ),
        )
        .into_any_element()
}
