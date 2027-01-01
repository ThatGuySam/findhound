use super::*;
use rune::{Spring, Tx, col, el, row, text};
use rune_headless as head;

struct Choice {
    id: String,
    label: String,
    description: Option<String>,
    disabled: bool,
}
pub struct RadioGroup {
    key: String,
    value: Option<String>,
    label: Option<String>,
    choices: Vec<Choice>,
    across: bool,
    cards: bool,
    disabled: bool,
    invalid: bool,
    on_change: Option<head::ItemHandler>,
}
/// A list to pick one from. `value` is the id that is picked. Arrow keys pick too.
pub fn radio_group(key: impl Into<String>, value: Option<&str>) -> RadioGroup {
    RadioGroup {
        key: key.into(),
        value: value.map(Into::into),
        label: None,
        choices: vec![],
        across: false,
        cards: false,
        disabled: false,
        invalid: false,
        on_change: None,
    }
}
impl RadioGroup {
    pub fn option(mut self, id: impl Into<String>, label: impl Into<String>) -> Self {
        let (id, label) = (id.into(), label.into());
        self.choices.push(Choice { id, label, description: None, disabled: false });
        self
    }
    /// Help below the label of the option added last.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        if let Some(c) = self.choices.last_mut() {
            c.description = Some(s.into());
        }
        self
    }
    /// Disables the option added last.
    pub fn option_disabled(mut self, on: bool) -> Self {
        if let Some(c) = self.choices.last_mut() {
            c.disabled = on;
        }
        self
    }
    /// What screen readers say for the group.
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
    /// Side by side.
    pub fn horizontal(mut self, on: bool) -> Self {
        self.across = on;
        self
    }
    /// A bordered card around each option, with the circle on the right.
    pub fn cards(mut self, on: bool) -> Self {
        self.cards = on;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }
    /// Gets the id of the option.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_change = Some(std::rc::Rc::new(move |s, _, id, tx| {
            if let Some(s) = s.cast::<S>() {
                f(s, id, tx);
            }
        }));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let (t, cards) = (*t, self.cards);
        let has_details = self.choices.iter().any(|c| c.description.is_some());
        let row_of = move |c: &Choice, on: bool, off: bool, invalid: bool| {
            let dot = circle(&t, on, off, invalid);
            let title = text(c.label.clone()).color(t.foreground);
            let Some(help) = &c.description else {
                // `Label` beside the circle: 14 high text, so the two share a middle.
                let title = title.font(font(14., 14., weight::MEDIUM));
                let title = if off { title.opacity(0.5) } else { title };
                let r = row().gap(12.).center_y();
                return if cards { r.child(title.grow(1.)).child(dot) } else { r.child(dot).child(title) };
            };
            let title = title.font(font(14., 19.25, weight::MEDIUM));
            let title = if off { title.opacity(0.5) } else { title };
            let help = text(help.clone()).font(font(14., 21., weight::REGULAR));
            let body = col().grow(1.).shrink().gap(6.).child(title);
            let body = body.child(help.color(t.muted_foreground).wrap());
            let r = row().gap(12.).items_start();
            let dot = dot.mt(1.);
            if cards { r.child(body).child(dot) } else { r.child(dot).child(body) }
        };
        let picked = self.value.as_deref();
        let mut g = head::RadioGroup::new(self.key.clone())
            .selected_id(picked)
            .disabled(self.disabled)
            .press_on_return(false)
            .container(if self.across {
                row().gap(if cards { 12. } else { 24. })
            } else {
                col().w_full().gap(12.)
            });
        if let Some(l) = self.label {
            g = g.label(l);
        }
        for c in &self.choices {
            let (on, off) = (picked == Some(&c.id), self.disabled || c.disabled);
            let mut v = row_of(c, on, off, self.invalid).key(format!("{}-{}", self.key, c.id));
            if cards {
                v = super::field::card(v, on, &t);
                v = if self.across { v.grow(1.).shrink() } else { v.w_full() };
            } else if !self.across {
                v = if has_details { v.w_full() } else { v.self_start() };
            }
            let mut item = head::RadioItem::new(c.id.clone(), c.label.clone()).visual(v);
            if let Some(d) = &c.description {
                item = item.description(d.clone());
            }
            g = g.item(item.disabled(c.disabled));
        }
        if let Some(f) = self.on_change {
            g = g.on_select_handler(f);
        }
        g.build()
    }
}
fn circle(t: &Theme, on: bool, off: bool, invalid: bool) -> El {
    let e = row().size(16., 16.).center().radius(radius::FULL).fill(super::input::well(t));
    let e = e.border(1., t.input).motion(Spring::NONE);
    let mut e = focus_ring(shadow_xs(e), t);
    if invalid {
        e = invalid_ring(e, t);
    }
    if on {
        let dot = el().size(8., 8.).radius(4.).fill(t.primary);
        e = e.child(dot.transition(Transition::none()));
    }
    let e = if off { e.opacity(0.5) } else { e };
    e.a11y_hidden()
}
