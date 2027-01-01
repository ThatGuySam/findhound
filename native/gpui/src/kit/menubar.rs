//! shadcn's Menubar, and a menu bar like the one of macOS. Once a menu is open, the
//! pointer and the arrow keys go from one to the next.
use super::dropdown_menu::{MenuStyle, close_menu, menu_popup};
use super::*;
use gpui::{
    App, Bounds, ElementId, Entity, FocusHandle, IntoElement, MouseButton, Pixels, RenderOnce,
    Role, SharedString, Window, canvas, div, prelude::*, px,
};
use std::{cell::RefCell, rc::Rc};

struct Title {
    label: SharedString,
    disabled: bool,
    width: Option<Pixels>,
    build: Box<dyn FnOnce(Menu, &mut Window, &mut App) -> Menu>,
}

#[derive(IntoElement)]
pub struct Menubar {
    id: ElementId,
    menus: Vec<Title>,
    width: Option<Pixels>,
}

pub fn menubar(id: impl Into<ElementId>) -> Menubar {
    Menubar {
        id: id.into(),
        menus: vec![],
        width: None,
    }
}

impl Menubar {
    /// A title and the entries below it.
    pub fn menu(
        mut self,
        label: impl Into<SharedString>,
        build: impl FnOnce(Menu, &mut Window, &mut App) -> Menu + 'static,
    ) -> Self {
        self.menus.push(Title {
            label: label.into(),
            disabled: false,
            width: None,
            build: Box::new(build),
        });
        self
    }
    /// Turns off the menu that was just added.
    pub fn disabled(mut self, disabled: bool) -> Self {
        if let Some(menu) = self.menus.last_mut() {
            menu.disabled = disabled;
        }
        self
    }
    /// The width of the menu that was just added.
    pub fn menu_width(mut self, width: Pixels) -> Self {
        if let Some(menu) = self.menus.last_mut() {
            menu.width = Some(width);
        }
        self
    }
    /// The width of the bar. Otherwise it is as wide as its titles.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
}

/// What every title needs to know about the others.
#[derive(Clone)]
struct Bar {
    states: Rc<Vec<(Entity<MenuState>, FocusHandle, bool)>>,
    places: Rc<RefCell<Vec<Bounds<Pixels>>>>,
}
impl Bar {
    fn open(&self, cx: &App) -> Option<usize> {
        (self.states.iter()).position(|(state, ..)| state.read(cx).is_open())
    }
    /// The next title that can be used. They go around at the ends, as in Radix and macOS.
    fn next(&self, from: usize, by: isize) -> usize {
        let count = self.states.len() as isize;
        (1..count)
            .map(|step| (from as isize + by * step).rem_euclid(count) as usize)
            .find(|ix| !self.states[*ix].2)
            .unwrap_or(from)
    }
    fn go(&self, to: usize, window: &mut Window, cx: &mut App) {
        if let Some(from) = self.open(cx) {
            if from == to {
                return;
            }
            close_menu(&self.states[from].0, &None, window, cx);
        }
        let (state, focus, _) = &self.states[to];
        window.focus(focus, cx);
        state.update(cx, |state, cx| state.show(None, window, cx));
    }
}

impl RenderOnce for Menubar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let (swift, c) = (t.swift(), &t.color);
        let key = |ix: usize, name: &str| {
            let id = std::sync::Arc::new(self.id.clone());
            ElementId::NamedChild(id, format!("{name}-{ix}").into())
        };
        let states: Vec<_> = (self.menus.iter().enumerate())
            .map(|(ix, menu)| {
                let state = window.use_keyed_state(key(ix, "menu"), cx, MenuState::new);
                let focus = own_focus(key(ix, "title"), window, cx);
                (state, focus, menu.disabled)
            })
            .collect();
        // Tab goes to the bar once, and the arrows move inside it.
        let count = states.len();
        let held = (states.iter()).position(|(_, focus, _)| focus.is_focused(window));
        let stop = held
            .or_else(|| states.iter().position(|s| !s.2))
            .unwrap_or(0);
        let bar = Bar {
            states: Rc::new(states),
            places: Rc::new(RefCell::new(vec![Default::default(); count])),
        };
        let any_open = bar.open(cx).is_some();

        let titles: Vec<_> = (self.menus.into_iter().enumerate())
            .map(|(ix, menu)| {
                let (state, focus, _) = &bar.states[ix];
                let open = state.read(cx).is_open();
                let (touch, mut now) = feel(key(ix, "feel"), Some(focus), window, cx);
                now.over &= !menu.disabled;
                let style = MenuStyle {
                    min_width: t.pick(px(160.), px(192.)),
                    width: menu.width,
                    edge: Some(Rc::new({
                        let bar = bar.clone();
                        move |by, window: &mut Window, cx: &mut App| {
                            bar.go(bar.next(ix, by), window, cx)
                        }
                    })),
                    ..Default::default()
                };
                let over = bar.clone();
                let popup = menu_popup(
                    state,
                    style,
                    move |window, cx| (menu.build)(Menu::new(), window, cx),
                    cx,
                )
                .align(PopupAlign::Start)
                .gap(t.pick(px(3.), px(8.)))
                .shift(t.pick(px(0.), px(-4.)))
                .name(menu.label.clone())
                .on_move_outside(move |at, window, cx| {
                    let to = over.places.borrow().iter().position(|b| b.contains(&at));
                    if let Some(to) = to.filter(|to| !over.states[*to].2) {
                        over.go(to, window, cx)
                    }
                });
                // shadcn fills the title whenever it has the focus.
                let lit = open || now.ring && !any_open;
                let back = match (swift, lit) {
                    (_, false) => clear(),
                    (true, _) => c.control,
                    (false, _) => c.accent,
                };
                let (press, keys, places) = (bar.clone(), bar.clone(), bar.places.clone());
                let disabled = menu.disabled;
                div()
                    .id(ix)
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(t.pick(px(22.), px(28.)))
                    .px(t.pick(px(10.), px(8.)))
                    .text_color(if lit {
                        c.accent_foreground
                    } else {
                        c.foreground
                    })
                    .role(Role::MenuItem)
                    .aria_label(menu.label.clone())
                    .aria_expanded(open)
                    .when(disabled, |el| el.opacity(0.5))
                    .when(!disabled, |el| {
                        el.track_focus(&focus.clone().tab_stop(ix == stop))
                            .feel(&touch)
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                press.go(ix, window, cx)
                            })
                            .on_key_down(move |event, window, cx| {
                                let to = match &*event.keystroke.key {
                                    "left" => keys.next(ix, -1),
                                    "right" => keys.next(ix, 1),
                                    "home" => keys.next(count - 1, 1),
                                    "end" => keys.next(0, -1),
                                    "down" | "enter" | "space" => {
                                        cx.stop_propagation();
                                        return keys.go(ix, window, cx);
                                    }
                                    _ => return,
                                };
                                cx.stop_propagation();
                                window.focus(&keys.states[to].1, cx)
                            })
                    })
                    .child(plate(t.radius.sm).bg(back))
                    .child(
                        canvas(
                            move |bounds, _, _| places.borrow_mut()[ix] = bounds,
                            |_, _, _, _| (),
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child({
                        // Only here, or the menu would get it too.
                        let weight = t.pick(gpui::FontWeight::NORMAL, MEDIUM);
                        let label = div().relative().font_weight(weight);
                        label.child(menu.label.clone())
                    })
                    .child(popup)
            })
            .collect();
        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(t.pick(px(28.), px(36.)))
            .px(t.pick(px(3.), px(5.)))
            .gap(t.pick(px(0.), px(4.)))
            .when_some(self.width, |el, width| el.w(width))
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .whitespace_nowrap()
            .role(Role::MenuBar)
            .when(!swift, |el| {
                let back = plate(t.radius.md).bg(c.background).border(c.border);
                el.child(back.shadow(Shadow::Xs))
            })
            // macOS's bar has no frame of its own, only a faint material.
            .when(swift, |el| el.child(plate(t.radius.md).bg(c.card)))
            .children(titles)
    }
}
