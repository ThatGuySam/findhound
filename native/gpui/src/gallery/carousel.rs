use super::*;
use gpui::Entity;
use std::time::Duration;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| {
        let state = cx.new(CarouselState::new);
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Page { state }
    })
    .into()
}

struct Page {
    state: Entity<CarouselState>,
}

/// A card with a number, and room for its shadow.
fn slide(n: usize, height: f32, size: f32) -> AnyElement {
    let number = div()
        .flex()
        .items_center()
        .justify_center()
        .h(px(height))
        .text_size(px(size))
        .line_height(px(size * 1.2))
        .font_weight(SEMIBOLD)
        .child((n + 1).to_string());
    div()
        .p(px(4.))
        .child(card().content(number))
        .into_any_element()
}
fn filled(base: Carousel, count: usize, height: f32, size: f32) -> Carousel {
    (0..count).fold(base, |all, n| all.slide(slide(n, height, size)))
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let quiet = cx.theme().color.muted_foreground;
        let (now, stops) = {
            let s = self.state.read(cx);
            (s.index() + 1, s.stops().max(1))
        };
        let boxed = || div().w(px(320.)).mx(px(56.));
        let one = boxed()
            .child(filled(carousel("one").state(&self.state), 5, 150., 36.))
            .child(
                div()
                    .text_center()
                    .pt(px(8.))
                    .text_color(quiet)
                    .child(format!("Slide {now} of {stops}")),
            );
        let three =
            boxed().child(filled(carousel("three").per_view(3.), 6, 50., 24.).spacing(px(4.)));
        let endless = boxed().mb(px(20.)).child(
            filled(
                carousel("endless").endless().per_view(1.5).dots(),
                5,
                80.,
                30.,
            )
            .autoplay(Duration::from_secs(2)),
        );
        let vertical = boxed().my(px(56.)).child(
            filled(carousel("vertical").vertical().per_view(2.), 5, 50., 24.)
                .spacing(px(4.))
                .h(px(230.)),
        );
        div()
            .child(part("One at a time", cx).child(one))
            .child(part("Three at a time", cx).child(three))
            .child(part("Endless and on its own, with dots", cx).child(endless))
            .child(part("Vertical", cx).child(vertical))
    }
}
