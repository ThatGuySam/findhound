//! shadcn's NavigationMenu: links and titles in a row, which share one panel. Its content
//! slides towards the title that the pointer went to.
use super::*;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, ElementId, Entity, FocusHandle, IntoElement,
    Keystroke, ParentElement, Pixels, RenderOnce, Role, SharedString, Size, Subscription, Task,
    Transformation, Window, canvas, div, percentage, prelude::*, px, size, svg,
};
use std::{cell::Cell, rc::Rc, time::Duration};

type Draw = Box<dyn FnOnce(Opening, &mut Window, &mut App) -> AnyElement>;
type Press = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

enum Kind {
    Panel(Draw),
    Link(Press, bool),
}
struct Entry {
    label: SharedString,
    disabled: bool,
    kind: Kind,
}

#[derive(IntoElement)]
pub struct NavigationMenu {
    id: ElementId,
    entries: Vec<Entry>,
    separate: bool,
    indicator: bool,
}

pub fn navigation_menu(id: impl Into<ElementId>) -> NavigationMenu {
    NavigationMenu {
        id: id.into(),
        entries: vec![],
        separate: false,
        indicator: false,
    }
}

impl NavigationMenu {
    /// A title with a panel, which can close itself through the [`Opening`].
    pub fn panel<E: IntoElement>(
        mut self,
        label: impl Into<SharedString>,
        draw: impl FnOnce(Opening, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.entries.push(Entry {
            label: label.into(),
            disabled: false,
            kind: Kind::Panel(Box::new(move |opening, window, cx| {
                draw(opening, window, cx).into_any_element()
            })),
        });
        self
    }
    /// A title that goes somewhere itself. `active` is for the page that is shown now.
    pub fn link(
        mut self,
        label: impl Into<SharedString>,
        active: bool,
        press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.entries.push(Entry {
            label: label.into(),
            disabled: false,
            kind: Kind::Link(Rc::new(press), active),
        });
        self
    }
    /// Turns off the title that was just added.
    pub fn disabled(mut self, disabled: bool) -> Self {
        if let Some(entry) = self.entries.last_mut() {
            entry.disabled = disabled;
        }
        self
    }
    /// Every panel opens below its own title, instead of one place for all. shadcn calls
    /// this `viewport={false}`.
    pub fn separate(mut self) -> Self {
        self.separate = true;
        self
    }
    /// A small point on the panel under the open title.
    pub fn indicator(mut self) -> Self {
        self.indicator = true;
        self
    }
}

#[derive(Default)]
struct Nav {
    open: Option<usize>,
    /// The panel that is shown, also while it closes, and the one it replaced.
    shown: usize,
    last: Option<usize>,
    /// Counts the changes from one panel to another.
    turns: usize,
    timer: Option<Task<()>>,
    /// Closed a moment ago, so the next one opens at once.
    warm: Option<std::time::Instant>,
    /// Closed by a click, so that resting on the title does not open it again.
    clicked: Option<usize>,
    size: Option<Size<Pixels>>,
    places: Vec<Rc<Cell<Bounds<Pixels>>>>,
    titles: Rc<Vec<FocusHandle>>,
    inside: Option<FocusHandle>,
    _keys: Option<Subscription>,
}
impl Nav {
    fn set(&mut self, to: Option<usize>, cx: &mut Context<Self>) {
        self.timer = None;
        if self.open == to {
            return;
        }
        match (self.open, to) {
            (Some(from), Some(_)) => {
                self.last = Some(from);
                self.turns += 1;
            }
            (None, Some(_)) => {
                self.last = None;
                self.size = None;
            }
            _ => self.warm = Some(cx.background_executor().now() + Duration::from_millis(300)),
        }
        self.open = to;
        self.shown = to.unwrap_or(self.shown);
        cx.notify()
    }
    fn later(&mut self, to: Option<usize>, wait: u64, cx: &mut Context<Self>) {
        let timer = cx.background_executor().timer(Duration::from_millis(wait));
        self.timer = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| this.set(to, cx));
        }));
    }
    fn hover(&mut self, ix: usize, over: bool, cx: &mut Context<Self>) {
        if !over {
            self.clicked = None;
            return self.later(None, 150, cx);
        }
        let now = cx.background_executor().now();
        let warm = self.open.is_some() || self.warm.is_some_and(|until| now < until);
        if self.clicked == Some(ix) {
        } else if warm {
            self.set(Some(ix), cx)
        } else {
            self.later(Some(ix), 200, cx)
        }
    }
}

/// Makes the panel come right after its title for Tab, as on the web. It is drawn after
/// everything else, so the order would be wrong without this.
fn tab(nav: &Entity<Nav>, key: &Keystroke, window: &mut Window, cx: &mut App) {
    let now = nav.read(cx);
    let (Some(open), Some(inside)) = (now.open, now.inside.clone()) else {
        return;
    };
    let titles = now.titles.clone();
    let on_title = titles[open].is_focused(window);
    let within = inside.contains_focused(window, cx);
    if key.key != "tab" || !(on_title && !key.modifiers.shift || within) {
        return;
    }
    cx.stop_propagation();
    if on_title {
        window.focus(&inside, cx);
    }
    if key.modifiers.shift {
        window.focus_prev(cx)
    } else {
        window.focus_next(cx)
    }
    if !inside.contains_focused(window, cx) {
        // Left the panel: back to the title, or on to the next one.
        let to = if key.modifiers.shift { open } else { open + 1 };
        if let Some(title) = titles.get(to) {
            window.focus(title, cx)
        }
        if to != open {
            nav.update(cx, |nav, cx| nav.set(None, cx))
        }
    }
}

/// How far the content comes from while it slides, as on the web.
const SLIDE: f32 = 208.;

impl RenderOnce for NavigationMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let (swift, c) = (t.swift(), t.color.clone());
        let key =
            |name: String| ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), name.into());
        let count = self.entries.len();
        let nav = window.use_keyed_state(key("nav".into()), cx, |_, cx| {
            let this = cx.weak_entity();
            Nav {
                _keys: Some(cx.intercept_keystrokes(move |event, window, cx| {
                    if let Some(nav) = this.upgrade() {
                        tab(&nav, &event.keystroke, window, cx)
                    }
                })),
                ..Default::default()
            }
        });
        nav.update(cx, |nav, _| nav.places.resize_with(count, Default::default));
        let (open, shown, last, turns) = {
            let nav = nav.read(cx);
            (nav.open, nav.shown, nav.last, nav.turns)
        };
        let focuses: Rc<Vec<_>> = Rc::new(
            (0..count)
                .map(|ix| own_focus(key(format!("title-{ix}")), window, cx))
                .collect(),
        );
        // Holds the links of the panel, and is no stop for Tab itself.
        let inside = own_focus(key("inside".into()), window, cx).tab_stop(false);
        let enter = {
            let inside = inside.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                window.focus(&inside, cx);
                window.focus_next(cx)
            })
        };
        nav.update(cx, |nav, _| {
            nav.titles = focuses.clone();
            nav.inside = Some(inside.clone());
        });
        let mut panels = vec![];
        let titles: Vec<_> = (self.entries.into_iter().enumerate())
            .map(|(ix, entry)| {
                let id = key(format!("title-{ix}"));
                let focus = &focuses[ix];
                let (touch, mut now) = feel(id.clone(), Some(focus), window, cx);
                now.over &= !entry.disabled;
                let is_open = open == Some(ix);
                let (press, active) = match entry.kind {
                    Kind::Panel(draw) => {
                        panels.push((ix, draw));
                        (None, false)
                    }
                    Kind::Link(press, active) => (Some(press), active),
                };
                let back = match (swift, now.over || now.ring, is_open || active) {
                    (true, _, _) if now.down => c.pressed,
                    (true, true, _) | (true, _, true) => c.control,
                    (false, true, _) => c.accent,
                    (false, _, true) => c.accent.opacity(0.5),
                    _ => t.pick(c.control, c.accent).opacity(0.),
                };
                let quick = t.quick();
                let back = toward(id.clone(), "bg", back, quick.clone(), window, cx);
                let lit = f32::from(now.ring as u8);
                let amount = toward(id.clone(), "ring", lit, quick, window, cx);
                let mut shape = plate(t.radius.md).bg(back);
                if amount > 0. {
                    let (color, width) = ring(&t, false, amount);
                    shape = shape.ring(color, width);
                }
                let turn = toward(
                    id,
                    "turn",
                    f32::from(is_open as u8),
                    over(300, ease_in_out()),
                    window,
                    cx,
                );
                let color = if now.over || is_open {
                    c.accent_foreground
                } else {
                    c.foreground
                };
                let has_panel = press.is_none();
                let place = nav.read(cx).places[ix].clone();
                let (hovering, clicking, keys) = (nav.clone(), nav.clone(), nav.clone());
                let all = focuses.clone();
                let enter = enter.clone();
                div()
                    .id(("title", ix))
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(t.height.md)
                    .px(t.pick(px(12.), px(16.)))
                    .gap(px(4.))
                    .font_weight(t.pick(gpui::FontWeight::NORMAL, MEDIUM))
                    .text_color(color)
                    .role(if has_panel { Role::Button } else { Role::Link })
                    .aria_label(entry.label.clone())
                    .when(has_panel, |el| el.aria_expanded(is_open))
                    .when(entry.disabled, |el| el.opacity(0.5))
                    .when(!entry.disabled, |el| {
                        el.track_focus(focus)
                            .feel(&touch)
                            .on_mouse_move(move |_, _, cx| {
                                // `feel` has the hover listener, and this one only starts it.
                                hovering.update(cx, |nav, cx| {
                                    if !has_panel {
                                        if nav.open.is_some() {
                                            nav.set(None, cx)
                                        }
                                    } else if nav.open != Some(ix) && nav.timer.is_none()
                                        || nav.open.is_some()
                                    {
                                        nav.hover(ix, true, cx)
                                    }
                                })
                            })
                            .on_click(move |event, window, cx| {
                                if let Some(press) = &press {
                                    return press(event, window, cx);
                                }
                                clicking.update(cx, |nav, cx| {
                                    let to = (nav.open != Some(ix)).then_some(ix);
                                    nav.clicked = to.is_none().then_some(ix);
                                    nav.set(to, cx)
                                })
                            })
                            .on_key_down(move |event, window, cx| {
                                let to = match &*event.keystroke.key {
                                    "left" if ix > 0 => ix - 1,
                                    "right" if ix + 1 < count => ix + 1,
                                    "home" => 0,
                                    "end" => count - 1,
                                    "down" if has_panel => {
                                        cx.stop_propagation();
                                        if is_open {
                                            return enter(window, cx);
                                        }
                                        return keys.update(cx, |nav, cx| nav.set(Some(ix), cx));
                                    }
                                    "escape" if keys.read(cx).open.is_some() => {
                                        cx.stop_propagation();
                                        return keys.update(cx, |nav, cx| nav.set(None, cx));
                                    }
                                    _ => return,
                                };
                                cx.stop_propagation();
                                window.focus(&all[to], cx)
                            })
                    })
                    .child(shape)
                    .child(
                        canvas(move |bounds, _, _| place.set(bounds), |_, _, _, _| ())
                            .absolute()
                            .inset_0(),
                    )
                    .child(div().relative().child(entry.label.clone()))
                    .when(has_panel, |el| {
                        let arrow = svg()
                            .path(Icon::ChevronDown.path())
                            .size(px(12.))
                            .text_color(color)
                            .with_transformation(Transformation::rotate(percentage(turn / 2.)));
                        el.child(div().relative().top(px(1.)).child(arrow))
                    })
            })
            .collect();

        let close = nav.clone();
        let opening = Opening::new(open.is_some(), move |to, _, cx| {
            if !to {
                close.update(cx, |nav, cx| nav.set(None, cx))
            }
        });
        let place = nav.read(cx).places.get(shown).map(|p| p.get());
        let (over_panel, dismiss, measure) = (nav.clone(), nav.clone(), nav.clone());
        let out = nav.clone();
        let title = focuses.get(shown).cloned();
        let slide_key = key("slide".into());
        let point = (self.indicator && !swift || swift).then_some(PopupArrow::Beak);
        let gap = px(if point.is_some() { 10. } else { 6. });
        let panel = floating("panel")
            .open(open.is_some())
            .at(place.filter(|p| self.separate && p.size.width > px(0.)))
            .align(PopupAlign::Start)
            .gap(gap)
            .grow(if self.separate { 0.95 } else { 0.9 })
            .slide(px(0.))
            .shadow(t.pick(Shadow::Md, Shadow::Sm))
            .arrow(point)
            .arrow_at(place.map(|p| p.center()))
            .without_focus()
            .on_hover(move |over, _, cx| {
                over_panel.update(cx, |nav, cx| {
                    if *over {
                        nav.timer = None;
                    } else {
                        nav.later(None, 150, cx)
                    }
                })
            })
            .on_dismiss(move |_, _, cx| dismiss.update(cx, |nav, cx| nav.set(None, cx)))
            .content(move |_, window, cx| {
                // A whole number of turns when it rests, and the share of the way between.
                let t = cx.theme().clone();
                let timing = over(250, ease());
                let at = toward(slide_key.clone(), "at", turns as f32, timing, window, cx);
                let left = (turns as f32 - at).clamp(0., 1.);
                let wanted = measure.read(cx).size;
                let wanted = wanted.unwrap_or_default();
                let first = measure.read(cx).last.is_none();
                let timing = if first {
                    over(0, ease())
                } else {
                    over(250, ease())
                };
                let width = f32::from(wanted.width);
                let height = f32::from(wanted.height);
                let width = toward(slide_key.clone(), "w", width, timing.clone(), window, cx);
                let height = toward(slide_key, "h", height, timing, window, cx);
                let way = match last {
                    Some(last) if last > shown => -1.,
                    _ => 1.,
                };
                let mut now = None;
                let mut before = None;
                for (ix, draw) in panels {
                    if ix == shown {
                        now = Some(draw(opening.clone(), window, cx));
                    } else if Some(ix) == last && left > 0. {
                        before = Some(draw(opening.clone(), window, cx));
                    }
                }
                let pad = t.pick(px(8.), px(9.));
                let known = measure.read(cx).size.is_some();
                let sheet = |x: f32, alpha: f32, el: AnyElement| {
                    div().flex_none().p(pad).ml(px(x)).opacity(alpha).child(el)
                };
                let measured = canvas(
                    move |bounds: Bounds<Pixels>, window, cx| {
                        let new = Some(bounds.size);
                        if measure.read(cx).size != new {
                            let measure = measure.clone();
                            measure.update(cx, |nav, _| nav.size = new);
                            window
                                .on_next_frame(move |_, cx| measure.update(cx, |_, cx| cx.notify()))
                        }
                    },
                    |_, _, _, _| (),
                )
                .absolute()
                .inset_0();
                div()
                    .id("viewport")
                    .track_focus(&inside)
                    .on_key_down(move |event, window, cx| match &*event.keystroke.key {
                        "escape" => {
                            cx.stop_propagation();
                            if let Some(title) = &title {
                                window.focus(title, cx)
                            }
                            out.update(cx, |nav, cx| nav.set(None, cx))
                        }
                        "down" => window.focus_next(cx),
                        "up" => window.focus_prev(cx),
                        _ => {}
                    })
                    .relative()
                    .flex()
                    .items_start()
                    .overflow_hidden()
                    .when(known, |el| el.w(px(width)).h(px(height)))
                    .children(before.map(|el| {
                        let gone = sheet(-way * SLIDE * (1. - left), left, el);
                        div().absolute().top_0().left_0().child(gone)
                    }))
                    .children(now.map(|el| {
                        sheet(way * SLIDE * left, 1. - left, el)
                            .relative()
                            .child(measured)
                    }))
            });
        let leave = nav;
        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(t.pick(px(2.), px(4.)))
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .whitespace_nowrap()
            .role(Role::Navigation)
            .on_hover(move |over, _, cx| {
                if !over {
                    leave.update(cx, |nav, cx| nav.hover(0, false, cx))
                }
            })
            .children(titles)
            .child(panel)
    }
}

/// A link inside a panel: a title, a line below it, and an icon if it has one.
#[derive(IntoElement)]
pub struct NavLink {
    id: ElementId,
    title: Option<SharedString>,
    description: Option<SharedString>,
    icon: Option<Icon>,
    active: bool,
    children: Vec<AnyElement>,
    press: Option<Press>,
}
pub fn nav_link(id: impl Into<ElementId>) -> NavLink {
    NavLink {
        id: id.into(),
        title: None,
        description: None,
        icon: None,
        active: false,
        children: vec![],
        press: None,
    }
}
impl NavLink {
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }
    /// Cut off after two lines.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// For the page that is shown now.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
    pub fn on_click(mut self, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.press = Some(Rc::new(run));
        self
    }
}
impl ParentElement for NavLink {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}
impl RenderOnce for NavLink {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let c = &t.color;
        let focus = own_focus(self.id.clone(), window, cx);
        let (touch, now) = feel(self.id.clone(), Some(&focus), window, cx);
        let back = match (now.over || now.ring, self.active) {
            (true, _) => c.accent,
            (_, true) => c.accent.opacity(0.5),
            _ => c.accent.opacity(0.),
        };
        let quick = t.quick();
        let back = toward(self.id.clone(), "bg", back, quick.clone(), window, cx);
        let lit = f32::from(now.ring as u8);
        let amount = toward(self.id.clone(), "ring", lit, quick, window, cx);
        let mut shape = plate(t.pick(px(6.), t.radius.sm)).bg(back);
        if amount > 0. {
            let (color, width) = ring(&t, false, amount);
            shape = shape.ring(color, width);
        }
        let text = t.text.sm;
        let stack = div()
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .flex_col()
            .gap(t.pick(px(1.), px(4.)))
            .children(self.title.clone().map(|title| {
                // shadcn sets the title without extra line height.
                div()
                    .font_weight(MEDIUM)
                    .line_height(if t.swift() { text.line } else { text.size })
                    .child(title)
            }))
            .children(self.description.map(|text| {
                div()
                    .text_color(c.muted_foreground)
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(text)
            }))
            .children(self.children);
        div()
            .id(self.id)
            .relative()
            .flex()
            .gap(px(8.))
            .p(px(8.))
            .whitespace_normal()
            .text_color(c.popover_foreground)
            .role(Role::Link)
            .when_some(self.title, |el, title| el.aria_label(title))
            .track_focus(&focus)
            .feel(&touch)
            .child(shape)
            .children(self.icon.map(|icon| {
                let icon = icon.draw(t.pick(px(14.), px(16.)), c.muted_foreground);
                div().relative().flex_none().pt(px(1.)).child(icon)
            }))
            .child(stack)
            .when_some(self.press, |el, press| {
                el.on_click(move |event, window, cx| press(event, window, cx))
            })
    }
}
