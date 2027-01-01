//! shadcn's HoverCard: a panel that shows while the pointer is on its trigger or on itself.
use super::*;
use gpui::{
    AnyElement, App, Context, ElementId, FocusHandle, IntoElement, ParentElement, Pixels,
    RenderOnce, Task, Window, div, prelude::*, px,
};
use std::time::Duration;

struct Hover {
    open: bool,
    timer: Option<Task<()>>,
    focus: FocusHandle,
    focused: bool,
}
impl Hover {
    fn go(&mut self, open: bool, wait: Duration, cx: &mut Context<Self>) {
        self.timer = None;
        if self.open == open {
            return;
        }
        let timer = cx.background_executor().timer(wait);
        self.timer = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| {
                this.open = open;
                cx.notify()
            });
        }));
    }
}

#[derive(IntoElement)]
pub struct HoverCard {
    id: ElementId,
    children: Vec<AnyElement>,
    side: PopupSide,
    align: PopupAlign,
    gap: Option<Pixels>,
    width: Option<Pixels>,
    wait: (Duration, Duration),
    content: Option<Box<dyn FnOnce(&mut Window, &mut App) -> AnyElement>>,
}

/// Its children are the trigger.
pub fn hover_card(id: impl Into<ElementId>) -> HoverCard {
    HoverCard {
        id: id.into(),
        children: vec![],
        side: PopupSide::Bottom,
        align: PopupAlign::Center,
        gap: None,
        width: Some(px(256.)),
        wait: (Duration::from_millis(700), Duration::from_millis(300)),
        content: None,
    }
}

impl HoverCard {
    pub fn side(mut self, side: PopupSide) -> Self {
        self.side = side;
        self
    }
    pub fn align(mut self, align: PopupAlign) -> Self {
        self.align = align;
        self
    }
    pub fn gap(mut self, gap: Pixels) -> Self {
        self.gap = Some(gap);
        self
    }
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
    /// As wide as its content.
    pub fn fit(mut self) -> Self {
        self.width = None;
        self
    }
    /// How many milliseconds it waits before it opens and closes.
    pub fn delays(mut self, open: u64, close: u64) -> Self {
        self.wait = (Duration::from_millis(open), Duration::from_millis(close));
        self
    }
    pub fn content<E: IntoElement>(
        mut self,
        draw: impl FnOnce(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content = Some(Box::new(move |window, cx| {
            draw(window, cx).into_any_element()
        }));
        self
    }
}
impl ParentElement for HoverCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for HoverCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "hover".into());
        let state = window.use_keyed_state(key, cx, |_, cx| Hover {
            open: false,
            timer: None,
            focus: cx.focus_handle(),
            focused: false,
        });
        let (open_wait, close_wait) = self.wait;
        let focus = state.read(cx).focus.clone();
        let focused = focus.contains_focused(window, cx) && window.last_input_was_keyboard();
        if focused != state.read(cx).focused {
            state.update(cx, |state, _| state.focused = focused);
            let state = state.clone();
            let wait = if focused { open_wait } else { close_wait };
            window.defer(cx, move |_, cx| {
                state.update(cx, |state, cx| state.go(focused, wait, cx))
            });
        }
        let t = cx.theme().clone();
        let arrow = t.swift();
        let hover = |state: &gpui::Entity<Hover>| {
            let state = state.clone();
            move |over: &bool, _: &mut Window, cx: &mut App| {
                let wait = if *over { open_wait } else { close_wait };
                state.update(cx, |state, cx| {
                    if *over || !state.focused {
                        state.go(*over, wait, cx)
                    }
                })
            }
        };
        let (width, content) = (self.width, self.content);
        let dismiss = state.clone();
        let card = floating("card")
            .open(state.read(cx).open)
            .side(self.side)
            .align(self.align)
            .gap(self.gap.unwrap_or(px(if arrow { 10. } else { 4. })))
            .arrow(arrow.then_some(PopupArrow::Beak))
            .without_focus()
            .on_hover(hover(&state))
            .on_dismiss(move |_, _, cx| dismiss.update(cx, |s, cx| s.go(false, Duration::ZERO, cx)))
            .content(move |_, window, cx| {
                div()
                    .p(px(16.))
                    .when_some(width, |el, width| el.w(width))
                    .children(content.map(|draw| draw(window, cx)))
            });
        div()
            .id(self.id)
            .relative()
            .flex_none()
            .track_focus(&focus.tab_stop(false))
            .on_hover(hover(&state))
            .children(self.children)
            .child(card)
    }
}
