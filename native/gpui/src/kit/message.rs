//! shadcn's Message: who said something, and everything that belongs to it.
use super::*;
use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, Styled, Window, div,
    prelude::*, px,
};

#[derive(IntoElement)]
pub struct Message {
    id: ElementId,
    end: bool,
    plain: bool,
    avatar: Option<AnyElement>,
    header: Option<AnyElement>,
    footer: Option<AnyElement>,
    children: Vec<AnyElement>,
}

/// Its children are bubbles, attachments and the like, one below the other.
pub fn message(id: impl Into<ElementId>) -> Message {
    Message {
        id: id.into(),
        end: false,
        plain: false,
        avatar: None,
        header: None,
        footer: None,
        children: vec![],
    }
}

impl Message {
    /// On the side of the person who writes. Call `end()` on its bubbles too.
    pub fn end(mut self) -> Self {
        self.end = true;
        self
    }
    /// Header and footer line up with a ghost bubble, which has no padding.
    pub fn plain(mut self) -> Self {
        self.plain = true;
        self
    }
    /// A picture of the person. An empty `div()` keeps its place free, for the messages
    /// above the last one of a group.
    pub fn avatar(mut self, avatar: impl IntoElement) -> Self {
        self.avatar = Some(avatar.into_any_element());
        self
    }
    /// The name of the person.
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }
    /// Such as "Delivered", or buttons.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }
}
impl ParentElement for Message {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Message {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let rtl = rtl(cx);
        let end = self.end != rtl;
        let small = t.text.xs;
        let side = if self.plain { px(0.) } else { px(12.) };
        let note = |el: AnyElement| {
            div()
                .flow(rtl)
                .items_center()
                .max_w_full()
                .min_w_0()
                .px(side)
                .text_size(small.size)
                .line_height(small.line)
                .font_weight(MEDIUM)
                .text_color(t.color.muted_foreground)
                .child(el)
        };
        let footed = self.footer.is_some();
        let avatar = self.avatar.map(|avatar| {
            div()
                .relative()
                .flex()
                .flex_none()
                .justify_center()
                .self_end()
                .min_w(t.pick(px(28.), px(32.)))
                // Beside the bubble, not its footer.
                .when(footed, |el| el.bottom(t.pick(px(22.), px(32.))))
                .child(avatar)
        });
        div()
            .id(self.id)
            .relative()
            .flow(end)
            .w_full()
            .min_w_0()
            .gap(px(8.))
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .role(gpui::Role::Article)
            .children(avatar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(t.pick(px(6.), px(10.)))
                    .when(end, |el| el.items_end())
                    .when(!end, |el| el.items_start())
                    .children(self.header.map(note))
                    .children(self.children)
                    .children(self.footer.map(note)),
            )
    }
}

/// Messages in a row by the same person, closer together.
pub fn message_group() -> MessageGroup {
    MessageGroup { children: vec![] }
}
#[derive(IntoElement)]
pub struct MessageGroup {
    children: Vec<AnyElement>,
}
impl ParentElement for MessageGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}
impl RenderOnce for MessageGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(cx.theme().pick(px(4.), px(8.)))
            .children(self.children)
    }
}
