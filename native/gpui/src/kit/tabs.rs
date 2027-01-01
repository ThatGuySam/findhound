//! shadcn's Tabs, and the macOS segmented control.
use super::dialog::part_id;
use super::*;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, IntoElement, KeyDownEvent, ParentElement, Pixels,
    RenderOnce, Role, SharedString, Styled, Window, div, prelude::*, px,
};
use std::rc::Rc;

/// Which one of a row gets the focus after this key, skipping the disabled ones and going
/// around at the ends. None if the key does something else.
pub(super) fn step(key: &str, upright: bool, now: usize, enabled: &[bool]) -> Option<usize> {
    let (back, on) = if upright {
        ("up", "down")
    } else {
        ("left", "right")
    };
    let n = enabled.len();
    let find = |mut order: Box<dyn Iterator<Item = usize>>| order.find(|i| enabled[*i]);
    if key == on {
        find(Box::new((1..=n).map(move |d| (now + d) % n)))
    } else if key == back {
        find(Box::new((1..=n).map(move |d| (now + n - d) % n)))
    } else if key == "home" {
        find(Box::new(0..n))
    } else if key == "end" {
        find(Box::new((0..n).rev()))
    } else {
        None
    }
}

/// Arrow keys and Home and End for a row of handles.
pub(super) fn arrows(
    now: usize,
    upright: bool,
    focus: Rc<Vec<FocusHandle>>,
    enabled: Rc<Vec<bool>>,
    then: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        if event.keystroke.modifiers.modified() {
            return;
        }
        if let Some(next) = step(&event.keystroke.key, upright, now, &enabled) {
            cx.stop_propagation();
            focus[next].focus(window, cx);
            then(next, window, cx)
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TabsVariant {
    #[default]
    Default,
    /// No background, and a line under the open tab.
    Line,
}

type Panel = Box<dyn FnOnce(&mut Window, &mut App) -> AnyElement>;

pub struct Tab {
    value: SharedString,
    label: SharedString,
    icon: Option<Icon>,
    disabled: bool,
    content: Option<Panel>,
}

/// One tab. The value names it, and the label is what people read.
pub fn tab(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Tab {
    Tab {
        value: value.into(),
        label: label.into(),
        icon: None,
        disabled: false,
        content: None,
    }
}
impl Tab {
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Built only while this tab is open.
    pub fn content<E: IntoElement>(
        mut self,
        build: impl FnOnce(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content = Some(Box::new(|window, cx| build(window, cx).into_any_element()));
        self
    }
}

type Change = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    tabs: Vec<Tab>,
    variant: TabsVariant,
    vertical: bool,
    stretch: bool,
    manual: bool,
    value: Option<SharedString>,
    start: Option<SharedString>,
    change: Option<Change>,
}

pub fn tabs(id: impl Into<ElementId>) -> Tabs {
    Tabs {
        id: id.into(),
        tabs: vec![],
        variant: Default::default(),
        vertical: false,
        stretch: false,
        manual: false,
        value: None,
        start: None,
        change: None,
    }
}
impl Tabs {
    pub fn tab(mut self, tab: Tab) -> Self {
        self.tabs.push(tab);
        self
    }
    pub fn variant(mut self, variant: TabsVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }
    /// The tabs share the whole width.
    pub fn stretch(mut self, stretch: bool) -> Self {
        self.stretch = stretch;
        self
    }
    /// Arrow keys only move the focus, and Return or Space opens.
    pub fn manual(mut self, manual: bool) -> Self {
        self.manual = manual;
        self
    }
    /// Keep the open tab yourself. Without this it remembers.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.start = Some(value.into());
        self
    }
    pub fn on_change(
        mut self,
        run: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(run));
        self
    }
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let first = self.tabs.iter().find(|t| !t.disabled);
        let first = first.map(|t| t.value.clone()).unwrap_or_default();
        let start = self.start.unwrap_or(first);
        let own = window.use_keyed_state(part_id(&self.id, "value"), cx, |_, _| start);
        let value = self.value.clone().unwrap_or_else(|| own.read(cx).clone());
        let fixed = self.value.is_some();
        let change = self.change;
        let open = move |value: &SharedString, window: &mut Window, cx: &mut App| {
            if !fixed {
                own.update(cx, |own, cx| {
                    *own = value.clone();
                    cx.notify()
                })
            }
            if let Some(change) = &change {
                change(value, window, cx)
            }
        };
        let open = Rc::new(open);
        let t = cx.theme().clone();
        let c = &t.color;
        let line = self.variant == TabsVariant::Line;
        let (vertical, manual) = (self.vertical, self.manual);
        let ids: Vec<ElementId> = (0..self.tabs.len())
            .map(|i| ElementId::NamedChild(self.id.clone().into(), format!("tab-{i}").into()))
            .collect();
        let focus: Vec<FocusHandle> = ids
            .iter()
            .map(|id| own_focus(id.clone(), window, cx))
            .collect();
        let focus = Rc::new(focus);
        let enabled = Rc::new(self.tabs.iter().map(|t| !t.disabled).collect::<Vec<_>>());
        let values: Rc<Vec<SharedString>> =
            Rc::new(self.tabs.iter().map(|t| t.value.clone()).collect());
        let inside = px(t.pick(2., 3.));
        let (height, pad, gap): (Pixels, f32, f32) =
            t.pick((t.height.md, 11., 5.), (px(36.), 9., 6.));
        // One less than the room, as in shadcn.
        let tall = height - inside * 2. - px(t.pick(0., 1.));
        let count = self.tabs.len();
        // Tab enters at the open one, or at the first if none is.
        let entry = values.iter().position(|v| *v == value).unwrap_or(0);
        let mut content = None;
        let buttons: Vec<AnyElement> = self
            .tabs
            .into_iter()
            .enumerate()
            .map(|(i, tab)| {
                let id = ids[i].clone();
                let on = tab.value == value;
                if on {
                    content = tab.content;
                }
                let handle = focus[i].clone().tab_stop(i == entry);
                let (state, mut now) = feel(id.clone(), Some(&handle), window, cx);
                if tab.disabled {
                    now = Feel::default();
                }
                let bright = on || now.over;
                let text = t.pick(
                    if bright {
                        c.foreground
                    } else {
                        c.foreground.opacity(0.8)
                    },
                    if bright {
                        c.foreground
                    } else {
                        t.mode(c.foreground.opacity(0.6), c.muted_foreground)
                    },
                );
                let filled = on && !line;
                let fill = t.pick(c.secondary, t.mode(c.background, c.input.opacity(0.3)));
                let border = t.pick(
                    t.mode(c.border.opacity(0.5), clear()),
                    t.mode(clear(), c.input),
                );
                let quick = t.quick();
                let mut go =
                    |channel, to: f32| toward(id.clone(), channel, to, quick.clone(), window, cx);
                let shown = go("fill", f32::from(filled as u8));
                let under = go("line", f32::from((on && line) as u8));
                let lit = go("ring", f32::from(now.ring as u8));
                let text = toward(id.clone(), "text", text, quick.clone(), window, cx);
                let (ring_color, ring_width) = ring(&t, false, lit);
                let mut shape = plate(t.pick(t.radius.md - px(2.), t.radius.md))
                    .bg(fill.opacity(shown))
                    .border(if now.ring {
                        c.ring
                    } else {
                        border.opacity(shown)
                    })
                    .shadow(if filled { Shadow::Sm } else { Shadow::None });
                if lit > 0. {
                    shape = shape.ring(ring_color, ring_width)
                }
                let bar = div().absolute().bg(t.pick(c.primary, c.foreground));
                let bar = if vertical {
                    bar.top_0().bottom_0().right(px(-4.)).w(px(2.))
                } else {
                    bar.left_0().right_0().bottom(px(-5.)).h(px(2.))
                };
                let keys = {
                    let (open, values) = (open.clone(), values.clone());
                    arrows(
                        i,
                        vertical,
                        focus.clone(),
                        enabled.clone(),
                        move |next, window, cx| {
                            if !manual {
                                open(&values[next], window, cx)
                            }
                        },
                    )
                };
                let (open, name) = (open.clone(), tab.value.clone());
                div()
                    .id(id)
                    .relative()
                    .flex()
                    .items_center()
                    .h(tall)
                    .px(px(pad))
                    .gap(px(gap))
                    .map(|el| {
                        if vertical {
                            el.w_full().justify_start()
                        } else {
                            el.flex_1().justify_center()
                        }
                    })
                    .text_color(text)
                    .whitespace_nowrap()
                    .role(Role::Tab)
                    .aria_label(tab.label.clone())
                    .aria_selected(on)
                    .aria_position_in_set(i + 1)
                    .aria_size_of_set(count)
                    .when(tab.disabled, |el| el.opacity(0.5))
                    .when(!tab.disabled, |el| {
                        el.track_focus(&handle)
                            .feel(&state)
                            .on_key_down(keys)
                            .on_click(move |_, window, cx| open(&name, window, cx))
                    })
                    .child(shape)
                    .when(under > 0., |el| el.child(bar.opacity(under)))
                    .children(tab.icon.map(|icon| icon.draw(px(t.pick(14., 16.)), text)))
                    .child(div().relative().child(tab.label))
                    .into_any_element()
            })
            .collect();
        let list = div()
            .id(part_id(&self.id, "list"))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .p(inside)
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .font_weight(t.pick(gpui::FontWeight::NORMAL, MEDIUM))
            .map(|el| {
                if vertical {
                    el.flex_col()
                } else {
                    el.h(height)
                }
            })
            .when(self.stretch, |el| el.w_full())
            .when(line, |el| el.gap(px(4.)))
            .role(Role::TabList)
            .when(!line, |el| {
                el.child(plate(t.pick(t.radius.md, t.radius.lg)).bg(c.muted))
            })
            .children(buttons);
        let content = content.map(|build| {
            div()
                .id(part_id(&self.id, "panel"))
                .flex_1()
                .min_w_0()
                .role(Role::TabPanel)
                .child(build(window, cx))
        });
        div()
            .flex()
            .gap(px(8.))
            .items_start()
            .when(!vertical, |el| el.flex_col())
            .child(list)
            .children(content.map(|el| el.when(!vertical, |el| el.w_full())))
    }
}

#[cfg(test)]
mod tests {
    use super::step;

    #[test]
    fn arrows_skip_disabled_ones_and_go_around() {
        let on = [true, false, true];
        assert_eq!(step("right", false, 0, &on), Some(2));
        assert_eq!(step("right", false, 2, &on), Some(0));
        assert_eq!(step("left", false, 0, &on), Some(2));
        assert_eq!(step("down", false, 0, &on), None);
        assert_eq!(step("up", true, 2, &on), Some(0));
        assert_eq!(step("end", true, 0, &[true, true, false]), Some(1));
        assert_eq!(step("home", true, 0, &[false, false]), None);
    }
}
