use super::dialog::overlay;
use super::*;
use rune::{Live, Phase, ScrollSpec, Tx, TxHandler, col, el};
use rune_headless as head;
use std::rc::Rc;

/// What one drawer keeps in the app's state.
#[derive(Clone)]
pub struct DrawerState {
    open: bool,
    /// How far it has been dragged from its place.
    pull: Live<[f32; 2]>,
    veil: Live<f32>,
}
impl Default for DrawerState {
    fn default() -> Self {
        Self { open: false, pull: Live::new([0.; 2]), veil: Live::new(1.) }
    }
}
impl DrawerState {
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn open(&mut self) {
        if !self.open {
            // One that is still leaving keeps its own handles.
            *self = Self { open: true, ..Self::default() };
        }
    }
    pub fn close(&mut self) {
        self.open = false;
    }
}
/// How fast a flick has to be to close it, in points a second.
const FLICK: f32 = 400.;
/// How much of its length it has to be dragged to close.
const FAR: f32 = 0.25;
/// The way out of each side.
fn out(side: Side) -> [f32; 2] {
    match side {
        Side::Top => [0., -1.],
        Side::Right => [1., 0.],
        Side::Bottom => [0., 1.],
        Side::Left => [-1., 0.],
    }
}
/// A drag further into the window moves less and less.
fn damped(d: f32) -> f32 {
    8. * ((d + 1.).ln() - 2.)
}
pub struct Drawer<S> {
    key: String,
    state: DrawerState,
    bind: Rc<dyn Fn(&mut S) -> &mut DrawerState>,
    side: Side,
    title: String,
    description: String,
    children: Vec<El>,
    scroll: bool,
    footer: Vec<El>,
    locked: bool,
    back: Option<String>,
}
/// A panel that slides in from an edge, the bottom one unless set, and can be dragged back out.
/// `bind` finds `state` in the app's state. `key` must be unique in the window.
pub fn drawer<S: 'static>(
    key: impl Into<String>, state: &DrawerState,
    bind: impl Fn(&mut S) -> &mut DrawerState + 'static,
) -> Drawer<S> {
    Drawer {
        key: key.into(),
        state: state.clone(),
        bind: Rc::new(bind),
        side: Side::Bottom,
        title: String::new(),
        description: String::new(),
        children: vec![],
        scroll: false,
        footer: vec![],
        locked: false,
        back: None,
    }
}
impl<S: 'static> Drawer<S> {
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
    /// Between the header and the footer. It reaches the edges, so add 16 at the sides.
    pub fn child(mut self, e: El) -> Self {
        self.children.push(e);
        self
    }
    pub fn children(mut self, e: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(e);
        self
    }
    /// Scrolls the children when they don't fit. The header and the footer stay.
    pub fn scroll(mut self, on: bool) -> Self {
        self.scroll = on;
        self
    }
    /// Buttons at the bottom, under each other and as wide as the drawer.
    pub fn footer(mut self, e: impl IntoIterator<Item = El>) -> Self {
        self.footer.extend(e);
        self
    }
    /// It can only be closed from the app: no Escape, no press outside, no drag.
    pub fn locked(mut self, on: bool) -> Self {
        self.locked = on;
        self
    }
    /// The key of the element that gets the keyboard focus when the drawer closes.
    pub fn focus_return(mut self, key: impl Into<String>) -> Self {
        self.back = Some(key.into());
        self
    }
    pub fn build(self, t: &Theme, cx: &Cx<S>, layer: &mut Vec<El>) {
        if !self.state.open {
            return;
        }
        let (w, h) = cx.window_size();
        let side = self.side;
        let upright = matches!(side, Side::Top | Side::Bottom);
        let round = radius::LG;
        let (line, corners) = match side {
            Side::Top => ([0., 0., 1., 0.], [0., 0., round, round]),
            Side::Right => ([0., 0., 0., 1.], [0.; 4]),
            Side::Bottom => ([1., 0., 0., 0.], [round, round, 0., 0.]),
            Side::Left => ([0., 1., 0., 0.], [0.; 4]),
        };
        let mut e = col().fill(t.background).color(t.foreground).corners(corners);
        e = e.border_sides(line, t.border).border_layout();
        e = if upright { e.max_h(h * 0.8) } else { e.w((w * 0.75).min(384.)) };
        // More of it past the edge, for when it is dragged too far in.
        let more = el().fill(t.background).inert();
        let long = 200.;
        e = e.child(match side {
            Side::Top => more.pin(Some(0.), Some(-long), Some(0.), None).h(long),
            Side::Bottom => more.pin(Some(0.), None, Some(0.), Some(-long)).h(long),
            Side::Left => more.pin(Some(-long), Some(0.), None, Some(0.)).w(long),
            Side::Right => more.pin(None, Some(0.), Some(-long), Some(0.)).w(long),
        });
        e = e.child(head::dialog_focus_shield());
        if side == Side::Bottom {
            let bar = el().w(100.).h(8.).radius(radius::FULL).fill(t.muted);
            e = e.child(bar.mt(16.).self_center());
        }
        if !self.title.is_empty() || !self.description.is_empty() {
            let roomy = w >= 768.;
            let gap = if roomy { 6. } else { 2. };
            e = e.child(sheet::words(&self.title, &self.description, gap, upright && !roomy, t));
        }
        if self.scroll {
            let body = col().key(format!("{}-body", self.key)).min_h(0.).shrink();
            let body = if upright { body } else { body.grow(1.) };
            e = e.child(body.children(self.children).scroll(ScrollSpec { stick_bottom: false }));
        } else {
            e = e.children(self.children);
        }
        if !self.footer.is_empty() {
            e = e.child(col().grow(1.)).child(col().padding(16.).gap(8.).children(self.footer));
        }
        let back = bezier(0.5, 0.32, 0.72, 0., 1.);
        let (pull, veil) = (self.state.pull, self.state.veil);
        let scrim = overlay(back, back).live_opacity(veil.smooth_with(back));
        e = e.live_offset(pull.smooth_with(back));
        let bind = self.bind;
        let close = (!self.locked).then(|| {
            let bind = bind.clone();
            TxHandler::new(move |s: &mut S, _| bind(s).close())
        });
        if !self.locked {
            let way = out(side);
            e = e.claims_drag_axis(!upright).on_drag(move |s: &mut S, d, tx| {
                let gone = d.dx * way[0] + d.dy * way[1];
                let size = if upright { d.h } else { d.w };
                match d.phase {
                    Phase::Down => return,
                    Phase::Move => {
                        let gone = if gone < 0. { -damped(-gone).max(0.) } else { gone };
                        pull.snap([way[0] * gone, way[1] * gone]);
                        veil.snap((1. - gone / size.max(1.)).clamp(0., 1.));
                        tx.live_only();
                        return;
                    }
                    Phase::Up => {}
                }
                let v = d.velocity();
                let speed = v[0] * way[0] + v[1] * way[1];
                if !d.cancelled() && gone > 0. && (speed > FLICK || gone >= size * FAR) {
                    bind(s).close();
                    tx.animated();
                } else {
                    pull.set([0.; 2]);
                    veil.set(1.);
                }
            });
        }
        sheet::slide(self.key, self.title, side, (back, back), e, scrim, self.back, close, layer);
    }
}

#[cfg(test)]
mod tests {
    use super::super::dialog::tests::*;
    use super::*;
    use rune::text;

    fn page(s: &Page, t: &Theme, cx: &mut Cx<Page>, layer: &mut Vec<El>) -> El {
        let e = drawer("d", &s.drawer, |s: &mut Page| &mut s.drawer).title("Goal");
        e.child(col().h(200.)).build(t, cx, layer);
        text("Behind")
    }
    fn drag(rt: &mut Rig, by: f32, steps: usize) {
        let (x, y) = middle(rt, "d-dialog");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        for i in 1..=steps {
            rt.pointer_move(x, y + by * i as f32 / steps as f32);
            wait(rt, 0.02);
        }
        // Long enough to be no flick.
        if steps > 2 {
            wait(rt, 0.3);
        }
        rt.pointer_up(x, y + by);
        wait(rt, 0.02);
    }
    #[test]
    fn a_long_drag_or_a_flick_closes_it() {
        let mut rt = rig(page);
        for (by, steps, open) in [(20., 10, true), (150., 10, false), (40., 2, false), (-150., 10, true)] {
            rt.state.drawer.open();
            rt.invalidate();
            wait(&mut rt, 0.7);
            drag(&mut rt, by, steps);
            assert_eq!(rt.state.drawer.is_open(), open, "{by} in {steps}");
            wait(&mut rt, 0.7);
            assert_eq!(rect(&rt, "d-dialog").is_some(), open, "{by} in {steps}");
        }
    }
}
