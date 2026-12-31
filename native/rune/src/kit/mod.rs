//! Two component kits, drawn natively in Rune. docs/looks.md gives their values.
//!
//! [`swift`] carries over the SwiftUI app. [`shadcn`] rebuilds shadcn/ui, New York v4.
//! Behaviour such as focus, menus and dismissal comes from `rune_headless` in both.
pub mod lucide;
pub mod shadcn;
pub mod swift;

use rune::{Color, Curve, Easing, El, Icon, Shadow, TextStyle, icon};

/// Which kit the app draws with. native/settings.py saves the choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Swift,
    Shadcn,
}
impl Look {
    pub fn named(name: &str) -> Self {
        if name.trim() == "shadcn" { Self::Shadcn } else { Self::Swift }
    }
}
/// `rgb(0xe5e5e5)`.
pub fn rgb(hex: u32) -> Color {
    Color::srgb(hex)
}
/// CSS writes a black shadow as offset, blur, spread and opacity.
pub const fn shade(y: f32, blur: f32, spread: f32, alpha: f32) -> Shadow {
    Shadow { x: 0., y, blur, spread, color: Color { r: 0., g: 0., b: 0., a: alpha }, inset: false }
}
/// Font size, line height and weight, in the app's font.
pub const fn font(size: f32, line: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).lh(line)
}
pub const fn bezier(secs: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> Curve {
    Curve::tween(secs, Easing::cubic(x1, y1, x2, y2))
}
/// A Lucide icon that never takes room from the text beside it.
pub fn glyph(i: &'static Icon, size: f32, color: Color) -> El {
    icon(i, size).color(color).a11y_hidden()
}
