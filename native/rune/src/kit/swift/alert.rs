use super::{popover::solid, *};
use rune::{Key, Transition, TxHandler, col, text};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Plain,
    /// Filled with the accent color. Return presses it.
    Default,
    /// Escape presses it.
    Cancel,
    /// Red text.
    Destructive,
}
type Act<S> = Rc<dyn Fn(&mut S, &mut Tx)>;
pub struct Alert<S> {
    key: String,
    open: bool,
    title: String,
    message: Option<String>,
    icon: Option<El>,
    buttons: Vec<(String, Kind, Act<S>)>,
    close: Option<Act<S>>,
}
/// A macOS alert in the middle of the window. A press outside does not close it.
pub fn alert<S: 'static>(key: impl Into<String>, open: bool, title: impl Into<String>) -> Alert<S> {
    Alert {
        key: key.into(),
        open,
        title: title.into(),
        message: None,
        icon: None,
        buttons: vec![],
        close: None,
    }
}
impl<S: 'static> Alert<S> {
    pub fn message(mut self, s: impl Into<String>) -> Self {
        self.message = Some(s.into());
        self
    }
    /// Above the title, 64 by 64. macOS puts the app's icon there.
    pub fn icon(mut self, e: El) -> Self {
        self.icon = Some(e);
        self
    }
    /// Add the main one first. `press` runs after `on_close`.
    pub fn button(
        mut self,
        label: impl Into<String>,
        kind: Kind,
        press: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.buttons.push((label.into(), kind, Rc::new(press)));
        self
    }
    /// Every button and Escape call this.
    pub fn on_close(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.close = Some(Rc::new(f));
        self
    }
    pub fn build(self, t: &Theme, layer: &mut Vec<El>) {
        if !self.open {
            return;
        }
        let close = self.close.unwrap_or_else(|| Rc::new(|_, _| {}));
        let acts: Vec<(String, Kind, Act<S>)> = self
            .buttons
            .into_iter()
            .map(|(label, kind, act)| {
                let close = close.clone();
                let both: Act<S> = Rc::new(move |s, tx| {
                    close(s, tx);
                    act(s, tx);
                });
                (label, kind, both)
            })
            .collect();
        let find = |k| acts.iter().find(|b| b.1 == k).map(|b| b.2.clone());
        let (enter, escape) = (find(Kind::Default), find(Kind::Cancel).unwrap_or(close));

        // Two fit beside each other, the main one at the right. More go below each other.
        let beside = acts.len() == 2;
        let mut buttons: Vec<El> = acts
            .into_iter()
            .enumerate()
            .map(|(i, (label, kind, act))| {
                push(format!("{}-button-{i}", self.key), &label, kind, t, move |s, tx| act(s, tx))
                    .h(28.)
                    .w_full()
                    .shrink()
            })
            .collect();
        let line = if beside {
            buttons.reverse();
            row()
        } else {
            col()
        };
        let named = format!("{}-title", self.key);
        let mut e = solid(col().w(260.).padding(16.).items_center(), t, 12.);
        if let Some(i) = self.icon {
            e = e.child(row().w(64.).h(64.).center().mb(12.).child(i));
        }
        let middle = |s: String, font| text(s).font(font).color(t.primary).wrap().align(rune::Align::Center);
        e = e.child(middle(self.title, font(13., 16., 700.)).key(named.clone()));
        if let Some(m) = self.message {
            let about = format!("{}-message", self.key);
            e = e.child(middle(m, font(11., 14., 400.)).key(about).mt(8.));
        }
        e = e
            .child(line.w_full().gap(8.).mt(16.).children(buttons))
            .focusable(true)
            .autofocus()
            .no_focus_ring()
            .chain_on_key_preview(move |s: &mut S, e, tx| match &enter {
                Some(act) if e.key == Key::Enter => {
                    act(s, tx);
                    true
                }
                _ => false,
            });
        head::AlertDialog::new(self.key)
            .open(true)
            .labelled_by(named)
            .content(popping(e))
            .scrim(dim())
            .on_close_handler(TxHandler::new(move |s: &mut S, tx| escape(s, tx)))
            .build(layer);
    }
}
/// What alerts and sheets put over the window.
pub(super) fn dim() -> El {
    rune::el().fill(Color::BLACK.alpha(0.14)).transition_motion(FADE, FADE)
}
/// How alerts and sheets come and go.
pub(super) fn popping(e: El) -> El {
    let grow = Transition::scale_anchor(0.94, rune::Vec2::new(0.5, 0.5));
    e.transition(Transition::asymmetric(grow, Transition::opacity()))
        .transition_motion(bezier(0.2, 0.23, 1., 0.32, 1.), bezier(0.14, 0.4, 0., 1., 1.))
}
/// The button of an alert. It is 22 high elsewhere.
pub fn push<S: 'static>(
    key: impl Into<String>,
    label: &str,
    kind: Kind,
    t: &Theme,
    press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let main = kind == Kind::Default;
    let (rest, down) = match (main, t.dark) {
        (true, _) => (t.accent, t.accent.mix(Color::BLACK, 0.15)),
        (_, true) => (Color::WHITE.alpha(0.16), Color::WHITE.alpha(0.26)),
        (_, false) => (Color::BLACK.alpha(0.08), Color::BLACK.alpha(0.15)),
    };
    let ink = match kind {
        Kind::Default => Color::WHITE,
        Kind::Destructive => t.red,
        _ => t.primary,
    };
    let weight = if main { 500. } else { 400. };
    let e = soft(row().h(22.).px(12.).center(), 6.)
        .fill(rest)
        .press_fill(down)
        .press_motion(Curve::Instant, Curve::Instant)
        .child(text(label).font(font(13., 16., weight)).color(ink));
    head::Button::new(e).label(label).on_press(press).build().key(key.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, KeyEvent, Mods, Runtime};

    #[derive(Default)]
    struct App {
        closed: bool,
        did: Vec<&'static str>,
    }
    fn view(s: &App, _: &mut Cx<App>) -> El {
        let mut layer = vec![];
        alert("a", !s.closed, "Save?")
            .button("Save", Kind::Default, |s: &mut App, _: &mut Tx| s.did.push("save"))
            .button("Cancel", Kind::Cancel, |s: &mut App, _: &mut Tx| s.did.push("cancel"))
            .on_close(|s: &mut App, _: &mut Tx| s.closed = true)
            .build(&Theme::new(false, Color::BLACK), &mut layer);
        col().size(400., 300.).children(layer)
    }
    #[test]
    fn return_and_escape_press_their_buttons() {
        for (key, did) in [(Key::Enter, "save"), (Key::Escape, "cancel")] {
            let mut rt = Runtime::new(App::default(), view, (400., 300.), Env::new(true, 1.));
            rt.frame(0.);
            rt.frame(0.1);
            rt.pointer_down(5., 5.);
            rt.pointer_up(5., 5.);
            rt.frame(0.1);
            assert!(!rt.state.closed);
            rt.key(KeyEvent { key, mods: Mods::default() });
            rt.frame(0.1);
            assert_eq!(rt.state.did, [did]);
            assert!(rt.state.closed);
        }
    }
}
