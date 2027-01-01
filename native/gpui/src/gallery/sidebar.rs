use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Page { picked: "Inbox" }).into()
}

struct Page {
    picked: &'static str,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let picked = self.picked;
        let pick = move |name: &'static str| {
            let this = this.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                this.update(cx, |page, cx| {
                    page.picked = name;
                    cx.notify()
                })
            }
        };
        let mail = framed("mail").sidebar(move |_, _, cx| {
            let row = |name: &'static str, icon| {
                sidebar_item(name, name)
                    .icon(icon)
                    .active(picked == name)
                    .on_click(pick(name))
            };
            sidebar()
                .collapsible(SidebarCollapse::Icon)
                .rail()
                .header_item(team(cx))
                .group(
                    sidebar_group("Application")
                        .action(Icon::Plus, "Add", |_, _| {})
                        .item(row("Home", Icon::House))
                        .item(row("Inbox", Icon::Inbox).badge("24"))
                        .item(row("Calendar", Icon::Calendar).badge("3").action(
                            Icon::MoreHorizontal,
                            "More",
                            |_, _| {},
                        ))
                        .item(row("Search", Icon::Search).disabled(true)),
                )
                .group(platform())
                .group(projects().hide_as_icons())
                .footer_item(person(cx))
        });
        let floating = framed("floating").sidebar(|_, _, cx| {
            sidebar()
                .variant(SidebarVariant::Floating)
                .collapsible(SidebarCollapse::Icon)
                .rail()
                .header_item(team(cx))
                .group(platform())
        });
        let inset = framed("inset").sidebar(|_, _, cx| {
            sidebar()
                .variant(SidebarVariant::Inset)
                .rail()
                .group(docs())
                .footer_item(person(cx))
        });
        let right = framed("right").sidebar(|_, _, _| {
            sidebar()
                .side(Edge::Right)
                .collapsible(SidebarCollapse::Icon)
                .rail()
                .group(sidebar_group("Loading").skeleton(5))
                .separator()
                .group(sizes())
        });
        let fixed = framed("fixed")
            .sidebar(|_, _, _| sidebar().collapsible(SidebarCollapse::None).group(sizes()));
        // Wider than any window, so it is always the narrow form.
        let narrow = framed("narrow").breakpoint(px(9999.)).sidebar(|_, _, cx| {
            sidebar()
                .header_item(team(cx))
                .group(platform())
                .footer_item(person(cx))
        });
        div()
            .child(part("Collapses to icons, ⌘B", cx).child(boxed(420., mail.shortcut(true), cx)))
            .child(part("Floating", cx).child(boxed(340., floating, cx)))
            .child(part("Inset, collapses out of sight", cx).child(boxed(340., inset, cx)))
            .child(part("At the right, loading", cx).child(boxed(300., right, cx)))
            .child(part("Can't collapse", cx).child(boxed(260., fixed, cx)))
            .child(part("In a narrow window", cx).child(boxed(200., narrow, cx)))
    }
}

fn boxed(height: f32, inside: SidebarProvider, cx: &App) -> impl IntoElement {
    div()
        .w_full()
        .h(px(height))
        .border_1()
        .border_color(cx.theme().color.border)
        .child(inside)
}

fn framed(id: &'static str) -> SidebarProvider {
    sidebar_provider(id)
        .breakpoint(px(0.))
        .shortcut(false)
        .content(|state, _, cx| {
            let t = cx.theme().clone();
            let fill = || div().rounded(t.radius.xl).bg(t.color.muted.opacity(0.5));
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(8.))
                        .h(px(48.))
                        .px(px(12.))
                        .child(sidebar_trigger(state))
                        .child(div().font_weight(MEDIUM).child("Documents")),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .gap(px(16.))
                        .p(px(16.))
                        .pt_0()
                        .child(fill().flex_1())
                        .child(fill().flex_1()),
                )
        })
}

fn team(cx: &App) -> SidebarItem {
    let t = cx.theme();
    let logo = div()
        .size(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(t.radius.md)
        .bg(t.color.sidebar_primary)
        .child(Icon::Layers.draw(px(16.), t.color.sidebar_primary_foreground));
    sidebar_item("team", "Acme Inc")
        .detail("Enterprise")
        .media(logo)
        .size(SidebarItemSize::Lg)
        .trailing(Icon::ChevronsUpDown)
}

fn person(cx: &App) -> SidebarItem {
    let t = cx.theme();
    let face = div()
        .size(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(t.radius.md)
        .bg(t.color.muted)
        .child("CN");
    sidebar_item("person", "shadcn")
        .detail("m@example.com")
        .media(face)
        .size(SidebarItemSize::Lg)
        .trailing(Icon::ChevronsUpDown)
}

fn platform() -> SidebarGroup {
    sidebar_group("Platform")
        .item(
            sidebar_item("play", "Playground")
                .icon(Icon::SquareTerminal)
                .collapsible(true)
                .sub(sidebar_sub_item("history", "History").active(true))
                .sub(sidebar_sub_item("starred", "Starred"))
                .sub(sidebar_sub_item("settings", "Settings").disabled(true)),
        )
        .item(
            sidebar_item("models", "Models")
                .icon(Icon::Bot)
                .collapsible(false)
                .sub(sidebar_sub_item("genesis", "Genesis"))
                .sub(sidebar_sub_item("explorer", "Explorer")),
        )
}

fn projects() -> SidebarGroup {
    let row = |name: &'static str, icon| {
        sidebar_item(name, name)
            .icon(icon)
            .action(Icon::MoreHorizontal, "More", |_, _| {})
            .action_on_hover()
    };
    sidebar_group("Projects")
        .collapsible(true)
        .item(row("Design Engineering", Icon::Frame))
        .item(row("Sales & Marketing", Icon::ChartPie))
        .item(row("Travel", Icon::Map))
}

fn docs() -> SidebarGroup {
    sidebar_group("")
        .item(
            sidebar_item("start", "Getting Started")
                .sub(sidebar_sub_item("install", "Installation"))
                .sub(sidebar_sub_item("structure", "Project Structure").active(true)),
        )
        .item(
            sidebar_item("api", "API Reference")
                .sub(sidebar_sub_item("parts", "Components").size(SidebarItemSize::Sm))
                .sub(sidebar_sub_item("cli", "CLI").icon(Icon::Terminal)),
        )
}

fn sizes() -> SidebarGroup {
    sidebar_group("Sizes")
        .item(
            sidebar_item("small", "Small")
                .icon(Icon::LifeBuoy)
                .size(SidebarItemSize::Sm),
        )
        .item(sidebar_item("normal", "Default").icon(Icon::Send))
        .item(
            sidebar_item("outline", "Outline")
                .icon(Icon::Settings)
                .outline(),
        )
}
