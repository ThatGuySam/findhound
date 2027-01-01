use super::dialog::{Run, buttons, handler, overlay, stage};
use super::*;
use button::Variant;
use rune::{Tx, col, row, text};
use rune_headless as head;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    /// 320 wide, all centered, with two buttons of the same width.
    Sm,
    #[default]
    Default,
}
struct Action<S> {
    label: String,
    variant: Variant,
    disabled: bool,
    run: Run<S>,
}
pub struct AlertDialog<S> {
    key: String,
    open: bool,
    size: Size,
    title: String,
    description: String,
    media: Option<&'static Icon>,
    media_colors: Option<(Color, Color)>,
    cancel: Option<String>,
    action: Option<Action<S>>,
    back: Option<String>,
    close: Option<Run<S>>,
}
/// A question that has to be answered: a press outside doesn't close it. `key` must be unique
/// in the window.
pub fn alert_dialog<S: 'static>(key: impl Into<String>, open: bool) -> AlertDialog<S> {
    AlertDialog {
        key: key.into(),
        open,
        size: Size::Default,
        title: String::new(),
        description: String::new(),
        media: None,
        media_colors: None,
        cancel: Some("Cancel".into()),
        action: None,
        back: None,
        close: None,
    }
}
impl<S: 'static> AlertDialog<S> {
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    pub fn title(mut self, s: impl Into<String>) -> Self {
        self.title = s.into();
        self
    }
    /// What the action leads to.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = s.into();
        self
    }
    /// A large icon in a square, beside the text or above it.
    pub fn media(mut self, i: &'static Icon) -> Self {
        self.media = Some(i);
        self
    }
    /// The square and the icon in it. Muted and foreground unless set.
    pub fn media_colors(mut self, fill: Color, ink: Color) -> Self {
        self.media_colors = Some((fill, ink));
        self
    }
    /// The button that closes it and does nothing else. It has the keyboard focus first.
    pub fn cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = Some(label.into());
        self
    }
    pub fn no_cancel(mut self) -> Self {
        self.cancel = None;
        self
    }
    /// The main button. It runs `f`, then `on_close`.
    pub fn action(
        mut self, label: impl Into<String>, variant: Variant, f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.action = Some(Action { label: label.into(), variant, disabled: false, run: Rc::new(f) });
        self
    }
    /// Turns the main button off, for while something is missing.
    pub fn action_disabled(mut self, on: bool) -> Self {
        if let Some(a) = &mut self.action {
            a.disabled = on;
        }
        self
    }
    /// The key of the element that gets the keyboard focus when it closes.
    pub fn focus_return(mut self, key: impl Into<String>) -> Self {
        self.back = Some(key.into());
        self
    }
    /// Runs on Escape and after either button. Set `open` to false in it.
    pub fn on_close(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.close = Some(Rc::new(f));
        self
    }
    pub fn build(self, t: &Theme, cx: &Cx<S>, layer: &mut Vec<El>) {
        if !self.open {
            return;
        }
        let w = cx.window_width();
        let wide = w >= 640.;
        let small = self.size == Size::Sm;
        // Centered text, with the icon above it.
        let middle = small || !wide;
        let center = |e: El| if middle { e.align(Align::Center) } else { e };
        let title = text(self.title.clone()).font(text_lg(weight::SEMIBOLD)).color(t.foreground);
        let more = text(self.description.clone()).font(text_sm(weight::REGULAR));
        let mut words = col().gap(6.).child(center(title.wrap()));
        if !self.description.is_empty() {
            words = words.child(center(more.color(t.muted_foreground).wrap()));
        }
        let top = match self.media {
            Some(i) => {
                let (fill, ink) = self.media_colors.unwrap_or((t.muted, t.foreground));
                let media = row().center().w(64.).h(64.).radius(radius::MD).fill(fill);
                let media = media.child(glyph(i, 32., ink));
                if middle {
                    col().gap(6.).child(media.mb(8.).self_center()).child(words)
                } else {
                    row().gap(24.).items_start().child(media).child(words.grow(1.).min_w(0.))
                }
            }
            None => words,
        };
        let mut footer = vec![];
        let close = self.close.clone();
        if let Some(label) = self.cancel {
            let b = button::button(format!("{}-cancel", self.key), label).variant(Variant::Outline);
            let b = match close.clone() {
                Some(f) => b.on_press(move |s: &mut S, tx| f(s, tx)),
                None => b,
            };
            footer.push(b.build(t).autofocus());
        }
        if let Some(a) = self.action {
            let b = button::button(format!("{}-action", self.key), a.label).variant(a.variant);
            let b = b.disabled(a.disabled).on_press(move |s: &mut S, tx| {
                (a.run)(s, tx);
                if let Some(f) = &close {
                    f(s, tx);
                }
            });
            footer.push(b.build(t));
        }
        let footer = if small {
            row().gap(8.).children(footer.into_iter().map(|b| b.grow(1.).flex_basis(0.).min_w(0.)))
        } else {
            buttons(footer, wide)
        };
        let most = if small { 320. } else { 512. };
        let e = col().w((w - 32.).min(most)).padding(24.).gap(16.).color(t.foreground);
        let e = e.radius(radius::LG).fill(t.background).border(1., t.border).border_layout();
        let e = shadow_lg(e).child(head::dialog_focus_shield()).child(top).child(footer);
        let quick = pop_curve(0.15);
        let mut d = head::AlertDialog::new(self.key)
            .open(true)
            .label(self.title)
            .description(self.description)
            .content(e)
            .scrim(overlay(quick, quick))
            .layer_box(stage(0.2));
        if let Some(key) = self.back {
            d = d.focus_return(key);
        }
        if let Some(f) = self.close {
            d = d.on_close_handler(handler(&f));
        }
        d.build(layer);
    }
}

#[cfg(test)]
mod tests {
    use super::super::dialog::tests::*;
    use super::*;
    use rune::Key;

    #[test]
    fn has_to_be_answered() {
        let mut rt = rig(|s, t, cx, layer| {
            alert_dialog("a", s.open)
                .title("Sure?")
                .action("Go", Variant::Default, |s: &mut Page, _| s.ran += 1)
                .on_close(|s, _| s.open = false)
                .build(t, cx, layer);
            opener(t)
        });
        click(&mut rt, "opener");
        wait(&mut rt, 0.4);
        assert_eq!(focused(&rt).as_deref(), Some("a-cancel"));
        click_at(&mut rt, (20., 20.));
        assert!(rt.state.open);
        click(&mut rt, "a-action");
        assert!(!rt.state.open && rt.state.ran == 1);
        wait(&mut rt, 0.4);
        click(&mut rt, "opener");
        wait(&mut rt, 0.4);
        press(&mut rt, Key::Enter);
        assert!(!rt.state.open && rt.state.ran == 1);
    }
}
