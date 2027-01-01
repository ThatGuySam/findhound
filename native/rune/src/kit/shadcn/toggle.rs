use super::*;
use rune::{Anim, Tx, row, text};
use rune_headless as head;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    #[default]
    Default,
    Outline,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    Sm,
    #[default]
    Default,
    Lg,
}
/// What a toggle draws, also inside a toggle group.
pub(super) struct Face {
    pub label: String,
    pub icon: Option<&'static Icon>,
    /// The icon's color while on.
    pub icon_on: Option<Color>,
    pub content: Option<El>,
    pub on: bool,
    pub variant: Variant,
    pub size: Size,
    pub invalid: bool,
    /// Inside a group, where every size has 12 at the sides and no least width.
    pub grouped: bool,
    /// Its neighbors share its borders, so it casts no shadow on them.
    pub touching: bool,
}
impl Face {
    pub fn draw(self, t: &Theme) -> El {
        let (h, px) = match self.size {
            Size::Sm => (32., 6.),
            Size::Default => (36., 8.),
            Size::Lg => (40., 10.),
        };
        let clear = t.accent.alpha(0.);
        let outline = self.variant == Variant::Outline;
        let ink_over = if self.on || outline { t.accent_foreground } else { t.muted_foreground };
        let ink = if self.on { t.accent_foreground } else { t.foreground };
        let paint = |e: El| {
            let e = e.color(ink).group_color(ink_over).group_motion(EASE, EASE);
            e.text_color_motion(EASE).animated_changes()
        };
        let mut e = row().center().gap(8.).h(h).radius(radius::MD);
        e = if self.grouped { e.px(12.) } else { e.min_w(h).px(px) };
        e = e.fill(if self.on { t.accent } else { clear }).hover_fill(t.accent).hover_group_pointer();
        if let Some(i) = self.icon {
            e = e.child(match self.icon_on.filter(|_| self.on) {
                Some(c) => glyph(i, 16., c),
                None => paint(glyph(i, 16., ink)),
            });
        }
        if !self.label.is_empty() {
            e = e.child(paint(text(self.label).font(text_sm(weight::MEDIUM))));
        }
        e = e.children(self.content);
        if outline {
            e = e.border(1., t.input).border_layout();
        }
        if outline && !self.touching {
            e = shadow_xs(e).shadow_outside();
        }
        e = focus_ring(e, t);
        if self.invalid && outline {
            e = invalid_ring(e, t).border_layout();
        } else if self.invalid {
            e = e.focus_ring(3., 0., t.destructive.alpha(if t.dark { 0.4 } else { 0.2 }));
        }
        // Only the text eases. The background changes at once.
        e.hover_motion(Anim::INSTANT, Anim::INSTANT).instant_changes()
    }
}
pub struct Toggle {
    key: String,
    name: Option<String>,
    face: Face,
    disabled: bool,
    acts: head::Acts,
}
/// A button that stays on. `key` must be unique in its parent.
pub fn toggle(key: impl Into<String>, label: impl Into<String>, on: bool) -> Toggle {
    Toggle {
        key: key.into(),
        name: None,
        face: Face {
            label: label.into(),
            icon: None,
            icon_on: None,
            content: None,
            on,
            variant: Variant::Default,
            size: Size::Default,
            invalid: false,
            grouped: false,
            touching: false,
        },
        disabled: false,
        acts: head::Acts::new(),
    }
}
/// A toggle with only an icon. `name` is what screen readers say.
pub fn icon_toggle(
    key: impl Into<String>, icon: &'static Icon, name: impl Into<String>, on: bool,
) -> Toggle {
    let mut e = toggle(key, "", on).icon(icon);
    e.name = Some(name.into());
    e
}
impl Toggle {
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.face.icon = Some(i);
        self
    }
    /// The icon's color while on, instead of the text's.
    pub fn icon_on(mut self, c: Color) -> Self {
        self.face.icon_on = Some(c);
        self
    }
    pub fn variant(mut self, v: Variant) -> Self {
        self.face.variant = v;
        self
    }
    pub fn size(mut self, s: Size) -> Self {
        self.face.size = s;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn invalid(mut self, on: bool) -> Self {
        self.face.invalid = on;
        self
    }
    /// Gets the new state.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        let next = !self.face.on;
        self.acts.press_tx(move |s: &mut S, tx| f(s, next, tx));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let name = self.name.unwrap_or_else(|| self.face.label.clone());
        let on = self.face.on;
        let e = self.face.draw(t);
        let e = if self.disabled { e.layer_opacity(0.5) } else { e };
        let toggle = head::Toggle::new(on, e).label(name).disabled(self.disabled);
        toggle.with_acts(self.acts).build().key(self.key)
    }
}
