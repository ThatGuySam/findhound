//! shadcn's Switch and the macOS one.
use super::checkbox::{OnToggle, is_return};
use super::*;
use gpui::{
    App, ElementId, FocusHandle, IntoElement, RenderOnce, Role, SharedString, Styled, Toggled,
    Window, div, prelude::*, px,
};
use std::rc::Rc;

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    checked: bool,
    small: bool,
    disabled: bool,
    invalid: bool,
    name: Option<SharedString>,
    focus: Option<FocusHandle>,
    change: Option<OnToggle>,
}

pub fn switch(id: impl Into<ElementId>) -> Switch {
    Switch {
        id: id.into(),
        checked: false,
        small: false,
        disabled: false,
        invalid: false,
        name: None,
        focus: None,
        change: None,
    }
}

impl Switch {
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
    /// The size macOS uses in its settings.
    pub fn small(mut self) -> Self {
        self.small = true;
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

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let own = own_focus(self.id.clone(), window, cx);
        let focus = self.focus.unwrap_or(own);
        let (state, now) = feel(self.id.clone(), Some(&focus), window, cx);
        let t = cx.theme().clone();
        let c = &t.color;
        let on = self.checked;
        // Width, height, thumb.
        let (w, h, thumb) = match (t.swift(), self.small) {
            (true, false) => (38., 22., 20.),
            (true, true) => (26., 15., 13.),
            (false, false) => (32., 18.4, 16.),
            (false, true) => (24., 14., 12.),
        };
        let track = match (on, t.swift()) {
            (true, _) => c.primary,
            (_, true) => c.pressed,
            _ => c.input.opacity(t.mode(1., 0.8)),
        };
        let track = if t.swift() && now.down {
            mix(t.mode(gpui::black(), gpui::white()), track, 0.1).alpha(track.a.max(0.2))
        } else {
            track
        };
        let knob = match (t.swift(), t.dark, on) {
            (true, ..) => gpui::white(),
            (_, false, _) => c.background,
            (_, _, true) => c.primary_foreground,
            _ => c.foreground,
        };
        let line = if self.invalid {
            c.destructive
        } else if now.ring {
            c.ring
        } else {
            clear()
        };
        let id = self.id.clone();
        let quick = t.quick();
        let track = toward(id.clone(), "track", track, quick.clone(), window, cx);
        let knob = toward(id.clone(), "knob", knob, quick.clone(), window, cx);
        let ringed = f32::from(now.ring as u8);
        let amount = toward(id.clone(), "ring", ringed, quick.clone(), window, cx);
        let end = f32::from(on as u8);
        let along = toward(id, "along", end, quick, window, cx);
        let mut shape = plate(px(h / 2.))
            .bg(track)
            .border(line)
            .shadow(t.pick(Shadow::None, Shadow::Xs));
        if amount > 0. {
            let (color, width) = ring(&t, self.invalid, amount);
            shape = shape.ring(color, width);
        }
        let left = 1. + along * (w - thumb - 2.);
        div()
            .id(self.id)
            .relative()
            .flex_none()
            .w(px(w))
            .h(px(h))
            .role(Role::Switch)
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .when_some(self.name, |el, name| el.aria_label(name))
            .child(shape)
            .child(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px((h - thumb) / 2.))
                    .size(px(thumb))
                    .child(
                        plate(px(thumb / 2.))
                            .bg(knob)
                            .shadow(t.pick(Shadow::Sm, Shadow::None)),
                    ),
            )
            .when(self.disabled, |el| el.opacity(0.5))
            .when(!self.disabled, |el| {
                el.track_focus(&focus)
                    .feel(&state)
                    .when_some(self.change, |el, change| {
                        el.on_click(move |e, window, cx| {
                            if !is_return(e) {
                                change(!on, window, cx)
                            }
                        })
                    })
            })
    }
}
