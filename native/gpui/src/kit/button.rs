//! shadcn's Button with all its variants and sizes, and the macOS push button.
use super::*;
use gpui::{
    AnyElement, App, ClickEvent, Corners, Edges, ElementId, FocusHandle, Hsla, IntoElement,
    ParentElement, Pixels, RenderOnce, SharedString, Styled, Window, div, prelude::*, px,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ButtonVariant {
    #[default]
    Default,
    Destructive,
    Outline,
    Secondary,
    Ghost,
    Link,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ButtonSize {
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

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    variant: ButtonVariant,
    size: ButtonSize,
    icon: Option<Icon>,
    label: Option<SharedString>,
    trailing: Option<Icon>,
    children: Vec<AnyElement>,
    name: Option<SharedString>,
    disabled: bool,
    invalid: bool,
    open: Option<bool>,
    quiet: bool,
    picked: bool,
    corners: Option<Corners<Pixels>>,
    borders: Option<Edges<Pixels>>,
    tight: bool,
    ringless: bool,
    focus: Option<FocusHandle>,
    fit: Option<(Type, Pixels, Pixels)>,
    click: Option<Click>,
}

pub fn button(id: impl Into<ElementId>) -> Button {
    Button {
        id: id.into(),
        variant: Default::default(),
        size: Default::default(),
        icon: None,
        label: None,
        trailing: None,
        children: vec![],
        name: None,
        disabled: false,
        invalid: false,
        open: None,
        quiet: false,
        picked: false,
        corners: None,
        borders: None,
        tight: false,
        ringless: false,
        focus: None,
        fit: None,
        click: None,
    }
}

impl Button {
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }
    /// An icon in front of the label, or alone in an icon size.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn trailing(mut self, icon: Icon) -> Self {
        self.trailing = Some(icon);
        self
    }
    /// What screen readers call it. Needed for buttons without a label.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    /// It keeps its hover look while the menu it opened is there.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }
    /// Gray until the pointer is over it, for icons that should not stand out.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }
    /// On a picked row, where the usual color under the pointer would not show.
    pub fn on_picked(mut self, picked: bool) -> Self {
        self.picked = picked;
        self
    }
    /// For joined buttons: the corners that stay round, and the sides with a border.
    pub fn joined(mut self, corners: Corners<Pixels>, borders: Edges<Pixels>) -> Self {
        self.corners = Some(corners);
        self.borders = Some(borders);
        self
    }
    /// Less room at the sides and around the icon, as in a pagination.
    pub fn tight(mut self) -> Self {
        self.tight = true;
        self
    }
    /// The group's size. An icon button stays one.
    pub(super) fn size_in_group(mut self, size: ButtonSize) -> Self {
        use ButtonSize::*;
        let icon = matches!(self.size, IconXs | IconSm | Icon | IconLg);
        self.size = match size {
            Xs | IconXs if icon => IconXs,
            Sm | IconSm if icon => IconSm,
            Default | Icon if icon => Icon,
            Lg | IconLg if icon => IconLg,
            size => size,
        };
        self
    }
    /// Leave the focus ring to a group, which draws it above the buttons beside it.
    pub(super) fn ringless(mut self) -> Self {
        self.ringless = true;
        self
    }
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    /// Another text size, padding at the sides and icon size than its size has.
    pub fn fit(mut self, text: Type, side: Pixels, icon: Pixels) -> Self {
        self.fit = Some((text, side, icon));
        self
    }
    pub fn on_click(mut self, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.click = Some(Box::new(run));
        self
    }
}
impl ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

/// Everything about a button that depends on its variant and state.
struct Skin {
    background: Hsla,
    text: Hsla,
    border: Hsla,
    shadow: Shadow,
}

fn skin(t: &Theme, variant: ButtonVariant, over: bool, down: bool) -> Skin {
    use ButtonVariant::*;
    let c = &t.color;
    let none = clear();
    let skin = |background, text, border, shadow| Skin {
        background,
        text,
        border,
        shadow,
    };
    if t.swift() {
        // Filled macOS buttons darken while pressed and ignore the pointer otherwise.
        let press = |color: Hsla| {
            let toward = if t.dark {
                t.color.foreground
            } else {
                gpui::black()
            };
            if down {
                mix(toward.alpha(1.), color, 0.12).alpha(color.a.max(0.12))
            } else {
                color
            }
        };
        let quiet = if down {
            c.pressed
        } else if over {
            c.control
        } else {
            none
        };
        return match variant {
            Default => skin(press(c.primary), c.primary_foreground, none, Shadow::Xs),
            Destructive => skin(press(c.secondary), c.destructive, c.border, Shadow::Xs),
            Outline => skin(
                press(c.secondary),
                c.secondary_foreground,
                c.border,
                Shadow::Xs,
            ),
            Secondary => skin(
                if down { c.pressed } else { c.control },
                c.foreground,
                none,
                Shadow::None,
            ),
            Ghost => skin(quiet, c.foreground, none, Shadow::None),
            Link => skin(none, c.primary, none, Shadow::None),
        };
    }
    let hover = |rest: Hsla, over_color: Hsla| if over { over_color } else { rest };
    match variant {
        Default => skin(
            hover(c.primary, c.primary.opacity(0.9)),
            c.primary_foreground,
            none,
            Shadow::None,
        ),
        Destructive => skin(
            hover(
                c.destructive.opacity(t.mode(1., 0.6)),
                c.destructive.opacity(0.9),
            ),
            gpui::white(),
            none,
            Shadow::None,
        ),
        Outline => skin(
            if t.dark {
                c.input.opacity(if over { 0.5 } else { 0.3 })
            } else {
                hover(c.background, c.accent)
            },
            hover(c.foreground, c.accent_foreground),
            t.mode(c.border, c.input),
            Shadow::Xs,
        ),
        Secondary => skin(
            hover(c.secondary, c.secondary.opacity(0.8)),
            c.secondary_foreground,
            none,
            Shadow::None,
        ),
        Ghost => skin(
            hover(c.accent.opacity(0.), c.accent.opacity(t.mode(1., 0.5))),
            hover(c.foreground, c.accent_foreground),
            none,
            Shadow::None,
        ),
        Link => skin(none, c.primary, none, Shadow::None),
    }
}

/// Height, side padding, side padding next to an icon, gap, icon size.
fn metrics(t: &Theme, size: ButtonSize) -> (Pixels, f32, f32, f32, f32) {
    use ButtonSize::*;
    let h = t.height;
    let shadcn = match size {
        Xs => (h.xs, 8., 6., 4., 12.),
        Sm => (h.sm, 12., 10., 6., 16.),
        Default => (h.md, 16., 12., 8., 16.),
        Lg => (h.lg, 24., 16., 8., 16.),
        IconXs => (h.xs, 0., 0., 0., 12.),
        IconSm => (h.sm, 0., 0., 0., 16.),
        Icon => (h.md, 0., 0., 0., 16.),
        IconLg => (h.lg, 0., 0., 0., 16.),
    };
    if !t.swift() {
        return shadcn;
    }
    match size {
        Xs => (h.xs, 7., 6., 3., 11.),
        Sm => (h.sm, 9., 8., 4., 13.),
        Default => (h.md, 12., 10., 5., 14.),
        Lg => (h.lg, 16., 13., 6., 16.),
        _ => shadcn,
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let own = own_focus(self.id.clone(), window, cx);
        let focus = self.focus.unwrap_or(own);
        let (state, mut now) = feel(self.id.clone(), Some(&focus), window, cx);
        if self.disabled {
            now = Feel::default();
        }
        let t = cx.theme().clone();
        let link = self.variant == ButtonVariant::Link;
        let open = self.open == Some(true);
        let mut skin = skin(&t, self.variant, now.over || open, now.down);
        if self.quiet && self.variant == ButtonVariant::Ghost && !now.over && !open {
            skin.text = t.color.muted_foreground;
        }
        if self.picked && self.variant == ButtonVariant::Ghost && (now.over || open) {
            skin.background = if now.down {
                t.color.pressed
            } else {
                t.color.control
            };
        }
        let (height, mut wide, mut tight, mut gap, mut glyph) = metrics(&t, self.size);
        if self.tight {
            (wide, tight, gap) = t.pick((8., 8., 3.), (10., 10., 4.));
        }
        let square = wide == 0.;
        let mut text = match self.size {
            ButtonSize::Xs => t.text.xs,
            ButtonSize::Sm if t.swift() => t.text.xs,
            _ => t.text.sm,
        };
        if let Some((other, side, icon)) = self.fit {
            (text, glyph) = (other, f32::from(icon));
            (wide, tight) = (f32::from(side), f32::from(side));
        }
        let quick = t.quick();
        // Pressed macOS buttons change at once.
        let background = if now.down {
            skin.background
        } else {
            toward(
                self.id.clone(),
                "bg",
                skin.background,
                quick.clone(),
                window,
                cx,
            )
        };
        let color = toward(
            self.id.clone(),
            "text",
            skin.text,
            quick.clone(),
            window,
            cx,
        );
        // As in the shadcn source, an invalid control has a red border and a ring with the focus.
        let lit = now.ring;
        let amount = toward(
            self.id.clone(),
            "ring",
            f32::from(lit as u8),
            quick,
            window,
            cx,
        );
        let destructive = self.variant == ButtonVariant::Destructive && !t.swift();
        let mut line = skin.border;
        if self.invalid || now.ring && destructive {
            line = t.color.destructive;
        } else if now.ring {
            line = t.color.ring;
        }
        let (ring_color, ring_width) = ring(&t, self.invalid || destructive, amount);
        let radius = t.pick(
            // Small macOS buttons have proportionally smaller corners.
            px(f32::from(height) / 4.),
            t.radius.md,
        );
        let mut shape = plate(self.corners.unwrap_or(Corners::all(radius)))
            .bg(background)
            .border(line)
            .shadow(skin.shadow);
        if amount > 0. && !self.ringless {
            shape = shape.ring(ring_color, ring_width);
        }
        if let Some(borders) = self.borders {
            shape = shape.border_widths(borders);
        }
        let name = self.name.or_else(|| self.label.clone());
        let base = div()
            .id(self.id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(height)
            .gap(px(gap))
            .when(square, |el| el.w(height))
            .when(!square, |el| {
                el.pl(px(if self.icon.is_some() { tight } else { wide }))
                    .pr(px(if self.trailing.is_some() { tight } else { wide }))
            })
            .text_size(text.size)
            .line_height(text.line)
            .font_weight(t.pick(gpui::FontWeight::NORMAL, MEDIUM))
            .text_color(color)
            .whitespace_nowrap()
            .role(gpui::Role::Button)
            .when_some(name, |el, name| el.aria_label(name))
            .when_some(self.open, |el, open| el.aria_expanded(open))
            .when(self.disabled, |el| el.opacity(0.5))
            .when(!self.disabled, |el| el.track_focus(&focus).feel(&state));
        base.child(shape)
            .children(self.icon.map(|icon| icon.draw(px(glyph), color)))
            .children(self.label.map(|label| {
                div()
                    .relative()
                    .child(label)
                    // CSS puts the underline 4 below the text.
                    .when(link && now.over, |el| {
                        let line = div().absolute().left_0().right_0().h(px(1.)).bg(color);
                        el.child(line.bottom(px(-1.)))
                    })
            }))
            .children(self.children)
            .children(self.trailing.map(|icon| icon.draw(px(glyph), color)))
            .when_some(self.click.filter(|_| !self.disabled), |el, click| {
                el.on_click(click)
            })
    }
}
