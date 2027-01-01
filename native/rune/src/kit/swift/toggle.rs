use super::*;
use button::{BODY, Size, bezel, focus_ring, prompt, tinted};
use rune::{Spring, Tx, el, row, text};
use rune_headless as head;

/// The thumb and the color of a switch, without bounce.
const SLIDE: Spring = Spring::new(0.22, 0.);

/// What a checkbox shows. Mixed is for one that stands for several others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Check {
    #[default]
    Off,
    On,
    Mixed,
}
impl From<bool> for Check {
    fn from(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }
}
enum Kind {
    Switch(bool),
    Checkbox(Check),
}
pub struct Toggle {
    key: String,
    label: String,
    kind: Kind,
    size: Size,
    hide_label: bool,
    disabled: bool,
    acts: head::Acts,
}
/// A switch. `label` is what screen readers say; the row it sits in shows the words.
pub fn switch(key: impl Into<String>, label: impl Into<String>, on: bool) -> Toggle {
    Toggle::new(key.into(), label.into(), Kind::Switch(on), true)
}
/// A checkbox with its label on the right.
pub fn checkbox(key: impl Into<String>, label: impl Into<String>, on: impl Into<Check>) -> Toggle {
    Toggle::new(key.into(), label.into(), Kind::Checkbox(on.into()), false)
}
impl Toggle {
    fn new(key: String, label: String, kind: Kind, hide_label: bool) -> Self {
        let acts = head::Acts::new();
        Self { key, label, kind, size: Size::Regular, hide_label, disabled: false, acts }
    }
    /// Settings forms use Mini switches.
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    pub fn hide_label(mut self, on: bool) -> Self {
        self.hide_label = on;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// Change your own state here.
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let face = match self.kind {
            Kind::Switch(on) => switch_face(on, self.size, t),
            Kind::Checkbox(c) => check_face(c, self.size, t),
        };
        let mut e = prompt(row().center_y().gap(6.).press_group().child(face.key("face")));
        if !self.hide_label {
            let style = if self.size == Size::Large { BODY } else { self.size.font() };
            e = e.child(text(self.label.clone()).font(style).color(t.primary).a11y_hidden());
        }
        // The ring belongs to the control, not to its label.
        e = e.no_focus_ring();
        if self.disabled {
            e = e.layer_opacity(0.4);
        }
        let e = match self.kind {
            Kind::Switch(on) => {
                let b = head::Switch::new(on, e).label(self.label).disabled(self.disabled);
                b.with_acts(self.acts).build()
            }
            Kind::Checkbox(c) => {
                let b = head::Checkbox::new(c == Check::On, e).indeterminate(c == Check::Mixed);
                b.label(self.label).disabled(self.disabled).with_acts(self.acts).build()
            }
        };
        e.key(self.key)
    }
}
fn switch_face(on: bool, size: Size, t: &Theme) -> El {
    let (w, h) = match size {
        Size::Mini => (26., 15.),
        Size::Small => (32., 18.),
        Size::Regular | Size::Large => (38., 22.),
    };
    let off = if t.dark { Color::WHITE.alpha(0.16) } else { Color::BLACK.alpha(0.11) };
    let d = h - 2.;
    let thumb = el()
        .key("thumb")
        .size(d, d)
        .absolute(if on { w - d - 1. } else { 1. }, 1.)
        .radius(d / 2.)
        .fill(rgb(if t.dark && !on { 0xd6d6d6 } else { 0xffffff }))
        .box_shadow(shade(0., 0., 0.5, 0.04))
        .box_shadow(shade(1., 2.5, 0., 0.25));
    let inner = Shadow { inset: true, ..shade(0.5, 1.5, 0., 0.1) };
    let track = el()
        .size(w, h)
        .radius(h / 2.)
        .fill(if on { t.accent } else { off })
        .box_shadow(inner)
        .press_brightness(0.9)
        .group_press()
        .motion(SLIDE)
        .child(thumb);
    focus_ring(track, t)
}
/// The check and the dash, with the round ends of the system's.
static CHECK: Icon = Icon {
    name: "swift-check",
    view: 14.,
    body: r#"<path d="M3.7 7.4 6.1 10 10.4 4" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
static DASH: Icon = Icon {
    name: "swift-dash",
    view: 14.,
    body: r#"<path d="M4 7h6" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" fill="none"/>"#,
};
fn check_face(c: Check, size: Size, t: &Theme) -> El {
    let (d, r) = match size {
        Size::Mini => (10., 2.5),
        Size::Small => (12., 3.),
        Size::Regular | Size::Large => (14., 3.5),
    };
    let e = soft(row().center().size(d, d), r).group_press();
    let e = match c {
        Check::Off => bezel(e, t),
        _ => tinted(e, t.accent),
    };
    let e = match c {
        Check::Off => e,
        Check::On => e.child(glyph(&CHECK, d, Color::WHITE)),
        Check::Mixed => e.child(glyph(&DASH, d, Color::WHITE)),
    };
    focus_ring(e, t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};

    fn view(on: &[bool; 3], _: &mut Cx<[bool; 3]>) -> El {
        let t = &Theme::new(false, rgb(0x0a84ff));
        let flip = |i: usize| move |s: &mut [bool; 3], _: &mut Tx| s[i] ^= true;
        col()
            .padding(20.)
            .gap(8.)
            .items_start()
            .child(switch("switch", "Sync", on[0]).on_toggle(flip(0)).build(t))
            .child(checkbox("check", "Files", on[1]).on_toggle(flip(1)).build(t))
            .child(checkbox("no", "Mail", on[2]).disabled(true).on_toggle(flip(2)).build(t))
    }
    #[test]
    fn click_and_space_toggle_unless_disabled() {
        let mut rt = Runtime::new([false; 3], view, (300., 200.), Env::new(false, 1.));
        rt.frame(0.);
        for key in ["switch", "check", "no"] {
            let (x, y) = rt.find(key).unwrap();
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(1. / 60.);
        }
        assert_eq!(rt.state, [true, true, false]);
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.key(KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() });
        rt.frame(1. / 60.);
        assert_eq!(rt.state, [false, true, false]);
    }
}
