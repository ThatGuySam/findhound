//! shadcn's Badge, and the small tinted states of the Swift app.
use super::*;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, Hsla, IntoElement, ParentElement, RenderOnce,
    SharedString, Window, div, prelude::*, px,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum BadgeVariant {
    #[default]
    Default,
    Secondary,
    Destructive,
    Outline,
    Ghost,
    Link,
    /// Something is open or fine: a green dot.
    Good,
    /// Something needs a look: a warning triangle.
    Warning,
    /// Any color, as a light background with text that stays readable on it.
    Tint(Hsla),
}

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Badge {
    label: SharedString,
    variant: BadgeVariant,
    lead: Option<AnyElement>,
    icon: Option<Icon>,
    trailing: Option<Icon>,
    children: Vec<AnyElement>,
    small: bool,
    invalid: bool,
    click: Option<(ElementId, Click)>,
}

pub fn badge(label: impl Into<SharedString>) -> Badge {
    Badge {
        label: label.into(),
        variant: Default::default(),
        lead: None,
        icon: None,
        trailing: None,
        children: vec![],
        small: false,
        invalid: false,
        click: None,
    }
}

impl Badge {
    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn trailing(mut self, icon: Icon) -> Self {
        self.trailing = Some(icon);
        self
    }
    /// Anything in front of the label, such as a spinner.
    pub fn lead(mut self, lead: impl IntoElement) -> Self {
        self.lead = Some(lead.into_any_element());
        self
    }
    /// 18 high, for a badge within a line of details. Swift badges are 16 high anyway.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    /// Makes it a link, with its hover look and a focus ring.
    pub fn on_click(
        mut self,
        id: impl Into<ElementId>,
        run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.click = Some((id.into(), Box::new(run)));
        self
    }
}
/// Children come after the label.
impl ParentElement for Badge {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

/// Background, text, border.
fn skin(t: &Theme, variant: BadgeVariant, over: bool) -> (Hsla, Hsla, Hsla) {
    use BadgeVariant::*;
    let c = &t.color;
    let none = clear();
    let tint = |color: Hsla| {
        (
            color.opacity(if over { 0.22 } else { 0.15 }),
            mix(c.foreground, color, 0.35),
            none,
        )
    };
    let lit = |color: Hsla, share: f32| if over { color.opacity(share) } else { color };
    let quiet = if over { c.accent } else { none };
    let on_quiet = if over {
        c.accent_foreground
    } else {
        c.foreground
    };
    match (variant, t.swift()) {
        (Tint(color), _) => tint(color),
        (Good, true) => tint(c.green),
        (Warning, true) => tint(c.orange),
        (Destructive, true) => tint(c.destructive),
        (Secondary, true) => (if over { c.pressed } else { c.control }, c.foreground, none),
        (Default, _) => (lit(c.primary, 0.9), c.primary_foreground, none),
        (Secondary | Good, _) => (lit(c.secondary, 0.9), c.secondary_foreground, none),
        (Destructive, false) => (
            c.destructive
                .opacity(if over { 0.9 } else { t.mode(1., 0.6) }),
            gpui::white(),
            none,
        ),
        (Warning, false) => (quiet, c.destructive, c.border),
        (Outline, _) => (quiet, on_quiet, c.border),
        (Ghost, _) => (quiet, on_quiet, none),
        (Link, _) => (none, c.primary, none),
    }
}

impl RenderOnce for Badge {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let (id, click) = match self.click {
            Some((id, click)) => (Some(id), Some(click)),
            None => (None, None),
        };
        let touch = id.clone().map(|id| {
            let focus = own_focus(id.clone(), window, cx);
            let (state, now) = feel(id, Some(&focus), window, cx);
            (focus, state, now)
        });
        let now = touch.as_ref().map(|t| t.2).unwrap_or_default();
        let (mut background, mut text, mut line) = skin(&t, self.variant, now.over);
        let mut amount = f32::from((now.ring || self.invalid) as u8);
        if let Some(id) = &id {
            let quick = t.quick();
            background = toward(id.clone(), "bg", background, quick.clone(), window, cx);
            text = toward(id.clone(), "text", text, quick.clone(), window, cx);
            amount = toward(id.clone(), "ring", amount, quick, window, cx);
        }
        let bad = self.invalid || self.variant == BadgeVariant::Destructive && !t.swift();
        if now.ring || self.invalid {
            line = if bad {
                t.color.destructive
            } else {
                t.color.ring
            };
        }
        let mut shape = plate(t.pick(px(5.), px(99.))).bg(background).border(line);
        if amount > 0. {
            let (color, width) = ring(&t, bad, amount);
            shape = shape.ring(color, width);
        }
        let (height, side) = match (t.swift(), self.small) {
            (true, _) => (16., 5.),
            (false, true) => (18., 7.),
            (false, false) => (22., 9.),
        };
        let glyph = px(t.pick(10., 12.));
        let lead = match self.variant {
            BadgeVariant::Good if self.icon.is_none() => Some(
                div()
                    .size(px(t.pick(7., 6.)))
                    .flex_none()
                    .rounded_full()
                    .bg(t.pick(text, t.color.green))
                    .into_any_element(),
            ),
            BadgeVariant::Warning if self.icon.is_none() => {
                let icon = t.pick(Icon::TriangleAlertFill, Icon::TriangleAlert);
                Some(icon.draw(glyph, text).into_any_element())
            }
            _ => None,
        };
        let underline = self.variant == BadgeVariant::Link && now.over;
        div()
            .id(id.unwrap_or_else(|| ElementId::Name(self.label.clone())))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(height))
            .px(px(side))
            .gap(px(t.pick(3., 4.)))
            .text_size(t.pick(px(10.5), t.text.xs.size))
            .line_height(t.text.xs.line)
            .font_weight(t.pick(SEMIBOLD, MEDIUM))
            .text_color(text)
            .whitespace_nowrap()
            .child(shape)
            .children(lead)
            .children(self.lead)
            .children(self.icon.map(|icon| icon.draw(glyph, text)))
            .child(
                div()
                    .relative()
                    .child(self.label.clone())
                    .when(underline, |el| {
                        let line = div().absolute().left_0().right_0().h(px(1.)).bg(text);
                        el.child(line.bottom(px(-1.)))
                    }),
            )
            .children(self.children)
            .children(self.trailing.map(|icon| icon.draw(glyph, text)))
            .when_some(touch, |el, (focus, state, _)| {
                el.role(gpui::Role::Link)
                    .aria_label(self.label)
                    .track_focus(&focus)
                    .feel(&state)
            })
            .when_some(click, |el, click| el.on_click(click))
    }
}
