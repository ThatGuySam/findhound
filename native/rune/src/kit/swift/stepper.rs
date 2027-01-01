use super::*;
use button::{BODY, bezel, focus_ring};
use rune::{Drag, Phase, StepHandler, Tx, col, el, row};
use rune_headless as head;
use rune_headless::number_field::NumberFieldState;
use std::{cell::Cell, ops::RangeInclusive, rc::Rc, time::Duration};

static UP: Icon = Icon {
    name: "swift-step-up",
    view: 10.,
    body: r#"<path d="M2.4 6.4 5 3.7 7.6 6.4" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
static DOWN: Icon = Icon {
    name: "swift-step-down",
    view: 10.,
    body: r#"<path d="M2.4 3.6 5 6.3 7.6 3.6" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
/// The two halves, each with its arrow. `wire` gives a half its behaviour.
fn halves(off: [bool; 2], t: &Theme, wire: impl Fn(El, bool) -> El) -> El {
    let down = if t.dark { Color::WHITE.alpha(0.2) } else { Color::BLACK.alpha(0.12) };
    let half = |up: bool| {
        let r = 5.;
        let corners = if up { [r, r, 0., 0.] } else { [0., 0., r, r] };
        let ink = t.primary.alpha(if off[!up as usize] { 0.25 } else { 0.75 });
        let e = row().size(15., 11.).center().corners(corners).fill(down.alpha(0.)).press_fill(down);
        let e = e.press_motion(Curve::Instant, Curve::Instant);
        wire(e.child(glyph(if up { &UP } else { &DOWN }, 10., ink)), up)
    };
    let line = el().size(9., 0.5).absolute(3., 10.75).fill(t.primary.alpha(0.15));
    // The face behind the halves never changes, only the pressed half does.
    let face = bezel(soft(el().size(15., 22.).absolute(0., 0.), 5.), t);
    col().size(15., 22.).child(face).child(half(true)).child(half(false)).child(line)
}

pub struct Stepper {
    key: String,
    label: String,
    value: f64,
    range: RangeInclusive<f64>,
    step: f64,
    disabled: bool,
    change: Option<Rc<dyn Fn(rune::StateAccess<'_>, f64, &mut Tx)>>,
}
/// Two arrows that change a number by one step. Holding one repeats. The number itself is the
/// caller's to show; [`number_field`] has both.
pub fn stepper(key: impl Into<String>, label: impl Into<String>, value: f64) -> Stepper {
    let range = f64::MIN..=f64::MAX;
    Stepper { key: key.into(), label: label.into(), value, range, step: 1., disabled: false, change: None }
}
impl Stepper {
    pub fn range(mut self, range: RangeInclusive<f64>) -> Self {
        self.range = range;
        self
    }
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, f64, &mut Tx) + 'static) -> Self {
        self.change = Some(Rc::new(move |s: rune::StateAccess<'_>, v, tx: &mut Tx| f(s.downcast::<S>(), v, tx)));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let (low, high) = (*self.range.start(), *self.range.end());
        let live = Rc::new(Cell::new(self.value));
        let (step, change, off) = (self.step, self.change, self.disabled);
        let go = Rc::new(move |s: rune::StateAccess<'_>, by: f64, tx: &mut Tx| {
            let next = (live.get() + by * step).clamp(low, high);
            if next != live.get() {
                live.set(next);
                if let Some(f) = &change {
                    f(s, next, tx);
                }
            }
        });
        let ends = [self.value >= high, self.value <= low];
        let mut e = halves(ends, t, |half, up| {
            let half = half.key(if up { "up" } else { "down" });
            if off {
                return half;
            }
            let go = go.clone();
            half.on_drag_handler(rune::DragHandler::from_erased(move |s, d: &mut Drag, tx| {
                let wait = match d.phase {
                    Phase::Down => 400,
                    Phase::Move if tx.drag_repeat() => 75,
                    _ => return,
                };
                tx.drag_repeat_after(Duration::from_millis(wait));
                go(s, if up { 1. } else { -1. }, tx);
            }))
        });
        e = soft(focus_ring(e, t), 5.).role("spinbutton").label(self.label).focusable(!off).disabled(off);
        e = e.range_value(self.value, low, high).keyboard_focus_only();
        if off {
            e = e.layer_opacity(0.4);
        } else {
            let go = go.clone();
            e = e.on_step_handler(StepHandler::from_erased(move |s, by, tx| go(s, by as f64, tx)));
        }
        e.key(self.key)
    }
}

/// A number to type in, with a stepper beside it.
pub struct NumberField {
    inner: head::NumberField,
    key: String,
    width: f32,
    disabled: bool,
}
/// `state` lives in your own state, and `on_edit` says where.
pub fn number_field(key: impl Into<String>, label: impl Into<String>, state: &NumberFieldState) -> NumberField {
    let inner = head::NumberField::new(state).label(label.into()).decimals(0);
    NumberField { inner, key: key.into(), width: 60., disabled: false }
}
impl NumberField {
    pub fn range(mut self, range: RangeInclusive<f64>) -> Self {
        self.inner = self.inner.range(range);
        self
    }
    pub fn step(mut self, step: f64) -> Self {
        self.inner = self.inner.step(step);
        self
    }
    /// How many digits after the point, none at first.
    pub fn decimals(mut self, n: u8) -> Self {
        self.inner = self.inner.decimals(n);
        self
    }
    /// Of the field, without the stepper.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn on_edit<S: 'static>(
        mut self,
        f: impl for<'a> Fn(&'a mut S) -> &'a mut NumberFieldState + 'static,
    ) -> Self {
        self.inner = self.inner.on_edit(f);
        self
    }
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, Option<f64>, &mut Tx) + 'static) -> Self {
        self.inner = self.inner.on_change_tx(f);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let w = self.inner.disabled(self.disabled).wiring();
        let ends = [w.increment_disabled(), w.decrement_disabled()];
        let input = rune::text_input(w.display_edit(), BODY).key("input").select_all_on_focus(true).w_full().color(t.primary);
        let field = text_field::frame(row().w(self.width).h(22.).px(6.).center_y(), Size::Regular, t);
        let field = field.child(w.bind_input(input));
        let arrows = halves(ends, t, |half, up| {
            if up { w.bind_increment(half.key("up")) } else { w.bind_decrement(half.key("down")) }
        });
        let e = row().key(self.key).gap(4.).center_y().child(field).child(arrows);
        if self.disabled { e.layer_opacity(0.4) } else { e }
    }
}
use button::Size;

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};

    fn view(v: &f64, _: &mut Cx<f64>) -> El {
        let steps = stepper("steps", "Guests", *v).range(0. ..=5.).on_change(|s: &mut f64, v, _| *s = v);
        col().padding(20.).items_start().child(steps.build(&Theme::new(false, rgb(0x0a84ff))))
    }
    #[test]
    fn steps_by_key_repeats_while_held_and_stops_at_the_end() {
        let mut rt = Runtime::new(3., view, (200., 200.), Env::new(false, 1.));
        rt.frame(0.);
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.key(KeyEvent { key: Key::Down, mods: Mods::default() });
        rt.frame(1. / 60.);
        assert_eq!(rt.state, 2.);
        let (x, y) = rt.find("up").unwrap();
        rt.pointer_down(x, y);
        rt.frame(1. / 60.);
        assert_eq!(rt.state, 3.);
        for _ in 0..90 {
            rt.frame(1. / 60.);
        }
        rt.pointer_up(x, y);
        assert_eq!(rt.state, 5.);
    }
}
