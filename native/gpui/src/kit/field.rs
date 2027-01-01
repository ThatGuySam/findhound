//! shadcn's Field: a control with its name, a description and what is wrong with it. And
//! the parts that hold several fields together.
use super::label::OnPress;
use super::*;
use gpui::{
    AnyElement, App, Div, ElementId, Hsla, IntoElement, ParentElement, Pixels, RenderOnce, Role,
    SharedString, Styled, Window, canvas, div, prelude::*, px,
};
use std::rc::Rc;

/// Where the label goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum FieldLayout {
    /// Above the control.
    #[default]
    Vertical,
    /// Beside it.
    Horizontal,
    /// Beside it from 448 points on.
    Responsive,
}

enum Part {
    Label(Label),
    Title(SharedString),
    Description(FieldDescription),
    Error(FieldError),
    Content(FieldContent),
    Other(AnyElement),
}

/// Parts in the order in which they were added.
#[derive(Default)]
struct Parts(Vec<Part>);

macro_rules! parts {
    () => {
        pub fn label(mut self, label: Label) -> Self {
            self.parts.0.push(Part::Label(label));
            self
        }
        /// Text like a label, where something else is the label already.
        pub fn title(mut self, title: impl Into<SharedString>) -> Self {
            self.parts.0.push(Part::Title(title.into()));
            self
        }
        pub fn description(mut self, text: impl Into<FieldDescription>) -> Self {
            self.parts.0.push(Part::Description(text.into()));
            self
        }
        /// Nothing is drawn without a message.
        pub fn error(mut self, error: impl Into<FieldError>) -> Self {
            self.parts.0.push(Part::Error(error.into()));
            self
        }
    };
}

impl Parts {
    fn draw(self, look: Look, t: &Theme) -> Vec<AnyElement> {
        let snug = t.pick(px(16.), px(19.));
        let count = self.0.len();
        let labelled = self.0.iter().any(|p| matches!(p, Part::Content(_)));
        let parts = self.0.into_iter().enumerate();
        parts
            .map(|(i, part)| match part {
                Part::Label(label) => {
                    let label = label.line(snug).disabled(look.disabled);
                    let label = div().child(label.invalid(look.invalid));
                    label
                        .when(look.beside, |el| el.flex_auto())
                        .into_any_element()
                }
                Part::Title(text) => div()
                    .line_height(snug)
                    .font_weight(t.pick(gpui::FontWeight::NORMAL, MEDIUM))
                    .when(look.disabled, |el| el.opacity(0.5))
                    .when(look.invalid, |el| el.text_color(t.color.destructive))
                    .child(text)
                    .into_any_element(),
                // Closer to what is above it when a control follows.
                Part::Description(text) => div()
                    .when(i > 0 && i + 2 == count && !look.beside, |el| {
                        el.mt(t.pick(px(-2.), px(-4.)))
                    })
                    .child(text)
                    .into_any_element(),
                Part::Error(error) => error.into_any_element(),
                Part::Content(mut content) => {
                    content.look = Look {
                        beside: false,
                        ..look
                    };
                    content.into_any_element()
                }
                // A checkbox lines up with the first line of the text.
                Part::Other(el) => div()
                    .when(look.beside, |el| el.flex_none())
                    .when(look.beside && labelled && i == 0, |el| el.mt(px(1.)))
                    .when(!look.beside, |el| el.w_full())
                    .child(el)
                    .into_any_element(),
            })
            .collect()
    }
}

#[derive(Clone, Copy, Default)]
struct Look {
    invalid: bool,
    disabled: bool,
    beside: bool,
}

#[derive(IntoElement)]
pub struct Field {
    id: ElementId,
    parts: Parts,
    layout: FieldLayout,
    look: Look,
}

/// Add the parts in the order in which they should appear: [`Field::label`], a control with
/// `child`, [`Field::description`] and [`Field::error`].
pub fn field(id: impl Into<ElementId>) -> Field {
    Field {
        id: id.into(),
        parts: Parts::default(),
        layout: Default::default(),
        look: Default::default(),
    }
}
impl Field {
    parts!();
    /// Label and description together, beside a control.
    pub fn content(mut self, content: FieldContent) -> Self {
        self.parts.0.push(Part::Content(content));
        self
    }
    pub fn layout(mut self, layout: FieldLayout) -> Self {
        self.layout = layout;
        self
    }
    pub fn horizontal(self) -> Self {
        self.layout(FieldLayout::Horizontal)
    }
    /// Turns the label red. Tell the control too.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.look.invalid = invalid;
        self
    }
    /// Fades the label. Tell the control too.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.look.disabled = disabled;
        self
    }
}
impl ParentElement for Field {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.parts.0.extend(elements.into_iter().map(Part::Other))
    }
}

impl RenderOnce for Field {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let key = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "width".into());
        let wide = window.use_keyed_state(key, cx, |_, _| false);
        let beside = match self.layout {
            FieldLayout::Vertical => false,
            FieldLayout::Horizontal => true,
            FieldLayout::Responsive => *wide.read(cx),
        };
        let top = beside && self.parts.0.iter().any(|p| matches!(p, Part::Content(_)));
        let look = Look {
            beside,
            ..self.look
        };
        div()
            .id(self.id)
            .relative()
            .flex()
            .w_full()
            .gap(if beside {
                t.pick(px(8.), px(12.))
            } else {
                t.pick(px(6.), px(12.))
            })
            .when(!beside, |el| el.flex_col())
            .when(beside && !top, |el| el.items_center())
            .when(top, |el| el.items_start())
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .role(Role::Group)
            .when(self.layout == FieldLayout::Responsive, |el| {
                let measure = move |b: gpui::Bounds<Pixels>, _: &mut Window, cx: &mut App| {
                    let now = b.size.width >= px(448.);
                    if *wide.read(cx) != now {
                        wide.update(cx, |wide, cx| {
                            *wide = now;
                            cx.notify()
                        })
                    }
                };
                el.child(canvas(measure, |_, _, _, _| ()).absolute().inset_0())
            })
            .children(self.parts.draw(look, &t))
    }
}

#[derive(IntoElement)]
pub struct FieldContent {
    parts: Parts,
    look: Look,
}
/// Text that stands beside a control: a label or title, and a description.
pub fn field_content() -> FieldContent {
    FieldContent {
        parts: Parts::default(),
        look: Default::default(),
    }
}
impl FieldContent {
    parts!();
}
impl ParentElement for FieldContent {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.parts.0.extend(elements.into_iter().map(Part::Other))
    }
}
impl RenderOnce for FieldContent {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(t.pick(px(2.), px(6.)))
            .children(self.parts.draw(self.look, t))
    }
}

/// Small print under a control. Text converts into it, and so can an element with links.
#[derive(IntoElement)]
pub struct FieldDescription(AnyElement);
pub fn field_description(text: impl IntoElement) -> FieldDescription {
    FieldDescription(text.into_any_element())
}
impl From<&'static str> for FieldDescription {
    fn from(text: &'static str) -> Self {
        field_description(text)
    }
}
impl From<String> for FieldDescription {
    fn from(text: String) -> Self {
        field_description(text)
    }
}
impl From<SharedString> for FieldDescription {
    fn from(text: SharedString) -> Self {
        field_description(text)
    }
}
impl RenderOnce for FieldDescription {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let text = t.pick(t.text.xs, t.text.sm);
        div()
            .text_size(text.size)
            .line_height(t.pick(text.line, px(21.)))
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(t.color.muted_foreground)
            .child(self.0)
    }
}

/// What is wrong, in red. Several different messages become a list.
#[derive(IntoElement, Default)]
pub struct FieldError(Vec<SharedString>);
pub fn field_error<T: Into<SharedString>>(messages: impl IntoIterator<Item = T>) -> FieldError {
    let mut all: Vec<SharedString> = vec![];
    for message in messages {
        let message = message.into();
        if !message.is_empty() && !all.contains(&message) {
            all.push(message)
        }
    }
    FieldError(all)
}
impl<T: Into<SharedString>> From<T> for FieldError {
    fn from(message: T) -> Self {
        field_error([message])
    }
}
impl FieldError {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
impl RenderOnce for FieldError {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let text = t.pick(t.text.xs, t.text.sm);
        let color = t.color.destructive;
        let list = self.0.len() > 1;
        let all = self.0.join("\n");
        let lines = self.0.into_iter().map(|message| {
            let line = div().flex().gap(px(7.));
            line.when(list, |el| {
                el.ml(px(4.)).child(
                    div()
                        .flex_none()
                        .mt((text.line - px(5.)) / 2.)
                        .size(px(5.))
                        .rounded_full()
                        .bg(color),
                )
            })
            .child(div().flex_1().min_w_0().child(message))
        });
        div()
            .id("error")
            .flex()
            .flex_col()
            .gap(px(4.))
            .text_size(text.size)
            .line_height(text.line)
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(color)
            // An empty one still gets the gap of its parent.
            .when(all.is_empty(), |el| el.hidden())
            .when(!all.is_empty(), |el| el.role(Role::Alert).aria_label(all))
            .children(lines)
    }
}

/// Several fields under each other.
pub fn field_group(cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(cx.theme().pick(px(16.), px(28.)))
}
/// The same, closer together: checkboxes, or a group within a group.
pub fn field_group_tight(cx: &App) -> Div {
    field_group(cx).gap(cx.theme().pick(px(8.), px(12.)))
}

#[derive(IntoElement)]
pub struct FieldSet {
    legend: SharedString,
    small: bool,
    tight: bool,
    description: Option<FieldDescription>,
    children: Vec<AnyElement>,
}
/// Fields under a heading.
pub fn field_set(legend: impl Into<SharedString>) -> FieldSet {
    FieldSet {
        legend: legend.into(),
        small: false,
        tight: false,
        description: None,
        children: vec![],
    }
}
impl FieldSet {
    /// A heading as large as a label.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    /// Closer together, for checkboxes or radios.
    pub fn tight(mut self) -> Self {
        self.tight = true;
        self
    }
    pub fn description(mut self, text: impl Into<FieldDescription>) -> Self {
        self.description = Some(text.into());
        self
    }
}
impl ParentElement for FieldSet {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}
impl RenderOnce for FieldSet {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let gap = if self.tight { (8., 12.) } else { (12., 24.) };
        let gap = px(t.pick(gap.0, gap.1));
        let size = if self.small { t.text.sm } else { t.text.base };
        let under = if self.description.is_some() {
            t.pick(px(2.), px(6.))
        } else {
            t.pick(px(8.), px(12.))
        };
        div()
            .id(ElementId::Name(self.legend.clone()))
            .flex()
            .flex_col()
            .w_full()
            .role(Role::Group)
            .aria_label(self.legend.clone())
            .child(
                div()
                    .mb(under)
                    .text_size(size.size)
                    .line_height(size.line)
                    .font_weight(t.pick(SEMIBOLD, MEDIUM))
                    .child(self.legend),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(gap)
                    .children(self.description)
                    .children(self.children),
            )
    }
}

/// A line between fields, with an optional word on it. `back` is the color behind it.
pub fn field_separator(text: Option<SharedString>, back: Option<Hsla>, cx: &App) -> Div {
    let t = cx.theme();
    let line = div().h(px(1.)).bg(t.color.border);
    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .h(px(20.))
        .my(px(-8.))
        .child(line.absolute().left_0().right_0().top(px(10.)))
        .children(text.map(|text| {
            div()
                .relative()
                .px(px(8.))
                .bg(back.unwrap_or(t.color.background))
                .text_size(t.text.sm.size)
                .line_height(t.text.sm.line)
                .text_color(t.color.muted_foreground)
                .child(text)
        }))
}

#[derive(IntoElement)]
pub struct FieldCard {
    id: ElementId,
    field: Field,
    checked: bool,
    disabled: bool,
    press: Option<OnPress>,
}
/// A field in a box, where a click anywhere picks it.
pub fn field_card(id: impl Into<ElementId>, field: Field) -> FieldCard {
    FieldCard {
        id: id.into(),
        field,
        checked: false,
        disabled: false,
        press: None,
    }
}
impl FieldCard {
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_press(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.press = Some(Rc::new(f));
        self
    }
}
impl RenderOnce for FieldCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let c = &t.color;
        let (line, back) = if self.checked {
            (c.primary, c.primary.opacity(t.mode(0.05, 0.1)))
        } else {
            (c.border, t.pick(c.card, clear()))
        };
        let id = self.id.clone();
        let line = toward(id.clone(), "line", line, t.quick(), window, cx);
        let back = toward(id, "back", back, t.quick(), window, cx);
        div()
            .id(self.id)
            .relative()
            .w_full()
            .p(t.pick(px(12.), px(17.)))
            .child(plate(t.radius.md).bg(back).border(line))
            .child(self.field.disabled(self.disabled))
            .when_some(self.press.filter(|_| !self.disabled), |el, press| {
                el.on_click(move |_, window, cx| press(window, cx))
            })
    }
}
