//! What a page or list shows when it has nothing: a picture, a title, a line of text and
//! something to do about it.
use super::*;
use gpui::{
    AnyElement, App, Hsla, IntoElement, ParentElement, RenderOnce, StyleRefinement, Styled, Window,
    div, prelude::*, px,
};
use gpui_base::StyledExt;

/// Fills its parent and centers its parts.
#[derive(IntoElement)]
pub struct Empty {
    outline: bool,
    background: Hsla,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

pub fn empty() -> Empty {
    Empty {
        outline: false,
        background: clear(),
        style: Default::default(),
        children: vec![],
    }
}

impl Empty {
    /// A dashed border, such as around a place to drop files.
    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }
    pub fn fill(mut self, color: Hsla) -> Self {
        self.background = color;
        self
    }
}
impl Styled for Empty {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl ParentElement for Empty {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Empty {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let mut shape = plate(t.radius.lg).bg(self.background).dashed();
        if self.outline {
            shape = shape.border(t.pick(t.color.input, t.color.border));
        }
        div()
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(t.pick(16., 24.)))
            .p(px(t.pick(32., 48.)))
            .text_center()
            .refine_style(&self.style)
            .child(shape)
            .children(self.children)
    }
}

/// The picture, title and description.
pub fn empty_header() -> Slot {
    slot(|el, t| {
        el.flex()
            .flex_col()
            .items_center()
            .w_full()
            .max_w(px(384.))
            .gap(px(t.pick(4., 8.)))
            .text_center()
    })
}

/// A large symbol in the Swift look, and a symbol on a tile in the shadcn look.
pub fn empty_icon(icon: Icon) -> Slot {
    slot(move |el, t| {
        let el = el
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .mb(px(8.));
        if t.swift() {
            return el.child(icon.draw(px(40.), t.color.muted_foreground));
        }
        el.size(px(40.))
            .child(plate(t.radius.lg).bg(t.color.muted))
            .child(icon.draw(px(24.), t.color.foreground))
    })
}

/// Any other picture, such as an avatar.
pub fn empty_media(media: impl IntoElement) -> Slot {
    slot(|el, _| {
        el.flex()
            .flex_none()
            .items_center()
            .justify_center()
            .mb(px(8.))
    })
    .child(media)
}

pub fn empty_title(title: impl IntoElement) -> Slot {
    slot(|el, t| {
        el.w_full()
            .text_size(t.text.lg.size)
            .line_height(t.text.lg.line)
            .font_weight(t.pick(gpui::FontWeight::BOLD, MEDIUM))
    })
    .child(title)
}

pub fn empty_description(text: impl IntoElement) -> Slot {
    slot(|el, t| {
        el.w_full()
            .text_size(t.text.sm.size)
            .line_height(t.pick(t.text.sm.line, px(22.75)))
            .text_color(t.color.muted_foreground)
    })
    .child(text)
}

/// Buttons, a field or links below the header, in a column. Use `flex_row()` for a row.
pub fn empty_content() -> Slot {
    slot(|el, t| {
        el.flex()
            .flex_col()
            .items_center()
            .justify_center()
            .w_full()
            .max_w(px(384.))
            .gap(px(t.pick(10., 16.)))
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
    })
}
