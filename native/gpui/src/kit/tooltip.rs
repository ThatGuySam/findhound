//! shadcn's Tooltip with its arrow, and the small label of macOS.
use super::*;
use gpui::{
    AnyElement, App, ElementId, Entity, FocusHandle, Global, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, Styled, Task, Window, div, prelude::*, px,
};
use std::time::{Duration, Instant};

/// How long the pointer has to rest, and how soon after one tooltip the next comes at once.
const WAIT: (Duration, Duration) = (Duration::from_millis(300), Duration::from_millis(250));
const WARM: Duration = Duration::from_millis(300);

/// When a tooltip was last seen, in any window.
#[derive(Default)]
struct Warm {
    open: usize,
    until: Option<Instant>,
}
impl Global for Warm {}

struct Tip {
    open: bool,
    timer: Option<Task<()>>,
    focus: FocusHandle,
    focused: bool,
}
impl Tip {
    fn set(&mut self, open: bool, cx: &mut gpui::Context<Self>) {
        self.timer = None;
        if self.open == open {
            return;
        }
        self.open = open;
        let now = cx.background_executor().now();
        let warm = cx.default_global::<Warm>();
        if open {
            warm.open += 1;
        } else {
            warm.open = warm.open.saturating_sub(1);
            warm.until = Some(now + WARM);
        }
        cx.notify()
    }
    fn arrive(&mut self, wait: Duration, cx: &mut gpui::Context<Self>) {
        let now = cx.background_executor().now();
        let warm = cx.default_global::<Warm>();
        if warm.open > 0 || warm.until.is_some_and(|until| now < until) {
            return self.set(true, cx);
        }
        let timer = cx.background_executor().timer(wait);
        self.timer = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| this.set(true, cx));
        }));
    }
}

/// Wrap it around anything. It adds no size of its own.
#[derive(IntoElement)]
pub struct Tooltip {
    id: ElementId,
    base: gpui::Div,
    text: Option<SharedString>,
    content: Vec<AnyElement>,
    side: Option<PopupSide>,
    align: PopupAlign,
    wait: Option<Duration>,
    disabled: bool,
}

pub fn tooltip(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Tooltip {
    let text = text.into();
    Tooltip {
        id: id.into(),
        base: div(),
        text: (!text.is_empty()).then_some(text),
        content: vec![],
        side: None,
        align: PopupAlign::Center,
        wait: None,
        disabled: false,
    }
}
impl Tooltip {
    /// More after the text, such as key caps.
    pub fn extra(mut self, element: impl IntoElement) -> Self {
        self.content.push(element.into_any_element());
        self
    }
    /// Above in shadcn and below on macOS unless told otherwise.
    pub fn side(mut self, side: PopupSide) -> Self {
        self.side = Some(side);
        self
    }
    pub fn align(mut self, align: PopupAlign) -> Self {
        self.align = align;
        self
    }
    pub fn wait(mut self, wait: Duration) -> Self {
        self.wait = Some(wait);
        self
    }
    /// Shows nothing, for example while the trigger's menu is open.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}
impl ParentElement for Tooltip {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.base.extend(elements)
    }
}
/// For a trigger that grows or has a fixed size in its row.
impl Styled for Tooltip {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "tip".into());
        let tip: Entity<Tip> = window.use_keyed_state(key, cx, |_, cx| Tip {
            open: false,
            timer: None,
            focus: cx.focus_handle(),
            focused: false,
        });
        let focus = tip.read(cx).focus.clone();
        // The keyboard shows it at once.
        let focused = focus.contains_focused(window, cx) && window.last_input_was_keyboard();
        if focused != tip.read(cx).focused {
            tip.update(cx, |tip, _| tip.focused = focused);
            let tip = tip.clone();
            window.defer(cx, move |_, cx| {
                tip.update(cx, |tip, cx| tip.set(focused, cx))
            });
        }
        let t = cx.theme().clone();
        let (swift, c) = (t.swift(), &t.color);
        let side = self
            .side
            .unwrap_or(t.pick(PopupSide::Bottom, PopupSide::Top));
        let (text, extra) = (self.text.clone(), self.content);
        let gap = t.pick(px(4.), px(10.));
        let size = t.pick(px(11.5), t.text.xs.size);
        let popup = floating("tip")
            .open(tip.read(cx).open && !self.disabled)
            .side(side)
            .align(self.align)
            .gap(gap)
            .without_focus()
            .through()
            .role(Role::Tooltip)
            .radius(t.radius.md)
            .slide(t.pick(px(2.), px(8.)))
            .arrow((!swift).then_some(PopupArrow::Diamond))
            .shadow(t.pick(Shadow::Sm, Shadow::None));
        let popup = if swift {
            popup.colors(c.popover, c.foreground.opacity(0.12), c.popover_foreground)
        } else {
            popup.colors(c.foreground, clear(), c.background)
        };
        let wait = self.wait.unwrap_or(t.pick(WAIT.0, WAIT.1));
        let popup = popup.content(move |_, _, _| {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .max_w(px(320.))
                .px(t.pick(px(8.), px(12.)))
                .py(t.pick(px(4.), px(6.)))
                .text_size(size)
                .line_height(px(16.))
                .font_weight(t.pick(MEDIUM, gpui::FontWeight::NORMAL))
                .children(text)
                .children(extra)
        });
        let (over, press, keys) = (tip.clone(), tip.clone(), tip);
        self.base
            .id(self.id)
            .relative()
            .flex_none()
            .track_focus(&focus.tab_stop(false))
            .on_hover(move |on, window, cx| {
                over.update(cx, |tip, cx| {
                    if *on {
                        tip.arrive(wait, cx)
                    } else if !window.last_input_was_keyboard() || !tip.focused {
                        tip.set(false, cx)
                    }
                })
            })
            .capture_any_mouse_down(move |_, _, cx| press.update(cx, |tip, cx| tip.set(false, cx)))
            .capture_key_down(move |event, _, cx| {
                if matches!(&*event.keystroke.key, "escape" | "enter" | "space") {
                    keys.update(cx, |tip, cx| tip.set(false, cx))
                }
            })
            .child(popup)
    }
}
