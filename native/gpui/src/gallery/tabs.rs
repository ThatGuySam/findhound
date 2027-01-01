use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn three(tabs: Tabs) -> Tabs {
    tabs.tab(tab("overview", "Overview"))
        .tab(tab("analytics", "Analytics"))
        .tab(tab("reports", "Reports"))
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let text = |words: &'static str| {
        move |_: &mut Window, cx: &mut App| {
            div()
                .p(px(4.))
                .text_color(cx.theme().color.muted_foreground)
                .child(words)
        }
    };
    let account = || tab("account", "Account").content(text("Make changes to your account here."));
    let password = || tab("password", "Password").content(text("Change your password here."));
    let side = |id: &'static str| {
        tabs(id)
            .vertical(true)
            .tab(account())
            .tab(password())
            .tab(tab("notifications", "Notifications"))
    };
    let upright = side("vertical").into_any_element();
    let upright_line = side("vertical-line").variant(TabsVariant::Line);
    div()
        .child(part("Tabs", cx).child(tabs("default").tab(account()).tab(password())))
        .child(part("Line", cx).child(three(tabs("line")).variant(TabsVariant::Line)))
        .child(
            part("Icons", cx).child(
                tabs("icons")
                    .tab(tab("preview", "Preview").icon(Icon::AppWindow))
                    .tab(tab("code", "Code").icon(Icon::Code)),
            ),
        )
        .child(
            part("Disabled", cx).child(
                tabs("disabled")
                    .tab(tab("home", "Home"))
                    .tab(tab("settings", "Disabled").disabled(true))
                    .tab(tab("more", "More")),
            ),
        )
        .child(
            part("Full width", cx).child(
                div()
                    .max_w(px(400.))
                    .child(three(tabs("wide")).stretch(true)),
            ),
        )
        .child(
            part("Vertical", cx)
                .child(row([upright, upright_line.into_any_element()]).gap(px(40.))),
        )
        .into_any_element()
}
