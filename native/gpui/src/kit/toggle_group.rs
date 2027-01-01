//! shadcn's ToggleGroup, and the macOS segmented control.
use super::radio_group::{Step, pass_focus};
use super::toggle::Face;
use super::*;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Corners, ElementId, FocusHandle, IntoElement, Pixels,
    RenderOnce, Role, SharedString, Styled, Toggled, Window, div, prelude::*, px,
};
use std::{rc::Rc, sync::Arc};

type OnChange = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;

/// One button of a [`toggle_group`].
pub struct ToggleItem {
    value: SharedString,
    icon: Option<Icon>,
    label: Option<SharedString>,
    name: Option<SharedString>,
    tile: Option<(Pixels, AnyElement)>,
    disabled: bool,
}
pub fn toggle_item(value: impl Into<SharedString>) -> ToggleItem {
    ToggleItem {
        value: value.into(),
        icon: None,
        label: None,
        name: None,
        tile: None,
        disabled: false,
    }
}
impl ToggleItem {
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// What screen readers call it, if it only shows an icon.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// A square of this size with any content, for choices that need a picture. For groups
    /// with space between the items.
    pub fn tile(mut self, size: Pixels, content: impl IntoElement) -> Self {
        self.tile = Some((size, content.into_any_element()));
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(IntoElement)]
pub struct ToggleGroup {
    id: ElementId,
    values: Vec<SharedString>,
    items: Vec<ToggleItem>,
    multiple: bool,
    required: bool,
    vertical: bool,
    variant: ToggleVariant,
    size: ToggleSize,
    spacing: f32,
    name: Option<SharedString>,
    disabled: bool,
    invalid: bool,
    focus: Option<FocusHandle>,
    change: Option<OnChange>,
}

/// One choice and joined buttons, until told otherwise. In the Swift look that is a
/// segmented control.
pub fn toggle_group(id: impl Into<ElementId>) -> ToggleGroup {
    ToggleGroup {
        id: id.into(),
        values: vec![],
        items: vec![],
        multiple: false,
        required: false,
        vertical: false,
        variant: ToggleVariant::Default,
        size: ToggleSize::Default,
        spacing: 0.,
        name: None,
        disabled: false,
        invalid: false,
        focus: None,
        change: None,
    }
}

impl ToggleGroup {
    pub fn value(self, value: impl Into<SharedString>) -> Self {
        self.values([value.into()])
    }
    pub fn values(mut self, values: impl IntoIterator<Item = SharedString>) -> Self {
        self.values = values.into_iter().collect();
        self
    }
    pub fn item(mut self, item: ToggleItem) -> Self {
        self.items.push(item);
        self
    }
    /// Any number can be on.
    pub fn multiple(mut self) -> Self {
        self.multiple = true;
        self
    }
    /// The last one that is on can't be turned off.
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    pub fn variant(mut self, variant: ToggleVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn outline(self) -> Self {
        self.variant(ToggleVariant::Outline)
    }
    pub fn size(mut self, size: ToggleSize) -> Self {
        self.size = size;
        self
    }
    /// The space between the items, in steps of 4 as on the web. They are joined at 0.
    pub fn spacing(mut self, steps: f32) -> Self {
        self.spacing = steps;
        self
    }
    /// What screen readers call the group.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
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
    /// Focusing this handle focuses the first item that is on. For labels and forms.
    pub fn focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    /// Gets all that are on, in the order of the items.
    pub fn on_change(
        mut self,
        f: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ToggleGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let c = &t.color;
        let id = |name: String| ElementId::NamedChild(Arc::new(self.id.clone()), name.into());
        let count = self.items.len();
        let joined = self.spacing == 0.;
        let segmented = t.swift() && joined && !self.multiple;
        let on: Vec<bool> = self
            .items
            .iter()
            .map(|i| self.values.contains(&i.value))
            .collect();
        let usable: Vec<bool> = self
            .items
            .iter()
            .map(|i| !i.disabled && !self.disabled)
            .collect();
        // Tab enters at the first one that is on.
        let stop = (0..count)
            .find(|i| usable[*i] && on[*i])
            .or_else(|| usable.iter().position(|u| *u));
        let focus: Vec<FocusHandle> = (0..count)
            .map(|i| own_focus(id(format!("item{i}")), window, cx).tab_stop(Some(i) == stop))
            .collect();
        // Where the items are, for what moves between them or lies above them.
        let seen =
            window.use_keyed_state(id("seen".into()), cx, |_, _| Vec::<Bounds<Pixels>>::new());
        let places = seen.read(cx).clone();
        let places = if places.len() == count {
            places
        } else {
            vec![]
        };
        let height = match self.size {
            ToggleSize::Sm => t.height.sm,
            ToggleSize::Default => t.height.md,
            ToggleSize::Lg => t.height.lg,
        };
        let radius = t.pick(px(f32::from(height) / 4.), t.radius.md);

        let all: Rc<Vec<SharedString>> =
            Rc::new(self.items.iter().map(|i| i.value.clone()).collect());
        let (mut items, mut rings) = (vec![], vec![]);
        for (i, item) in self.items.into_iter().enumerate() {
            let key = id(format!("item{i}"));
            let (state, now) = feel(key.clone(), Some(&focus[i]), window, cx);
            let now = if usable[i] { now } else { Feel::default() };
            let (first, last) = (i == 0 || !joined, i + 1 == count || !joined);
            let corners = if self.vertical {
                [first, first, last, last]
            } else {
                [first, last, last, first]
            };
            let borders = [first || !self.vertical, true, true, first || self.vertical];
            let rounding = if item.tile.is_some() {
                t.radius.xl
            } else {
                radius
            };
            let lit = toward(
                key.clone(),
                "ring",
                f32::from(now.ring as u8),
                t.quick(),
                window,
                cx,
            );
            if let (true, Some(place)) = (lit > 0., places.get(i)) {
                let (color, width) = ring(&t, self.invalid, lit);
                let [a, b, d, e] =
                    corners.map(|round| if round || segmented { rounding } else { px(0.) });
                let corners = Corners {
                    top_left: a,
                    top_right: b,
                    bottom_right: d,
                    bottom_left: e,
                };
                let line = if self.variant == ToggleVariant::Outline && !self.invalid {
                    c.ring.opacity(lit)
                } else {
                    clear()
                };
                rings.push(at(*place).child(plate(corners).border(line).ring(color, width)));
            }
            let name = item
                .name
                .or_else(|| item.label.clone())
                .unwrap_or(item.value.clone());
            let face = Face {
                icon: item.icon,
                label: item.label,
                variant: self.variant,
                size: self.size,
                invalid: self.invalid,
                grouped: true,
                corners,
                borders,
                bare: segmented,
                tile: item.tile,
                ..Face::default()
            };
            // Lines between segments, gone beside the chosen one.
            let split = (segmented && i > 0).then(|| {
                let shown = f32::from(!(on[i] || on[i - 1]) as u8);
                let shown = toward(key.clone(), "split", shown, t.quick(), window, cx);
                let line = div().absolute().bg(c.input.opacity(shown));
                if self.vertical {
                    line.top_0().left(px(8.)).right(px(8.)).h(px(1.))
                } else {
                    line.left_0().top(px(7.)).bottom(px(7.)).w(px(1.))
                }
            });
            let change = self.change.clone().filter(|_| usable[i]);
            let (all, now_on) = (all.clone(), on.clone());
            let (multiple, required) = (self.multiple, self.required);
            let pressed = Toggled::from(on[i]);
            let item = div()
                .id(key.clone())
                .relative()
                .flex_none()
                .role(if multiple {
                    Role::Button
                } else {
                    Role::RadioButton
                })
                .aria_toggled(pressed)
                .aria_label(name)
                .child(face.draw(&key, on[i], now, window, cx))
                .children(split)
                .when(!usable[i], |el| el.opacity(0.5))
                .when(usable[i], |el| el.track_focus(&focus[i]).feel(&state))
                .when_some(change, |el, change| {
                    el.on_click(move |_: &ClickEvent, window, cx| {
                        let mut next = now_on.clone();
                        if !multiple {
                            next = vec![false; next.len()];
                        }
                        next[i] = !now_on[i];
                        if required && !next.contains(&true) {
                            return;
                        }
                        let next: Vec<_> = all
                            .iter()
                            .zip(next)
                            .filter(|v| v.1)
                            .map(|v| v.0.clone())
                            .collect();
                        change(&next, window, cx)
                    })
                });
            items.push(item);
        }

        // The chosen segment slides to its new place.
        let pill = on.iter().position(|on| *on).filter(|_| segmented);
        let pill = pill.and_then(|i| places.get(i)).map(|place| {
            let mut go = |name, to| toward(id("pill".into()), name, to, t.quick(), window, cx);
            let b = Bounds::new(
                gpui::point(go("x", place.origin.x), go("y", place.origin.y)),
                gpui::size(go("w", place.size.width), go("h", place.size.height)),
            );
            let back = t.mode(gpui::white(), c.secondary);
            at(b.dilate(px(-2.)))
                .child(plate(radius - px(2.)).bg(back).shadow(Shadow::Sm))
                .when(self.disabled, |el| el.opacity(0.5))
        });
        let under = if segmented {
            let line = if self.invalid { c.destructive } else { clear() };
            Some(plate(radius).bg(c.control).border(line))
        } else if joined && self.variant == ToggleVariant::Outline {
            let back = t.pick(clear(), t.mode(c.background, clear()));
            Some(plate(radius).bg(back).shadow(Shadow::Xs))
        } else {
            None
        };
        let vertical = self.vertical;
        let el = div().id(self.id.clone());
        let first = stop.map(|i| focus[i].clone());
        let group = pass_focus(el, self.focus, first.as_ref(), window, cx)
            .relative()
            .flex_none()
            .role(Role::Group)
            .when_some(self.name.clone(), |el, name| el.aria_label(name))
            .children(under)
            .children(pill)
            .child(
                div()
                    .flex()
                    .when(vertical, |el| el.flex_col())
                    .when(!vertical, |el| el.items_center())
                    .gap(px(self.spacing * 4.))
                    .children(items)
                    .on_children_prepainted(move |all, _, cx| {
                        let Some(start) = all.first().map(|b| b.origin) else {
                            return;
                        };
                        let all = all
                            .into_iter()
                            .map(|b| Bounds::new(b.origin - start, b.size));
                        let all: Vec<_> = all.collect();
                        if *seen.read(cx) != all {
                            seen.update(cx, |seen, cx| {
                                *seen = all;
                                cx.notify()
                            })
                        }
                    }),
            )
            .children(rings)
            .on_key_down(move |e, window, cx| {
                let at = focus.iter().position(|f| f.is_focused(window));
                let (Some(step), Some(at)) = (Step::along(e, vertical), at) else {
                    return;
                };
                cx.stop_propagation();
                window.prevent_default();
                if let Some(to) = step.from(at, focus.len(), |i| usable[i]) {
                    focus[to].focus(window, cx)
                }
            });
        // A column would stretch the group itself.
        div().flex().flex_none().child(group)
    }
}

fn at(place: Bounds<Pixels>) -> gpui::Div {
    div()
        .absolute()
        .left(place.origin.x)
        .top(place.origin.y)
        .w(place.size.width)
        .h(place.size.height)
}
