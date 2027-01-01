//! shadcn's Card. In the Swift look it is the grouped box of System Settings.
use super::*;
use gpui::{
    AnyElement, App, IntoElement, ParentElement, Pixels, RenderOnce, StyleRefinement, Styled,
    Window, div, prelude::*, px,
};
use gpui_base::StyledExt;

enum Part {
    Header(CardHeader),
    Content(AnyElement),
    Footer(AnyElement, bool),
    Bleed(AnyElement),
}

/// Parts appear in the order they are added.
#[derive(IntoElement)]
pub struct Card {
    spacing: Option<Pixels>,
    small: bool,
    flush: (bool, bool),
    parts: Vec<Part>,
    style: StyleRefinement,
}

pub fn card() -> Card {
    Card {
        spacing: None,
        small: false,
        flush: (false, false),
        parts: vec![],
        style: Default::default(),
    }
}

impl Card {
    /// Less room around and between the parts.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    /// Room around and between the parts.
    pub fn spacing(mut self, spacing: Pixels) -> Self {
        self.spacing = Some(spacing);
        self
    }
    /// Leave out the room above the first part, for a picture there.
    pub fn flush_top(mut self) -> Self {
        self.flush.0 = true;
        self
    }
    pub fn flush_bottom(mut self) -> Self {
        self.flush.1 = true;
        self
    }
    pub fn header(mut self, header: CardHeader) -> Self {
        self.parts.push(Part::Header(header));
        self
    }
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.parts.push(Part::Content(content.into_any_element()));
        self
    }
    /// Without room at the sides. Round the corners of a picture at the top or bottom
    /// with [`card_radius`], as GPUI only clips to straight edges.
    pub fn bleed(mut self, content: impl IntoElement) -> Self {
        self.parts.push(Part::Bleed(content.into_any_element()));
        self
    }
    /// Usually buttons, next to each other.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.parts
            .push(Part::Footer(footer.into_any_element(), false));
        self
    }
    /// A footer with a line above it.
    pub fn footer_below_line(mut self, footer: impl IntoElement) -> Self {
        self.parts
            .push(Part::Footer(footer.into_any_element(), true));
        self
    }
}
impl Styled for Card {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The corner radius of a card, for pictures that reach its edge.
pub fn card_radius(t: &Theme) -> Pixels {
    t.pick(t.radius.lg, t.radius.xl)
}

#[derive(Default)]
pub struct CardHeader {
    title: Option<AnyElement>,
    description: Option<AnyElement>,
    action: Option<AnyElement>,
    line: bool,
}
pub fn card_header() -> CardHeader {
    CardHeader::default()
}
impl CardHeader {
    pub fn title(mut self, title: impl IntoElement) -> Self {
        self.title = Some(title.into_any_element());
        self
    }
    pub fn description(mut self, text: impl IntoElement) -> Self {
        self.description = Some(text.into_any_element());
        self
    }
    /// At the top right, such as a button.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
    /// A line below the header.
    pub fn line(mut self) -> Self {
        self.line = true;
        self
    }
}

pub fn card_title(title: impl IntoElement) -> Slot {
    slot(|el, t| {
        el.text_size(t.pick(t.text.sm, t.text.base).size)
            .line_height(t.pick(t.text.sm.line, px(16.)))
            .font_weight(SEMIBOLD)
    })
    .child(title)
}
pub fn card_description(text: impl IntoElement) -> Slot {
    slot(|el, t| {
        let text = t.pick(t.text.xs, t.text.sm);
        el.text_size(text.size)
            .line_height(text.line)
            .text_color(t.color.muted_foreground)
    })
    .child(text)
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let normal = match self.small {
            true => t.pick(12., 16.),
            false => t.pick(16., 24.),
        };
        let space = self.spacing.unwrap_or(px(normal));
        // The border takes no room, so its 1 is part of the padding.
        let edge = space + px(1.);
        let line = || div().h(px(1.)).w_full().flex_none().bg(t.color.border);
        let side = || div().w_full().min_w_0().px(edge);
        let parts = self.parts.into_iter().map(|part| match part {
            Part::Bleed(el) => div().w_full().px(px(1.)).child(el),
            Part::Content(el) => side().child(el),
            Part::Footer(el, false) => side().flex().items_center().child(el),
            Part::Footer(el, true) => div()
                .w_full()
                .child(line())
                .child(side().pt(space).flex().items_center().child(el)),
            Part::Header(header) => {
                let words = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(t.pick(2., 8.)))
                    .children(header.title.map(card_title))
                    .children(header.description.map(card_description));
                let row = side()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .child(words)
                    .children(header.action.map(|el| div().flex_none().child(el)));
                div()
                    .w_full()
                    .child(row)
                    .when(header.line, |el| el.child(div().pt(space).child(line())))
            }
        });
        let shadow = t.pick(Shadow::None, Shadow::Sm);
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(space)
            .pt(if self.flush.0 { px(1.) } else { edge })
            .pb(if self.flush.1 { px(1.) } else { edge })
            .text_color(t.color.card_foreground)
            .refine_style(&self.style)
            .child(
                plate(card_radius(t))
                    .bg(t.color.card)
                    .border(t.color.border)
                    .shadow(shadow),
            )
            .children(parts)
    }
}
