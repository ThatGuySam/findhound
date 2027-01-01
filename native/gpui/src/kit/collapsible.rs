//! One part that can be hidden, with any trigger. shadcn's appears at once. In the Swift look
//! it opens like a disclosure group.
use super::dialog::{Changed, Door, door, part_id};
use super::*;
use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, Pixels, RenderOnce, Styled, Window,
    div, prelude::*, px,
};
use gpui_base::MotionReveal;
use std::rc::Rc;

type Build = Box<dyn FnOnce(Door, &mut Window, &mut App) -> AnyElement>;

#[derive(IntoElement)]
pub struct Collapsible {
    id: ElementId,
    open: Option<bool>,
    start: bool,
    changed: Option<Changed>,
    animated: Option<bool>,
    gap: Pixels,
    trigger: Option<Build>,
    content: Vec<AnyElement>,
    always: Vec<AnyElement>,
}

/// Children are what hides.
pub fn collapsible(id: impl Into<ElementId>) -> Collapsible {
    Collapsible {
        id: id.into(),
        open: None,
        start: false,
        changed: None,
        animated: None,
        gap: px(0.),
        trigger: None,
        content: vec![],
        always: vec![],
    }
}
impl Collapsible {
    /// Keep the state yourself. Without this it remembers.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }
    pub fn default_open(mut self, open: bool) -> Self {
        self.start = open;
        self
    }
    pub fn on_open_change(mut self, run: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.changed = Some(Rc::new(run));
        self
    }
    /// Slide open and closed, or change at once.
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = Some(animated);
        self
    }
    /// Between the trigger, what always shows and the content.
    pub fn gap(mut self, gap: impl Into<Pixels>) -> Self {
        self.gap = gap.into();
        self
    }
    /// The row on top. Something in it calls `door.toggle(..)`.
    pub fn trigger<E: IntoElement>(
        mut self,
        build: impl FnOnce(Door, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.trigger = Some(Box::new(|door, window, cx| {
            build(door, window, cx).into_any_element()
        }));
        self
    }
    /// Something between the trigger and the content that never hides.
    pub fn always(mut self, element: impl IntoElement) -> Self {
        self.always.push(element.into_any_element());
        self
    }
}
impl ParentElement for Collapsible {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements)
    }
}

impl RenderOnce for Collapsible {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let door = door(&self.id, self.open, self.start, self.changed, window, cx);
        let open = door.is_open(cx);
        let animated = self.animated.unwrap_or(cx.theme().swift());
        let timing = over(if animated { 200 } else { 0 }, ease_out());
        let at = f32::from(open as u8);
        let at = toward(self.id.clone(), "open", at, timing, window, cx);
        let trigger = self.trigger.map(|build| build(door, window, cx));
        let gap = self.gap;
        let content = div().w_full().pt(gap).children(self.content);
        // The gap belongs to what hides, so nothing jumps.
        let fixed = div()
            .flex()
            .flex_col()
            .gap(gap)
            .children(trigger)
            .children(self.always);
        div()
            .id(self.id.clone())
            .w_full()
            .flex()
            .flex_col()
            .child(fixed)
            .child(MotionReveal::new(
                part_id(&self.id, "content"),
                at,
                content.into_any_element(),
            ))
    }
}
