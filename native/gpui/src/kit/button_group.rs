//! Buttons, text and fields that touch and share their borders.
use super::*;
use gpui::{
    AnyElement, App, Bounds, Corners, Edges, ElementId, FocusHandle, IntoElement, Pixels,
    RenderOnce, Window, canvas, div, prelude::*, px,
};
use std::{cell::Cell, rc::Rc};

type Join = Box<dyn FnOnce(Corners<Pixels>, Edges<Pixels>) -> AnyElement>;
enum Part {
    Button(Button),
    Joined(Join),
    Text(AnyElement),
    Separator,
    Group(ButtonGroup),
}

#[derive(IntoElement)]
pub struct ButtonGroup {
    id: ElementId,
    vertical: bool,
    size: ButtonSize,
    parts: Vec<Part>,
}

pub fn button_group(id: impl Into<ElementId>) -> ButtonGroup {
    ButtonGroup {
        id: id.into(),
        vertical: false,
        size: Default::default(),
        parts: vec![],
    }
}

impl ButtonGroup {
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    /// The size of its buttons, which decides the radius of the outer corners.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }
    /// The group gives the button its focus handle and its corners.
    pub fn button(mut self, button: Button) -> Self {
        self.parts.push(Part::Button(button));
        self
    }
    /// A label with a muted background. Takes icons and text.
    pub fn text(mut self, content: impl IntoElement) -> Self {
        self.parts.push(Part::Text(content.into_any_element()));
        self
    }
    /// A line between two filled buttons, which have no border.
    pub fn separator(mut self) -> Self {
        self.parts.push(Part::Separator);
        self
    }
    /// Anything else, such as an input. It gets the corners to round and its borders.
    pub fn joined<E: IntoElement>(
        mut self,
        draw: impl FnOnce(Corners<Pixels>, Edges<Pixels>) -> E + 'static,
    ) -> Self {
        let draw = |corners, borders| draw(corners, borders).into_any_element();
        self.parts.push(Part::Joined(Box::new(draw)));
        self
    }
    /// Groups in a group stand apart.
    pub fn group(mut self, group: ButtonGroup) -> Self {
        self.parts.push(Part::Group(group));
        self
    }
}

impl RenderOnce for ButtonGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let (xs, sm, md, lg) = (t.height.xs, t.height.sm, t.height.md, t.height.lg);
        let height = match self.size {
            ButtonSize::Xs | ButtonSize::IconXs => xs,
            ButtonSize::Sm | ButtonSize::IconSm => sm,
            ButtonSize::Default | ButtonSize::Icon => md,
            ButtonSize::Lg | ButtonSize::IconLg => lg,
        };
        let radius = t.pick(height / 4., t.radius.md);
        let apart = self.parts.iter().any(|p| matches!(p, Part::Group(_)));
        let last = self.parts.len().saturating_sub(1);
        let vertical = self.vertical;
        let (none, line) = (px(0.), px(1.));
        let shape = |i: usize| {
            let first = apart || i == 0;
            let last = apart || i == last;
            let corner = |yes: bool| if yes { radius } else { none };
            let side = |yes: bool| if yes { line } else { none };
            // Only the first one draws the border it shares with the next.
            let corners = Corners {
                top_left: corner(first),
                top_right: corner(if vertical { first } else { last }),
                bottom_right: corner(last),
                bottom_left: corner(if vertical { last } else { first }),
            };
            let borders = Edges {
                top: side(!vertical || first),
                left: side(vertical || first),
                right: line,
                bottom: line,
            };
            (corners, borders)
        };
        // Where the focused button is. Its ring has to cover the buttons after it, so the
        // group draws it at the end.
        let place: Rc<Cell<Option<(Bounds<Pixels>, Corners<Pixels>)>>> = Default::default();
        let id = self.id.clone();
        let mut parts = vec![];
        for (i, part) in self.parts.into_iter().enumerate() {
            let (corners, borders) = shape(i);
            parts.push(match part {
                Part::Group(group) => group.into_any_element(),
                Part::Joined(draw) => draw(corners, borders),
                Part::Separator => {
                    let line = if vertical {
                        separator()
                    } else {
                        separator_vertical()
                    };
                    line.bg(t.pick(t.color.border, t.color.input))
                        .into_any_element()
                }
                Part::Text(content) => {
                    let plate = plate(corners)
                        .bg(t.color.muted)
                        .border(t.color.border)
                        .border_widths(borders)
                        .shadow(t.pick(Shadow::None, Shadow::Xs));
                    div()
                        .relative()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(8.))
                        .min_h(height)
                        .px(px(t.pick(10., 17.)))
                        .text_size(t.text.sm.size)
                        .line_height(t.text.sm.line)
                        .font_weight(t.pick(gpui::FontWeight::NORMAL, MEDIUM))
                        .child(plate)
                        .child(content)
                        .into_any_element()
                }
                Part::Button(button) => {
                    let key = ElementId::NamedInteger(format!("{id:?}").into(), i as u64);
                    let focus: FocusHandle = own_focus(key, window, cx);
                    let (spot, mine) = (place.clone(), focus.clone());
                    let button = button
                        .size_in_group(self.size)
                        .joined(corners, borders)
                        .ringless()
                        .track_focus(&focus);
                    let find = canvas(
                        move |bounds, window, _| {
                            if mine.is_focused(window) && window.last_input_was_keyboard() {
                                spot.set(Some((bounds, corners)))
                            }
                        },
                        |_, _, _, _| (),
                    );
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .child(button)
                        .child(find.absolute().inset_0())
                        .into_any_element()
                }
            });
        }
        let (color, width) = ring(&t, false, 1.);
        let top = canvas(
            |_, _, _| (),
            move |_, _, window, cx| {
                if let Some((bounds, corners)) = place.take() {
                    let ring = plate(corners).ring(color, width);
                    ring.paint_at(bounds, window, cx)
                }
            },
        );
        div()
            .id(self.id)
            .role(gpui::Role::Group)
            .relative()
            .flex()
            .flex_none()
            .when(vertical, |el| el.flex_col())
            // As wide or high as its parts, also in a parent that stretches.
            .self_start()
            .when(apart, |el| el.gap(px(8.)))
            .children(parts)
            .child(top.absolute().inset_0())
    }
}
