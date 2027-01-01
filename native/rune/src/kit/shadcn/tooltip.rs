use super::*;
use rune::{BoolHandler, HelpLook, TextWrap, Tx, TxHandler, el, row, text};
use rune_headless as head;
use std::{f32::consts::FRAC_PI_4, rc::Rc, time::Duration};

/// Seconds the pointer rests on a control before its tooltip shows.
pub const DELAY: f32 = 0.25;
/// Moving on to another control within this time shows its tooltip at once.
pub const SKIP: f32 = 0.3;

/// Gives every `.help("…")` in the window this look: `cx.help_look(help_look(t))`.
pub fn help_look(t: &Theme) -> HelpLook {
    let (cap, cap_ink) = keycap(t);
    HelpLook::system(t.dark)
        .fill(t.foreground)
        .ink(t.background)
        .ring(0., t.foreground)
        .shadows([])
        .radius(radius::MD)
        .padding(12., 6.)
        .font(text_xs(weight::REGULAR))
        .max_width(None)
        .gap(5.)
        .margin(0.)
        .delay(DELAY as f64)
        .skip_delay(SKIP as f64)
        .on_focus(true)
        .fade(0.15, 0.15, 0.95)
        .side(Side::Top)
        .arrow(5.)
        .keycaps(cap, cap_ink, text_xs(weight::MEDIUM), true)
        .keycap_shape(20., 4., radius::SM, 4., 8.)
}
/// Fill and text of a key inside a tooltip.
fn keycap(t: &Theme) -> (Color, Color) {
    (t.background.alpha(if t.dark { 0.1 } else { 0.2 }), t.background)
}
/// A key inside a tooltip, as in "Save ⌘S".
pub fn key(label: impl Into<String>, t: &Theme) -> El {
    let (fill, ink) = keycap(t);
    let label = text(label.into()).font(text_xs(weight::MEDIUM)).color(ink);
    row().center().h(20.).min_w(20.).px(4.).radius(radius::SM).fill(fill).child(label)
}

/// Which tooltip shows. One for all the tooltips of a window, so that the next one shows at
/// once after the first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tips {
    open: Option<String>,
    /// Was let in without the wait, or has waited.
    waiting: Option<String>,
    closed: Option<f64>,
}
impl Tips {
    pub fn is_open(&self, key: &str) -> bool {
        self.open.as_deref() == Some(key)
    }
    fn show(&mut self, key: &str) {
        self.open = Some(key.into());
        self.waiting = None;
    }
    fn hide(&mut self, key: &str, now: f64) {
        self.waiting = None;
        if self.is_open(key) {
            self.open = None;
            self.closed = Some(now);
        }
    }
    /// The pointer is on `key`. False while it still has to wait.
    fn over(&mut self, key: &str, now: f64) -> bool {
        let recent = self.closed.is_some_and(|at| now - at < SKIP as f64);
        if recent || self.open.is_some() || self.waiting.as_deref() == Some(key) {
            self.show(key);
            return true;
        }
        self.waiting = Some(key.into());
        false
    }
}
pub struct Tooltip {
    key: String,
    open: bool,
    side: Side,
    align: Align,
    gap: f32,
    trigger: Option<El>,
    children: Vec<El>,
    name: String,
    hover: BoolHandler,
    focus: BoolHandler,
    escape: TxHandler,
}
/// A tooltip that holds more than a line of text, or sits on a chosen side. For plain text use
/// `.help("…")` with [`help_look`]. `bind` finds `tips` in the app's state. `key` must be unique
/// in the window.
pub fn tooltip<S: 'static>(
    key: impl Into<String>, tips: &Tips, bind: impl Fn(&mut S) -> &mut Tips + 'static,
) -> Tooltip {
    let key = key.into();
    let bind = Rc::new(bind);
    let (k1, b1) = (key.clone(), bind.clone());
    let hover = BoolHandler::new(move |s: &mut S, on, tx: &mut Tx| {
        let now = tx.t();
        if !on {
            b1(s).hide(&k1, now);
        } else if !b1(s).over(&k1, now) {
            tx.defer_hover_enter(Duration::from_secs_f32(DELAY));
        }
        tx.animated();
    });
    let (k2, b2) = (key.clone(), bind.clone());
    let focus = BoolHandler::new(move |s: &mut S, on, tx: &mut Tx| match on {
        // A press focuses too, and hides the tooltip.
        true if tx.is_hovered(&head::trigger_key(&k2)) => {}
        true => b2(s).show(&k2),
        false => b2(s).hide(&k2, tx.t()),
    });
    let k3 = key.clone();
    Tooltip {
        open: tips.is_open(&key),
        key,
        side: Side::Top,
        align: Align::Center,
        gap: 0.,
        trigger: None,
        children: vec![],
        name: String::new(),
        hover,
        focus,
        escape: TxHandler::new(move |s: &mut S, tx| bind(s).hide(&k3, tx.t())),
    }
}
impl Tooltip {
    pub fn trigger(mut self, e: El) -> Self {
        self.trigger = Some(e);
        self
    }
    /// The side it prefers. It takes the other one when there is no room.
    pub fn side(mut self, s: Side) -> Self {
        self.side = s;
        self
    }
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    /// Distance from the tip of the arrow's box to the trigger.
    pub fn gap(mut self, g: f32) -> Self {
        self.gap = g;
        self
    }
    /// Text, which wraps into lines of similar length. Screen readers say it too.
    pub fn text(mut self, s: impl Into<String>) -> Self {
        self.name = s.into();
        self
    }
    /// After the text, such as a [`key`].
    pub fn child(mut self, e: El) -> Self {
        self.children.push(e);
        self
    }
    /// Returns the trigger.
    pub fn build<S>(self, t: &Theme, cx: &Cx<S>, layer: &mut Vec<El>) -> El {
        let (tip_key, trigger_key) = (head::tooltip_key(&self.key), head::trigger_key(&self.key));
        let (side, align) = placed(cx, &tip_key, self.side, self.align);
        let mut tip = row().px(12.).py(6.).gap(8.).center_y().max_w(cx.window_width() - 16.);
        tip = tip.radius(radius::MD).fill(t.foreground).inert();
        if self.open {
            // The arrow points at the middle of the trigger, wherever the tooltip ends up.
            let wide = matches!(side, Side::Top | Side::Bottom);
            let middle = match (cx.window_layout(&trigger_key), cx.window_layout(&tip_key)) {
                (Some(a), Some(b)) if wide => Some((a[0] + a[2] / 2. - b[0], b[2])),
                (Some(a), Some(b)) => Some((a[1] + a[3] / 2. - b[1], b[3])),
                _ => None,
            };
            if let Some((at, len)) = middle {
                // 10 square with its middle 2 inside the edge.
                let at = at.clamp(8., (len - 8.).max(8.)) - 5.;
                let arrow = el().w(10.).h(10.).radius(radius::XS).fill(t.foreground).rotate(FRAC_PI_4);
                tip = tip.child(match side {
                    Side::Top => arrow.pin(Some(at), None, None, Some(-3.)),
                    Side::Bottom => arrow.pin(Some(at), Some(-3.), None, None),
                    Side::Left => arrow.pin(None, Some(at), Some(-3.), None),
                    Side::Right => arrow.pin(Some(-3.), Some(at), None, None),
                });
            }
        }
        if !self.name.is_empty() {
            let line = text(self.name.clone()).font(text_xs(weight::REGULAR)).color(t.background);
            tip = tip.child(line.wrap().text_wrap(TextWrap::Balance).shrink());
        }
        tip = tip.children(self.children);
        let mut e = head::Tooltip::new(self.key)
            .open(self.open)
            .content(popped_at(tip, side, align, 0.15))
            .placement(head::Placement::from_parts(self.side, self.align))
            .gap(self.gap + 10.)
            .label(self.name)
            .on_trigger_hover_handler(self.hover)
            .on_trigger_focus_handler(self.focus);
        if let Some(trigger) = self.trigger {
            e = e.trigger(trigger);
        }
        // `Tips` decides how long to wait. Only an element with a delay can wait again.
        let e = e.build(layer).hover_delays(Duration::from_millis(1), Duration::ZERO);
        if self.open { e.chain_on_escape_handler(self.escape) } else { e }
    }
}

#[cfg(test)]
mod tests {
    use super::super::dialog::tests::*;
    use super::*;
    use rune::Key;

    fn two(s: &Page, t: &Theme, cx: &mut Cx<Page>, layer: &mut Vec<El>) -> El {
        let mut line = row().gap(40.);
        for k in ["a", "b"] {
            let b = button::button(format!("{k}-button"), k).build(t);
            let e = tooltip(k, &s.tips, |s: &mut Page| &mut s.tips).trigger(b).text("Tip");
            line = line.child(e.build(t, cx, layer));
        }
        line
    }
    #[test]
    fn waits_once_and_then_moves_along() {
        let mut rt = rig(two);
        let (a, b) = (middle(&rt, "a-button"), middle(&rt, "b-button"));
        rt.pointer_move(a.0, a.1);
        wait(&mut rt, 0.2);
        assert!(!rt.state.tips.is_open("a"));
        wait(&mut rt, 0.12);
        assert!(rt.state.tips.is_open("a"));
        // Off both for a moment, then on to the next.
        rt.pointer_move(a.0, 400.);
        wait(&mut rt, 0.1);
        assert!(!rt.state.tips.is_open("a"));
        rt.pointer_move(b.0, b.1);
        wait(&mut rt, 0.06);
        assert!(rt.state.tips.is_open("b"));
        rt.pointer_move(b.0, 400.);
        wait(&mut rt, 0.5);
        rt.pointer_move(a.0, a.1);
        wait(&mut rt, 0.1);
        assert!(!rt.state.tips.is_open("a"));
    }
    #[test]
    fn follows_the_keyboard() {
        let mut rt = rig(two);
        press(&mut rt, Key::Tab);
        assert!(rt.state.tips.is_open("a"));
        press(&mut rt, Key::Tab);
        assert!(rt.state.tips.is_open("b") && !rt.state.tips.is_open("a"));
        press(&mut rt, Key::Escape);
        assert!(!rt.state.tips.is_open("b"));
    }
}
