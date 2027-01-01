//! A 1 wide line between things.
use super::*;
use gpui::{
    App, ElementId, IntoElement, RenderOnce, StyleRefinement, Styled, Window, div, prelude::*, px,
};
use gpui_base::StyledExt;

#[derive(IntoElement)]
pub struct Separator {
    vertical: bool,
    spoken: Option<ElementId>,
    style: StyleRefinement,
}

/// Fills the width.
pub fn separator() -> Separator {
    Separator {
        vertical: false,
        spoken: None,
        style: Default::default(),
    }
}
/// Fills the height of a row. In a centered row give it a height with `h()`.
pub fn separator_vertical() -> Separator {
    Separator {
        vertical: true,
        ..separator()
    }
}

impl Separator {
    /// Tell screen readers about it. By default it is only decoration.
    pub fn spoken(mut self, id: impl Into<ElementId>) -> Self {
        self.spoken = Some(id.into());
        self
    }
}
impl Styled for Separator {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Separator {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let line = div()
            .flex_none()
            .bg(cx.theme().color.border)
            .map(|el| match self.vertical {
                true => el.w(px(1.)).self_stretch(),
                false => el.h(px(1.)).w_full(),
            })
            .refine_style(&self.style);
        match self.spoken {
            None => line.into_any_element(),
            Some(id) => line
                .id(id)
                .role(gpui::Role::Splitter)
                .aria_orientation(if self.vertical {
                    gpui::Orientation::Vertical
                } else {
                    gpui::Orientation::Horizontal
                })
                .into_any_element(),
        }
    }
}
