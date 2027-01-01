//! shadcn's RadioGroup and macOS radio buttons.
use super::checkbox::{Tick, is_return, tick};
use super::*;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, IntoElement, KeyDownEvent, RenderOnce, Role,
    SharedString, Styled, Toggled, Window, div, prelude::*, px,
};
use std::rc::Rc;

type Pick = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// One choice of a [`radio_group`].
pub struct RadioItem {
    value: SharedString,
    label: Option<SharedString>,
    description: Option<SharedString>,
    disabled: bool,
}
/// The value is also the label, until [`RadioItem::label`] sets another.
pub fn radio_item(value: impl Into<SharedString>) -> RadioItem {
    let value = value.into();
    RadioItem {
        label: Some(value.clone()),
        value,
        description: None,
        disabled: false,
    }
}
impl RadioItem {
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    value: Option<SharedString>,
    items: Vec<RadioItem>,
    name: Option<SharedString>,
    horizontal: bool,
    cards: bool,
    disabled: bool,
    invalid: bool,
    focus: Option<FocusHandle>,
    change: Option<Pick>,
}

pub fn radio_group(id: impl Into<ElementId>) -> RadioGroup {
    RadioGroup {
        id: id.into(),
        value: None,
        items: vec![],
        name: None,
        horizontal: false,
        cards: false,
        disabled: false,
        invalid: false,
        focus: None,
        change: None,
    }
}

impl RadioGroup {
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }
    pub fn item(mut self, item: RadioItem) -> Self {
        self.items.push(item);
        self
    }
    /// What screen readers call the group.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// Beside each other.
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }
    /// Each choice in a box of its own, which can be clicked anywhere.
    pub fn cards(mut self) -> Self {
        self.cards = true;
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
    /// Focusing this handle focuses the chosen item. For labels and forms.
    pub fn focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    pub fn on_change(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }
}

/// A step that an arrow key, Home or End takes in a group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Step {
    On,
    Back,
    First,
    Last,
}
impl Step {
    /// Radio groups take all four arrows, whatever their direction.
    pub fn any(key: &KeyDownEvent) -> Option<Self> {
        Self::along(key, true).or(Self::along(key, false))
    }
    pub fn along(e: &KeyDownEvent, vertical: bool) -> Option<Self> {
        if e.keystroke.modifiers.modified() {
            return None;
        }
        Some(match (e.keystroke.key.as_str(), vertical) {
            ("down", true) | ("right", false) => Step::On,
            ("up", true) | ("left", false) => Step::Back,
            ("home", _) => Step::First,
            ("end", _) => Step::Last,
            _ => return None,
        })
    }
    /// The next of `len` items that can be used, going around at the ends.
    pub fn from(self, at: usize, len: usize, usable: impl Fn(usize) -> bool) -> Option<usize> {
        let (start, back) = match self {
            Step::On => (at + 1, false),
            Step::Back => (at + len - 1, true),
            Step::First => (0, false),
            Step::Last => (len - 1, true),
        };
        let mut all = (0..len).map(|n| if back { start + len - n } else { start + n } % len);
        all.find(|i| usable(*i))
    }
}

/// Hand the focus of a whole group on to one of its items.
pub(super) fn pass_focus<E: InteractiveElement>(
    el: E,
    group: Option<FocusHandle>,
    item: Option<&FocusHandle>,
    window: &mut Window,
    cx: &mut App,
) -> E {
    let Some(group) = group else { return el };
    if let (true, Some(item)) = (group.is_focused(window), item) {
        let item = item.clone();
        window.defer(cx, move |window, cx| item.focus(window, cx));
    }
    el.track_focus(&group.tab_stop(false))
}

/// The button alone.
fn radio(
    id: ElementId,
    on: bool,
    (disabled, invalid): (bool, bool),
    focus: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<gpui::Div> {
    let (state, now) = feel(id.clone(), Some(focus), window, cx);
    let t = cx.theme().clone();
    let size = px(t.pick(14., 16.));
    let look = Tick {
        on,
        invalid,
        round: true,
        size,
    };
    let shape = tick(&id, look, now, window, cx);
    let (dot, color) = t.pick((5., t.color.primary_foreground), (8., t.color.primary));
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(size)
        .role(Role::RadioButton)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .child(shape)
        .when(on, |el| {
            el.child(div().relative().size(px(dot)).rounded_full().bg(color))
        })
        .when(disabled, |el| el.opacity(0.5))
        .when(!disabled, |el| el.track_focus(focus).feel(&state))
}

impl RenderOnce for RadioGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let base = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "item".into());
        let id = |i: usize| {
            ElementId::NamedChild(std::sync::Arc::new(base.clone()), i.to_string().into())
        };
        let usable: Vec<bool> = self
            .items
            .iter()
            .map(|i| !i.disabled && !self.disabled)
            .collect();
        let chosen = self
            .items
            .iter()
            .position(|i| Some(&i.value) == self.value.as_ref());
        // Tab enters the group at the chosen one, or the first.
        let stop = chosen
            .filter(|i| usable[*i])
            .or_else(|| usable.iter().position(|u| *u));
        let focus: Vec<FocusHandle> = (0..self.items.len())
            .map(|i| own_focus(id(i), window, cx).tab_stop(Some(i) == stop))
            .collect();
        let values: Vec<SharedString> = self.items.iter().map(|i| i.value.clone()).collect();
        let mut items: Vec<AnyElement> = vec![];
        for (i, item) in self.items.into_iter().enumerate() {
            let on = chosen == Some(i);
            let off = !usable[i];
            let pick = self.change.clone().filter(|_| !off && !on).map(|change| {
                let value = item.value.clone();
                move |window: &mut Window, cx: &mut App| change(&value, window, cx)
            });
            let button = radio(id(i), on, (off, self.invalid), &focus[i], window, cx)
                .when_some(item.label.clone(), |el, name| el.aria_label(name))
                .when_some(pick.clone(), |el, pick| {
                    el.on_click(move |e, window, cx| {
                        // A card takes the press too.
                        cx.stop_propagation();
                        if !is_return(e) {
                            pick(window, cx)
                        }
                    })
                });
            let Some(text) = item.label else {
                items.push(button.into_any_element());
                continue;
            };
            let mut name = label(text).id(("label", i));
            if let Some(pick) = pick.clone().filter(|_| !self.cards) {
                name = name.on_press(pick);
            }
            let row = field(("row", i))
                .horizontal()
                .disabled(off)
                .invalid(self.invalid);
            let long = item.description.is_some();
            let content = |name| {
                let content = field_content().label(name);
                match item.description {
                    Some(text) => content.description(text),
                    None => content,
                }
            };
            items.push(if self.cards {
                let card = field_card(("card", i), row.content(content(name)).child(button));
                let card = card.checked(on).disabled(off);
                match pick {
                    Some(pick) => card.on_press(pick).into_any_element(),
                    None => card.into_any_element(),
                }
            } else if long {
                row.child(button).content(content(name)).into_any_element()
            } else {
                let row = row.child(button).label(name);
                // Beside each other, a row must not take the whole width.
                let space = div().when(self.horizontal, |el| el.flex_none());
                space.child(row).into_any_element()
            });
        }
        let change = self.change;
        let el = div().id(self.id);
        let first = stop.map(|i| focus[i].clone());
        pass_focus(el, self.focus, first.as_ref(), window, cx)
            .flex()
            .when(!self.horizontal, |el| el.flex_col())
            .gap(px(if self.horizontal {
                t.pick(16., 20.)
            } else if self.cards {
                t.pick(8., 12.)
            } else {
                t.pick(6., 12.)
            }))
            .role(Role::RadioGroup)
            .when_some(self.name, |el, name| el.aria_label(name))
            .on_key_down(move |e, window, cx| {
                let (Some(step), Some(at)) = (
                    Step::any(e).filter(|s| matches!(s, Step::On | Step::Back)),
                    focus.iter().position(|f| f.is_focused(window)),
                ) else {
                    return;
                };
                cx.stop_propagation();
                window.prevent_default();
                if let Some(to) = step.from(at, focus.len(), |i| usable[i]) {
                    focus[to].focus(window, cx);
                    // Arrows choose at once.
                    if let Some(change) = change.as_ref().filter(|_| chosen != Some(to)) {
                        change(&values[to], window, cx)
                    }
                }
            })
            .children(items)
    }
}

#[cfg(test)]
mod tests {
    use super::Step::*;
    #[test]
    fn steps_go_around_and_skip() {
        let all = |_| true;
        assert_eq!(On.from(2, 3, all), Some(0));
        assert_eq!(Back.from(0, 3, all), Some(2));
        assert_eq!(First.from(1, 3, |i| i > 0), Some(1));
        assert_eq!(Last.from(1, 3, |i| i < 2), Some(1));
        assert_eq!(On.from(0, 3, |i| i != 1), Some(2));
        assert_eq!(Back.from(2, 3, |i| i != 1), Some(0));
        assert_eq!(On.from(0, 2, |_| false), None);
    }
}
