use super::*;
use rune::{Tx, row, text};
use rune_headless as head;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    #[default]
    Default,
    Destructive,
    Outline,
    Secondary,
    Ghost,
    Link,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    Xs,
    Sm,
    #[default]
    Default,
    Lg,
    IconXs,
    IconSm,
    Icon,
    IconLg,
}
pub struct Button {
    key: String,
    label: String,
    name: Option<String>,
    variant: Variant,
    size: Size,
    icon: Option<&'static Icon>,
    trailing: Option<&'static Icon>,
    disabled: bool,
    invalid: bool,
    acts: head::Acts,
}
/// A button. `key` must be unique in its parent, `label` is its text.
pub fn button(key: impl Into<String>, label: impl Into<String>) -> Button {
    Button {
        key: key.into(),
        label: label.into(),
        name: None,
        variant: Variant::Default,
        size: Size::Default,
        icon: None,
        trailing: None,
        disabled: false,
        invalid: false,
        acts: head::Acts::new(),
    }
}
/// A button with only an icon. `name` is what screen readers say.
pub fn icon_button(key: impl Into<String>, icon: &'static Icon, name: impl Into<String>) -> Button {
    let mut b = button(key, "").icon(icon).size(Size::Icon);
    b.name = Some(name.into());
    b
}
impl Button {
    pub fn variant(mut self, v: Variant) -> Self {
        self.variant = v;
        self
    }
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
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
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }
    /// [`Self::on_press`] with a handler that is already made. The last one set runs.
    pub fn on_press_handler(mut self, f: rune::TxHandler) -> Self {
        self.acts.press_handler(f);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        // Height, side padding, side padding with an icon, gap, icon, text.
        let (h, px, px_icon, gap, glyph_size, style) = match self.size {
            Size::Xs => (24., 8., 6., 4., 12., text_xs(weight::MEDIUM)),
            Size::Sm => (32., 12., 10., 6., 16., text_sm(weight::MEDIUM)),
            Size::Default => (36., 16., 12., 8., 16., text_sm(weight::MEDIUM)),
            Size::Lg => (40., 24., 16., 8., 16., text_sm(weight::MEDIUM)),
            Size::IconXs => (24., 0., 0., 0., 12., text_xs(weight::MEDIUM)),
            Size::IconSm => (32., 0., 0., 0., 16., text_sm(weight::MEDIUM)),
            Size::Icon => (36., 0., 0., 0., 16., text_sm(weight::MEDIUM)),
            Size::IconLg => (40., 0., 0., 0., 16., text_sm(weight::MEDIUM)),
        };
        let square = matches!(self.size, Size::IconXs | Size::IconSm | Size::Icon | Size::IconLg);
        let has_icon = self.icon.is_some() || self.trailing.is_some();
        let white = rgb(0xffffff);
        let clear = t.accent.alpha(0.);
        let (fill, over, ink, ink_over) = match self.variant {
            Variant::Default => (t.primary, t.primary.alpha(0.9), t.primary_foreground, None),
            Variant::Destructive if t.dark => {
                (t.destructive.alpha(0.6), t.destructive.alpha(0.9), white, None)
            }
            Variant::Destructive => (t.destructive, t.destructive.alpha(0.9), white, None),
            Variant::Outline if t.dark => {
                (t.input.alpha(0.045), t.input.alpha(0.075), t.foreground, None)
            }
            Variant::Outline => (t.background, t.accent, t.foreground, Some(t.accent_foreground)),
            Variant::Secondary => (t.secondary, t.secondary.alpha(0.8), t.secondary_foreground, None),
            Variant::Ghost if t.dark => (clear, t.accent.alpha(0.5), t.foreground, None),
            Variant::Ghost => (clear, t.accent, t.foreground, Some(t.accent_foreground)),
            Variant::Link => (clear, clear, t.primary, None),
        };
        let paint = |e: El| match ink_over {
            Some(c) => e.color(ink).group_color(c).group_motion(EASE, EASE),
            None => e.color(ink),
        };
        let mut e = row().center().gap(gap).h(h).radius(radius::MD).fill(fill).hover_fill(over).hover_group();
        e = if square { e.w(h) } else { e.px(if has_icon { px_icon } else { px }) };
        if let Some(i) = self.icon {
            e = e.child(paint(glyph(i, glyph_size, ink)));
        }
        if !self.label.is_empty() {
            e = e.child(paint(text(self.label.clone()).font(style)));
        }
        if let Some(i) = self.trailing {
            e = e.child(paint(glyph(i, glyph_size, ink)));
        }
        if self.variant == Variant::Outline {
            e = shadow_xs(e.border(1., if t.dark { t.input } else { t.border }));
        }
        e = eased(focus_ring(e, t));
        if self.variant == Variant::Destructive {
            e = e.focus_ring(3., 0., t.destructive.alpha(if t.dark { 0.4 } else { 0.2 }));
        }
        if self.invalid {
            e = invalid_ring(e, t);
        }
        if self.disabled {
            e = e.opacity(0.5);
        }
        head::Button::new(e)
            .label(self.name.unwrap_or(self.label))
            .disabled(self.disabled)
            .with_acts(self.acts)
            .build()
            .key(self.key)
    }
}
