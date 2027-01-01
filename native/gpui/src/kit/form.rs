//! shadcn's Form: fields with a label, a description and a message, checked by rules.
//!
//! Keep a [`FormState`] in your view, draw [`form_field`]s for its fields and put them in
//! a [`form`]. As with react-hook-form, nothing is red before the first try to send it.
//! After that, each change checks its field again.
use super::*;
use gpui::{
    AnyElement, App, Context, Div, ElementId, Entity, FocusHandle, Focusable, IntoElement,
    ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*, px,
};
use std::rc::Rc;

/// What a field holds.
#[derive(Clone, Debug, PartialEq)]
pub enum FormValue {
    Text(SharedString),
    Flag(bool),
    List(Vec<SharedString>),
    Number(f32),
}
macro_rules! values {
    ($($from:ty => |$v:ident| $to:expr,)*) => {$(
        impl From<$from> for FormValue {
            fn from($v: $from) -> Self {
                $to
            }
        }
    )*};
}
values! {
    &str => |v| FormValue::Text(SharedString::new(v)),
    String => |v| FormValue::Text(v.into()),
    SharedString => |v| FormValue::Text(v),
    bool => |v| FormValue::Flag(v),
    Vec<SharedString> => |v| FormValue::List(v),
    f32 => |v| FormValue::Number(v),
}
/// Each gives an empty value if the field holds something else.
impl FormValue {
    pub fn text(&self) -> SharedString {
        match self {
            FormValue::Text(text) => text.clone(),
            _ => Default::default(),
        }
    }
    pub fn flag(&self) -> bool {
        *self == FormValue::Flag(true)
    }
    pub fn list(&self) -> Vec<SharedString> {
        match self {
            FormValue::List(list) => list.clone(),
            _ => vec![],
        }
    }
    pub fn number(&self) -> f32 {
        match self {
            FormValue::Number(number) => *number,
            _ => 0.,
        }
    }
    fn is_empty(&self) -> bool {
        match self {
            FormValue::Text(text) => text.trim().is_empty(),
            FormValue::Flag(on) => !on,
            FormValue::List(list) => list.is_empty(),
            FormValue::Number(_) => false,
        }
    }
}

/// Gives a message if something is wrong. The form is there to compare with other fields.
type Rule = Box<dyn Fn(&FormValue, &FormState) -> Option<SharedString>>;
type Submit = Rc<dyn Fn(&Entity<FormState>, &mut Window, &mut App)>;

/// The text must not be empty, the box must be checked, or something must be chosen.
pub fn required(
    message: impl Into<SharedString>,
) -> impl Fn(&FormValue, &FormState) -> Option<SharedString> {
    let message = message.into();
    move |value, _| value.is_empty().then(|| message.clone())
}
/// At least this many characters, or things chosen.
pub fn at_least(
    count: usize,
    message: impl Into<SharedString>,
) -> impl Fn(&FormValue, &FormState) -> Option<SharedString> {
    let message = message.into();
    move |value, _| {
        let now = match value {
            FormValue::List(list) => list.len(),
            other => other.text().chars().count(),
        };
        (now < count).then(|| message.clone())
    }
}

struct Entry {
    name: SharedString,
    first: FormValue,
    value: FormValue,
    rules: Vec<Rule>,
    error: Option<SharedString>,
    /// From the control, once it was drawn.
    focus: Option<FocusHandle>,
    /// Puts a text into the field on the screen.
    write: Option<Rc<dyn Fn(SharedString, &mut Window, &mut App)>>,
    /// Return sends the form from here.
    sends: bool,
}

#[derive(Default)]
pub struct FormState {
    entries: Vec<Entry>,
    tried: bool,
    submit: Option<Submit>,
}

impl FormState {
    pub fn new() -> Self {
        Self::default()
    }
    /// Add a field with the value it starts with.
    pub fn field(mut self, name: impl Into<SharedString>, first: impl Into<FormValue>) -> Self {
        let first = first.into();
        self.entries.push(Entry {
            name: name.into(),
            value: first.clone(),
            first,
            rules: vec![],
            error: None,
            focus: None,
            write: None,
            sends: false,
        });
        self
    }
    /// A rule for the field that was added last. The first rule that fails gives the message.
    pub fn rule(
        mut self,
        rule: impl Fn(&FormValue, &FormState) -> Option<SharedString> + 'static,
    ) -> Self {
        let entry = self.entries.last_mut().expect("Add a field first");
        entry.rules.push(Box::new(rule));
        self
    }

    fn at(&self, name: &str) -> usize {
        let at = self.entries.iter().position(|e| e.name == name);
        at.unwrap_or_else(|| panic!("The form has no field {name}"))
    }
    pub fn value(&self, name: &str) -> &FormValue {
        &self.entries[self.at(name)].value
    }
    pub fn error(&self, name: &str) -> Option<SharedString> {
        self.entries[self.at(name)].error.clone()
    }
    pub fn is_dirty(&self) -> bool {
        self.entries.iter().any(|e| e.value != e.first)
    }
    /// Whether all rules hold, without showing any message.
    pub fn is_valid(&self) -> bool {
        (0..self.entries.len()).all(|i| self.check(i).is_none())
    }
    fn check(&self, i: usize) -> Option<SharedString> {
        let entry = &self.entries[i];
        entry.rules.iter().find_map(|rule| rule(&entry.value, self))
    }

    fn changed(&mut self, name: &str, value: FormValue, cx: &mut Context<Self>) {
        let i = self.at(name);
        self.entries[i].value = value;
        // This also clears a message from `set_error`.
        self.entries[i].error = self.check(i).filter(|_| self.tried);
        cx.notify();
    }
    /// Show a message that no rule can know, such as a name that is taken.
    pub fn set_error(
        &mut self,
        name: &str,
        message: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let i = self.at(name);
        self.entries[i].error = Some(message.into());
        cx.notify();
    }
    /// Check everything and show the messages.
    pub fn validate(&mut self, cx: &mut Context<Self>) -> bool {
        self.tried = true;
        for i in 0..self.entries.len() {
            self.entries[i].error = self.check(i);
        }
        cx.notify();
        self.entries.iter().all(|e| e.error.is_none())
    }
}

/// Set a field from elsewhere.
pub fn set_form_value(
    form: &Entity<FormState>,
    name: &str,
    value: impl Into<FormValue>,
    window: &mut Window,
    cx: &mut App,
) {
    let value = value.into();
    let write = form.update(cx, |form, cx| {
        form.changed(name, value.clone(), cx);
        form.entries[form.at(name)].write.clone()
    });
    if let Some(write) = write {
        write(value.text(), window, cx)
    }
}
/// Back to what it started with, without messages.
pub fn reset_form(form: &Entity<FormState>, window: &mut Window, cx: &mut App) {
    let writes = form.update(cx, |form, cx| {
        form.tried = false;
        cx.notify();
        let back = form.entries.iter_mut().filter_map(|e| {
            e.value = e.first.clone();
            e.error = None;
            Some((e.write.clone()?, e.first.text()))
        });
        back.collect::<Vec<_>>()
    });
    for (write, text) in writes {
        write(text, window, cx)
    }
}
/// What the button that sends the form does. If something is wrong, the first field with a
/// message gets the focus.
pub fn submit_form(form: &Entity<FormState>, window: &mut Window, cx: &mut App) {
    if form.update(cx, |form, cx| form.validate(cx)) {
        if let Some(submit) = form.read(cx).submit.clone() {
            submit(form, window, cx)
        }
        return;
    }
    let mut wrong = form.read(cx).entries.iter().filter(|e| e.error.is_some());
    if let Some(focus) = wrong.find_map(|e| e.focus.clone()) {
        focus.focus(window, cx)
    }
}

/// Holds the fields. Return in a one-line field sends the form.
#[derive(IntoElement)]
pub struct Form {
    id: ElementId,
    state: Entity<FormState>,
    submit: Option<Submit>,
    el: Div,
}
pub fn form(id: impl Into<ElementId>, state: &Entity<FormState>) -> Form {
    Form {
        id: id.into(),
        state: state.clone(),
        submit: None,
        el: div(),
    }
}
impl Form {
    /// When it is sent and all rules hold.
    pub fn on_submit(
        mut self,
        f: impl Fn(&Entity<FormState>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.submit = Some(Rc::new(f));
        self
    }
}
impl ParentElement for Form {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.el.extend(elements)
    }
}
impl RenderOnce for Form {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        state.update(cx, |state, _| state.submit = self.submit);
        self.el
            .id(self.id)
            .flex()
            .flex_col()
            .w_full()
            .gap(px(cx.theme().pick(20., 32.)))
            .role(gpui::Role::Form)
            .capture_action(move |_: &gpui_base::input::Enter, window, cx| {
                let mut all = state.read(cx).entries.iter();
                let here =
                    |e: &Entry| e.sends && e.focus.as_ref().is_some_and(|f| f.is_focused(window));
                if all.any(here) {
                    cx.stop_propagation();
                    submit_form(&state, window, cx)
                }
            })
    }
}

/// What a control in a form needs to know.
pub struct FormControl {
    pub value: FormValue,
    pub invalid: bool,
    /// Hand it to the control, so that the form can move there.
    pub focus: FocusHandle,
    pub set: Rc<dyn Fn(FormValue, &mut Window, &mut App)>,
}

enum Control {
    None,
    Input(Input),
    Textarea(Textarea),
    Other(Box<dyn FnOnce(FormControl) -> AnyElement>),
}

/// One field of a form. It brings the value to the control and back.
#[derive(IntoElement)]
pub struct FormField {
    form: Entity<FormState>,
    name: SharedString,
    label: Option<SharedString>,
    description: Option<FieldDescription>,
    required: bool,
    horizontal: bool,
    control: Control,
}
pub fn form_field(form: &Entity<FormState>, name: impl Into<SharedString>) -> FormField {
    FormField {
        form: form.clone(),
        name: name.into(),
        label: None,
        description: None,
        required: false,
        horizontal: false,
        control: Control::None,
    }
}
impl FormField {
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn description(mut self, text: impl Into<FieldDescription>) -> Self {
        self.description = Some(text.into());
        self
    }
    /// Only draws the star. The rule is part of the [`FormState`].
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }
    /// The control first and the text beside it, for a checkbox.
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }
    /// The form takes care of its value, state and `on_change`.
    pub fn input(mut self, input: Input) -> Self {
        self.control = Control::Input(input);
        self
    }
    pub fn textarea(mut self, textarea: Textarea) -> Self {
        self.control = Control::Textarea(textarea);
        self
    }
    /// Any other control.
    pub fn control<E: IntoElement>(
        mut self,
        draw: impl FnOnce(FormControl) -> E + 'static,
    ) -> Self {
        self.control = Control::Other(Box::new(|control| draw(control).into_any_element()));
        self
    }
}

impl RenderOnce for FormField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (form, name) = (self.form, self.name);
        let (value, error) = {
            let form = form.read(cx);
            (form.value(&name).clone(), form.error(&name))
        };
        let invalid = error.is_some();
        let set: Rc<dyn Fn(FormValue, &mut Window, &mut App)> = {
            let (form, name) = (form.clone(), name.clone());
            Rc::new(move |value, _, cx| form.update(cx, |form, cx| form.changed(&name, value, cx)))
        };
        let typed = set.clone();
        let typed =
            move |text: &str, window: &mut Window, cx: &mut App| typed(text.into(), window, cx);
        let mut write: Option<Rc<dyn Fn(SharedString, &mut Window, &mut App)>> = None;
        let mut sends = false;
        // A click on the label of a checkbox or switch toggles it.
        let mut toggle = None;
        let (focus, control) = match self.control {
            Control::Input(input) => {
                let mut input = input.value(value.text()).invalid(invalid).on_change(typed);
                let state = input.resolve(window, cx);
                sends = true;
                let focus = state.focus_handle(cx);
                write = Some(Rc::new(move |text, window, cx| {
                    state.update(cx, |s, cx| s.set_value(text, window, cx))
                }));
                (focus, input.into_any_element())
            }
            Control::Textarea(area) => {
                let mut area = area.value(value.text()).invalid(invalid).on_change(typed);
                let state = area.resolve(window, cx);
                let focus = state.focus_handle(cx);
                write = Some(Rc::new(move |text, window, cx| {
                    state.update(cx, |s, cx| s.set_value(text, window, cx))
                }));
                (focus, area.into_any_element())
            }
            other => {
                let focus = own_focus(name.clone(), window, cx);
                if let FormValue::Flag(on) = value {
                    let set = set.clone();
                    toggle = Some(move |window: &mut Window, cx: &mut App| {
                        set((!on).into(), window, cx)
                    });
                }
                let control = FormControl {
                    value,
                    invalid,
                    focus: focus.clone(),
                    set,
                };
                let control = match other {
                    Control::Other(draw) => draw(control),
                    _ => div().into_any_element(),
                };
                (focus, control)
            }
        };
        form.update(cx, |form, _| {
            let i = form.at(&name);
            let entry = &mut form.entries[i];
            entry.focus = Some(focus.clone());
            (entry.write, entry.sends) = (write, sends);
        });
        let label = self.label.map(|text| {
            let text = label(text)
                .id(name.clone())
                .invalid(invalid)
                .required(self.required);
            match toggle {
                Some(toggle) => text.on_press(toggle),
                None => text.focuses(&focus),
            }
        });
        let error = field_error(error);
        if self.horizontal {
            let mut text = field_content();
            if let Some(label) = label {
                text = text.label(label)
            }
            if let Some(description) = self.description {
                text = text.description(description)
            }
            let row = field(name).horizontal().invalid(invalid);
            return row
                .child(control)
                .content(text.error(error))
                .into_any_element();
        }
        let t = cx.theme();
        div()
            .id(name)
            .flex()
            .flex_col()
            .w_full()
            .gap(px(t.pick(6., 8.)))
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .children(label.map(|label| div().flex().child(label)))
            .child(control)
            .children(self.description)
            .when(!error.is_empty(), |el| el.child(error))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[gpui::test]
    fn messages_wait_for_the_first_try(cx: &mut TestAppContext) {
        let form = cx.new(|_| {
            FormState::new()
                .field("name", "")
                .rule(at_least(2, "Too short"))
                .field("again", "")
                .rule(|v, form| (v != form.value("name")).then(|| "Not the same".into()))
        });
        form.update(cx, |form, cx| {
            form.changed("name", "a".into(), cx);
            assert_eq!(form.error("name"), None);
            assert!(form.is_dirty() && !form.is_valid());
            assert!(!form.validate(cx));
            assert_eq!(form.error("name"), Some("Too short".into()));
            assert_eq!(form.error("again"), Some("Not the same".into()));
            form.changed("name", "ab".into(), cx);
            form.changed("again", "ab".into(), cx);
            assert!(form.error("name").is_none() && form.validate(cx));
        });
    }
}
