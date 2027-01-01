use super::*;
use rune::{Anim, Tx, el, row, text};
use rune_headless as head;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    #[default]
    Default,
    Secondary,
    Destructive,
    Outline,
    Ghost,
    Link,
}
pub struct Badge {
    label: String,
    variant: Variant,
    icon: Option<&'static Icon>,
    trailing: Option<&'static Icon>,
    dot: Option<Color>,
    loading: bool,
    compact: bool,
    counter: bool,
    invalid: bool,
    fill: Option<Color>,
    ink: Option<Color>,
    press: Option<(String, head::Acts)>,
}
/// A small round label.
pub fn badge(label: impl Into<String>) -> Badge {
    Badge {
        label: label.into(),
        variant: Variant::Default,
        icon: None,
        trailing: None,
        dot: None,
        loading: false,
        compact: false,
        counter: false,
        invalid: false,
        fill: None,
        ink: None,
        press: None,
    }
}
/// A number. One digit makes a circle.
pub fn counter(n: impl ToString) -> Badge {
    let mut b = badge(n.to_string());
    b.counter = true;
    b
}
impl Badge {
    pub fn variant(mut self, v: Variant) -> Self {
        self.variant = v;
        self
    }
    /// Before the label.
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// After the label.
    pub fn trailing(mut self, i: &'static Icon) -> Self {
        self.trailing = Some(i);
        self
    }
    /// A 6 wide dot before the label, for a state such as open or live.
    pub fn dot(mut self, c: Color) -> Self {
        self.dot = Some(c);
        self
    }
    /// A spinner before the label.
    pub fn loading(mut self, on: bool) -> Self {
        self.loading = on;
        self
    }
    /// 18 high instead of 22, to sit in a line of 12 point text.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }
    /// Background, instead of the variant's.
    pub fn fill(mut self, c: Color) -> Self {
        self.fill = Some(c);
        self
    }
    /// Color of the label and icons, instead of the variant's.
    pub fn ink(mut self, c: Color) -> Self {
        self.ink = Some(c);
        self
    }
    /// Makes it a link: it takes focus and changes under the pointer.
    pub fn on_press<S: 'static>(
        mut self, key: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        let mut acts = head::Acts::new();
        acts.press_tx(f);
        self.press = Some((key.into(), acts));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let none = t.accent.alpha(0.);
        let (fill, over, ink) = match self.variant {
            Variant::Default => (t.primary, t.primary.alpha(0.9), t.primary_foreground),
            Variant::Secondary => (t.secondary, t.secondary.alpha(0.9), t.secondary_foreground),
            Variant::Destructive => {
                let rest = t.destructive.alpha(if t.dark { 0.6 } else { 1. });
                (rest, t.destructive.alpha(0.9), rgb(0xffffff))
            }
            Variant::Outline | Variant::Ghost => (none, t.accent, t.foreground),
            Variant::Link => (none, none, t.primary),
        };
        let ink_over = match self.variant {
            Variant::Outline | Variant::Ghost if self.ink.is_none() => t.accent_foreground,
            _ => self.ink.unwrap_or(ink),
        };
        let (fill, over) = match self.fill {
            Some(c) => (c, c.alpha(c.a * 0.9)),
            None => (fill, over),
        };
        let ink = self.ink.unwrap_or(ink);
        let style = text_xs(weight::MEDIUM);
        let style = if self.counter { style.features("'tnum' 1") } else { style };
        let link = self.press.is_some();
        // Without a press there is no hover group here, and one further out must not reach in.
        let paint = |e: El| {
            let e = e.color(ink);
            if link { e.group_color(ink_over).group_motion(EASE, EASE) } else { e }
        };
        let line = if self.variant == Variant::Outline { t.border } else { none };
        let mut e = row().center().gap(4.).radius(radius::FULL).fill(fill);
        e = e.border(1., line).border_layout();
        e = if self.counter {
            e.min_w(if self.compact { 18. } else { 20. }).h(if self.compact { 18. } else { 20. }).px(4.)
        } else {
            e.px(8.).py(if self.compact { 0. } else { 2. })
        };
        if self.loading {
            e = e.child(paint(spinner::spinner().size(12.).build(t)));
        }
        if let Some(c) = self.dot {
            e = e.child(el().size(6., 6.).radius(3.).fill(c));
        }
        if let Some(i) = self.icon {
            e = e.child(paint(glyph(i, 12., ink)));
        }
        if link && self.variant == Variant::Link {
            e = e.child(button::hover_underlined(&self.label, style, ink));
        } else if !self.label.is_empty() {
            e = e.child(paint(text(self.label.clone()).font(style)));
        }
        if let Some(i) = self.trailing {
            e = e.child(paint(glyph(i, 12., ink)));
        }
        if self.invalid {
            e = invalid_ring(e, t).border_layout();
        }
        let Some((key, acts)) = self.press else { return e };
        if !self.invalid {
            e = focus_ring(e, t);
            if self.variant == Variant::Destructive {
                e = e.focus_ring(3., 0., t.destructive.alpha(if t.dark { 0.4 } else { 0.2 }));
            }
        }
        // Only text and shadow ease on a badge. Its background changes at once.
        let e = e.hover_fill(over).hover_group_pointer().hover_motion(Anim::INSTANT, Anim::INSTANT);
        head::Button::new(e).label(self.label).with_acts(acts).build().role("link").key(key)
    }
}
