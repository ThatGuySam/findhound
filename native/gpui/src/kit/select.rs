//! shadcn's Select and the macOS pop-up button. The list opens over the button, so that
//! the chosen item lies where it was, as both do.
use super::dropdown_menu::{MenuStyle, menu_popup};
use super::*;
use gpui::{
    AnyElement, App, ElementId, IntoElement, MouseButton, Pixels, RenderOnce, Role, SharedString,
    Window, div, prelude::*, px,
};
use std::rc::Rc;

/// One choice.
#[derive(Clone)]
pub struct SelectOption<T> {
    value: T,
    label: SharedString,
    icon: Option<Icon>,
    picture: Option<Rc<dyn Fn() -> AnyElement>>,
    disabled: bool,
}
pub fn select_option<T>(value: T, label: impl Into<SharedString>) -> SelectOption<T> {
    SelectOption {
        value,
        label: label.into(),
        icon: None,
        picture: None,
        disabled: false,
    }
}
impl<T> SelectOption<T> {
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// Something else in the place of the icon, such as an app's own.
    pub fn picture<E: IntoElement>(mut self, draw: impl Fn() -> E + 'static) -> Self {
        self.picture = Some(Rc::new(move || draw().into_any_element()));
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}
impl<T> From<(T, &'static str)> for SelectOption<T> {
    fn from((value, label): (T, &'static str)) -> Self {
        select_option(value, label)
    }
}

enum Part<T> {
    Option(SelectOption<T>),
    Label(SharedString),
    Separator,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SelectSize {
    Sm,
    #[default]
    Default,
}

type Change<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Select<T: Clone + PartialEq + 'static> {
    id: ElementId,
    value: Option<T>,
    parts: Vec<Part<T>>,
    placeholder: SharedString,
    size: SelectSize,
    width: Option<Pixels>,
    full: bool,
    below: bool,
    native: bool,
    disabled: bool,
    invalid: bool,
    name: Option<SharedString>,
    change: Option<Change<T>>,
}

pub fn select<T: Clone + PartialEq + 'static>(id: impl Into<ElementId>) -> Select<T> {
    Select {
        id: id.into(),
        value: None,
        parts: vec![],
        placeholder: Default::default(),
        size: Default::default(),
        width: None,
        full: false,
        below: false,
        native: false,
        disabled: false,
        invalid: false,
        name: None,
        change: None,
    }
}

impl<T: Clone + PartialEq + 'static> Select<T> {
    /// The chosen one, or none to show the placeholder.
    pub fn value(mut self, value: impl Into<Option<T>>) -> Self {
        self.value = value.into();
        self
    }
    pub fn option(mut self, option: impl Into<SelectOption<T>>) -> Self {
        self.parts.push(Part::Option(option.into()));
        self
    }
    /// Options as [`select_option`]s or pairs of value and label.
    pub fn options<O: Into<SelectOption<T>>>(mut self, all: impl IntoIterator<Item = O>) -> Self {
        self.parts
            .extend(all.into_iter().map(|o| Part::Option(o.into())));
        self
    }
    /// A label with the options that belong to it.
    pub fn group<O: Into<SelectOption<T>>>(
        mut self,
        label: impl Into<SharedString>,
        all: impl IntoIterator<Item = O>,
    ) -> Self {
        self.parts.push(Part::Label(label.into()));
        self.options(all)
    }
    pub fn separator(mut self) -> Self {
        self.parts.push(Part::Separator);
        self
    }
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }
    pub fn size(mut self, size: SelectSize) -> Self {
        self.size = size;
        self
    }
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
    /// As wide as its parent.
    pub fn full(mut self) -> Self {
        self.full = true;
        self
    }
    /// Opens the list under the button instead of over it.
    pub fn below(mut self) -> Self {
        self.below = true;
        self
    }
    pub(super) fn native(mut self) -> Self {
        self.native = true;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    /// What screen readers call it.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn on_change(mut self, run: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(run));
        self
    }
}

impl<T: Clone + PartialEq + 'static> RenderOnce for Select<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let (swift, c) = (t.swift(), &t.color);
        let key = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "menu".into());
        let state = window.use_keyed_state(key, cx, MenuState::new);
        let focus = own_focus(self.id.clone(), window, cx);
        let (touch, mut now) = feel(self.id.clone(), Some(&focus), window, cx);
        if self.disabled {
            now = Feel::default();
        }

        let mut menu = Menu::new();
        let mut chosen = None;
        for part in &self.parts {
            menu = match part {
                Part::Label(text) => menu.label(text.clone()),
                Part::Separator => menu.separator(),
                Part::Option(option) => {
                    let on = self.value.as_ref() == Some(&option.value);
                    if on {
                        chosen = Some(option.clone());
                        menu.start = Some(menu.entries.len());
                    }
                    let item = menu_item(option.label.clone())
                        .checked(on)
                        .disabled(option.disabled);
                    let item = match option.icon {
                        Some(icon) => item.icon(icon),
                        None => item,
                    };
                    let item = match option.picture.clone() {
                        Some(draw) => item.picture(move || draw()),
                        None => item,
                    };
                    let (change, value) = (self.change.clone(), option.value.clone());
                    menu.item(item.on_select(move |window, cx| {
                        if let Some(run) = change.as_ref().filter(|_| !on) {
                            run(&value, window, cx)
                        }
                    }))
                }
            };
        }
        let style = MenuStyle {
            check_last: !self.native,
            quiet_labels: true,
            as_trigger: true,
            listbox: true,
            covers: !self.below,
            check_room: self.native,
            ..Default::default()
        };
        let first = menu.start.or_else(|| menu.step(None, 1));
        let cover = (first.filter(|_| !self.below)).map(|ix| menu.cover(ix, &style, &t));
        let closed = menu.clone();
        let popup = menu_popup(&state, style, move |_, _| menu, cx)
            .align(PopupAlign::Start)
            .cover(cover)
            // The words in the list start where those on the button do.
            .shift(match (self.below, swift, self.native) {
                (true, ..) => px(0.),
                (_, true, _) => px(-18.),
                (_, _, true) => px(-24.),
                _ => px(0.),
            });
        let popup = match &self.name {
            Some(name) => popup.name(name.clone()),
            None => popup,
        };

        let small = self.size == SelectSize::Sm;
        let height = if small { t.height.sm } else { t.height.md };
        let quick = t.quick();
        let lit = f32::from(now.ring as u8);
        let amount = toward(self.id.clone(), "ring", lit, quick.clone(), window, cx);
        let (ring_color, ring_width) = ring(&t, self.invalid, amount);
        let border = match (self.invalid, now.ring) {
            (true, _) => c.destructive,
            (_, true) => c.ring,
            _ => t.pick(c.border, c.input),
        };
        let border = toward(self.id.clone(), "border", border, quick.clone(), window, cx);
        let rest = match (swift, t.dark) {
            (true, _) if now.down => mix(t.mode(gpui::black(), gpui::white()), c.secondary, 0.1),
            (true, _) => c.secondary,
            (_, true) => c.input.opacity(if now.over { 0.5 } else { 0.3 }),
            _ => c.field,
        };
        let back = toward(self.id.clone(), "bg", rest, quick, window, cx);
        let mut shape = plate(t.pick(height / 4., t.radius.md))
            .bg(back)
            .border(border)
            .shadow(Shadow::Xs);
        if amount > 0. {
            shape = shape.ring(ring_color, ring_width);
        }

        let label = chosen.as_ref().map(|o| o.label.clone());
        let color = if chosen.is_some() || swift {
            c.foreground
        } else {
            c.muted_foreground
        };
        let glyph = t.pick(px(14.), px(16.));
        let value = div()
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(t.pick(px(6.), px(8.)))
            .children(
                (chosen.as_ref().and_then(|o| o.icon))
                    .map(|icon| icon.draw(glyph, t.pick(c.foreground, c.muted_foreground))),
            )
            .children(chosen.as_ref().and_then(|o| Some(o.picture.as_ref()?())))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(label.clone().unwrap_or_else(|| self.placeholder.clone())),
            );
        let arrow = if swift {
            // The accent colored cap with two chevrons of a macOS pop-up button.
            let side = if small { px(14.) } else { px(16.) };
            div()
                .relative()
                .flex()
                .flex_none()
                .size(side)
                .items_center()
                .justify_center()
                .child(plate(px(4.5)).bg(c.primary))
                .child(Icon::ChevronsUpDown.draw(side - px(4.), c.primary_foreground))
        } else {
            let faint = c.muted_foreground.opacity(0.5);
            div()
                .relative()
                .flex_none()
                .child(Icon::ChevronDown.draw(px(16.), faint))
        };
        let (side, end) = match (swift, self.native) {
            (true, _) => (px(10.), (height - px(if small { 14. } else { 16. })) / 2.),
            (_, true) => (px(13.), px(15.)),
            _ => (px(13.), px(13.)),
        };

        let (by_mouse, by_key) = (state.clone(), state.clone());
        let key = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "typed".into());
        let typed = window.use_keyed_state(key, cx, |_, _| (String::new(), None));
        let text = if swift && small { t.text.xs } else { t.text.sm };
        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(height)
            .pl(side)
            .pr(end)
            .gap(px(8.))
            .when_some(self.width, |el, width| el.w(width))
            .when(self.full, |el| el.w_full())
            .text_size(text.size)
            .line_height(text.line)
            .text_color(color)
            .whitespace_nowrap()
            .role(Role::ComboBox)
            .aria_expanded(state.read(cx).is_open())
            .aria_value(label.unwrap_or_else(|| self.placeholder.clone()))
            .when_some(self.name, |el, name| el.aria_label(name))
            .when(self.disabled, |el| el.opacity(0.5))
            .when(!self.disabled, |el| {
                el.track_focus(&focus)
                    .feel(&touch)
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        by_mouse.update(cx, |state, cx| state.show(None, window, cx))
                    })
                    .on_key_down(move |event, window, cx| {
                        let stroke = &event.keystroke;
                        if stroke.modifiers.platform || stroke.modifiers.control {
                            return;
                        }
                        if matches!(&*stroke.key, "up" | "down" | "enter" | "space") {
                            cx.stop_propagation();
                            return by_key.update(cx, |state, cx| state.show(None, window, cx));
                        }
                        let Some(letter) = stroke.key_char.as_ref() else {
                            return;
                        };
                        // Typing on the closed button picks an option right away.
                        let now = cx.background_executor().now();
                        let text = typed.update(cx, |(text, until), _| {
                            if until.is_none_or(|until| now > until) {
                                text.clear()
                            }
                            *until = Some(now + std::time::Duration::from_secs(1));
                            text.push_str(letter);
                            text.clone()
                        });
                        let run = closed
                            .typed(&text, closed.start)
                            .and_then(|ix| closed.action(ix));
                        if let Some(run) = run {
                            cx.stop_propagation();
                            run(window, cx)
                        }
                    })
            })
            .child(shape)
            .child(value)
            .child(arrow)
            .child(popup)
    }
}
