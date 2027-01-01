use super::*;
use gpui::{ObjectFit, StyledImage, img};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    let radius = cx.theme().radius.lg;
    let boxed = |ratio: f32, width: f32, n: usize| {
        let picture = img(super::avatar::scene(n))
            .size_full()
            .object_fit(ObjectFit::Cover)
            .rounded(radius);
        div().w(px(width)).child(aspect_ratio(ratio).child(picture))
    };
    div()
        .child(part("16 to 9", cx).child(boxed(16. / 9., 384., 0)))
        .child(
            part("Square and portrait", cx).child(
                row([
                    boxed(1., 192., 1).into_any_element(),
                    boxed(9. / 16., 160., 2).into_any_element(),
                ])
                .items_start(),
            ),
        )
        .into_any_element()
}
