use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn header(icon: Icon, title: &'static str, text: &'static str) -> Slot {
    empty_header()
        .child(empty_icon(icon))
        .child(empty_title(title))
        .child(empty_description(text))
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let t = cx.theme();
    let muted = t.color.muted.opacity(t.pick(0.5, 0.3));
    let small = |name: &'static str| {
        button(name)
            .label(name)
            .size(ButtonSize::Sm)
            .variant(ButtonVariant::Outline)
    };
    let projects = empty()
        .child(header(
            Icon::FolderOpen,
            "No Projects Yet",
            "You haven't created any projects yet. Get started by creating your first project.",
        ))
        .child(
            empty_content()
                .flex_row()
                .gap(px(8.))
                .child(button("create").label("Create Project"))
                .child(
                    button("import")
                        .label("Import Project")
                        .variant(ButtonVariant::Outline),
                ),
        )
        .child(
            button("more")
                .label("Learn More")
                .trailing(Icon::ArrowUpRight)
                .size(ButtonSize::Sm)
                .variant(ButtonVariant::Link),
        );
    let cloud = empty()
        .outline()
        .child(header(
            Icon::Cloud,
            "Cloud Storage Empty",
            "Upload files to your cloud storage to access them anywhere.",
        ))
        .child(empty_content().child(small("Upload Files")));
    let quiet = empty()
        .fill(muted)
        .child(header(
            Icon::Bell,
            "No Notifications",
            "You're all caught up. New notifications will appear here.",
        ))
        .child(
            empty_content().child(
                button("refresh")
                    .label("Refresh")
                    .icon(Icon::RefreshCcw)
                    .variant(ButtonVariant::Outline),
            ),
        );
    let team = empty()
        .child(
            empty_header()
                .child(empty_media(
                    avatar_group()
                        .size(px(48.))
                        .avatar(avatar("CN").image(super::avatar::face(0)))
                        .avatar(avatar("LR").image(super::avatar::face(1)))
                        .avatar(avatar("ER")),
                ))
                .child(empty_title("No Team Members"))
                .child(empty_description(
                    "Invite your team to collaborate on this project.",
                )),
        )
        .child(
            empty_content().child(
                button("invite")
                    .label("Invite Members")
                    .icon(Icon::Plus)
                    .size(ButtonSize::Sm),
            ),
        );
    div()
        .child(part("Icon and buttons", cx).child(projects))
        .child(part("Outline", cx).child(cloud))
        .child(part("Background", cx).child(quiet))
        .child(part("Avatars", cx).child(team))
        .into_any_element()
}
