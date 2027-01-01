use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let open = |id: &'static str, label: &'static str, variant: ButtonVariant| {
        move |door: Door| {
            button((id, 0usize))
                .label(label)
                .variant(variant)
                .on_click(door.opens())
        }
    };
    let outline = ButtonVariant::Outline;
    let basic = alert_dialog("basic")
        .trigger(open("basic", "Show Dialog", outline))
        .title("Are you absolutely sure?")
        .description(
            "This action cannot be undone. This will permanently delete your account from our \
             servers.",
        )
        .action("Continue", |_, _| {});
    let media = alert_dialog("media")
        .trigger(open("media", "With media", outline))
        .media(Icon::CirclePlus)
        .title("Share this project?")
        .description("Anyone with the link will be able to view and edit this project.")
        .action("Share", |_, _| {});
    let small = alert_dialog("small")
        .trigger(open("small", "Small", outline))
        .size(AlertDialogSize::Sm)
        .title("Allow accessory to connect?")
        .description("Do you want to allow the USB accessory to connect to this device?")
        .cancel("Don’t allow")
        .action("Allow", |_, _| {});
    let both = alert_dialog("both")
        .trigger(open("both", "Small with media", outline))
        .size(AlertDialogSize::Sm)
        .media(Icon::Bluetooth)
        .title("Allow accessory to connect?")
        .description("Do you want to allow the USB accessory to connect to this device?")
        .cancel("Don’t allow")
        .action("Allow", |_, _| {});
    let delete = alert_dialog("delete")
        .trigger(open("delete", "Delete Chat", ButtonVariant::Destructive))
        .size(AlertDialogSize::Sm)
        .media(Icon::Trash2)
        .destructive(true)
        .title("Delete chat?")
        .description("This will permanently delete this chat conversation.")
        .action("Delete", |_, _| {});
    div()
        .child(part("Alert dialog", cx).child(row([
            basic.into_any_element(),
            media.into_any_element(),
            small.into_any_element(),
            both.into_any_element(),
            delete.into_any_element(),
        ])))
        .into_any_element()
}
