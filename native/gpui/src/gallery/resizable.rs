use super::*;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn word(text: &'static str) -> gpui::Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .font_weight(SEMIBOLD)
        .child(text)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let right = resizable("right")
        .vertical(true)
        .with_handle(true)
        .panel(resizable_panel().default_size(25.).child(word("Two")))
        .panel(resizable_panel().default_size(75.).child(word("Three")));
    let nested = resizable("nested")
        .with_handle(true)
        .bordered(true)
        .panel(resizable_panel().default_size(50.).child(word("One")))
        .panel(resizable_panel().default_size(50.).child(right));
    let upright = resizable("upright")
        .vertical(true)
        .bordered(true)
        .panel(resizable_panel().default_size(25.).child(word("Header")))
        .panel(resizable_panel().default_size(75.).child(word("Content")));
    let limits = resizable("limits")
        .bordered(true)
        .panel(
            resizable_panel()
                .default_size(25.)
                .min_size(20.)
                .max_size(40.)
                .collapsible(0.)
                .child(word("Collapses")),
        )
        .panel(resizable_panel().min_size(30.).child(word("30% or more")))
        .panel(
            resizable_panel()
                .default_size(25.)
                .min_size(15.)
                .child(word("Pushed")),
        );
    let frame = |w: f32| div().w(px(w)).h(px(200.));
    div()
        .child(part("Side by side and nested", cx).child(frame(384.).child(nested)))
        .child(part("Vertical", cx).child(frame(384.).child(upright)))
        .child(part("With limits", cx).child(frame(520.).child(limits)))
        .into_any_element()
}
