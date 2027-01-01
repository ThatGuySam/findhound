use super::input::{SETTLE, well};
use super::*;
use rune::{Beat, LoopSpec, Sequence, Spring, TextEdit, Tx, el, row, text, text_input};
use rune_headless as head;
use std::rc::Rc;

/// Which characters a code takes. Others are left out, also from what is pasted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pattern {
    #[default]
    Digits,
    Letters,
    LettersAndDigits,
}
impl Pattern {
    fn takes(self, c: char) -> bool {
        match self {
            Self::Digits => c.is_ascii_digit(),
            Self::Letters => c.is_ascii_alphabetic(),
            Self::LettersAndDigits => c.is_ascii_alphanumeric(),
        }
    }
}
/// `caret-blink 1.25s ease-out infinite`.
const BLINK: &[Beat] = &[
    Beat::new(0.).easing(Easing::EASE_OUT),
    Beat::new(0.25).opacity(0.).easing(Easing::EASE_OUT),
    Beat::new(0.625).opacity(0.).easing(Easing::EASE_OUT),
    Beat::new(0.875).easing(Easing::EASE_OUT),
    Beat::new(1.25).easing(Easing::EASE_OUT),
];

pub struct InputOtp {
    key: String,
    len: usize,
    value: Vec<char>,
    picked: (usize, usize),
    focused: bool,
    raw: El,
    groups: Vec<usize>,
    pattern: Pattern,
    label: String,
    disabled: bool,
    invalid: bool,
    edits: head::EditActs,
}
/// A code of `len` characters, one in each box. `key` also takes focus.
pub fn input_otp(key: impl Into<String>, edit: &TextEdit, len: usize) -> InputOtp {
    InputOtp {
        key: key.into(),
        len,
        value: edit.text.chars().collect(),
        picked: edit.range(),
        focused: edit.focused,
        raw: text_input(edit, text_sm(weight::REGULAR)),
        groups: vec![len],
        pattern: Pattern::Digits,
        label: "Code".into(),
        disabled: false,
        invalid: false,
        edits: head::EditActs::new(),
    }
}
impl InputOtp {
    /// Boxes per group, with a dash between groups: `&[3, 3]`.
    pub fn groups(mut self, all: &[usize]) -> Self {
        self.groups = all.to_vec();
        self
    }
    /// Set it before [`InputOtp::on_edit`].
    pub fn pattern(mut self, p: Pattern) -> Self {
        self.pattern = p;
        self
    }
    /// What screen readers say.
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = s.into();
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
    /// Where the code lives in the app's state.
    pub fn on_edit<S: 'static>(
        self,
        f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    ) -> Self {
        self.on_edit_done(f, |_: &mut S, _, _| {})
    }
    /// As [`InputOtp::on_edit`], and `done` gets the code whenever it is complete.
    pub fn on_edit_done<S: 'static>(
        mut self,
        f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
        done: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> Self {
        let (f, done) = (Rc::new(f), Rc::new(done));
        let (len, pattern, key) = (self.len, self.pattern, self.key.clone());
        let e = &mut self.edits;
        let g = f.clone();
        e.edit(move |s: &mut S| g(s));
        let (g, d) = (f.clone(), done.clone());
        e.change(move |s: &mut S, tx| {
            let edit = g(s);
            tidy(edit, len, pattern);
            pick(edit, len);
            if edit.text.len() == len {
                let code = edit.text.clone();
                d(s, &code, tx);
            }
        });
        let g = f.clone();
        e.paste(move |s: &mut S, what, tx| {
            let edit = g(s);
            let new: String = what.text().chars().filter(|c| pattern.takes(*c)).collect();
            let (a, b) = edit.range();
            let mut all = edit.text.clone();
            all.replace_range(a..b, &new);
            all.truncate(len);
            let end = (a + new.len()).min(all.len());
            edit.replace_text(all);
            (edit.anchor, edit.focus) = (end, end);
            pick(edit, len);
            if edit.text.len() == len {
                let code = edit.text.clone();
                done(s, &code, tx);
            }
            true
        });
        let g = f.clone();
        e.selection(move |s: &mut S, _| pick(g(s), len));
        let g = f.clone();
        e.key(move |s: &mut S, ev, _| {
            let edit = g(s);
            let (at, n) = (edit.range().0, edit.text.len());
            let to = match ev.key {
                _ if ev.mods != rune::Mods::default() => return false,
                rune::Key::Left => at.saturating_sub(1),
                rune::Key::Right => (at + 1).min(n),
                _ => return false,
            };
            (edit.anchor, edit.focus) = (to, to);
            pick(edit, len);
            true
        });
        e.input_press(move |s: &mut S, _, tx| {
            let edit = f(s);
            (edit.anchor, edit.focus) = (edit.text.len(), edit.text.len());
            pick(edit, len);
            tx.focus(key.clone(), false);
            true
        });
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let clear = t.foreground.alpha(0.);
        let live = self.focused && !self.disabled;
        let mut line = row().center_y().gap(8.).a11y_hidden();
        let mut i = 0;
        for (g, n) in self.groups.iter().enumerate() {
            if g > 0 {
                line = line.child(glyph(&lucide::MINUS, 24., t.foreground));
            }
            let mut group = shadow_xs(row().radius(radius::MD));
            for j in 0..*n {
                let (a, b) = self.picked;
                let on = live && (if a == b { i == a } else { (a..b).contains(&i) });
                group = group.child(self.slot(i, j == 0, j + 1 == *n, on, t));
                i += 1;
            }
            line = line.child(group);
        }
        // The real field lies on top without showing its text, so typing, pasting, input methods
        // and screen readers all work as in any other.
        let raw = self.raw.color(clear).caret(clear, clear);
        let raw = raw.pin(Some(0.), Some(8.), Some(0.), None).h(20.);
        let field = head::TextField::wrap(raw)
            .single_line()
            .key(self.key.clone())
            .label(self.label)
            .disabled(self.disabled)
            .invalid(self.invalid)
            .with_edits(self.edits)
            .build();
        let e = row().role("textbox").self_start().child(line).child(field.hit_slop_xy(0., 8.));
        let e = e.key(format!("{}-box", self.key));
        if self.disabled { e.opacity(0.5) } else { e }
    }
    fn slot(&self, i: usize, first: bool, last: bool, on: bool, t: &Theme) -> El {
        let (l, r) = (if first { radius::MD } else { 0. }, if last { radius::MD } else { 0. });
        let (edge, ring) = match (self.invalid, on) {
            (true, _) => (t.destructive, t.destructive.alpha(if t.dark { 0.4 } else { 0.2 })),
            (_, true) => (t.ring, t.ring.alpha(0.5)),
            _ => (t.input, t.ring.alpha(0.5)),
        };
        let sides = [1., 1., 1., if first { 1. } else { 0. }];
        let e = row().key(format!("slot{i}")).size(36., 36.).center().fill(well(t));
        let e = e.corners([l, r, r, l]).border_sides(sides, edge).motion(SETTLE);
        let e = e.outline(3., 0., if on { ring } else { ring.alpha(0.) }).paint_order(on as i16);
        match self.value.get(i) {
            Some(c) => {
                let c = text(c.to_string()).font(text_sm(weight::REGULAR)).color(t.foreground);
                e.child(c.transition(Transition::none()))
            }
            None if on => {
                let bar = el().key("caret").size(1., 16.).fill(t.foreground).motion(Spring::NONE);
                let blink = LoopSpec::sequence(Sequence::new(BLINK).repeating());
                e.child(bar.transition(Transition::none()).looping(blink))
            }
            None => e,
        }
    }
}
/// Drops what the pattern does not take. A character typed past the end replaces the last.
fn tidy(edit: &mut TextEdit, len: usize, pattern: Pattern) {
    let at = edit.text[..edit.focus].chars().filter(|c| pattern.takes(*c)).count();
    let mut all: String = edit.text.chars().filter(|c| pattern.takes(*c)).collect();
    if all.len() > len {
        let last = all.pop();
        all.truncate(len - 1);
        all.extend(last);
    }
    if all != edit.text {
        let at = at.min(all.len());
        edit.replace_text(all);
        (edit.anchor, edit.focus) = (at, at);
    }
}
/// A caret on a filled box selects it, so that typing replaces what is there.
fn pick(edit: &mut TextEdit, len: usize) {
    if edit.anchor == edit.focus {
        let at = edit.focus.min(len.saturating_sub(1));
        if at < edit.text.len() {
            (edit.anchor, edit.focus) = (at, at + 1);
        }
    }
}
