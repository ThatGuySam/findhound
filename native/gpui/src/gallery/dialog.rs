use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn opener(id: &'static str, label: &'static str) -> impl FnOnce(Door) -> Button {
    move |door| {
        button(id)
            .label(label)
            .variant(ButtonVariant::Outline)
            .on_click(door.opens())
    }
}

pub fn words(cx: &App) -> gpui::Div {
    let t = cx.theme();
    div()
        .text_size(t.text.sm.size)
        .line_height(t.text.sm.line)
        .child(
            "Results come from every app you connected. Findhound keeps the index on this \
             Mac and updates it while you work, so searches stay fast without a connection.",
        )
}

fn long(cx: &App) -> gpui::Stateful<gpui::Div> {
    div()
        .id("long")
        .max_h(px(260.))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(16.))
        .children((0..9).map(|_| words(cx)))
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let edit = dialog("edit")
        .trigger(opener("open-edit", "Open Dialog"))
        .width(px(425.))
        .title("Edit profile")
        .description("Make changes to your profile here. Click save when you’re done.")
        .content(|_, _, cx| words(cx))
        .footer(|door, _, _| {
            vec![
                button("cancel")
                    .label("Cancel")
                    .variant(ButtonVariant::Outline)
                    .on_click(door.closes())
                    .into_any_element(),
                button("save")
                    .label("Save changes")
                    .on_click(door.closes())
                    .into_any_element(),
            ]
        });
    let share = dialog("share")
        .trigger(opener("open-share", "Close in the footer"))
        .width(px(448.))
        .title("Share link")
        .description("Anyone who has this link will be able to view this.")
        .footer_close(true);
    let bare = dialog("bare")
        .trigger(opener("open-bare", "No close button"))
        .close_button(false)
        .title("No Close Button")
        .description("This dialog doesn’t have a close button in the top-right corner.");
    let scroll = dialog("scroll")
        .trigger(opener("open-scroll", "Scrollable content"))
        .title("Scrollable Content")
        .description("This is a dialog with scrollable content.")
        .content(|_, _, cx| long(cx));
    let sticky = dialog("sticky")
        .trigger(opener("open-sticky", "Sticky footer"))
        .title("Sticky Footer")
        .description("The footer stays in view while the content scrolls.")
        .content(|_, _, cx| long(cx))
        .footer_close(true);
    let nested = dialog("nested")
        .trigger(opener("open-nested", "One in another"))
        .title("First dialog")
        .description("Escape closes only the one on top.")
        .content(|_, _, _| {
            dialog("second")
                .trigger(opener("open-second", "Open another"))
                .width(px(360.))
                .title("Second dialog")
                .description("It lies over the first.")
                .footer_close(true)
        });
    div()
        .child(part("Dialog", cx).child(row([
            edit.into_any_element(),
            share.into_any_element(),
            bare.into_any_element(),
            scroll.into_any_element(),
            sticky.into_any_element(),
            nested.into_any_element(),
        ])))
        .into_any_element()
}
