//! shadcn's Textarea, which grows with its text, and the macOS text view.
use super::input::{OnText, Shell, editor_style, keys, shell, text_state};
use super::*;
use gpui::{
    App, Bounds, CursorStyle, DragMoveEvent, Edges, ElementId, Empty, Entity, EntityId, Focusable,
    Hsla, IntoElement, MouseButton, PathBuilder, Pixels, RenderOnce, Role, SharedString, Styled,
    Window, canvas, div, point, prelude::*, px,
};
use gpui_base::input::{self as base, InputAccessibility, InputEditorStyle};
use std::rc::Rc;

#[derive(IntoElement)]
pub struct Textarea {
    id: ElementId,
    state: Option<Entity<TextareaState>>,
    value: SharedString,
    placeholder: Option<SharedString>,
    name: Option<SharedString>,
    disabled: bool,
    readonly: bool,
    invalid: bool,
    bare: bool,
    mono: bool,
    resizable: bool,
    min: Option<Pixels>,
    rows: usize,
    padding: Option<Edges<Pixels>>,
    change: Option<OnText>,
    key: Option<OnKey>,
}

/// A text field with several lines, as wide as its parent. Like [`input`], it keeps its own
/// text or takes a [`TextareaState`].
pub fn textarea(id: impl Into<ElementId>) -> Textarea {
    Textarea {
        id: id.into(),
        state: None,
        value: Default::default(),
        placeholder: None,
        name: None,
        disabled: false,
        readonly: false,
        invalid: false,
        bare: false,
        mono: false,
        resizable: false,
        min: None,
        rows: 1000,
        padding: None,
        change: None,
        key: None,
    }
}

impl Textarea {
    pub fn state(mut self, state: &Entity<TextareaState>) -> Self {
        self.state = Some(state.clone());
        self
    }
    /// The text to start with, for a field without a state of yours.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = value.into();
        self
    }
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = Some(text.into());
        self
    }
    /// What screen readers call it. Otherwise they read the placeholder.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    /// Without a box and focus ring, for use inside one.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }
    /// The font for code.
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
    /// A handle in the corner to make it higher.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }
    pub fn min_height(mut self, height: Pixels) -> Self {
        self.min = Some(height);
        self
    }
    /// It grows up to this many lines, and then scrolls.
    pub fn max_rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }
    /// Space around the text.
    pub fn padding(mut self, padding: Edges<Pixels>) -> Self {
        self.padding = Some(padding);
        self
    }
    /// After every change by the user.
    pub fn on_change(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }
    /// Runs before the field uses the key. Return true to keep the key from it.
    pub fn on_key(mut self, f: impl Fn(InputKey, &mut Window, &mut App) -> bool + 'static) -> Self {
        self.key = Some(Rc::new(f));
        self
    }

    /// Make the state now, so that something around the field can read it.
    pub(super) fn resolve(&mut self, window: &mut Window, cx: &mut App) -> Entity<TextareaState> {
        let (value, rows) = (self.value.clone(), self.rows);
        let make = |window: &mut Window, cx: &mut gpui::Context<TextareaState>| {
            TextareaState::new(window, cx)
                .auto_grow(1, rows)
                .default_value(value)
        };
        let (given, change) = (self.state.take(), self.change.take());
        let state = text_state(&self.id, given, change, window, cx, make);
        self.state = Some(state.clone());
        state
    }
    pub(super) fn is_off(&self) -> (bool, bool) {
        (self.disabled, self.invalid)
    }
}

impl RenderOnce for Textarea {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let state = self.resolve(window, cx);
        // 12 and 8 on the web, plus the border there.
        let (x, y) = t.pick((px(8.), px(6.)), (px(13.), px(9.)));
        let padding = self.padding.unwrap_or(Edges {
            top: y,
            bottom: y,
            left: x,
            right: x,
        });
        let rows = window.use_keyed_state(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "rows".into()),
            cx,
            |_, _| 0,
        );
        let most = self.rows;
        if *rows.read(cx) != most {
            rows.update(cx, |rows, _| *rows = most);
            state.update(cx, |s, cx| s.set_auto_grow(1, most, cx));
        }
        state.update(cx, |s, cx| {
            let now = s.presentation();
            if let Some(text) = self.placeholder.filter(|text| text != now.placeholder()) {
                s.set_placeholder(text, window, cx);
            }
            s.set_disabled(self.disabled, cx);
            s.set_readonly(self.readonly, cx);
            s.set_editor_paddings(padding);
            s.set_editor_style(InputEditorStyle {
                // Like a browser, which keeps the text's color here. Only the one-line
                // field inverts it.
                selection: t.pick(t.color.selection, t.color.mark),
                ..editor_style(&t)
            });
            let hint = Some(s.presentation().placeholder().clone()).filter(|p| !p.is_empty());
            s.set_accessibility(
                InputAccessibility::new(Some(Role::MultilineTextInput))
                    .with_label(self.name.or_else(|| hint.clone()))
                    .with_placeholder(hint),
            );
        });
        let text = t.text.sm;
        let least = self.min.unwrap_or(px(t.pick(56., 64.)));
        let dragged = window.use_keyed_state(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "height".into()),
            cx,
            |_, _| None::<Pixels>,
        );
        let chosen = dragged.read(cx).filter(|_| self.resizable);
        let back = (!self.bare).then(|| {
            let look = Shell {
                focused: state.focus_handle(cx).is_focused(window),
                invalid: self.invalid,
                disabled: self.disabled,
                ..Default::default()
            };
            shell(&self.id, look, window, cx)
        });
        let empty = state.read(cx).text().len() == 0;
        let handle = (self.resizable && !self.disabled)
            .then(|| grip(dragged.entity_id(), t.color.muted_foreground));
        let field = div()
            .id(self.id)
            .relative()
            .flex()
            .w_full()
            .min_w_0()
            .min_h(least)
            .when_some(chosen, |el, height| el.h(height))
            .text_size(text.size)
            .line_height(text.line)
            .text_color(t.color.foreground)
            .when(self.mono, |el| el.font_family(t.mono.clone()))
            .children(back)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .self_stretch()
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .child(base::Textarea::new(&state)),
                    ),
            )
            .children(handle)
            .when(self.resizable, |el| {
                el.on_drag_move(move |e: &DragMoveEvent<Resize>, _, cx| {
                    if e.drag(cx).0 == dragged.entity_id() {
                        let height = (e.event.position.y - e.bounds.top()).max(least);
                        dragged.update(cx, |to, cx| {
                            *to = Some(height);
                            cx.notify()
                        })
                    }
                })
            });
        keys(field, empty, self.key)
    }
}

/// Carried while someone drags the corner of this field.
struct Resize(EntityId);

/// The two lines in a browser's corner. Dragging them sets the height.
fn grip(id: EntityId, color: Hsla) -> impl IntoElement {
    div()
        .id("grip")
        .absolute()
        .right_0()
        .bottom_0()
        .size(px(15.))
        .cursor(CursorStyle::ResizeUpDown)
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation()
        })
        .on_drag(Resize(id), |_, _, _, cx| cx.new(|_| Empty))
        .child(
            canvas(
                |_, _, _| (),
                move |b: Bounds<Pixels>, _, window, _| {
                    let corner = b.bottom_right() - point(px(4.), px(4.));
                    for long in [px(8.), px(4.)] {
                        let mut line = PathBuilder::stroke(px(1.));
                        line.move_to(corner - point(long, px(0.)));
                        line.line_to(corner - point(px(0.), long));
                        if let Ok(line) = line.build() {
                            window.paint_path(line, color);
                        }
                    }
                },
            )
            .size_full(),
        )
}
