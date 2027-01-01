//! Headings that open to show more. In the Swift look they are disclosure groups, with the
//! chevron in front.
use super::dialog::part_id;
use super::tabs::arrows;
use super::*;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Styled, Transformation, Window, div, percentage, prelude::*, px,
};
use gpui_base::MotionReveal;
use std::rc::Rc;

pub struct AccordionItem {
    value: SharedString,
    title: SharedString,
    disabled: bool,
    children: Vec<AnyElement>,
}

/// One heading with its content as children. The value names it.
pub fn accordion_item(
    value: impl Into<SharedString>,
    title: impl Into<SharedString>,
) -> AccordionItem {
    AccordionItem {
        value: value.into(),
        title: title.into(),
        disabled: false,
        children: vec![],
    }
}
impl AccordionItem {
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}
impl ParentElement for AccordionItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

type Change = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Accordion {
    id: ElementId,
    items: Vec<AccordionItem>,
    multiple: bool,
    collapsible: bool,
    bordered: bool,
    disabled: bool,
    value: Option<Vec<SharedString>>,
    start: Vec<SharedString>,
    change: Option<Change>,
}

pub fn accordion(id: impl Into<ElementId>) -> Accordion {
    Accordion {
        id: id.into(),
        items: vec![],
        multiple: false,
        collapsible: false,
        bordered: false,
        disabled: false,
        value: None,
        start: vec![],
        change: None,
    }
}
impl Accordion {
    pub fn item(mut self, item: AccordionItem) -> Self {
        self.items.push(item);
        self
    }
    /// Several can be open at once.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }
    /// The open one can be closed again. Always so with `multiple`.
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }
    /// A border around it, with room at the sides.
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Keep what is open yourself. Without this it remembers.
    pub fn value(mut self, open: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.value = Some(open.into_iter().map(Into::into).collect());
        self
    }
    pub fn default_value(
        mut self,
        open: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.start = open.into_iter().map(Into::into).collect();
        self
    }
    pub fn on_change(
        mut self,
        run: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(run));
        self
    }
}

/// What is open after a press on `this`.
fn pressed(
    open: &[SharedString],
    this: &SharedString,
    multiple: bool,
    collapsible: bool,
) -> Vec<SharedString> {
    match (open.contains(this), multiple) {
        (true, false) if !collapsible => open.to_vec(),
        (true, _) => open.iter().filter(|v| *v != this).cloned().collect(),
        (false, false) => vec![this.clone()],
        (false, true) => open.iter().chain([this]).cloned().collect(),
    }
}

/// A chevron part of the way from its closed to its open position.
pub(super) fn turned(icon: Icon, size: f32, color: gpui::Hsla, turns: f32) -> gpui::Svg {
    icon.draw(px(size), color)
        .with_transformation(Transformation::rotate(percentage(turns)))
}

impl RenderOnce for Accordion {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let start = self.start;
        let own = window.use_keyed_state(part_id(&self.id, "value"), cx, |_, _| start);
        let fixed = self.value.is_some();
        let open = Rc::new(self.value.unwrap_or_else(|| own.read(cx).clone()));
        let t = cx.theme().clone();
        let c = &t.color;
        let mac = t.swift();
        let ids: Vec<ElementId> = (0..self.items.len())
            .map(|i| ElementId::NamedChild(self.id.clone().into(), format!("item-{i}").into()))
            .collect();
        let focus: Vec<FocusHandle> = ids
            .iter()
            .map(|id| own_focus(id.clone(), window, cx))
            .collect();
        let focus = Rc::new(focus);
        let off = self.disabled;
        let enabled = Rc::new(
            self.items
                .iter()
                .map(|i| !i.disabled && !off)
                .collect::<Vec<_>>(),
        );
        let count = self.items.len();
        let (multiple, collapsible) = (self.multiple, self.collapsible);
        let side = px(if self.bordered { t.pick(12., 16.) } else { 0. });
        let items: Vec<AnyElement> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(i, item)| {
                let id = ids[i].clone();
                let on = open.contains(&item.value);
                let disabled = !enabled[i];
                let (state, mut now) = feel(id.clone(), Some(&focus[i]), window, cx);
                if disabled {
                    now = Feel::default();
                }
                let lit = f32::from(now.ring as u8);
                let lit = toward(id.clone(), "ring", lit, t.quick(), window, cx);
                let (ring_color, ring_width) = ring(&t, false, lit);
                let timing = over(200, ease_out());
                let at = toward(
                    id.clone(),
                    "open",
                    f32::from(on as u8),
                    timing.clone(),
                    window,
                    cx,
                );
                let half = ease();
                let turn = f32::from(on as u8);
                let turn = toward(id.clone(), "turn", turn, over(200, half), window, cx);
                let chevron = if mac {
                    turned(Icon::ChevronRight, 12., c.muted_foreground, turn * 0.25)
                } else {
                    turned(Icon::ChevronDown, 16., c.muted_foreground, turn * 0.5).mt(px(2.))
                };
                let press = {
                    let (open, own) = (open.clone(), own.clone());
                    let (this, change) = (item.value.clone(), self.change.clone());
                    move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                        let next = pressed(&open, &this, multiple, collapsible);
                        if next == *open {
                            return;
                        }
                        if !fixed {
                            own.update(cx, |own, cx| {
                                *own = next.clone();
                                cx.notify()
                            })
                        }
                        if let Some(change) = &change {
                            change(&next, window, cx)
                        }
                    }
                };
                let keys = arrows(i, true, focus.clone(), enabled.clone(), |_, _, _| {});
                let title = div()
                    .relative()
                    .min_w_0()
                    .when(now.over && !mac, |el| el.underline())
                    .child(item.title.clone());
                let trigger = div()
                    .id(id.clone())
                    .relative()
                    .flex()
                    .py(t.pick(px(8.), px(16.)))
                    .map(|el| {
                        if mac {
                            el.items_center().gap(px(6.)).child(chevron).child(title)
                        } else {
                            el.items_start()
                                .justify_between()
                                .gap(px(16.))
                                .child(title)
                                .child(chevron)
                        }
                    })
                    .font_weight(t.pick(SEMIBOLD, MEDIUM))
                    .role(Role::Button)
                    .aria_label(item.title)
                    .aria_expanded(on)
                    .when(disabled, |el| el.opacity(0.5))
                    .when(!disabled, |el| {
                        el.track_focus(&focus[i])
                            .feel(&state)
                            .on_key_down(keys)
                            .on_click(press)
                    })
                    .when(lit > 0., |el| {
                        el.child(plate(t.radius.md).ring(ring_color, ring_width))
                    });
                let content = div()
                    .w_full()
                    .pb(t.pick(px(12.), px(16.)))
                    // Under the title, after the chevron.
                    .when(mac, |el| el.pl(px(18.)).text_color(c.muted_foreground))
                    .children(item.children);
                div()
                    .px(side)
                    .when(i + 1 < count, |el| el.border_b_1().border_color(c.border))
                    .child(trigger)
                    .child(MotionReveal::new(
                        part_id(&id, "content"),
                        at,
                        content.into_any_element(),
                    ))
                    .into_any_element()
            })
            .collect();
        div()
            .relative()
            .w_full()
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .text_color(c.foreground)
            .when(self.bordered, |el| {
                el.p(px(1.)).child(
                    plate(t.radius.lg)
                        .bg(t.pick(c.card, clear()))
                        .border(c.border),
                )
            })
            .children(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressing_opens_and_closes() {
        let (a, b): (SharedString, SharedString) = ("a".into(), "b".into());
        let one = vec![a.clone()];
        assert_eq!(pressed(&one, &b, false, false), vec![b.clone()]);
        assert_eq!(pressed(&one, &a, false, false), one);
        assert!(pressed(&one, &a, false, true).is_empty());
        assert!(pressed(&one, &a, true, false).is_empty());
        assert_eq!(pressed(&one, &b, true, false), vec![a, b]);
    }
}
