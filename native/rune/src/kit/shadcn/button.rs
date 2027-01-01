use super::*;
use rune::{Anim, TextDecoration, Tx, row, text};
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
    leading: Option<El>,
    children: Vec<El>,
    disabled: bool,
    loading: bool,
    invalid: bool,
    lit: bool,
    expanded: Option<bool>,
    ink: Option<Color>,
    hover_ink: Option<Color>,
    hover_fill: Option<Color>,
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
        leading: None,
        children: vec![],
        disabled: false,
        loading: false,
        invalid: false,
        lit: false,
        expanded: None,
        ink: None,
        hover_ink: None,
        hover_fill: None,
        acts: head::Acts::new(),
    }
}
/// A button with only an icon. `name` is what screen readers say.
pub fn icon_button(key: impl Into<String>, icon: &'static Icon, name: impl Into<String>) -> Button {
    button(key, "").icon(icon).size(Size::Icon).name(name)
}
/// Text with a line 4 below its baseline while the nearest hover group is pointed at.
pub fn hover_underlined(label: &str, style: TextStyle, ink: Color) -> El {
    let line = TextDecoration::underline(0..label.len()).offset(4.).thickness(1.).color(ink);
    let line = text(label).font(style).color(ink.alpha(0.)).text_decoration(line);
    let line = line.absolute(0., 0.).group_opacity(0., 1.).group_motion(Anim::INSTANT, Anim::INSTANT);
    row().child(text(label).font(style).color(ink)).child(line.a11y_hidden())
}
impl Variant {
    /// The color of the label and icons at rest.
    pub fn ink(self, t: &Theme) -> Color {
        match self {
            Self::Default => t.primary_foreground,
            Self::Destructive => rgb(0xffffff),
            Self::Secondary => t.secondary_foreground,
            Self::Link => t.primary,
            Self::Outline | Self::Ghost => t.foreground,
        }
    }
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
    /// What screen readers say instead of the label.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// Before the label.
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Any element in the icon's place, such as an app icon.
    pub fn leading(mut self, e: El) -> Self {
        self.leading = Some(e);
        self
    }
    /// After the label.
    pub fn trailing(mut self, i: &'static Icon) -> Self {
        self.trailing = Some(i);
        self
    }
    /// Anything else, after the label and before the trailing icon. It keeps its own colors:
    /// [`Variant::ink`] gives the button's.
    pub fn child(mut self, e: El) -> Self {
        self.children.push(e);
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// A spinner takes the place of the first icon, and the button can't be pressed.
    pub fn loading(mut self, on: bool) -> Self {
        self.loading = on;
        self
    }
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }
    /// Holds the hover look, such as while the menu it opened is showing.
    pub fn lit(mut self, on: bool) -> Self {
        self.lit = on;
        self
    }
    /// For a button that shows or hides something: whether that is open, for screen readers.
    pub fn expanded(mut self, open: bool) -> Self {
        self.expanded = Some(open);
        self
    }
    /// Color of the label and icons, instead of the variant's.
    pub fn ink(mut self, c: Color) -> Self {
        self.ink = Some(c);
        self
    }
    /// Their color under the pointer.
    pub fn hover_ink(mut self, c: Color) -> Self {
        self.hover_ink = Some(c);
        self
    }
    /// Background under the pointer, for a button on a surface that hides the usual one.
    pub fn hover_fill(mut self, c: Color) -> Self {
        self.hover_fill = Some(c);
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
    /// Only the drawing, without focus or presses, for a headless part that adds its own.
    pub fn look(&mut self, t: &Theme) -> El {
        // Height, side padding, side padding with an icon, gap, icon, text.
        let (h, px, px_icon, gap, glyph_size, style) = match self.size {
            Size::Xs => (24., 8., 6., 4., 12., text_xs(weight::MEDIUM)),
            Size::Sm => (32., 12., 10., 6., 16., text_sm(weight::MEDIUM)),
            Size::Default => (36., 16., 12., 8., 16., text_sm(weight::MEDIUM)),
            Size::Lg => (40., 24., 16., 8., 16., text_sm(weight::MEDIUM)),
            Size::IconXs => (24., 0., 0., 8., 12., text_sm(weight::MEDIUM)),
            Size::IconSm => (32., 0., 0., 8., 16., text_sm(weight::MEDIUM)),
            Size::Icon => (36., 0., 0., 8., 16., text_sm(weight::MEDIUM)),
            Size::IconLg => (40., 0., 0., 8., 16., text_sm(weight::MEDIUM)),
        };
        let square = matches!(self.size, Size::IconXs | Size::IconSm | Size::Icon | Size::IconLg);
        let has_icon = self.icon.is_some() || self.leading.is_some() || self.trailing.is_some() || self.loading;
        let (fill, over) = match self.variant {
            Variant::Default => (t.primary, t.primary.alpha(0.9)),
            Variant::Destructive if t.dark => (t.destructive.alpha(0.6), t.destructive.alpha(0.9)),
            Variant::Destructive => (t.destructive, t.destructive.alpha(0.9)),
            Variant::Outline if t.dark => (t.input.alpha(0.045), t.input.alpha(0.075)),
            Variant::Outline => (t.background, t.accent),
            Variant::Secondary => (t.secondary, t.secondary.alpha(0.8)),
            Variant::Ghost if t.dark => (t.accent.alpha(0.), t.accent.alpha(0.5)),
            Variant::Ghost => (t.accent.alpha(0.), t.accent),
            Variant::Link => (t.accent.alpha(0.), t.accent.alpha(0.)),
        };
        let over = self.hover_fill.unwrap_or(over);
        // Fading in from the same color keeps the middle of the change clean.
        let fill = if fill.a == 0. { over.alpha(0.) } else { fill };
        let bordered = self.variant == Variant::Outline;
        let ink = self.ink.unwrap_or(self.variant.ink(t));
        let ink_over = self.hover_ink.unwrap_or(match self.variant {
            Variant::Outline | Variant::Ghost if self.ink.is_none() => t.accent_foreground,
            _ => ink,
        });
        let (fill, ink) = if self.lit { (over, ink_over) } else { (fill, ink) };
        let paint = |e: El| e.color(ink).text_color_motion(EASE).group_color(ink_over).group_motion(EASE, EASE);
        let mut e = row().center().gap(gap).h(h).radius(radius::MD);
        e = e.fill(fill).hover_fill(over).hover_group_pointer();
        e = if square { e.w(h) } else { e.px(if has_icon { px_icon } else { px }) };
        if self.loading {
            e = e.child(paint(spinner::spinner().size(glyph_size).build(t)).a11y_hidden());
        } else if let Some(i) = self.icon {
            e = e.child(paint(glyph(i, glyph_size, ink)));
        } else if let Some(i) = self.leading.take() {
            e = e.child(i);
        }
        if !self.label.is_empty() {
            e = e.child(match self.variant {
                Variant::Link => hover_underlined(&self.label, style, ink),
                _ => paint(text(self.label.clone()).font(style)),
            });
        }
        e = e.children(std::mem::take(&mut self.children));
        if let Some(i) = self.trailing {
            e = e.child(paint(glyph(i, glyph_size, ink)));
        }
        if bordered {
            // As in CSS, the border takes room beside the padding.
            e = shadow_xs(e.border(1., if t.dark { t.input } else { t.border }).border_layout()).shadow_outside();
        }
        e = eased(focus_ring(e, t));
        if self.invalid && bordered {
            e = invalid_ring(e, t).border_layout();
        } else if self.invalid || self.variant == Variant::Destructive {
            e = e.focus_ring(3., 0., t.destructive.alpha(if t.dark { 0.4 } else { 0.2 }));
        }
        if self.disabled || self.loading { e.layer_opacity(0.5) } else { e }
    }
    pub fn build(mut self, t: &Theme) -> El {
        let e = self.look(t).busy(self.loading);
        let mut b = head::Button::new(e)
            .label(self.name.unwrap_or(self.label))
            .disabled(self.disabled || self.loading)
            .with_acts(self.acts);
        if let Some(open) = self.expanded {
            b = b.expanded(open);
        }
        b.build().key(self.key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::shadcn::{label::label, progress::progress};
    use rune::{Cx, Env, Runtime, col};

    #[derive(Default)]
    struct State {
        presses: usize,
        loading: bool,
        done: f32,
    }
    fn view(s: &State, _: &mut Cx<State>) -> El {
        let t = Theme::new(false);
        let go = |s: &mut State, _: &mut Tx| {
            s.presses += 1;
            s.done = 1.;
        };
        col()
            .w(200.)
            .child(button("go", "Go").loading(s.loading).on_press(go).build(&t))
            .child(label("Name").target("go").build(&t).key("name"))
            .child(progress(s.done).build(&t).key("bar"))
    }
    fn start(loading: bool) -> Runtime<State> {
        let state = State { loading, ..State::default() };
        let mut rt = Runtime::new(state, view, (200., 200.), Env::new(true, 1.));
        rt.frame(0.05);
        rt
    }
    #[test]
    fn a_loading_button_cannot_be_pressed() {
        let mut rt = start(true);
        let _ = rt.try_click("go");
        assert_eq!(rt.state.presses, 0);
        let mut rt = start(false);
        rt.click("go");
        assert_eq!(rt.state.presses, 1);
    }
    #[test]
    fn a_label_focuses_its_control_without_a_ring() {
        let mut rt = start(false);
        rt.click("name");
        rt.frame(0.05);
        let all = rt.elements();
        let go = all.iter().find(|e| e.key.as_deref() == Some("go")).unwrap();
        assert!(go.focused && !go.focus_visible);
        assert_eq!(rt.state.presses, 0);
    }
    #[test]
    fn progress_eases_to_its_new_value() {
        let mut rt = start(false);
        rt.click("go");
        let mut widths = vec![];
        for _ in 0..30 {
            rt.frame(0.016);
            let all = rt.elements();
            widths.push(all.iter().find(|e| e.path.contains("bar/")).unwrap().rect[2]);
        }
        assert!(widths.iter().any(|w| *w > 20. && *w < 180.), "{widths:?}");
        assert!((widths[29] - 200.).abs() < 0.5, "{widths:?}");
    }
}
