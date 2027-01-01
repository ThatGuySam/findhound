use super::*;
use rune::{Cursor, Tx, row, text};
use rune_headless as head;

/// How a button looks. All of them are the standard macOS ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    /// White in light mode, light grey in dark.
    #[default]
    Bordered,
    /// The accent color, for the default action.
    Prominent,
    /// Only its label, in secondary.
    Borderless,
    /// Only its label, in the accent color, with a hand as the pointer.
    Link,
}
/// The macOS control sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    Mini,
    Small,
    #[default]
    Regular,
    Large,
}
impl Size {
    /// The height of a push button, a pop-up button and a text field.
    pub const fn height(self) -> f32 {
        match self {
            Size::Mini => 16.,
            Size::Small => 19.,
            Size::Regular => 22.,
            Size::Large => 28.,
        }
    }
    pub const fn radius(self) -> f32 {
        match self {
            Size::Mini => 4.,
            Size::Small => 5.,
            Size::Regular => 6.,
            Size::Large => 7.,
        }
    }
    pub const fn font(self) -> TextStyle {
        match self {
            Size::Mini => font(9., 12., 400.),
            Size::Small => font(11., 14., 400.),
            Size::Regular | Size::Large => BODY,
        }
    }
}
/// The system font at its standard size.
pub const BODY: TextStyle = font(13., 16., 400.);

/// The ring that macOS draws around the control the keyboard is on.
pub fn focus_ring(e: El, t: &Theme) -> El {
    e.focus_ring(3., 0., t.accent.alpha(0.5))
}
/// The face of a push button: white with a soft edge, or light grey on dark.
pub fn bezel(e: El, t: &Theme) -> El {
    let (face, down) = if t.dark { (0.24, 0.34) } else { (1., 1.) };
    let edge = shade(0., 0., 0.5, if t.dark { 0.25 } else { 0.08 });
    let drop = shade(0.5, 2.5, 0., 0.3);
    let e = e.fill(Color::WHITE.alpha(face)).box_shadow(edge).box_shadow(drop);
    if t.dark {
        let lit = Shadow { x: 0., y: 0.5, blur: 0., spread: 0., color: Color::WHITE.alpha(0.12), inset: true };
        e.box_shadow(lit).press_fill(Color::WHITE.alpha(down))
    } else {
        e.press_fill(rgb(0xececec))
    }
}
/// The same shape in a color, a little lighter at the top.
pub fn tinted(e: El, color: Color) -> El {
    let glow = |y, blur, spread, a| Shadow { x: 0., y, blur, spread, color: color.alpha(a), inset: false };
    e.fill(color)
        .gradient(Color::WHITE.alpha(0.17), Color::WHITE.alpha(0.))
        .box_shadow(glow(0., 0., 0.5, 0.12))
        .box_shadow(glow(0.5, 2.5, 0., 0.3))
        .press_brightness(0.86)
}
/// Presses show at once, like everywhere on macOS.
pub fn prompt(e: El) -> El {
    e.press_motion(Curve::Instant, Curve::Instant).keyboard_focus_only()
}

pub struct Button {
    key: String,
    label: String,
    name: Option<String>,
    style: Style,
    size: Size,
    icon: Option<El>,
    destructive: bool,
    disabled: bool,
    help: Option<String>,
    acts: head::Acts,
}
/// A push button. `key` must be unique in its parent, `label` is its text.
pub fn button(key: impl Into<String>, label: impl Into<String>) -> Button {
    Button {
        key: key.into(),
        label: label.into(),
        name: None,
        style: Style::Bordered,
        size: Size::Regular,
        icon: None,
        destructive: false,
        disabled: false,
        help: None,
        acts: head::Acts::new(),
    }
}
impl Button {
    pub fn style(mut self, s: Style) -> Self {
        self.style = s;
        self
    }
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    /// Before the label.
    pub fn icon(mut self, e: El) -> Self {
        self.icon = Some(e);
        self
    }
    /// What screen readers say, for a button without text.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// Deletes or discards something: a red label, or all red when prominent.
    pub fn destructive(mut self, on: bool) -> Self {
        self.destructive = on;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// A tooltip.
    pub fn help(mut self, text: impl Into<String>) -> Self {
        self.help = Some(text.into());
        self
    }
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let edge = match self.size {
            Size::Mini => 6.,
            Size::Small => 8.,
            Size::Regular => 10.,
            Size::Large => 14.,
        };
        let tint = if self.destructive { t.red } else { t.accent };
        let boxed = matches!(self.style, Style::Bordered | Style::Prominent);
        let ink = match self.style {
            Style::Prominent => Color::WHITE,
            Style::Link => tint,
            _ if self.destructive => t.red,
            Style::Bordered => t.primary,
            Style::Borderless => t.secondary,
        };
        let mut e = soft(row().center().gap(5.).h(self.size.height()), self.size.radius());
        e = match self.style {
            Style::Bordered => bezel(e, t),
            Style::Prominent => tinted(e, tint),
            Style::Borderless => e.press_color(if self.destructive { ink.alpha(0.6) } else { t.primary }),
            Style::Link => e.press_color(ink.alpha(0.6)).cursor(Cursor::Pointer),
        };
        if boxed {
            e = e.px(if self.label.is_empty() { 7. } else { edge });
        }
        if let Some(i) = self.icon {
            e = e.child(i.color(ink));
        }
        if !self.label.is_empty() {
            e = e.child(text(self.label.clone()).font(self.size.font()).color(ink));
        }
        if self.disabled {
            e = e.layer_opacity(0.4);
        }
        if let Some(help) = self.help {
            e = e.help(help);
        }
        head::Button::new(prompt(focus_ring(e, t)))
            .label(self.name.unwrap_or(self.label))
            .disabled(self.disabled)
            .with_acts(self.acts)
            .build()
            .key(self.key)
    }
}

/// A button of the bottom bar: what it does, then the keys that do the same.
pub fn bar_button<S: 'static>(
    key: impl Into<String>,
    label: &str,
    keys: &[&str],
    t: &Theme,
    press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let label_el = text(label.to_string()).font(FOOTER).color(t.quiet);
    let caps = keys.iter().map(|k| key_cap::key_cap(k, t));
    // 7 between the label and the first cap, 4 between caps.
    let e = row().h(28.).px(6.).gap(7.).center_y().child(label_el);
    let e = if keys.is_empty() { e } else { e.child(row().gap(4.).children(caps)) };
    let e = focus_ring(quiet_button(e, t), t).keyboard_focus_only();
    head::Button::new(e).label(label).on_press(press).build().key(key.into())
}
