use super::*;
use rune::{el, row, text};

/// The filled triangle of a missing file.
pub static WARNING: Icon = Icon {
    name: "swift-warning",
    view: 16.,
    body: r#"<path fill="currentColor" fill-rule="evenodd" d="M6.6 1.9a1.62 1.62 0 0 1 2.8 0l5.9 10.2a1.62 1.62 0 0 1-1.4 2.4H2.1a1.62 1.62 0 0 1-1.4-2.4ZM8 4.7a.95.95 0 0 0-.95 1l.2 3.6a.75.75 0 0 0 1.5 0l.2-3.6a.95.95 0 0 0-.95-1ZM8 11a1 1 0 1 0 0 2 1 1 0 0 0 0-2Z"/>"#,
};
/// Mixes two colors the way SwiftUI does, by how the eye sees them.
pub fn blend(a: Color, b: Color, part: f32) -> Color {
    let (a, b) = (a.to_oklab(), b.to_oklab());
    Color::from_oklab(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part))
}
/// A short state in front of the details, such as Open in Rex. `symbol` is drawn 9 wide in the
/// badge's color. Without one it is a [`dot`].
pub fn badge(label: &str, symbol: Option<&'static Icon>, color: Color, t: &Theme) -> El {
    // Towards black or white, so it stays readable in light and dark.
    let ink = blend(color, t.primary, 0.35);
    let mark = match symbol {
        Some(i) => glyph(i, 9., ink),
        None => dot(ink),
    };
    let face = text(label.to_string()).font(font(10.5, 13., 600.)).color(ink);
    soft(row().h(16.).px(5.).gap(3.).center_y(), radius::KEY).fill(color.alpha(0.15)).child(mark).child(face)
}
/// The filled circle of an open conversation.
pub fn dot(color: Color) -> El {
    el().size(8., 8.).radius(4.).fill(color).a11y_hidden()
}
