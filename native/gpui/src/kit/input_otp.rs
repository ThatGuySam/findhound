//! shadcn's InputOTP: one box for each character of a code. An invisible text field behind
//! the boxes does the editing, so paste, undo and input methods work as in any other.
use super::input::{OnText, Shell, shell, text_state};
use super::*;
use gpui::{
    Animation, AnimationExt, App, Corners, Edges, ElementId, Entity, Focusable, IntoElement,
    MouseButton, RenderOnce, Role, SharedString, Styled, Window, div, prelude::*, px,
};
use gpui_base::input::{self as base, InputAccessibility, InputState};
use std::{ops::Range, rc::Rc, sync::Arc, time::Duration};

#[derive(IntoElement)]
pub struct InputOtp {
    id: ElementId,
    state: Option<Entity<InputState>>,
    value: SharedString,
    groups: Vec<usize>,
    allowed: fn(char) -> bool,
    name: Option<SharedString>,
    large: bool,
    disabled: bool,
    invalid: bool,
    change: Option<OnText>,
    complete: Option<OnText>,
}

/// Six boxes side by side that take any character, until told otherwise.
pub fn input_otp(id: impl Into<ElementId>) -> InputOtp {
    InputOtp {
        id: id.into(),
        state: None,
        value: Default::default(),
        groups: vec![6],
        allowed: |c| !c.is_whitespace(),
        name: None,
        large: false,
        disabled: false,
        invalid: false,
        change: None,
        complete: None,
    }
}

impl InputOtp {
    /// How many boxes are in each group. There is a dash between the groups.
    pub fn groups(mut self, groups: impl IntoIterator<Item = usize>) -> Self {
        self.groups = groups.into_iter().collect();
        self
    }
    /// Which characters it takes. Others can't be typed and are left out of a paste.
    pub fn chars(mut self, allowed: fn(char) -> bool) -> Self {
        self.allowed = allowed;
        self
    }
    pub fn digits(self) -> Self {
        self.chars(|c| c.is_ascii_digit())
    }
    /// To read, set or focus it from elsewhere.
    pub fn state(mut self, state: &Entity<InputState>) -> Self {
        self.state = Some(state.clone());
        self
    }
    /// What it starts with, without a state of yours.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = value.into();
        self
    }
    /// What screen readers call it.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn large(mut self) -> Self {
        self.large = true;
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
    pub fn on_change(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }
    /// Once every box is filled.
    pub fn on_complete(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.complete = Some(Rc::new(f));
        self
    }
}

/// The bytes of character `i`, or an empty range at the end.
fn bytes(text: &str, i: usize) -> Range<usize> {
    match text.char_indices().nth(i) {
        Some((at, c)) => at..at + c.len_utf8(),
        None => text.len()..text.len(),
    }
}
/// The caret stands on a box, not between two. So the character there is selected, and
/// typing replaces it. `len` is how many boxes there are.
fn on_box(text: &str, selected: Range<usize>, len: usize) -> Range<usize> {
    if !selected.is_empty() {
        return selected;
    }
    let i = text[..selected.start].chars().count();
    bytes(text, i.min(len.saturating_sub(1)))
}

impl RenderOnce for InputOtp {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let (len, allowed) = (self.groups.iter().sum::<usize>(), self.allowed);
        let (change, complete) = (self.change, self.complete);
        let changed: OnText = Rc::new(move |text, window, cx| {
            if let Some(change) = &change {
                change(text, window, cx)
            }
            if let (Some(complete), true) = (&complete, text.chars().count() == len) {
                complete(text, window, cx)
            }
        });
        let value = self.value;
        let state = text_state(
            &self.id,
            self.state,
            Some(changed),
            window,
            cx,
            |window, cx| InputState::new(window, cx).default_value(value),
        );
        let focused = state.focus_handle(cx).is_focused(window) && !self.disabled;
        state.update(cx, |s, cx| {
            s.set_disabled(self.disabled, cx);
            s.set_validator(
                move |text, _| text.chars().count() <= len && text.chars().all(allowed),
                cx,
            );
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput)).with_label(self.name),
            );
            let now = s.selected_range();
            let wanted = on_box(&s.value(), now.clone(), len);
            if focused && !s.is_composing() && wanted != now {
                s.set_selected_range(wanted, cx);
            }
        });
        let (text, selected) = (state.read(cx).value(), state.read(cx).selected_range());
        let (wide, high) = match (t.swift(), self.large) {
            (true, false) => (30., 36.),
            (true, true) => (38., 46.),
            (false, false) => (36., 36.),
            (false, true) => (44., 48.),
        };
        let at_size = |size| Type {
            size: px(size),
            line: px(28.),
        };
        let size = match (t.swift(), self.large) {
            (true, false) => t.text.lg,
            (true, true) => at_size(22.),
            (false, false) => t.text.sm,
            (false, true) => at_size(20.),
        };
        // On macOS each box stands alone.
        let apart = t.pick(6., 0.);
        let mut row = vec![];
        let mut at = 0;
        for (g, count) in self.groups.iter().copied().enumerate() {
            if g > 0 {
                let dash = Icon::Minus.draw(
                    px(t.pick(12., 16.)),
                    t.pick(t.color.muted_foreground, t.color.foreground),
                );
                row.push(div().flex_none().child(dash).into_any_element());
            }
            let mut boxes = vec![];
            for i in 0..count {
                let here = bytes(&text, at + i);
                let active = focused
                    && if selected.is_empty() {
                        text.chars().count() == at + i && selected.start == here.start
                    } else {
                        !here.is_empty() && selected.start <= here.start && here.end <= selected.end
                    };
                let id = ElementId::NamedChild(
                    Arc::new(self.id.clone()),
                    format!("box{}", at + i).into(),
                );
                let end = |round| {
                    if round || t.swift() {
                        t.radius.md
                    } else {
                        px(0.)
                    }
                };
                let (left, right) = (end(i == 0), end(i + 1 == count));
                let look = Shell {
                    focused: active,
                    invalid: self.invalid,
                    corners: Some(Corners {
                        top_left: left,
                        bottom_left: left,
                        top_right: right,
                        bottom_right: right,
                    }),
                    borders: Some(Edges {
                        left: px(if i == 0 || t.swift() { 1. } else { 0. }),
                        ..Edges::all(px(1.))
                    }),
                    ..Default::default()
                };
                let back = shell(&id, look, window, cx);
                let pick = state.clone();
                let one = div()
                    .id(id)
                    .absolute()
                    .left(px(i as f32 * (wide + apart)))
                    .top_0()
                    .w(px(wide))
                    .h(px(high))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(back)
                    .child(div().relative().child(text[here.clone()].to_string()))
                    .when(active && here.is_empty(), |el| {
                        el.child(caret(&t, high, cx))
                    })
                    .when(!self.disabled, |el| {
                        el.cursor_text().occlude().on_mouse_down(
                            MouseButton::Left,
                            move |_, window, cx| {
                                window.prevent_default();
                                pick.update(cx, |s, cx| {
                                    s.focus(window, cx);
                                    s.set_selected_range(here.clone(), cx);
                                })
                            },
                        )
                    });
                boxes.push((active, one));
            }
            // The ring of the active box lies above its neighbours.
            boxes.sort_by_key(|(active, _)| *active);
            row.push(
                div()
                    .relative()
                    .flex_none()
                    .w(px(count as f32 * (wide + apart) - apart))
                    .h(px(high))
                    .children(boxes.into_iter().map(|b| b.1))
                    .into_any_element(),
            );
            at += count;
        }

        let (left, right, paste) = (state.clone(), state.clone(), state.clone());
        let step = move |state: &Entity<InputState>, on: bool, cx: &mut App| {
            state.update(cx, |s, cx| {
                let (text, now) = (s.value(), s.selected_range());
                let i = text[..now.start].chars().count();
                let to = if on { i + 1 } else { i.saturating_sub(1) };
                s.set_selected_range(on_box(&text, bytes(&text, to), len), cx)
            });
            cx.stop_propagation()
        };
        let row = div()
            .id(self.id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .text_size(size.size)
            .line_height(size.line)
            .text_color(t.color.foreground)
            .when(self.disabled, |el| el.opacity(0.5))
            .capture_action(move |_: &base::MoveLeft, _, cx| step(&left, false, cx))
            .capture_action(move |_: &base::MoveRight, _, cx| step(&right, true, cx))
            .capture_action(move |_: &base::Paste, window, cx| {
                cx.stop_propagation();
                let Some(new) = cx.read_from_clipboard().and_then(|c| c.text()) else {
                    return;
                };
                let new: String = new.chars().filter(|c| allowed(*c)).collect();
                if new.is_empty() {
                    return;
                }
                paste.update(cx, |s, cx| {
                    let (old, now) = (s.value(), s.selected_range());
                    // A whole code replaces what was there, wherever the caret is.
                    let all = if new.chars().count() >= len {
                        new
                    } else {
                        format!("{}{new}{}", &old[..now.start], &old[now.end..])
                    };
                    let all: String = all.chars().take(len).collect();
                    s.replace_all(all, window, cx);
                })
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .overflow_hidden()
                    .opacity(0.)
                    .child(base::Input::new(&state)),
            )
            .children(row);
        // A column would stretch it.
        div().flex().flex_none().child(row)
    }
}

/// tw-animate-css's caret-blink, once a second.
fn caret(t: &Theme, high: f32, cx: &App) -> impl IntoElement {
    let line = div()
        .absolute()
        .top(px(high / 2. - t.pick(high / 4., 8.)))
        .w(px(t.pick(2., 1.)))
        .h(px(t.pick(high / 2., 16.)))
        .when(t.swift(), |el| el.rounded_full())
        .bg(t.pick(t.color.primary, t.color.foreground));
    if still(cx) {
        return line.into_any_element();
    }
    line.with_animation(
        "caret",
        Animation::new(Duration::from_secs(1)).repeat(),
        |el, at| {
            el.opacity(match at {
                0. ..0.2 => 1. - at / 0.2,
                0.2..0.5 => 0.,
                0.5..0.7 => (at - 0.5) / 0.2,
                _ => 1.,
            })
        },
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_caret_stands_on_a_box() {
        // Past the end it waits for the next character.
        assert_eq!(on_box("12", 2..2, 4), 2..2);
        assert_eq!(on_box("12", 0..0, 4), 0..1);
        // All are full: the last one.
        assert_eq!(on_box("1234", 4..4, 4), 3..4);
        assert_eq!(on_box("1234", 1..3, 4), 1..3);
        assert_eq!(on_box("ä2", 2..2, 4), 2..3);
    }
}
