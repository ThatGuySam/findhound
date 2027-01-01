use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn order(id: &'static str, cx: &App) -> Collapsible {
    let t = cx.theme().clone();
    let muted = t.color.muted_foreground;
    let frame = || {
        div()
            .relative()
            .px(px(16.))
            .py(px(8.))
            .child(plate(t.radius.md).border(t.color.border))
    };
    let pair = |title: &'static str, text: &'static str| {
        frame()
            .child(div().font_weight(MEDIUM).child(title))
            .child(div().text_color(muted).child(text))
    };
    collapsible(id)
        .gap(px(8.))
        .trigger(move |door, _, _| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(16.))
                .child(div().font_weight(SEMIBOLD).child("Order #4189"))
                .child(
                    button("toggle")
                        .icon(Icon::ChevronsUpDown)
                        .name("Toggle details")
                        .size(ButtonSize::IconSm)
                        .variant(ButtonVariant::Ghost)
                        .on_click(move |_, window, cx| door.toggle(window, cx)),
                )
        })
        .always(
            frame()
                .flex()
                .justify_between()
                .child(div().text_color(muted).child("Status"))
                .child(div().font_weight(MEDIUM).child("Shipped")),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(pair("Shipping address", "100 Market St, San Francisco"))
                .child(pair("Items", "2x Studio Headphones")),
        )
}

enum Node {
    File(&'static str),
    Folder(&'static str, Vec<Node>),
}
use Node::*;

fn tree(node: Node, cx: &App) -> AnyElement {
    let t = cx.theme().clone();
    let line = move |icon: Icon, name: &'static str| {
        let row = div()
            .id(name)
            .relative()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(t.height.sm)
            .px(px(8.));
        (row, icon.draw(px(16.), t.color.foreground), t.clone())
    };
    match node {
        File(name) => {
            let (row, icon, _) = line(Icon::File, name);
            row.pl(px(32.)).child(icon).child(name).into_any_element()
        }
        Folder(name, inside) => {
            let inside: Vec<_> = inside.into_iter().map(|n| tree(n, cx)).collect();
            collapsible((name, 9usize))
                .default_open(name == "components")
                .trigger(move |door, window, cx| {
                    let (row, icon, t) = line(Icon::Folder, name);
                    let open = f32::from(door.is_open(cx) as u8);
                    let turn = toward(name, "turn", open, t.quick(), window, cx);
                    let chevron = Icon::ChevronRight
                        .draw(px(16.), t.color.muted_foreground)
                        .with_transformation(gpui::Transformation::rotate(gpui::percentage(
                            turn * 0.25,
                        )));
                    row.hover(|el| el.bg(t.color.accent))
                        .rounded(t.radius.md)
                        .child(chevron)
                        .child(icon)
                        .child(name)
                        .on_click(move |_, window, cx| door.toggle(window, cx))
                })
                .child(div().ml(px(20.)).children(inside))
                .into_any_element()
        }
    }
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let files = [
        Folder(
            "components",
            vec![
                Folder("ui", vec![File("button.tsx"), File("card.tsx")]),
                File("login-form.tsx"),
            ],
        ),
        Folder("lib", vec![File("utils.ts"), File("api.ts")]),
        File("package.json"),
    ];
    let files = files.map(|n| tree(n, cx));
    div()
        .child(part("Collapsible", cx).child(div().w(px(350.)).child(order("order", cx))))
        .child(
            part("Animated in both looks", cx)
                .child(div().w(px(350.)).child(order("slow", cx).animated(true))),
        )
        .child(part("File tree", cx).child(div().w(px(256.)).children(files)))
        .into_any_element()
}
