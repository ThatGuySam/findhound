//! shadcn's Input and the macOS text field. Editing comes from gpui-base: selection, IME,
//! clipboard, undo and the system's shortcuts.
use super::*;
use gpui::{
    AnyElement, App, Bounds, ContentMask, Corners, Edges, ElementId, Entity, Focusable,
    IntoElement, KeyDownEvent, MouseButton, ParentElement, PathPromptOptions, Pixels, RenderOnce,
    Role, SharedString, Styled, Subscription, TextAlign, Window, canvas, div, fill, point,
    prelude::{FluentBuilder, *},
    px,
};
use gpui_base::input::{self as base, InputAccessibility, InputEditorStyle, InputEvent};
pub use gpui_base::input::{InputState, TextareaState};
use std::{path::PathBuf, rc::Rc};

/// A key that a list around the field may want before the field does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKey {
    Up,
    Down,
    PageUp,
    PageDown,
    /// Command-Up and Command-Down, or Control-Home and Control-End.
    Top,
    Bottom,
    /// `second` is Command, or Control outside macOS.
    Enter {
        shift: bool,
        second: bool,
        alt: bool,
    },
    Escape,
    Tab,
    BackTab,
    /// Only reported while the field is empty.
    Backspace,
}

pub type OnKey = Rc<dyn Fn(InputKey, &mut Window, &mut App) -> bool>;
pub type OnText = Rc<dyn Fn(&str, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Input {
    id: ElementId,
    state: Option<Entity<InputState>>,
    value: SharedString,
    placeholder: Option<SharedString>,
    name: Option<SharedString>,
    role: Option<Role>,
    password: bool,
    disabled: bool,
    readonly: bool,
    invalid: bool,
    bare: bool,
    align: TextAlign,
    height: Option<Pixels>,
    text: Option<Type>,
    padding: Option<(Pixels, Pixels)>,
    corners: Option<Corners<Pixels>>,
    borders: Option<Edges<Pixels>>,
    change: Option<OnText>,
    key: Option<OnKey>,
}

/// A text field as wide as its parent. It keeps its own text, or takes an [`InputState`]
/// with [`Input::state`] when other code has to read, set or focus it.
pub fn input(id: impl Into<ElementId>) -> Input {
    Input {
        id: id.into(),
        state: None,
        value: Default::default(),
        placeholder: None,
        name: None,
        role: None,
        password: false,
        disabled: false,
        readonly: false,
        invalid: false,
        bare: false,
        align: TextAlign::Left,
        height: None,
        text: None,
        padding: None,
        corners: None,
        borders: None,
        change: None,
        key: None,
    }
}

impl Input {
    pub fn state(mut self, state: &Entity<InputState>) -> Self {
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
    /// What kind of text it takes, such as `Role::EmailInput`, for screen readers.
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }
    /// Dots instead of letters. The text can't be copied.
    pub fn password(mut self, password: bool) -> Self {
        self.password = password;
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
    /// Only the text, without a box, padding or focus ring, for use inside one.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }
    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }
    /// Another text size. The line is as high as the text needs.
    pub fn text_size(mut self, size: Pixels) -> Self {
        let line = px((f32::from(size) * 1.4).ceil());
        self.text = Some(Type { size, line });
        self
    }
    /// Space left and right of the text.
    pub fn padding(mut self, left: Pixels, right: Pixels) -> Self {
        self.padding = Some((left, right));
        self
    }
    /// For joined controls: the corners that stay round, and the sides with a border.
    pub fn joined(mut self, corners: Corners<Pixels>, borders: Edges<Pixels>) -> Self {
        self.corners = Some(corners);
        self.borders = Some(borders);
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
}

impl Input {
    /// Make the state now, so that something around the field can read it.
    pub(super) fn resolve(&mut self, window: &mut Window, cx: &mut App) -> Entity<InputState> {
        let (value, password) = (self.value.clone(), self.password);
        let make = |window: &mut Window, cx: &mut gpui::Context<InputState>| {
            InputState::new(window, cx)
                .default_value(value)
                .masked(password)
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

/// The state behind a field and the latest `on_change`.
struct Own<S> {
    state: Entity<S>,
    change: Option<OnText>,
    _events: Subscription,
}

/// The field's state: the given one, or its own that is kept between frames.
pub(super) fn text_state<M: base::InputModeKind>(
    id: &ElementId,
    given: Option<Entity<base::InputBaseState<M>>>,
    change: Option<OnText>,
    window: &mut Window,
    cx: &mut App,
    make: impl FnOnce(
        &mut Window,
        &mut gpui::Context<base::InputBaseState<M>>,
    ) -> base::InputBaseState<M>,
) -> Entity<base::InputBaseState<M>> {
    // A field that gets another state starts over with it.
    let which = given.as_ref().map_or(0, |s| s.entity_id().as_u64());
    let key = ElementId::NamedChild(
        std::sync::Arc::new(id.clone()),
        format!("text-{which}").into(),
    );
    let own = window.use_keyed_state(key, cx, |window, cx| {
        let state = given.unwrap_or_else(|| cx.new(|cx| make(window, cx)));
        let _events = cx.subscribe_in(
            &state,
            window,
            |own: &mut Own<_>, state, event, window, cx| {
                if let (InputEvent::Change, Some(change)) = (event, own.change.clone()) {
                    let text = state.read(cx).value();
                    // The callback may redraw this field, so it can't run while we hold it.
                    window.defer(cx, move |window, cx| change(&text, window, cx));
                }
            },
        );
        Own {
            state,
            change: None,
            _events,
        }
    });
    own.update(cx, |own, _| {
        own.change = change;
        own.state.clone()
    })
}

/// Hands the keys of [`InputKey`] to `on_key` before the field sees them.
pub(super) fn keys<E: InteractiveElement + FluentBuilder>(
    el: E,
    empty: bool,
    on_key: Option<OnKey>,
) -> E {
    let Some(f) = on_key else { return el };
    fn take<A: gpui::Action>(
        f: &OnKey,
        key: impl Fn(&A) -> InputKey + 'static,
    ) -> impl Fn(&A, &mut Window, &mut App) + 'static {
        let f = f.clone();
        move |action, window, cx| {
            if f(key(action), window, cx) {
                cx.stop_propagation()
            }
        }
    }
    use InputKey::*;
    let alt = f.clone();
    el.capture_action(take(&f, |_: &base::MoveUp| Up))
        .capture_action(take(&f, |_: &base::MoveDown| Down))
        .capture_action(take(&f, |_: &base::MovePageUp| PageUp))
        .capture_action(take(&f, |_: &base::MovePageDown| PageDown))
        .capture_action(take(&f, |_: &base::MoveToStart| Top))
        .capture_action(take(&f, |_: &base::MoveToEnd| Bottom))
        .capture_action(take(&f, |_: &base::Escape| Escape))
        .capture_action(take(&f, |_: &base::IndentInline| Tab))
        .capture_action(take(&f, |_: &base::OutdentInline| BackTab))
        .capture_action(take(&f, |e: &base::Enter| Enter {
            shift: e.shift,
            second: e.secondary,
            alt: false,
        }))
        .when(empty, |el| {
            el.capture_action(take(&f, |_: &base::Backspace| Backspace))
        })
        // Option-Return has no action.
        .capture_key_down(move |e: &KeyDownEvent, window, cx| {
            let m = e.keystroke.modifiers;
            let enter = Enter {
                shift: m.shift,
                second: m.secondary(cx),
                alt: true,
            };
            if e.keystroke.key == "enter" && m.alt && alt(enter, window, cx) {
                cx.stop_propagation()
            }
        })
}

pub(super) fn editor_style(t: &Theme) -> InputEditorStyle {
    InputEditorStyle {
        foreground: t.color.foreground,
        muted_foreground: t.color.placeholder,
        // macOS tints the caret with the accent color.
        caret: t.pick(t.color.primary, t.color.foreground),
        selection: t.color.selection,
        ..Default::default()
    }
}

/// How the box of a text field looks right now.
#[derive(Clone, Copy, Default)]
pub(super) struct Shell {
    pub focused: bool,
    pub invalid: bool,
    pub disabled: bool,
    pub corners: Option<Corners<Pixels>>,
    pub borders: Option<Edges<Pixels>>,
}

/// The box behind a text field. Text fields show their ring after a click too, as on
/// the web and macOS.
pub(super) fn shell(id: &ElementId, s: Shell, window: &mut Window, cx: &mut App) -> AnyElement {
    let t = cx.theme().clone();
    let c = &t.color;
    let border = if s.invalid {
        c.destructive
    } else if s.focused {
        c.ring
    } else {
        c.input
    };
    let border = toward(id.clone(), "border", border, t.quick(), window, cx);
    // shadcn only shows the red ring with the focus.
    let amount = f32::from((s.focused && !s.disabled) as u8);
    let amount = toward(id.clone(), "ring", amount, t.quick(), window, cx);
    let mut shape = plate(s.corners.unwrap_or(Corners::all(t.radius.md)))
        .bg(c.field)
        .border(border)
        .shadow(t.pick(Shadow::None, Shadow::Xs));
    if amount > 0. {
        let (color, width) = ring(&t, s.invalid, amount);
        shape = shape.ring(color, width);
    }
    if let Some(borders) = s.borders {
        shape = shape.border_widths(borders);
    }
    let shape = div().absolute().inset_0().child(shape);
    shape
        .when(s.disabled, |el| el.opacity(0.5))
        .into_any_element()
}

/// The engine colors only the background of selected text, so this draws those letters
/// again in their own color.
fn selected_text(state: Entity<InputState>, t: &Theme) -> Option<impl IntoElement> {
    let (back, color) = (t.color.selection, t.color.selection_foreground);
    (color != t.color.foreground).then(|| {
        canvas(
            |_, _, _| (),
            move |_, _, window, cx| {
                let s = state.read(cx);
                let range = s.selected_range();
                let shown = s.has_selection_focus(window, cx) && window.is_window_active();
                if range.is_empty() || s.is_composing() || !shown {
                    return;
                }
                let Some(area) = s.range_to_bounds(&range) else {
                    return;
                };
                let (mut text, mut start) = (s.value().to_string(), range.start);
                if s.presentation().is_masked() {
                    const DOT: &str = "•";
                    start = text[..start].chars().count() * DOT.len();
                    text = DOT.repeat(text.chars().count());
                }
                let mask = ContentMask {
                    bounds: area.intersect(&s.input_bounds()),
                    ..Default::default()
                };
                let style = window.text_style();
                let mut run = style.to_run(text.len());
                run.color = color;
                let size = style.font_size.to_pixels(window.rem_size());
                let line = window
                    .text_system()
                    .shape_line(text.into(), size, &[run], None);
                let origin = point(area.left() - line.x_for_index(start), area.top());
                window.with_content_mask(Some(mask), |window| {
                    window.paint_quad(fill(area, back));
                    let _ = line.paint(origin, area.size.height, TextAlign::Left, None, window, cx);
                });
            },
        )
        .absolute()
        .inset_0()
    })
}

impl RenderOnce for Input {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let password = self.password;
        let state = self.resolve(window, cx);
        let role = self.role.unwrap_or(if password {
            Role::PasswordInput
        } else {
            Role::TextInput
        });
        state.update(cx, |s, cx| {
            let now = s.presentation();
            if now.is_masked() != password {
                s.set_masked(password, window, cx);
            }
            if let Some(text) = self.placeholder.filter(|text| text != now.placeholder()) {
                s.set_placeholder(text, window, cx);
            }
            s.set_disabled(self.disabled, cx);
            s.set_readonly(self.readonly, cx);
            s.set_text_align(self.align, cx);
            s.set_editor_style(editor_style(&t));
            let hint = Some(s.presentation().placeholder().clone()).filter(|p| !p.is_empty());
            s.set_accessibility(
                InputAccessibility::new(Some(role))
                    .with_label(self.name.or_else(|| hint.clone()))
                    .with_placeholder(hint)
                    .with_value_exposed(!password),
            );
        });
        let focused = state.focus_handle(cx).is_focused(window);
        let empty = state.read(cx).text().len() == 0;
        let text = self.text.unwrap_or(t.text.sm);
        let side = t.pick(px(8.), px(13.));
        let (left, right) = self.padding.unwrap_or(if self.bare {
            Default::default()
        } else {
            (side, side)
        });
        let back = (!self.bare).then(|| {
            let look = Shell {
                focused,
                invalid: self.invalid,
                disabled: self.disabled,
                corners: self.corners,
                borders: self.borders,
            };
            shell(&self.id, look, window, cx)
        });
        let press = state.clone();
        let field = div()
            .id(self.id)
            .relative()
            .flex()
            .items_center()
            .w_full()
            .min_w_0()
            .h(self
                .height
                .unwrap_or(if self.bare { text.line } else { t.height.md }))
            .pl(left)
            .pr(right)
            .text_size(text.size)
            .line_height(text.line)
            .text_color(t.color.foreground)
            .when(!self.disabled, |el| {
                // The padding belongs to the field too.
                el.cursor_text()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        if !press.focus_handle(cx).is_focused(window) {
                            press.update(cx, |s, cx| s.focus(window, cx));
                        }
                        window.prevent_default();
                    })
            })
            .children(back)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h(text.line)
                    .child(base::Input::new(&state))
                    .children(selected_text(state, &t)),
            );
        keys(field, empty, self.key)
    }
}

/// shadcn's Input of type file: a button and the name of what was chosen.
#[derive(IntoElement)]
pub struct FileInput {
    id: ElementId,
    files: Vec<PathBuf>,
    multiple: bool,
    folders: bool,
    disabled: bool,
    invalid: bool,
    name: Option<SharedString>,
    change: Option<Rc<dyn Fn(Vec<PathBuf>, &mut Window, &mut App)>>,
}

pub fn file_input(id: impl Into<ElementId>) -> FileInput {
    FileInput {
        id: id.into(),
        files: vec![],
        multiple: false,
        folders: false,
        disabled: false,
        invalid: false,
        name: None,
        change: None,
    }
}

impl FileInput {
    /// What is chosen now.
    pub fn files(mut self, files: impl IntoIterator<Item = PathBuf>) -> Self {
        self.files = files.into_iter().collect();
        self
    }
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }
    /// Choose folders instead of files.
    pub fn folders(mut self, folders: bool) -> Self {
        self.folders = folders;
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
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// After the system's dialog, unless it was cancelled.
    pub fn on_change(mut self, f: impl Fn(Vec<PathBuf>, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for FileInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let focus = own_focus(self.id.clone(), window, cx);
        let (state, now) = feel(self.id.clone(), Some(&focus), window, cx);
        let look = Shell {
            focused: now.ring,
            invalid: self.invalid,
            disabled: self.disabled,
            ..Default::default()
        };
        let noun = if self.folders { "Folder" } else { "File" };
        let s = if self.multiple { "s" } else { "" };
        let verb = format!("Choose {noun}{s}");
        let chosen = match &self.files[..] {
            [] => format!("No {} chosen", noun.to_lowercase()),
            [one] => one
                .file_name()
                .unwrap_or(one.as_os_str())
                .to_string_lossy()
                .into_owned(),
            all => format!("{} {}s", all.len(), noun.to_lowercase()),
        };
        let name = self.name.unwrap_or_else(|| verb.clone().into());
        let text = t.text.sm;
        // macOS puts a push button in front of the name and draws no field.
        let (back, verb) = if t.swift() {
            let shape = plate(t.radius.md)
                .bg(if now.down {
                    t.color.pressed
                } else {
                    t.color.secondary
                })
                .border(t.color.input)
                .shadow(Shadow::Xs);
            let amount = f32::from((now.ring || self.invalid) as u8);
            let (color, width) = ring(&t, self.invalid, amount);
            let shape = if amount > 0. {
                shape.ring(color, width)
            } else {
                shape
            };
            let button = div()
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .h(t.height.md)
                .px(px(12.))
                .child(shape)
                .child(div().relative().child(verb));
            (None, button)
        } else {
            let back = shell(&self.id, look, window, cx);
            let button = div().relative().flex_none().font_weight(MEDIUM).child(verb);
            (Some(back), button)
        };
        let pick = self.change.filter(|_| !self.disabled);
        let (files, multiple) = (!self.folders, self.multiple);
        div()
            .id(self.id)
            .relative()
            .flex()
            .items_center()
            .w_full()
            .min_w_0()
            .h(t.height.md)
            .gap(t.pick(px(8.), px(4.)))
            .when(!t.swift(), |el| el.px(px(13.)))
            .text_size(text.size)
            .line_height(text.line)
            .text_color(t.color.foreground)
            .whitespace_nowrap()
            .role(Role::Button)
            .aria_label(name)
            .aria_value(chosen.clone())
            .when(!self.disabled, |el| el.track_focus(&focus).feel(&state))
            .children(back)
            .child(verb)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(t.swift(), |el| el.text_color(t.color.muted_foreground))
                    .child(chosen),
            )
            // The box fades itself, and the rest has to match.
            .when(self.disabled && t.swift(), |el| el.opacity(0.5))
            .when(self.disabled && !t.swift(), |el| {
                el.text_color(t.color.foreground.opacity(0.5))
            })
            .when_some(pick, |el, pick| {
                el.on_click(move |_, window, cx| {
                    let asked = cx.prompt_for_paths(PathPromptOptions {
                        files,
                        directories: !files,
                        multiple,
                        prompt: None,
                    });
                    let pick = pick.clone();
                    window
                        .spawn(cx, async move |cx| {
                            if let Ok(Ok(Some(paths))) = asked.await {
                                let _ = cx.update(|window, cx| pick(paths, window, cx));
                            }
                        })
                        .detach();
                })
            })
    }
}
