use super::*;
use rune::{row, text};

#[derive(Clone, Debug)]
enum Face {
    Text(String),
    Icon(&'static Icon),
}
#[derive(Clone, Debug)]
pub struct Kbd {
    face: Face,
    name: Option<String>,
    on_tooltip: bool,
}
/// One key cap: `kbd("⌘")`, or a word such as `kbd("Ctrl")`.
pub fn kbd(key: impl Into<String>) -> Kbd {
    Kbd { face: Face::Text(key.into()), name: None, on_tooltip: false }
}
/// A key cap with an icon. `name` is what screen readers say.
pub fn kbd_icon(icon: &'static Icon, name: impl Into<String>) -> Kbd {
    Kbd { face: Face::Icon(icon), name: Some(name.into()), on_tooltip: false }
}
impl Kbd {
    /// Colors for a cap inside a tooltip.
    pub fn on_tooltip(mut self, on: bool) -> Self {
        self.on_tooltip = on;
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let (fill, ink) = if self.on_tooltip {
            (t.background.alpha(if t.dark { 0.1 } else { 0.2 }), t.background)
        } else {
            (t.muted, t.muted_foreground)
        };
        let e = row().center().h(20.).min_w(20.).px(4.).gap(4.).radius(radius::SM).fill(fill);
        let e = e.child(match self.face {
            Face::Text(s) => text(s).font(text_xs(weight::MEDIUM)).color(ink),
            Face::Icon(i) => glyph(i, 12., ink),
        });
        match self.name {
            Some(name) => e.role("img").label(name),
            None => e,
        }
    }
}

pub struct KbdGroup {
    parts: Vec<Part>,
    on_tooltip: bool,
}
enum Part {
    Key(Kbd),
    Text(String),
}
/// Key caps side by side: `kbd_group(["⌘", "K"])`.
pub fn kbd_group<K: Into<String>>(keys: impl IntoIterator<Item = K>) -> KbdGroup {
    KbdGroup { parts: keys.into_iter().map(|k| Part::Key(kbd(k))).collect(), on_tooltip: false }
}
impl KbdGroup {
    pub fn key(mut self, k: Kbd) -> Self {
        self.parts.push(Part::Key(k));
        self
    }
    /// Plain text between caps, such as a plus.
    pub fn text(mut self, s: impl Into<String>) -> Self {
        self.parts.push(Part::Text(s.into()));
        self
    }
    pub fn on_tooltip(mut self, on: bool) -> Self {
        self.on_tooltip = on;
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let ink = if self.on_tooltip { t.background } else { t.muted_foreground };
        row().center_y().gap(4.).children(self.parts.into_iter().map(|p| match p {
            Part::Key(k) => {
                let on = self.on_tooltip || k.on_tooltip;
                k.on_tooltip(on).build(t)
            }
            Part::Text(s) => text(s).font(text_sm(weight::REGULAR)).color(ink),
        }))
    }
}
