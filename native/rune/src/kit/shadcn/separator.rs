use super::*;
use rune::{Orientation, el};

pub struct Separator {
    vertical: bool,
    meaningful: bool,
    color: Option<Color>,
}
/// A 1 px line across a column. [`Separator::vertical`] turns it, to stand in a row.
pub fn separator() -> Separator {
    Separator { vertical: false, meaningful: false, color: None }
}
impl Separator {
    /// As tall as the row it is in, also when that row centers its other parts.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    /// Screen readers skip the line unless this is on.
    pub fn meaningful(mut self, on: bool) -> Self {
        self.meaningful = on;
        self
    }
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let e = el().fill(self.color.unwrap_or(t.border));
        let (e, way) = if self.vertical {
            (e.w(1.).self_stretch(), Orientation::Vertical)
        } else {
            (e.h(1.).w_full(), Orientation::Horizontal)
        };
        if self.meaningful { e.role("separator").orientation(way) } else { e.a11y_hidden() }
    }
}
