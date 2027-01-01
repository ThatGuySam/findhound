use super::*;
use rune::{Pixels, row};

/// What kind of thing a result is, for results that have no app icon.
pub fn tile(symbol: &'static Icon, t: &Theme) -> El {
    let face = glyph(symbol, 15., t.secondary);
    soft(row().size(28., 28.).center(), radius::TILE).fill(t.control).child(face).a11y_hidden()
}
/// The icon of the app a result comes from.
pub fn image_tile(image: &Pixels) -> El {
    soft(row().size(28., 28.), radius::TILE).pixels(image).a11y_hidden()
}
/// Half as strong, when the file behind it is missing.
pub fn missing(tile: El) -> El {
    tile.opacity(0.5)
}
