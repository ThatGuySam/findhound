use super::*;
use rune::{BoolHandler, Direction, Drag, DragHandler, Phase, StateAccess, StepHandler, Tx};
use rune::{ValueHandler, el};
use rune_headless as head;
use std::{cell::RefCell, ops::RangeInclusive, rc::Rc};

type Change = Rc<dyn Fn(StateAccess<'_>, &[f32], &mut Tx)>;

pub struct Slider {
    key: String,
    values: Vec<f32>,
    rail: Rail,
    label: Option<String>,
    height: Option<f32>,
    disabled: bool,
    on_change: Option<Change>,
}
#[derive(Clone, Copy)]
struct Rail {
    min: f32,
    max: f32,
    step: f32,
}
impl Rail {
    fn part(self, v: f32) -> f32 {
        if self.max > self.min { ((v - self.min) / (self.max - self.min)).clamp(0., 1.) } else { 0. }
    }
    fn snap(self, v: f32) -> f32 {
        let steps = ((v - self.min) / self.step).round();
        let v = if self.step > 0. { self.min + steps * self.step } else { v };
        v.clamp(self.min, self.max)
    }
}
/// Moves thumb `i` and keeps the values in order. Returns where the thumb is now: one that is
/// pushed past another trades places with it.
fn moved(values: &mut [f32], i: usize, v: f32) -> usize {
    values[i] = v;
    let mut i = i;
    while i > 0 && values[i - 1] > values[i] {
        values.swap(i - 1, i);
        i -= 1;
    }
    while i + 1 < values.len() && values[i + 1] < values[i] {
        values.swap(i, i + 1);
        i += 1;
    }
    i
}
/// A slider with a thumb for each value: one for a plain slider, two for a range. It goes from
/// 0 to 100 in steps of 1 unless set, and fills the width it gets.
pub fn slider(key: impl Into<String>, values: &[f32]) -> Slider {
    Slider {
        key: key.into(),
        values: values.to_vec(),
        rail: Rail { min: 0., max: 100., step: 1. },
        label: None,
        height: None,
        disabled: false,
        on_change: None,
    }
}
impl Slider {
    pub fn range(mut self, r: RangeInclusive<f32>) -> Self {
        (self.rail.min, self.rail.max) = (*r.start(), *r.end());
        self
    }
    pub fn step(mut self, s: f32) -> Self {
        self.rail.step = s;
        self
    }
    /// What screen readers say.
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
    /// Upright and this high, with the least value at the bottom. shadcn uses at least 176.
    pub fn vertical(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// Gets all values, in order, on every step of a drag and for every key.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &[f32], &mut Tx) + 'static) -> Self {
        self.on_change = Some(Rc::new(move |s, v, tx| {
            if let Some(s) = s.cast::<S>() {
                f(s, v, tx);
            }
        }));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let (rail, upright) = (self.rail, self.height.is_some());
        let part = |v: Option<&f32>| rail.part(v.copied().unwrap_or(rail.min));
        let to = part(self.values.last());
        let from = if self.values.len() > 1 { part(self.values.first()) } else { 0. };
        let (z, half) = (Some(0.), Some(5.));
        let fill = el().fill(t.primary);
        let track = el().key("track").radius(3.).fill(t.muted).clip_rounded(3.).a11y_hidden();
        let (e, track) = match self.height {
            Some(h) => (
                el().size(16., h),
                track
                    .pin(half, z, None, z)
                    .w(6.)
                    .child(fill.pin_frac(z, Some(1. - to), z, Some(from))),
            ),
            None => (
                el().w_full().h(16.),
                track
                    .pin(z, half, z, None)
                    .h(6.)
                    .child(fill.pin_frac(Some(from), z, Some(1. - to), z)),
            ),
        };
        let live = Rc::new(RefCell::new(self.values.clone()));
        let name = move |key: &str, i: usize| format!("{key}-thumb{i}");
        // All changes go through here. The focus follows the thumb. Returns where it is now.
        let set = self.on_change.filter(|_| !self.disabled).map(|f| {
            let (live, key) = (live.clone(), self.key.clone());
            Rc::new(move |s: StateAccess<'_>, i: usize, v: f32, tx: &mut Tx| -> usize {
                let (now, j, same) = {
                    let mut all = live.borrow_mut();
                    let old = all.clone();
                    let j = if i < all.len() { moved(&mut all, i, rail.snap(v)) } else { i };
                    (all.clone(), j, *all == old)
                };
                if i != j {
                    tx.focus(name(&key, j), tx.focus_visible());
                }
                tx.instant();
                if !same {
                    f(s, &now, tx);
                }
                j
            })
        });
        let count = self.values.len();
        let mut e = e.key(self.key.clone()).child(track);
        for (i, v) in self.values.iter().enumerate() {
            let p = rail.part(*v);
            // At the ends the thumb stays inside the rail.
            let thumb = el().size(16., 16.).hover_group_pointer();
            let thumb = if upright {
                thumb.pin_frac(z, None, None, Some(p)).mb(-16. * p)
            } else {
                thumb.pin_frac(Some(p), z, None, None).ml(-16. * p)
            };
            let halo = el().absolute(-4., -4.).size(24., 24.).radius(12.).fill(t.ring.alpha(0.));
            let halo = halo.group_fill(t.ring.alpha(0.5)).group_motion(EASE, EASE);
            let knob = el().size(16., 16.).radius(8.).fill(rgb(0xffffff)).border(1., t.primary);
            let knob = shadow_sm(knob).focus_ring(4., 0., t.ring.alpha(0.5));
            let label = self.label.clone().unwrap_or_default();
            let label = match (count, i) {
                (1, _) => label,
                (2, 0) => format!("{label} minimum"),
                (2, _) => format!("{label} maximum"),
                _ => format!("{label} {} of {count}", i + 1),
            };
            let mut thumb = head::Slider::new(name(&self.key, i), *v)
                .range(rail.min..=rail.max)
                .step(rail.step)
                .label(label.trim().to_owned())
                .disabled(self.disabled)
                .content(thumb.child(halo).child(knob))
                .build();
            if let Some(set) = &set {
                let (a, b, c) = (set.clone(), set.clone(), set.clone());
                let now = live.clone();
                thumb = thumb
                    .on_step_handler(StepHandler::from_erased(move |s, n, tx| {
                        let v = now.borrow()[i] + n as f32 * rail.step;
                        a(s, i, v, tx);
                    }))
                    .on_step_limit_handler(BoolHandler::from_erased(move |s, top, tx| {
                        b(s, i, if top { rail.max } else { rail.min }, tx);
                    }))
                    .on_set_value_handler(ValueHandler::from_erased(move |s, v, tx| {
                        c(s, i, v as f32, tx);
                    }));
            }
            e = e.child(thumb);
        }
        if let Some(set) = set {
            let key = self.key;
            e = e.on_drag_handler(DragHandler::from_erased(move |s, d: &mut Drag, tx| {
                let p = match (upright, d.direction()) {
                    (true, _) => 1. - (d.y - 8.) / (d.h - 16.).max(1.),
                    (false, Direction::Rtl) => 1. - (d.x - 8.) / (d.w - 16.).max(1.),
                    _ => (d.x - 8.) / (d.w - 16.).max(1.),
                };
                let v = rail.min + p.clamp(0., 1.) * (rail.max - rail.min);
                if d.phase == Phase::Down {
                    let all = live.borrow().clone();
                    let far = |i: usize| (all[i] - v).abs();
                    let near = (0..all.len()).min_by(|a, b| far(*a).total_cmp(&far(*b)));
                    let Some(near) = near else { return };
                    d.data = near as f32;
                    tx.focus(name(&key, near), false);
                    // A press on the thumb itself only takes hold of it.
                    let length = if upright { d.h } else { d.w } - 16.;
                    if (rail.part(all[near]) - p).abs() * length <= 8. {
                        return;
                    }
                }
                if d.phase != Phase::Up {
                    d.data = set(s, d.data as usize, v, tx) as f32;
                }
            }));
            // A press that starts on a thumb belongs to the thumb until it moves.
            e = e.claims_drag_axis(!upright).drag_threshold(1.);
        }
        if self.disabled { e.opacity(0.5) } else { e }
    }
}
