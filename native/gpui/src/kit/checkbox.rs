//! shadcn's Checkbox and the macOS one. Both can also show a dash for "some of them".
use super::*;
use gpui::{
    App, Bounds, ClickEvent, ElementId, FocusHandle, Hsla, IntoElement, KeyboardButton,
    PathBuilder, Pixels, RenderOnce, Role, SharedString, Styled, Toggled, Window, canvas, div,
    point, prelude::*, px,
};
use std::rc::Rc;

pub type OnToggle = Rc<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    checked: bool,
    mixed: bool,
    disabled: bool,
    invalid: bool,
    name: Option<SharedString>,
    focus: Option<FocusHandle>,
    change: Option<OnToggle>,
}

pub fn checkbox(id: impl Into<ElementId>) -> Checkbox {
    Checkbox {
        id: id.into(),
        checked: false,
        mixed: false,
        disabled: false,
        invalid: false,
        name: None,
        focus: None,
        change: None,
    }
}

impl Checkbox {
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
    /// A dash, when only some of what it stands for is chosen. The next click checks it.
    pub fn indeterminate(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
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
    pub fn focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    pub fn on_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }
}

/// Return belongs to the form around a checkbox, radio or switch. Only Space toggles it.
pub(super) fn is_return(e: &ClickEvent) -> bool {
    matches!(e, ClickEvent::Keyboard(e) if e.button == KeyboardButton::Enter)
}

/// What a checkbox and a radio button look like, apart from the mark in them.
pub(super) struct Tick {
    pub on: bool,
    pub invalid: bool,
    pub round: bool,
    pub size: Pixels,
}
pub(super) fn tick(
    id: &ElementId,
    look: Tick,
    now: Feel,
    window: &mut Window,
    cx: &mut App,
) -> Plate {
    let t = cx.theme().clone();
    let c = &t.color;
    // A chosen radio button stays hollow in shadcn.
    let full = look.on && (t.swift() || !look.round);
    let mut back = if full { c.primary } else { c.field };
    if t.swift() {
        if now.down {
            back = if full {
                mix(t.mode(gpui::black(), gpui::white()), back, 0.15)
            } else {
                c.pressed
            };
        }
        back = toward(id.clone(), "back", back, t.quick(), window, cx);
    }
    let line = match (look.invalid, now.ring, full) {
        (true, ..) => c.destructive,
        (_, true, _) => c.ring,
        (.., true) => t.pick(clear(), c.primary),
        _ => c.input,
    };
    let ringed = f32::from(now.ring as u8);
    let amount = toward(id.clone(), "ring", ringed, t.quick(), window, cx);
    let radius = match look.round {
        true => look.size / 2.,
        false => t.pick(t.radius.xs, px(4.)),
    };
    let shape = plate(radius).bg(back).border(line).shadow(Shadow::Xs);
    if amount > 0. {
        let (color, width) = ring(&t, look.invalid, amount);
        shape.ring(color, width)
    } else {
        shape
    }
}

/// macOS's check mark is thicker than Lucide's at this size.
fn bold_mark(mixed: bool, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b: Bounds<Pixels>, _, window, _| {
            let at = |x: f32, y: f32| b.origin + point(b.size.width * x, b.size.height * y);
            let mut line = PathBuilder::stroke(px(1.8));
            if mixed {
                line.move_to(at(0.26, 0.5));
                line.line_to(at(0.74, 0.5));
            } else {
                line.move_to(at(0.25, 0.53));
                line.line_to(at(0.43, 0.72));
                line.line_to(at(0.75, 0.28));
            }
            if let Ok(line) = line.build() {
                window.paint_path(line, color);
            }
        },
    )
    .absolute()
    .inset_0()
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let own = own_focus(self.id.clone(), window, cx);
        let focus = self.focus.unwrap_or(own);
        let (state, now) = feel(self.id.clone(), Some(&focus), window, cx);
        let t = cx.theme().clone();
        let on = self.checked || self.mixed;
        let size = px(t.pick(14., 16.));
        let look = Tick {
            on,
            invalid: self.invalid,
            round: false,
            size,
        };
        let shape = tick(&self.id, look, now, window, cx);
        let color = t.color.primary_foreground;
        let mark = on.then(|| match (t.swift(), self.mixed) {
            (true, mixed) => bold_mark(mixed, color).into_any_element(),
            (_, true) => Icon::Minus.draw(px(14.), color).into_any_element(),
            _ => Icon::Check.draw(px(14.), color).into_any_element(),
        });
        let next = !self.checked;
        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(size)
            .role(Role::CheckBox)
            .aria_toggled(match (self.mixed, self.checked) {
                (true, _) => Toggled::Mixed,
                (_, true) => Toggled::True,
                _ => Toggled::False,
            })
            .when_some(self.name, |el, name| el.aria_label(name))
            .child(shape)
            .children(mark)
            .when(self.disabled, |el| el.opacity(0.5))
            .when(!self.disabled, |el| {
                el.track_focus(&focus)
                    .feel(&state)
                    .when_some(self.change, |el, change| {
                        el.on_click(move |e, window, cx| {
                            if !is_return(e) {
                                change(next, window, cx)
                            }
                        })
                    })
            })
    }
}
