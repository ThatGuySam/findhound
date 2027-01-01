//! A box that tells something important, in place. Not a dialog, see [`super::AlertDialog`].
use super::*;
use gpui::{
    AnyElement, App, ElementId, Hsla, IntoElement, RenderOnce, StyleRefinement, Styled, Window,
    div, prelude::*, px,
};
use gpui_base::StyledExt;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum AlertVariant {
    #[default]
    Default,
    Destructive,
    /// Any color, for the background, border and text.
    Tint(Hsla),
}

#[derive(IntoElement)]
pub struct Alert {
    id: ElementId,
    variant: AlertVariant,
    icon: Option<Icon>,
    title: Option<AnyElement>,
    description: Option<AnyElement>,
    action: Option<AnyElement>,
    style: StyleRefinement,
}

pub fn alert(id: impl Into<ElementId>) -> Alert {
    Alert {
        id: id.into(),
        variant: Default::default(),
        icon: None,
        title: None,
        description: None,
        action: None,
        style: Default::default(),
    }
}

impl Alert {
    pub fn variant(mut self, variant: AlertVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// One line.
    pub fn title(mut self, title: impl IntoElement) -> Self {
        self.title = Some(title.into_any_element());
        self
    }
    /// Text, or a column with a list in it.
    pub fn description(mut self, text: impl IntoElement) -> Self {
        self.description = Some(text.into_any_element());
        self
    }
    /// A small button at the end.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}
impl Styled for Alert {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Alert {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let c = &t.color;
        let tint = |color: Hsla| {
            let text = mix(c.foreground.alpha(1.), color, t.mode(0.6, 0.8));
            (
                mix(color, c.background, t.mode(0.08, 0.18)),
                mix(color, c.background, t.mode(0.3, 0.4)),
                text,
                text.opacity(0.9),
            )
        };
        // Background, border, title and description.
        let (background, line, text, quiet) = match (self.variant, t.swift()) {
            (AlertVariant::Tint(color), _) => tint(color),
            (AlertVariant::Destructive, true) => {
                let (background, line, _, _) = tint(c.destructive);
                (background, line, c.foreground, c.quiet)
            }
            (AlertVariant::Default, _) => (c.card, c.border, c.card_foreground, c.muted_foreground),
            (AlertVariant::Destructive, false) => {
                let red = c.destructive;
                (c.card, c.border, red, red.opacity(0.9))
            }
        };
        let mark = match (self.variant, t.swift()) {
            (AlertVariant::Destructive, true) => c.destructive,
            (AlertVariant::Default, true) => c.primary,
            _ => text,
        };
        let body = t.pick(t.text.xs.size, t.text.sm.size);
        let words = div()
            .flex()
            .flex_1()
            .min_w_0()
            .flex_col()
            .gap(px(2.))
            .children(self.title.map(|title| {
                div()
                    .font_weight(t.pick(SEMIBOLD, MEDIUM))
                    .truncate()
                    .child(title)
            }))
            .children(self.description.map(|text| {
                div()
                    .text_size(body)
                    .line_height(px(t.pick(15., 22.75)))
                    .text_color(quiet)
                    .child(text)
            }));
        let middle = (t.text.sm.line - px(16.)) / 2.;
        div()
            .id(self.id)
            .role(gpui::Role::Alert)
            .relative()
            .flex()
            .items_start()
            .w_full()
            .gap(px(t.pick(10., 12.)))
            .px(px(t.pick(12., 17.)))
            .py(px(t.pick(10., 13.)))
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .text_color(text)
            .refine_style(&self.style)
            .child(plate(t.radius.lg).bg(background).border(line))
            // Centered on the first line.
            .children(
                self.icon
                    .map(|icon| icon.draw(px(16.), mark).relative().top(middle)),
            )
            .child(words)
            .children(
                self.action
                    .map(|el| div().flex_none().self_center().child(el)),
            )
    }
}
