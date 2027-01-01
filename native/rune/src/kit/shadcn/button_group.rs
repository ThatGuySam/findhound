use super::*;
use rune::{col, row, text};

/// Squares the corners between two parts that touch and drops the second one's border there.
pub(super) fn joined(e: El, first: bool, last: bool, vertical: bool) -> El {
    let [tl, tr, br, bl] = e.vis.radii();
    let (width, color) = (e.vis.border_width(), e.vis.border());
    let start = if first { 1. } else { 0. };
    let end = if last { 1. } else { 0. };
    let (corners, sides) = if vertical {
        ([tl * start, tr * start, br * end, bl * end], [width * start, width, width, width])
    } else {
        ([tl * start, tr * end, br * end, bl * start], [width, width, width, width * start])
    };
    let e = e.corners(corners);
    if width > 0. && !first { e.border_sides(sides, color) } else { e }
}
enum Part {
    Plain(El),
    Group(ButtonGroup),
    Text(Option<&'static Icon>, String),
    Line,
}
pub struct ButtonGroup {
    name: Option<String>,
    parts: Vec<Part>,
    vertical: bool,
}
/// Buttons, fields and texts that touch. Give it built elements, in order.
pub fn button_group() -> ButtonGroup {
    ButtonGroup { name: None, parts: vec![], vertical: false }
}
impl ButtonGroup {
    /// What screen readers say.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// A button, an input or a select trigger. Its radius and border must be on the element itself.
    pub fn child(mut self, e: El) -> Self {
        self.parts.push(Part::Plain(e));
        self
    }
    /// A group inside this one. Then all parts stand 8 apart.
    pub fn group(mut self, g: ButtonGroup) -> Self {
        self.parts.push(Part::Group(g));
        self
    }
    /// A label on a muted background, such as "https://".
    pub fn text(mut self, s: impl Into<String>) -> Self {
        self.parts.push(Part::Text(None, s.into()));
        self
    }
    /// The same, with an icon before it.
    pub fn icon_text(mut self, i: &'static Icon, s: impl Into<String>) -> Self {
        self.parts.push(Part::Text(Some(i), s.into()));
        self
    }
    /// A line, for variants without a border of their own.
    pub fn separator(mut self) -> Self {
        self.parts.push(Part::Line);
        self
    }
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let vertical = self.vertical;
        let nested = self.parts.iter().any(|p| matches!(p, Part::Group(_)));
        let count = self.parts.len();
        let mut e = if vertical { col() } else { row() }.items_stretch().role("group");
        if nested {
            e = e.gap(8.);
        }
        if let Some(name) = self.name {
            e = e.label(name);
        }
        e.children(self.parts.into_iter().enumerate().map(|(i, part)| match part {
            Part::Group(g) => g.build(t),
            Part::Line => {
                let line = separator::separator().color(t.input);
                if vertical { line } else { line.vertical() }.build(t)
            }
            Part::Plain(e) => joined(e, i == 0, i + 1 == count, vertical),
            Part::Text(icon, s) => {
                let words = text(s).font(text_sm(weight::MEDIUM)).color(t.foreground);
                let e = row().center_y().gap(8.).px(16.).radius(radius::MD).fill(t.muted);
                let e = e.children(icon.map(|i| glyph(i, 16., t.foreground))).child(words);
                let e = shadow_xs(e.border(1., t.border).border_layout());
                joined(e, i == 0, i + 1 == count, vertical)
            }
        }))
    }
}
