//! Panels with lines between them that can be dragged. They behave like
//! react-resizable-panels, which shadcn uses: sizes are shares of the whole in percent, and a
//! panel that can't get smaller pushes the next one.
use super::dialog::part_id;
use super::*;
use gpui::{
    AnyElement, App, Bounds, CursorStyle, DispatchPhase, ElementId, Entity, IntoElement,
    MouseButton, MouseMoveEvent, MouseUpEvent, Orientation, ParentElement, Pixels, RenderOnce,
    Role, Styled, Window, canvas, div, prelude::*, px,
};
use std::rc::Rc;

pub struct ResizablePanel {
    size: Option<f32>,
    min: f32,
    max: f32,
    /// What it shrinks to when pulled well below its minimum.
    collapsed: Option<f32>,
    children: Vec<AnyElement>,
}

pub fn resizable_panel() -> ResizablePanel {
    ResizablePanel {
        size: None,
        min: 0.,
        max: 100.,
        collapsed: None,
        children: vec![],
    }
}
impl ResizablePanel {
    /// In percent. Panels without one share what is left.
    pub fn default_size(mut self, percent: f32) -> Self {
        self.size = Some(percent);
        self
    }
    pub fn min_size(mut self, percent: f32) -> Self {
        self.min = percent;
        self
    }
    pub fn max_size(mut self, percent: f32) -> Self {
        self.max = percent;
        self
    }
    /// Pulled below half of its minimum it snaps to this size, often 0. Return on its line
    /// does the same.
    pub fn collapsible(mut self, collapsed: f32) -> Self {
        self.collapsed = Some(collapsed);
        self
    }
}
impl ParentElement for ResizablePanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

type Change = Rc<dyn Fn(&[f32], &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Resizable {
    id: ElementId,
    panels: Vec<ResizablePanel>,
    vertical: bool,
    handles: bool,
    bordered: bool,
    disabled: bool,
    change: Option<Change>,
}

/// It fills its parent.
pub fn resizable(id: impl Into<ElementId>) -> Resizable {
    Resizable {
        id: id.into(),
        panels: vec![],
        vertical: false,
        handles: false,
        bordered: false,
        disabled: false,
        change: None,
    }
}
impl Resizable {
    pub fn panel(mut self, panel: ResizablePanel) -> Self {
        self.panels.push(panel);
        self
    }
    /// On top of each other instead of side by side.
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }
    /// A grip in the middle of each line.
    pub fn with_handle(mut self, shown: bool) -> Self {
        self.handles = shown;
        self
    }
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// All sizes in percent, for saving them.
    pub fn on_resize(mut self, run: impl Fn(&[f32], &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(run));
        self
    }
}

#[derive(Clone, Copy, Debug)]
struct Limit {
    min: f32,
    max: f32,
    collapsed: Option<f32>,
}
impl Limit {
    /// The nearest size this panel may have.
    fn fit(self, size: f32) -> f32 {
        if size >= self.min {
            return size.min(self.max);
        }
        match self.collapsed {
            Some(small) if size < (small + self.min) / 2. => small,
            _ => self.min,
        }
    }
}

/// Move the line after panel `line` by `delta` percent. The panels it moves into shrink one
/// after the other, and the one behind it grows by the same amount.
fn resized(sizes: &[f32], limits: &[Limit], line: usize, delta: f32) -> Vec<f32> {
    let mut next = sizes.to_vec();
    let on = delta > 0.;
    let shrinking: Vec<usize> = if on {
        (line + 1..sizes.len()).collect()
    } else {
        (0..=line).rev().collect()
    };
    let growing: Vec<usize> = if on {
        (0..=line).rev().collect()
    } else {
        (line + 1..sizes.len()).collect()
    };
    // No more than the growing side can take.
    let room: f32 = growing.iter().map(|i| limits[*i].max - sizes[*i]).sum();
    let mut left = delta.abs().min(room);
    let mut freed = 0.;
    for i in shrinking {
        let size = limits[i].fit(sizes[i] - left).min(sizes[i]);
        freed += sizes[i] - size;
        left -= sizes[i] - size;
        next[i] = size;
        if left <= 0. {
            break;
        }
    }
    for i in growing {
        let size = limits[i].fit(sizes[i] + freed).max(sizes[i]);
        // A closed panel opens only once there is enough for its minimum.
        let size = if size - sizes[i] > freed + 0.001 {
            sizes[i]
        } else {
            size
        };
        freed -= size - sizes[i];
        next[i] = size;
        if freed <= 0.001 {
            return next;
        }
    }
    // Nobody could take it, so nothing moves.
    sizes.to_vec()
}

/// Sizes at the start: as asked, and equal parts of the rest.
fn shares(asked: &[Option<f32>]) -> Vec<f32> {
    let used: f32 = asked.iter().flatten().sum();
    let open = asked.iter().filter(|a| a.is_none()).count();
    let rest = (100. - used).max(0.) / open.max(1) as f32;
    let all: Vec<f32> = asked.iter().map(|a| a.unwrap_or(rest)).collect();
    let sum: f32 = all.iter().sum::<f32>().max(0.001);
    all.iter().map(|a| a * 100. / sum).collect()
}

struct Split {
    sizes: Vec<f32>,
    bounds: Bounds<Pixels>,
    /// The line that is held, where that began, and the sizes then.
    held: Option<(usize, f32, Vec<f32>)>,
}

impl RenderOnce for Resizable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let start: Vec<Option<f32>> = self.panels.iter().map(|p| p.size).collect();
        let first = shares(&start);
        let split = window.use_keyed_state(part_id(&self.id, "split"), cx, |_, _| Split {
            sizes: first.clone(),
            bounds: Bounds::default(),
            held: None,
        });
        if split.read(cx).sizes.len() != first.len() {
            let first = first.clone();
            split.update(cx, |s, _| {
                s.sizes = first;
                s.held = None
            })
        }
        let sizes = split.read(cx).sizes.clone();
        let held = split.read(cx).held.as_ref().map(|h| h.0);
        let limits: Rc<Vec<Limit>> = Rc::new(
            self.panels
                .iter()
                .map(|p| Limit {
                    min: p.min,
                    max: p.max,
                    collapsed: p.collapsed,
                })
                .collect(),
        );
        let t = cx.theme().clone();
        let (vertical, change) = (self.vertical, self.change);
        let count = self.panels.len();
        let mut parts: Vec<AnyElement> = vec![];
        for (i, panel) in self.panels.into_iter().enumerate() {
            parts.push(
                div()
                    .id(("panel", i))
                    .flex_grow(sizes[i].max(0.0001))
                    .flex_shrink(1.)
                    .flex_basis(px(0.))
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .children(panel.children)
                    .into_any_element(),
            );
            if i + 1 < count {
                let line = Line {
                    id: ElementId::NamedChild(self.id.clone().into(), format!("line-{i}").into()),
                    at: i,
                    vertical,
                    grip: self.handles,
                    held: held == Some(i),
                    disabled: self.disabled,
                    sizes: sizes.clone(),
                    start: first.clone(),
                    limits: limits.clone(),
                    split: split.clone(),
                    change: change.clone(),
                };
                parts.push(line.draw(window, cx));
            }
        }
        let (sized, dragged) = (split.clone(), split);
        let watch = canvas(
            move |bounds, _, cx| sized.update(cx, |s, _| s.bounds = bounds),
            move |_, _, window, cx| {
                if dragged.read(cx).held.is_some() {
                    follow(dragged, vertical, limits, change, window)
                }
            },
        )
        .absolute()
        .inset_0();
        div()
            .id(self.id)
            .relative()
            .size_full()
            .flex()
            .when(vertical, |el| el.flex_col())
            .when(self.bordered, |el| {
                el.p(px(1.))
                    .child(plate(t.radius.lg).border(t.color.border))
            })
            .child(watch)
            .children(parts)
    }
}

fn apply(
    split: &Entity<Split>,
    next: Vec<f32>,
    change: &Option<Change>,
    window: &mut Window,
    cx: &mut App,
) {
    if split.read(cx).sizes == next {
        return;
    }
    split.update(cx, |s, cx| {
        s.sizes = next.clone();
        cx.notify()
    });
    if let Some(change) = change {
        change(&next, window, cx)
    }
}

fn follow(
    split: Entity<Split>,
    vertical: bool,
    limits: Rc<Vec<Limit>>,
    change: Option<Change>,
    window: &mut Window,
) {
    window.set_window_cursor_style(if vertical {
        CursorStyle::ResizeRow
    } else {
        CursorStyle::ResizeColumn
    });
    let held = split.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture {
            return;
        }
        let Some((line, from, sizes)) = held.read(cx).held.clone() else {
            return;
        };
        let area = held.read(cx).bounds.size;
        let (now, whole) = if vertical {
            (event.position.y, area.height)
        } else {
            (event.position.x, area.width)
        };
        let delta = (f32::from(now) - from) * 100. / f32::from(whole).max(1.);
        apply(
            &held,
            resized(&sizes, &limits, line, delta),
            &change,
            window,
            cx,
        );
        cx.stop_propagation()
    });
    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Capture {
            split.update(cx, |s, cx| {
                s.held = None;
                cx.notify()
            })
        }
    });
}

struct Line {
    id: ElementId,
    at: usize,
    vertical: bool,
    grip: bool,
    held: bool,
    disabled: bool,
    sizes: Vec<f32>,
    start: Vec<f32>,
    limits: Rc<Vec<Limit>>,
    split: Entity<Split>,
    change: Option<Change>,
}

impl Line {
    fn draw(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.theme().clone();
        let id = self.id;
        let focus = own_focus(id.clone(), window, cx);
        let (state, now) = feel(id.clone(), Some(&focus), window, cx);
        let (at, vertical) = (self.at, self.vertical);
        let lit = now.ring;
        let active = f32::from((t.swift() && (self.held || now.over)) as u8);
        let active = toward(id.clone(), "active", active, t.quick(), window, cx);
        // shadcn's ring is 1 wide, 1 away from the line.
        let ring = lit.then(|| {
            let band = div().absolute().child(
                plate(px(0.))
                    .ring(t.color.ring, px(1.))
                    .bg(t.pick(t.color.ring, clear())),
            );
            band.inset(t.pick(px(0.), px(-1.)))
        });
        let grip = self.grip.then(|| {
            let quiet = t.color.muted_foreground;
            if t.swift() {
                // A short capsule, like the one between two iPad apps.
                let (w, h) = if vertical { (28., 5.) } else { (5., 28.) };
                let color = mix(
                    t.color.foreground.alpha(1.),
                    t.color.background,
                    0.3 + 0.25 * active,
                );
                return div()
                    .relative()
                    .flex_none()
                    .w(px(w))
                    .h(px(h))
                    .child(plate(px(2.5)).bg(color).ring(t.color.background, px(2.)));
            }
            let (w, h) = if vertical { (16., 12.) } else { (12., 16.) };
            let border = mix(
                t.color.border.alpha(1.),
                t.color.background,
                t.color.border.a,
            );
            let icon = if vertical {
                Icon::GripHorizontal
            } else {
                Icon::GripVertical
            };
            div()
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .w(px(w))
                .h(px(h))
                .child(plate(t.radius.xs).bg(border).border(t.color.border))
                .child(icon.draw(px(10.), t.pick(quiet, t.color.foreground)))
        });
        let (split, sizes) = (self.split.clone(), self.sizes.clone());
        let press = move |event: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
            let from = f32::from(if vertical {
                event.position.y
            } else {
                event.position.x
            });
            let held = Some((at, from, sizes.clone()));
            split.update(cx, |s, cx| {
                s.held = held;
                cx.notify()
            })
        };
        let (split, sizes, limits) = (self.split.clone(), self.sizes.clone(), self.limits.clone());
        let (change, start) = (self.change.clone(), self.start.clone());
        let keys = move |event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut App| {
            let move_by = |by: f32| resized(&sizes, &limits, at, by);
            let next = match event.keystroke.key.as_str() {
                "left" if !vertical => move_by(-5.),
                "right" if !vertical => move_by(5.),
                "up" if vertical => move_by(-5.),
                "down" if vertical => move_by(5.),
                "home" => move_by(limits[at].min - sizes[at]),
                "end" => move_by(100.),
                "enter" => match limits[at].collapsed {
                    Some(small) if sizes[at] > small => move_by(small - sizes[at]),
                    Some(_) => move_by(start[at].max(limits[at].min) - sizes[at]),
                    None => return,
                },
                _ => return,
            };
            cx.stop_propagation();
            apply(&split, next, &change, window, cx)
        };
        let (split, change, start) = (self.split, self.change, self.start);
        let reset = move |event: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            if event.click_count() == 2 {
                apply(&split, start.clone(), &change, window, cx)
            }
        };
        // Wider than the line, so it is easy to grab.
        let area = div()
            .id(id)
            .absolute()
            .map(|el| {
                if vertical {
                    el.left_0().right_0().top(px(-4.)).bottom(px(-4.))
                } else {
                    el.top_0().bottom_0().left(px(-4.)).right(px(-4.))
                }
            })
            .role(Role::Splitter)
            .aria_label("Resize")
            .aria_orientation(if vertical {
                Orientation::Horizontal
            } else {
                Orientation::Vertical
            })
            .aria_numeric_value(self.sizes[at] as f64)
            .aria_min_numeric_value(self.limits[at].min as f64)
            .aria_max_numeric_value(self.limits[at].max as f64)
            .when(!self.disabled, |el| {
                el.cursor(if vertical {
                    CursorStyle::ResizeRow
                } else {
                    CursorStyle::ResizeColumn
                })
                .occlude()
                .track_focus(&focus)
                .feel(&state)
                .on_mouse_down(MouseButton::Left, press)
                .on_key_down(keys)
                .on_click(reset)
            });
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .map(|el| {
                if vertical {
                    el.w_full().h(px(1.))
                } else {
                    el.h_full().w(px(1.))
                }
            })
            .bg(t.color.border)
            .children(ring)
            .children(grip)
            .child(area)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(min: [f32; 3]) -> Vec<Limit> {
        min.map(|min| Limit {
            min,
            max: 100.,
            collapsed: None,
        })
        .to_vec()
    }

    #[test]
    fn a_full_panel_pushes_the_next() {
        let limits = limits([10., 20., 10.]);
        let sizes = [40., 30., 30.];
        assert_eq!(resized(&sizes, &limits, 0, 5.), vec![45., 25., 30.]);
        assert_eq!(resized(&sizes, &limits, 0, 15.), vec![55., 20., 25.]);
        assert_eq!(resized(&sizes, &limits, 0, 90.), vec![70., 20., 10.]);
        assert_eq!(resized(&sizes, &limits, 1, -90.), vec![10., 20., 70.]);
    }

    #[test]
    fn a_collapsible_panel_snaps_shut_and_open() {
        let mut limits = limits([20., 0., 0.]);
        limits[0].collapsed = Some(0.);
        assert_eq!(resized(&[30., 40., 30.], &limits, 0, -15.)[0], 20.);
        assert_eq!(resized(&[30., 40., 30.], &limits, 0, -25.)[0], 0.);
        assert_eq!(resized(&[0., 70., 30.], &limits, 0, 5.)[0], 0.);
        assert_eq!(resized(&[0., 70., 30.], &limits, 0, 25.)[0], 25.);
    }

    #[test]
    fn what_is_left_is_shared() {
        assert_eq!(shares(&[Some(50.), None, None]), vec![50., 25., 25.]);
        assert_eq!(shares(&[Some(50.), Some(150.)]), vec![25., 75.]);
    }
}
