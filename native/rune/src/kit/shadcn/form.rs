use super::field::{Field, field};
use super::*;
use rune::{LiveRegion, Tx, col, text};
use rune_headless as head;

type Rule<V> = Box<dyn Fn(&V) -> Option<String>>;

/// The checks of a form and what they found. Keep it in the app's state beside the values `V`.
/// Errors first show when the form is submitted. From then on they follow each change.
pub struct Form<V> {
    rules: Vec<(&'static str, Rule<V>)>,
    errors: Vec<(&'static str, String)>,
    submitted: bool,
}
impl<V> Default for Form<V> {
    fn default() -> Self {
        Self { rules: vec![], errors: vec![], submitted: false }
    }
}
impl<V> Form<V> {
    pub fn new() -> Self {
        Self::default()
    }
    /// Checks one field. `name` is also the key of its control. The first rule that returns a
    /// message counts.
    pub fn rule<M: Into<String>>(
        mut self,
        name: &'static str,
        f: impl Fn(&V) -> Option<M> + 'static,
    ) -> Self {
        self.rules.push((name, Box::new(move |v| f(v).map(Into::into))));
        self
    }
    fn check(&mut self, v: &V) {
        self.errors.clear();
        for (name, rule) in &self.rules {
            if self.errors.iter().all(|e| e.0 != *name) {
                self.errors.extend(rule(v).map(|e| (*name, e)));
            }
        }
    }
    /// Checks everything. True if the form may go out, else the first wrong field gets focus.
    pub fn submit(&mut self, v: &V, tx: &mut Tx) -> bool {
        self.submitted = true;
        self.check(v);
        if let Some(e) = self.errors.first() {
            tx.focus(e.0, true);
        }
        self.errors.is_empty()
    }
    /// Call it after a value changed.
    pub fn changed(&mut self, v: &V) {
        if self.submitted {
            self.check(v);
        }
    }
    /// An error from elsewhere, such as a name that the server says is taken.
    pub fn set_error(&mut self, name: &'static str, message: impl Into<String>) {
        self.errors.retain(|e| e.0 != name);
        self.errors.push((name, message.into()));
    }
    pub fn error(&self, name: &str) -> Option<&str> {
        self.errors.iter().find(|e| e.0 == name).map(|e| e.1.as_str())
    }
    /// Forgets all errors, and waits for the next submit to look again.
    pub fn reset(&mut self) {
        self.errors.clear();
        self.submitted = false;
    }
    /// A [`field`] that shows this form's error for `name`. Its label puts the focus on the
    /// control with that key.
    pub fn field(&self, name: &'static str, label: impl Into<String>) -> Field {
        field(format!("{name}-field"), label).error(self.error(name)).focuses(name)
    }
    /// The older form item: label, control, help and error, 8 apart.
    pub fn item(&self, name: &'static str, label: &str, help: &str, control: El, t: &Theme) -> El {
        let wrong = self.error(name);
        let ink = if wrong.is_some() { t.destructive } else { t.foreground };
        let title = text(label.to_owned()).font(font(14., 14., weight::MEDIUM)).color(ink);
        let title = title.self_start().a11y_hidden();
        let focus = rune::TxHandler::any(move |tx: &mut Tx| tx.focus(name, false));
        let title = title.on_press(focus).preserve_focus_on_press(true);
        let small = |s: &str, c| text(s.to_owned()).font(text_sm(weight::REGULAR)).color(c).wrap();
        let mut control = control.append_control_description(help);
        if let Some(e) = wrong {
            control = head::FieldGroup::attach_error(control, e);
        }
        let mut e = col().key(format!("{name}-item")).w_full().gap(8.).child(title).child(control);
        if !help.is_empty() {
            e = e.child(small(help, t.muted_foreground));
        }
        if let Some(s) = wrong {
            let line = small(s, t.destructive).key("error").transition(Transition::none());
            e = e.child(line.live_region(LiveRegion::Assertive));
        }
        e
    }
}

/// The controls of a form, driven with real presses and keys.
#[cfg(test)]
mod tests {
    use super::super::{checkbox::*, input::*, input_otp::*, radio_group::*, slider::*, switch::*};
    use super::*;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, TextEdit, TxHandler};

    struct App {
        on: bool,
        checked: bool,
        pick: String,
        one: Vec<f32>,
        two: Vec<f32>,
        code: TextEdit,
        done: Vec<String>,
        name: TextEdit,
        form: Form<String>,
        sent: bool,
    }
    fn view(s: &App, _: &mut Cx<App>) -> El {
        let t = &Theme::new(false);
        let flip = TxHandler::new(|s: &mut App, _: &mut Tx| s.on = !s.on);
        let toggle = field("switch-field", "Notify").horizontal().on_press(flip.clone());
        let slide = |key: &str, v: &[f32]| slider(key, v).label("Level");
        col().w(300.).gap(20.).children([
            toggle.control(switch("switch", s.on).on_toggle(flip).build(t)).build(t),
            switch("off", s.on).disabled(true).on_toggle(|s: &mut App| s.on = !s.on).build(t),
            checkbox("check", s.checked).label("Agree").on_toggle(|s: &mut App| s.checked = !s.checked).build(t),
            radio_group("radio", Some(&s.pick))
                .option("a", "A")
                .option("b", "B")
                .option_disabled(true)
                .option("c", "C")
                .on_change(|s: &mut App, id, _| s.pick = id.into())
                .build(t),
            slide("one", &s.one).step(10.).on_change(|s: &mut App, v, _| s.one = v.into()).build(t),
            slide("two", &s.two).on_change(|s: &mut App, v, _| s.two = v.into()).build(t),
            input_otp("code", &s.code, 4)
                .on_edit_done(|s: &mut App| &mut s.code, |s, v, _| s.done.push(v.into()))
                .build(t),
            s.form
                .field("name", "Name")
                .control(
                    input("name", &s.name)
                        .label("Name")
                        .on_edit(|s: &mut App| &mut s.name)
                        .on_change(|s: &mut App, _| s.form.changed(&s.name.text.to_string()))
                        .build(t),
                )
                .build(t),
            text("Send").key("send").on_press(|s: &mut App, tx: &mut Tx| {
                s.sent = s.form.submit(&s.name.text.to_string(), tx);
            }),
        ])
    }
    fn start() -> Runtime<App> {
        let app = App {
            on: false,
            checked: false,
            pick: "a".into(),
            one: vec![50.],
            two: vec![20., 60.],
            code: TextEdit::new(""),
            done: vec![],
            name: TextEdit::new(""),
            form: Form::new().rule("name", |v: &String| v.is_empty().then_some("Enter a name.")),
            sent: false,
        };
        let mut rt = Runtime::new(app, view, (400., 900.), Env::new(true, 1.));
        rt.frame(0.05);
        rt
    }
    fn press(rt: &mut Runtime<App>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.05);
        rt.pointer_up(x, y);
        rt.frame(0.3);
    }
    fn key(rt: &mut Runtime<App>, key: Key) {
        rt.key(KeyEvent { key, mods: Mods::default() });
        rt.frame(0.05);
    }
    fn write(rt: &mut Runtime<App>, s: &str) {
        s.chars().for_each(|c| key(rt, Key::Text(c.into())));
    }
    fn focus(rt: &Runtime<App>) -> Option<String> {
        rt.elements().iter().find(|e| e.focused).and_then(|e| e.key.as_deref().map(Into::into))
    }

    #[test]
    fn toggles_take_presses_and_space() {
        let mut rt = start();
        press(&mut rt, "switch");
        assert!(rt.state.on);
        key(&mut rt, Key::Text(" ".into()));
        assert!(!rt.state.on);
        press(&mut rt, "off");
        assert!(!rt.state.on);
        press(&mut rt, "check");
        assert!(rt.state.checked);
        key(&mut rt, Key::Text(" ".into()));
        assert!(!rt.state.checked);
    }
    #[test]
    fn a_field_label_flips_its_switch() {
        let mut rt = start();
        let at = rt.elements().iter().find(|e| e.key.as_deref() == Some("switch-field")).unwrap().rect;
        let (x, y) = (at[0] + 10., at[1] + 9.);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.05);
        assert!(rt.state.on);
    }
    #[test]
    fn arrows_pick_radios_and_skip_disabled_ones() {
        let mut rt = start();
        press(&mut rt, "radio-b");
        assert_eq!(rt.state.pick, "a");
        press(&mut rt, "radio-a");
        key(&mut rt, Key::Down);
        assert_eq!(rt.state.pick, "c");
        key(&mut rt, Key::Down);
        assert_eq!(rt.state.pick, "a");
    }
    #[test]
    fn slider_takes_keys_and_drags() {
        let mut rt = start();
        press(&mut rt, "one-thumb0");
        assert_eq!(rt.state.one, [50.]);
        key(&mut rt, Key::Right);
        assert_eq!(rt.state.one, [60.]);
        key(&mut rt, Key::Home);
        assert_eq!(rt.state.one, [0.]);
        key(&mut rt, Key::Left);
        assert_eq!(rt.state.one, [0.]);
        key(&mut rt, Key::End);
        assert_eq!(rt.state.one, [100.]);
        // A press on the rail moves the thumb there.
        let (x, y) = rt.find("one").unwrap();
        rt.pointer_down(x, y);
        rt.frame(0.05);
        rt.pointer_up(x, y);
        assert_eq!(rt.state.one, [50.]);
    }
    #[test]
    fn a_dragged_thumb_passes_the_other() {
        let mut rt = start();
        let (x, y) = rt.find("two-thumb0").unwrap();
        rt.pointer_down(x, y);
        rt.frame(0.05);
        for i in 1..=12 {
            rt.pointer_move(x + 19.2 * i as f32, y);
            rt.frame(0.05);
        }
        rt.pointer_up(x + 230.4, y);
        rt.frame(0.05);
        // The rail is 384 long between its ends, so each step is 5.
        assert_eq!(rt.state.two, [60., 80.]);
        assert_eq!(focus(&rt).as_deref(), Some("two-thumb1"));
    }
    #[test]
    fn a_code_takes_digits_only_and_replaces() {
        let mut rt = start();
        press(&mut rt, "code-box");
        assert_eq!(focus(&rt).as_deref(), Some("code"));
        write(&mut rt, "1a23");
        assert_eq!(rt.state.code.text.as_str(), "123");
        assert!(rt.state.done.is_empty());
        write(&mut rt, "4");
        assert_eq!(rt.state.done, ["1234"]);
        // The last box stays picked, and the next digit replaces it.
        write(&mut rt, "5");
        assert_eq!(rt.state.code.text.as_str(), "1235");
        key(&mut rt, Key::Left);
        write(&mut rt, "9");
        assert_eq!(rt.state.code.text.as_str(), "1295");
        key(&mut rt, Key::Backspace);
        assert_eq!(rt.state.code.text.as_str(), "129");
    }
    #[test]
    fn a_form_shows_errors_from_the_first_submit_on() {
        let mut rt = start();
        press(&mut rt, "name");
        write(&mut rt, "x");
        key(&mut rt, Key::Backspace);
        assert_eq!(rt.state.form.error("name"), None);
        press(&mut rt, "send");
        assert!(!rt.state.sent);
        assert_eq!(rt.state.form.error("name"), Some("Enter a name."));
        assert_eq!(focus(&rt).as_deref(), Some("name"));
        write(&mut rt, "M");
        assert_eq!(rt.state.form.error("name"), None);
        press(&mut rt, "send");
        assert!(rt.state.sent);
    }
}
