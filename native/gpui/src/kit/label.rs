//! shadcn's Label, and the text in front of a macOS control.
use super::*;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, IntoElement, MouseButton, ParentElement, Pixels,
    RenderOnce, Role, SharedString, Styled, Window, div, prelude::*, px,
};
use std::rc::Rc;

pub type OnPress = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Label {
    id: ElementId,
    text: SharedString,
    children: Vec<AnyElement>,
    required: bool,
    disabled: bool,
    invalid: bool,
    line: Option<Pixels>,
    focus: Option<FocusHandle>,
    press: Option<OnPress>,
}

/// The name of a control. Its text is also its id, so set [`Label::id`] where two are alike.
pub fn label(text: impl Into<SharedString>) -> Label {
    let text = text.into();
    Label {
        id: ElementId::Name(text.clone()),
        text,
        children: vec![],
        required: false,
        disabled: false,
        invalid: false,
        line: None,
        focus: None,
        press: None,
    }
}

impl Label {
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }
    /// A star after the text.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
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
    /// A click moves the focus to this control, as with `htmlFor`.
    pub fn focuses(mut self, control: &FocusHandle) -> Self {
        self.focus = Some(control.clone());
        self
    }
    /// A click does what the control does, such as toggling a checkbox.
    pub fn on_press(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.press = Some(Rc::new(f));
        self
    }
    pub(super) fn line(mut self, line: Pixels) -> Self {
        self.line = Some(line);
        self
    }
}
impl ParentElement for Label {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Label {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let text = t.text.sm;
        let (focus, press) = (self.focus, self.press);
        div()
            .id(self.id)
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(text.size)
            .line_height(self.line.unwrap_or(t.pick(px(16.), text.size)))
            .font_weight(t.pick(gpui::FontWeight::NORMAL, MEDIUM))
            .when(self.invalid, |el| el.text_color(t.color.destructive))
            .when(self.disabled, |el| el.opacity(0.5))
            .role(Role::Label)
            .aria_label(self.text.clone())
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .child(self.text)
                    .when(self.required, |el| {
                        el.child(div().text_color(t.color.destructive).child("*"))
                    }),
            )
            .children(self.children)
            .when(!self.disabled, |el| {
                el.when_some(press, |el, press| {
                    el.on_click(move |_, window, cx| press(window, cx))
                })
                .when_some(focus, |el, focus| {
                    el.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        focus.focus(window, cx);
                        window.prevent_default()
                    })
                })
            })
    }
}
