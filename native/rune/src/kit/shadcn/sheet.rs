use super::dialog::{Run, close_x, handler, overlay};
use super::*;
use rune::{Edge, Tx, TxHandler, col, text};
use rune_headless as head;
use std::rc::Rc;

/// Pins `panel` to one edge of the window over `scrim`. It slides in by its own size and out
/// the same way.
pub(super) fn slide(
    key: String, name: String, side: Side, (enter, exit): (Curve, Curve), panel: El, scrim: El,
    back: Option<String>, close: Option<TxHandler>, layer: &mut Vec<El>,
) {
    let scrim = scrim.key(head::scrim_key(&key)).absolute(0., 0.).w_full().h_full().a11y_hidden();
    layer.push(scrim);
    let (edge, [l, t, r, b]) = match side {
        Side::Top => (Edge::Top, [true, true, true, false]),
        Side::Right => (Edge::Trailing, [false, true, true, true]),
        Side::Bottom => (Edge::Bottom, [true, false, true, true]),
        Side::Left => (Edge::Leading, [true, true, false, true]),
    };
    let at = |on: bool| on.then_some(0.);
    let mut d = head::Dialog::new(key).label(name).content(panel);
    if let Some(key) = back {
        d = d.focus_return(key);
    }
    let e = d.build_panel().pin(at(l), at(t), at(r), at(b));
    let e = match close {
        Some(f) => e.modal_handler(true, f),
        None => e.modal_trap(),
    };
    // It stays solid until it is out of the window.
    let out = Transition::move_edge(edge).fade_last(0.01);
    layer.push(e.transition(out).transition_motion(enter, exit));
}
/// The title and the line under it, at the top of a sheet.
pub(super) fn words(title: &str, description: &str, gap: f32, middle: bool, t: &Theme) -> El {
    let center = |e: El| if middle { e.align(Align::Center) } else { e };
    let mut e = col().padding(16.).gap(gap);
    if !title.is_empty() {
        let title = text(title).font(text_base(weight::SEMIBOLD)).color(t.foreground);
        e = e.child(center(title.wrap()));
    }
    if !description.is_empty() {
        let more = text(description).font(text_sm(weight::REGULAR)).color(t.muted_foreground);
        e = e.child(center(more.wrap()));
    }
    e
}
pub struct Sheet<S> {
    key: String,
    open: bool,
    side: Side,
    title: String,
    description: String,
    children: Vec<El>,
    footer: Vec<El>,
    x: bool,
    back: Option<String>,
    close: Option<Run<S>>,
}
/// A panel along one edge of the window, the right one unless set. `key` must be unique in the
/// window.
pub fn sheet<S: 'static>(key: impl Into<String>, open: bool) -> Sheet<S> {
    Sheet {
        key: key.into(),
        open,
        side: Side::Right,
        title: String::new(),
        description: String::new(),
        children: vec![],
        footer: vec![],
        x: true,
        back: None,
        close: None,
    }
}
impl<S: 'static> Sheet<S> {
    pub fn side(mut self, s: Side) -> Self {
        self.side = s;
        self
    }
    pub fn title(mut self, s: impl Into<String>) -> Self {
        self.title = s.into();
        self
    }
    /// Quiet text under the title.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = s.into();
        self
    }
    /// Under the header. It reaches the edges, so add 16 at the sides.
    pub fn child(mut self, e: El) -> Self {
        self.children.push(e);
        self
    }
    pub fn children(mut self, e: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(e);
        self
    }
    /// Buttons at the bottom, under each other and as wide as the sheet.
    pub fn footer(mut self, e: impl IntoIterator<Item = El>) -> Self {
        self.footer.extend(e);
        self
    }
    /// The close button in the corner. On unless turned off.
    pub fn close_button(mut self, on: bool) -> Self {
        self.x = on;
        self
    }
    /// The key of the element that gets the keyboard focus when the sheet closes.
    pub fn focus_return(mut self, key: impl Into<String>) -> Self {
        self.back = Some(key.into());
        self
    }
    /// Runs on Escape, a press outside and the close button. Set `open` to false in it.
    pub fn on_close(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.close = Some(Rc::new(f));
        self
    }
    pub fn build(self, t: &Theme, cx: &Cx<S>, layer: &mut Vec<El>) {
        if !self.open {
            return;
        }
        let mut e = col().gap(16.).fill(t.background).color(t.foreground);
        let line = match self.side {
            Side::Top => [0., 0., 1., 0.],
            Side::Right => [0., 0., 0., 1.],
            Side::Bottom => [1., 0., 0., 0.],
            Side::Left => [0., 1., 0., 0.],
        };
        if matches!(self.side, Side::Left | Side::Right) {
            e = e.w((cx.window_width() * 0.75).min(384.));
        }
        e = shadow_lg(e.border_sides(line, t.border).border_layout());
        e = e.child(head::dialog_focus_shield());
        if !self.title.is_empty() || !self.description.is_empty() {
            e = e.child(words(&self.title, &self.description, 6., false, t));
        }
        e = e.children(self.children);
        if !self.footer.is_empty() {
            e = e.child(col().grow(1.)).child(col().padding(16.).gap(8.).mt(-16.).children(self.footer));
        }
        let close = self.close.as_ref().map(handler);
        if let (true, Some(f)) = (self.x, close.clone()) {
            e = e.child(close_x(&self.key, f, t));
        }
        let quick = pop_curve(0.15);
        let motion = (bezier(0.5, 0.4, 0., 0.2, 1.), bezier(0.3, 0.4, 0., 0.2, 1.));
        slide(self.key, self.title, self.side, motion, e, overlay(quick, quick), self.back, close, layer);
    }
}

#[cfg(test)]
mod tests {
    use super::super::dialog::tests::*;
    use super::*;

    #[test]
    fn sits_on_its_edge() {
        let mut rt = rig(|s, t, cx, layer| {
            for (k, side) in [("t", Side::Top), ("r", Side::Right), ("b", Side::Bottom), ("l", Side::Left)] {
                let e = sheet(k, s.open).side(side).title("Title");
                e.on_close(|s: &mut Page, _| s.open = false).build(t, cx, layer);
            }
            opener(t)
        });
        click(&mut rt, "opener");
        wait(&mut rt, 0.6);
        let at = |k| rect(&rt, k).unwrap();
        assert_eq!(at("r-dialog"), [416., 0., 384., 600.]);
        assert_eq!(at("l-dialog"), [0., 0., 384., 600.]);
        let (top, bottom) = (at("t-dialog"), at("b-dialog"));
        assert_eq!((top[0], top[1], top[2]), (0., 0., 800.));
        assert_eq!((bottom[1] + bottom[3], bottom[2]), (600., 800.));
    }
}
