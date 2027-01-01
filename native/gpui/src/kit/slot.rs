//! A plain part of a component, such as the title of a card: a div with the look's style,
//! which can be styled further where it is used.
use super::theme::{Theme, Themed};
use gpui::{
    AnyElement, App, Div, IntoElement, ParentElement, RenderOnce, StyleRefinement, Styled, Window,
    div,
};
use gpui_base::StyledExt;

type Look = Box<dyn FnOnce(Div, &Theme) -> Div>;

#[derive(IntoElement)]
pub struct Slot {
    look: Look,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

pub fn slot(look: impl FnOnce(Div, &Theme) -> Div + 'static) -> Slot {
    Slot {
        look: Box::new(look),
        style: Default::default(),
        children: vec![],
    }
}

impl Styled for Slot {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl ParentElement for Slot {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}
impl RenderOnce for Slot {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        (self.look)(div(), cx.theme())
            .refine_style(&self.style)
            .children(self.children)
    }
}
