//! shadcn's Slider and the macOS one, with any number of thumbs.
use super::radio_group::pass_focus;
use super::*;
use gpui::{
    App, Bounds, ElementId, FocusHandle, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent,
    MouseUpEvent, Orientation, Pixels, Point, RenderOnce, Role, SharedString, Styled, Window,
    canvas, div, prelude::*, px, relative,
};
use std::{cell::Cell, rc::Rc};

type OnValues = Rc<dyn Fn(&[f32], &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    values: Vec<f32>,
    scale: Scale,
    vertical: bool,
    disabled: bool,
    name: Option<SharedString>,
    focus: Option<FocusHandle>,
    change: Option<OnValues>,
    commit: Option<OnValues>,
}

/// From 0 to 100 in steps of 1, until told otherwise. As wide as its parent, or as high if
/// it is vertical.
pub fn slider(id: impl Into<ElementId>) -> Slider {
    Slider {
        id: id.into(),
        values: vec![0.],
        scale: Scale {
            min: 0.,
            max: 100.,
            step: 1.,
            gap: 0.,
        },
        vertical: false,
        disabled: false,
        name: None,
        focus: None,
        change: None,
        commit: None,
    }
}

impl Slider {
    pub fn value(self, value: f32) -> Self {
        self.values([value])
    }
    /// One thumb for each, in rising order. The color runs from the first to the last, or
    /// from the start if there is only one.
    pub fn values(mut self, values: impl IntoIterator<Item = f32>) -> Self {
        self.values = values.into_iter().collect();
        self
    }
    pub fn range(mut self, min: f32, max: f32) -> Self {
        (self.scale.min, self.scale.max) = (min, max.max(min));
        self
    }
    pub fn step(mut self, step: f32) -> Self {
        self.scale.step = step;
        self
    }
    /// How far apart the thumbs stay at least. Without one they can pass each other.
    pub fn gap(mut self, gap: f32) -> Self {
        self.scale.gap = gap;
        self
    }
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// What screen readers call it.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// Focusing this handle focuses the first thumb. For labels and forms.
    pub fn focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    /// While a thumb moves.
    pub fn on_change(mut self, f: impl Fn(&[f32], &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }
    /// Once the thumb is let go, and after every key.
    pub fn on_commit(mut self, f: impl Fn(&[f32], &mut Window, &mut App) + 'static) -> Self {
        self.commit = Some(Rc::new(f));
        self
    }
}

#[derive(Clone, Copy, Debug)]
struct Scale {
    min: f32,
    max: f32,
    step: f32,
    gap: f32,
}
impl Scale {
    /// 0 to 1.
    fn part(&self, value: f32) -> f32 {
        if self.max > self.min {
            ((value - self.min) / (self.max - self.min)).clamp(0., 1.)
        } else {
            0.
        }
    }
    fn snap(&self, value: f32) -> f32 {
        let value = if self.step > 0. {
            let steps = ((value - self.min) / self.step).round();
            // Through f64 and back, so that steps of 0.1 give 0.3 and not 0.30000001.
            let exact = self.min as f64 + steps as f64 * self.step as f64;
            ((exact * 1e6).round() / 1e6) as f32
        } else {
            value
        };
        value.clamp(self.min, self.max)
    }
    /// The thumb to move for a press at `value`. Of two at the same place, the one that
    /// can go there.
    fn nearest(&self, values: &[f32], value: f32) -> usize {
        let mut best = 0;
        for (i, v) in values.iter().enumerate() {
            let (now, then) = ((v - value).abs(), (values[best] - value).abs());
            if now < then || now == then && value > *v {
                best = i;
            }
        }
        best
    }
    /// Move one thumb, and say which one it is afterwards. With a gap it stops at its
    /// neighbours, without one it goes past them.
    fn moved(&self, values: &[f32], i: usize, value: f32) -> (Vec<f32>, usize) {
        if self.gap <= 0. {
            let value = self.snap(value);
            let mut values = values.to_vec();
            values.remove(i);
            // Beside equal values it keeps its place.
            let below = values.iter().filter(|v| **v < value).count();
            let to = i.clamp(below, values.iter().filter(|v| **v <= value).count());
            values.insert(to, value);
            return (values, to);
        }
        let low = i.checked_sub(1).map_or(self.min, |i| values[i] + self.gap);
        let high = values.get(i + 1).map_or(self.max, |v| v - self.gap);
        let mut values = values.to_vec();
        values[i] = self.snap(value).min(high).max(low);
        (values, i)
    }
    fn key(&self, e: &KeyDownEvent, now: f32) -> Option<f32> {
        let m = e.keystroke.modifiers;
        if m.control || m.alt || m.platform {
            return None;
        }
        let step = if self.step > 0. {
            self.step
        } else {
            (self.max - self.min) / 100.
        };
        let step = if m.shift { step * 10. } else { step };
        Some(match e.keystroke.key.as_str() {
            "right" | "up" => now + step,
            "left" | "down" => now - step,
            "pageup" => now + step * 10.,
            "pagedown" => now - step * 10.,
            "home" => self.min,
            "end" => self.max,
            _ => return None,
        })
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let c = &t.color;
        let (scale, vertical) = (self.scale, self.vertical);
        let mut values = self.values;
        if values.is_empty() {
            values.push(scale.min);
        }
        let child =
            |name: String| ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), name.into());
        // Which thumb the pointer holds.
        let held = window.use_keyed_state(child("held".into()), cx, |_, _| None::<usize>);
        let (track, size) = t.pick((4., 18.), (6., 16.));
        let focus: Vec<FocusHandle> = (0..values.len())
            .map(|i| own_focus(child(format!("thumb{i}")), window, cx))
            .collect();

        let mut thumbs = vec![];
        for (i, value) in values.iter().enumerate() {
            let id = child(format!("thumb{i}"));
            let (state, now) = feel(id.clone(), Some(&focus[i]), window, cx);
            let holding = *held.read(cx) == Some(i);
            let lit = now.ring || !t.swift() && !self.disabled && (now.over || holding);
            let amount = toward(
                id.clone(),
                "ring",
                f32::from(lit as u8),
                t.quick(),
                window,
                cx,
            );
            let (back, line) = if t.swift() {
                let pressed = holding || now.down;
                let back = if pressed { 0.94 } else { 1. };
                (gpui::hsla(0., 0., back, 1.), t.mode(c.border, clear()))
            } else {
                (gpui::white(), c.primary)
            };
            // At half opacity the track would show through the thumb.
            let faded = |color| match self.disabled {
                true => mix(color, c.background, 0.5),
                false => color,
            };
            let (back, line) = (faded(back), faded(line));
            let mut shape = plate(px(size / 2.))
                .bg(back)
                .border(line)
                .shadow(Shadow::Sm);
            if amount > 0. {
                let (color, width) = ring(&t, false, amount);
                shape = shape.ring(color, t.pick(width, px(4.)));
            }
            let at = relative(scale.part(*value));
            let thumb = div()
                .id(id)
                .absolute()
                .size(px(size))
                .map(|el| {
                    if vertical {
                        el.left_0().bottom(at).mb(px(-size / 2.))
                    } else {
                        el.top_0().left(at).ml(px(-size / 2.))
                    }
                })
                .role(Role::Slider)
                .aria_numeric_value(*value as f64)
                .aria_min_numeric_value(scale.min as f64)
                .aria_max_numeric_value(scale.max as f64)
                .aria_numeric_value_step(scale.step as f64)
                .aria_orientation(if vertical {
                    Orientation::Vertical
                } else {
                    Orientation::Horizontal
                })
                .when_some(self.name.clone(), |el, name| {
                    el.aria_label(match values.len() {
                        1 => name,
                        n => format!("{name}, {} of {n}", i + 1).into(),
                    })
                })
                .when(!self.disabled, |el| el.track_focus(&focus[i]).feel(&state))
                .child(shape);
            thumbs.push(thumb);
        }

        let parts: Vec<f32> = values.iter().map(|v| scale.part(*v)).collect();
        let from = if parts.len() > 1 { parts[0] } else { 0. };
        let long = parts[parts.len() - 1] - from;
        let edge = px((size - track) / 2.);
        let bar = div()
            .absolute()
            .overflow_hidden()
            .rounded(px(track / 2.))
            .when(self.disabled, |el| el.opacity(0.5))
            .bg(t.pick(c.control, c.muted))
            .map(|el| {
                if vertical {
                    el.top_0().bottom_0().left(edge).w(px(track))
                } else {
                    el.left_0().right_0().top(edge).h(px(track))
                }
            })
            .child(
                div()
                    .absolute()
                    .bg(c.primary)
                    // GPUI clips to a rectangle, so the ends need their own corners.
                    .rounded(px(track / 2.))
                    .map(|el| {
                        if vertical {
                            el.left_0()
                                .right_0()
                                .bottom(relative(from))
                                .h(relative(long))
                        } else {
                            el.top_0().bottom_0().left(relative(from)).w(relative(long))
                        }
                    }),
            );

        // Where a point of the window is on the scale. The thumb's center stays within.
        let area = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let measured = area.clone();
        let at = move |p: Point<Pixels>| {
            let b = area.get();
            let (start, room) = if vertical {
                (b.bottom() - p.y, b.size.height)
            } else {
                (p.x - b.left(), b.size.width)
            };
            let part = (f32::from(start) - size / 2.) / (f32::from(room) - size).max(1.);
            scale.min + part.clamp(0., 1.) * (scale.max - scale.min)
        };
        let values = Rc::new(values);
        let handles = focus.clone();
        let (change, commit) = (self.change, self.commit);
        let put = {
            let values = values.clone();
            move |i: usize, value: f32, window: &mut Window, cx: &mut App| {
                let (next, to) = scale.moved(&values, i, value);
                if !handles[to].is_focused(window) {
                    handles[to].focus(window, cx)
                }
                if next != *values
                    && let Some(change) = &change
                {
                    change(&next, window, cx)
                }
                (next, to)
            }
        };
        let (press, drag) = ((put.clone(), at.clone(), held.clone()), (put.clone(), at));
        let (let_go, holding) = (commit.clone(), held.clone());
        let now = values.clone();
        let keys = values.clone();
        let listen = canvas(
            move |b, _, _| measured.set(b),
            move |_, _, window, cx| {
                if holding.read(cx).is_none() {
                    return;
                }
                // The pointer leaves the slider while it drags, so listen everywhere.
                let held = holding.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if let (true, Some(i)) = (phase.capture(), *held.read(cx)) {
                        let to = drag.0(i, drag.1(e.position), window, cx).1;
                        held.update(cx, |held, _| *held = Some(to));
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                    if phase.capture() && holding.read(cx).is_some() {
                        holding.update(cx, |held, cx| {
                            *held = None;
                            cx.notify()
                        });
                        if let Some(commit) = &let_go {
                            commit(&now, window, cx)
                        }
                    }
                });
            },
        );
        let el = div().id(self.id.clone());
        pass_focus(el, self.focus, focus.first(), window, cx)
            .relative()
            .flex_none()
            .map(|el| {
                if vertical {
                    el.w(px(size)).h_full().min_h(px(176.))
                } else {
                    el.h(px(size)).w_full()
                }
            })
            .child(listen.absolute().inset_0())
            .child(bar)
            .child(
                // Thumbs stay inside the track.
                div()
                    .absolute()
                    .map(|el| {
                        let in_ = px(size / 2.);
                        if vertical {
                            el.top(in_).bottom(in_).left_0().right_0()
                        } else {
                            el.left(in_).right(in_).top_0().bottom_0()
                        }
                    })
                    .children(thumbs),
            )
            .when(!self.disabled, |el| {
                el.on_mouse_down(MouseButton::Left, move |e, window, cx| {
                    let (put, at, held) = &press;
                    let value = at(e.position);
                    let i = scale.nearest(&values, value);
                    window.prevent_default();
                    let to = put(i, value, window, cx).1;
                    held.update(cx, |held, cx| {
                        *held = Some(to);
                        cx.notify()
                    });
                })
                .on_key_down(move |e, window, cx| {
                    let Some(i) = focus.iter().position(|f| f.is_focused(window)) else {
                        return;
                    };
                    if let Some(value) = scale.key(e, keys[i]) {
                        cx.stop_propagation();
                        window.prevent_default();
                        let (next, _) = put(i, value, window, cx);
                        if let (true, Some(commit)) = (next != *keys, &commit) {
                            commit(&next, window, cx)
                        }
                    }
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::Scale;
    #[test]
    fn thumbs_snap_and_stop_at_each_other() {
        let s = Scale {
            min: 0.,
            max: 1.,
            step: 0.1,
            gap: 0.1,
        };
        assert_eq!(s.snap(0.34), 0.3);
        assert_eq!(s.snap(7.), 1.);
        assert_eq!(s.moved(&[0.2, 0.5], 0, 0.9), (vec![0.4, 0.5], 0));
        assert_eq!(s.moved(&[0.2, 0.5], 1, 0.), (vec![0.2, 0.3], 1));
        let free = Scale { gap: 0., ..s };
        assert_eq!(free.moved(&[0.2, 0.5], 0, 0.9), (vec![0.5, 0.9], 1));
        assert_eq!(free.moved(&[0.2, 0.5], 1, 0.1), (vec![0.1, 0.2], 0));
        assert_eq!(free.moved(&[0.2, 0.5], 0, 0.5), (vec![0.5, 0.5], 0));
        assert_eq!(s.nearest(&[0.2, 0.5], 0.4), 1);
        // Both at one place: the press decides which one moves.
        assert_eq!(s.nearest(&[0.5, 0.5], 0.8), 1);
        assert_eq!(s.nearest(&[0.5, 0.5], 0.2), 0);
    }
}
