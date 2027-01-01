use super::*;
use gpui::{Image, ImageFormat, ImageSource};
use std::sync::Arc;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    still_page(draw, cx)
}

/// Drawn pictures, because the gallery works without the network.
fn picture(svg: String) -> ImageSource {
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes())).into()
}
const HUES: [(u32, u32); 4] = [
    (0xf6b73c, 0xe0533d),
    (0x5ec6f2, 0x3450c9),
    (0xb58cf0, 0xd4477f),
    (0x7fd68a, 0x1c7a78),
];
pub fn face(n: usize) -> ImageSource {
    let (a, b) = HUES[n % HUES.len()];
    picture(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 64 64"><defs><linearGradient id="g" x2="1" y2="1"><stop stop-color="#{a:06x}"/><stop offset="1" stop-color="#{b:06x}"/></linearGradient></defs><rect width="64" height="64" fill="url(#g)"/><circle cx="32" cy="26" r="11" fill="#fff" fill-opacity=".9"/><path d="M10 64a22 20 0 0 1 44 0z" fill="#fff" fill-opacity=".9"/></svg>"##
    ))
}
pub fn scene(n: usize) -> ImageSource {
    let (a, b) = HUES[(n + 1) % HUES.len()];
    picture(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="960" height="540" viewBox="0 0 160 90"><defs><linearGradient id="g" x2="0" y2="1"><stop stop-color="#{b:06x}"/><stop offset="1" stop-color="#{a:06x}"/></linearGradient></defs><rect width="160" height="90" fill="url(#g)"/><circle cx="112" cy="34" r="13" fill="#fff" fill-opacity=".8"/><path d="M0 90V66l34-26 30 24 26-16 70 42z" fill="#000" fill-opacity=".28"/><path d="M0 90V78l54-16 46 18 60-22v32z" fill="#000" fill-opacity=".3"/></svg>"##
    ))
}

fn draw(_: &mut Window, cx: &mut App) -> AnyElement {
    use AvatarSize as S;
    let green = cx.theme().color.green;
    let sizes = [S::Sm, S::Default, S::Lg];
    let group = |size: S| {
        avatar_group()
            .avatar(avatar("CN").image(face(0)).size(size))
            .avatar(avatar("LR").image(face(1)).size(size))
            .avatar(avatar("ER").image(face(2)).size(size))
    };
    div()
        .child(
            part("Picture, missing picture and letters", cx).child(row([
                avatar("CN")
                    .image(face(0))
                    .name("A person")
                    .into_any_element(),
                avatar("LR").image("/does/not/exist.png").into_any_element(),
                avatar("ER").into_any_element(),
                avatar("User").icon(Icon::User).into_any_element(),
            ])),
        )
        .child(
            part("Sizes", cx).child(row(sizes.iter().enumerate().flat_map(|(i, size)| {
                [
                    avatar("CN").image(face(i)).size(*size).into_any_element(),
                    avatar("CN").size(*size).into_any_element(),
                ]
            }))),
        )
        .child(
            part("Badge", cx).child(row(sizes.iter().enumerate().flat_map(|(i, size)| {
                let one = || avatar("CN").image(face(i)).size(*size);
                [
                    one().badge(avatar_badge()).into_any_element(),
                    one().badge(avatar_badge().color(green)).into_any_element(),
                    one()
                        .badge(avatar_badge().icon(Icon::Plus))
                        .into_any_element(),
                ]
            }))),
        )
        .child(part("Group", cx).child(row(sizes.map(|s| group(s).into_any_element()))))
        .child(
            part("Group with a count", cx)
                .child(row(sizes.map(|s| group(s).count("+3").into_any_element()))),
        )
        .child(
            part("Group with an icon, grey", cx).child(row(sizes.map(|s| {
                group(s)
                    .grayscale()
                    .count_icon(Icon::Plus)
                    .into_any_element()
            }))),
        )
        .into_any_element()
}
