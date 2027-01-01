//! shadcn's ContextMenu: a right click anywhere on its content opens a menu at the pointer.
use super::dropdown_menu::{MenuStyle, menu_popup};
use super::*;
use gpui::{
    AnyElement, App, Div, ElementId, Entity, IntoElement, MouseButton, ParentElement, Pixels,
    RenderOnce, StyleRefinement, Styled, Window, div, prelude::*, px,
};
use std::rc::Rc;

/// Wraps what can be right clicked. Its [`Menu`] is the same as a dropdown's.
#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    base: Div,
    state: Option<Entity<MenuState>>,
    side: PopupSide,
    disabled: bool,
    style: MenuStyle,
    content: Option<Box<dyn FnOnce(Menu, &mut Window, &mut App) -> Menu>>,
}

pub fn context_menu(id: impl Into<ElementId>) -> ContextMenu {
    ContextMenu {
        id: id.into(),
        base: div(),
        state: None,
        side: PopupSide::Right,
        disabled: false,
        style: Default::default(),
        content: None,
    }
}

impl ContextMenu {
    /// The entries. Called each time the open menu is drawn.
    pub fn content(
        mut self,
        build: impl FnOnce(Menu, &mut Window, &mut App) -> Menu + 'static,
    ) -> Self {
        self.content = Some(Box::new(build));
        self
    }
    /// For an owner that also opens it from a key.
    pub fn state(mut self, state: &Entity<MenuState>) -> Self {
        self.state = Some(state.clone());
        self
    }
    /// The side of the pointer it opens on.
    pub fn side(mut self, side: PopupSide) -> Self {
        self.side = side;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn width(mut self, width: Pixels) -> Self {
        self.style.width = Some(width);
        self
    }
    /// The keys 1 to 9 choose the first items, and show as their shortcuts.
    pub fn numbered(mut self) -> Self {
        self.style.numbered = true;
        self
    }
    pub fn on_open_change(mut self, run: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.style.change = Some(Rc::new(run));
        self
    }
}
impl ParentElement for ContextMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.base.extend(elements)
    }
}
impl Styled for ContextMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state.unwrap_or_else(|| {
            let key = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "menu".into());
            window.use_keyed_state(key, cx, MenuState::new)
        });
        let content = self.content;
        let change = self.style.change.clone();
        let area = std::rc::Rc::new(std::cell::Cell::new(gpui::Bounds::default()));
        let (measured, again) = (area.clone(), state.clone());
        let change_again = change.clone();
        let popup = menu_popup(
            &state,
            self.style,
            move |window, cx| match content {
                Some(build) => build(Menu::new(), window, cx),
                None => Menu::new(),
            },
            cx,
        )
        .side(self.side)
        .align(PopupAlign::Start)
        .gap(px(2.))
        .on_dismiss(move |why, window, cx| {
            super::dropdown_menu::close_menu(&again, &change_again, window, cx);
            // Another right click moves the menu instead of only closing it.
            if let Dismiss::Outside(at, MouseButton::Right) = why
                && area.get().contains(&at)
            {
                again.update(cx, |state, cx| state.open_at_point(at, window, cx));
                if let Some(run) = &change_again {
                    run(true, window, cx)
                }
            }
        });
        self.base
            .id(self.id)
            .relative()
            .when(!self.disabled, |el| {
                el.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    cx.stop_propagation();
                    let at = event.position;
                    state.update(cx, |state, cx| state.open_at_point(at, window, cx));
                    if let Some(run) = &change {
                        run(true, window, cx)
                    }
                })
            })
            .child(
                gpui::canvas(move |bounds, _, _| measured.set(bounds), |_, _, _, _| ())
                    .absolute()
                    .inset_0(),
            )
            .child(popup)
    }
}
