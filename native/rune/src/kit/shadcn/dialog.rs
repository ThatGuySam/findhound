use super::*;
use rune::{ScrollSpec, Tx, TxHandler, col, el, row, text};
use rune_headless as head;
use std::rc::Rc;

/// A handler that more than one control can run.
pub(super) type Run<S> = Rc<dyn Fn(&mut S, &mut Tx)>;
pub(super) fn handler<S: 'static>(f: &Run<S>) -> TxHandler {
    let f = f.clone();
    TxHandler::new(move |s: &mut S, tx: &mut Tx| f(s, tx))
}

/// The black half that covers the window behind a dialog.
pub(super) fn overlay(enter: Curve, exit: Curve) -> El {
    let e = el().fill(rgb(0x000000).alpha(0.5));
    e.transition(Transition::opacity()).transition_motion(enter, exit)
}
/// The close button in the top right corner.
pub(super) fn close_x(key: &str, close: TxHandler, t: &Theme) -> El {
    let x = glyph(&lucide::X, 16., t.foreground).group_opacity(0.7, 1.).group_motion(EASE, EASE);
    let e = el().w(16.).h(16.).radius(radius::XS).hover_group().child(x).focus_ring(2., 2., t.ring);
    let e = head::Button::new(e).label("Close").with_acts(sonner::acts(close)).build();
    e.key(format!("{key}-close")).pin(None, Some(16.), Some(16.), None)
}
/// Buttons at the bottom of a dialog: on the right, or under each other in a narrow window with
/// the last one on top.
pub(super) fn buttons(mut all: Vec<El>, wide: bool) -> El {
    if wide {
        return row().gap(8.).justify_end().children(all);
    }
    all.reverse();
    col().gap(8.).children(all)
}
pub struct Dialog<S> {
    key: String,
    open: bool,
    title: String,
    description: String,
    children: Vec<El>,
    scroll: bool,
    footer: Vec<El>,
    close_label: Option<String>,
    x: bool,
    max_width: f32,
    locked: bool,
    back: Option<String>,
    close: Option<Run<S>>,
}
/// A box over the darkened window. `key` must be unique in the window.
pub fn dialog<S: 'static>(key: impl Into<String>, open: bool) -> Dialog<S> {
    Dialog {
        key: key.into(),
        open,
        title: String::new(),
        description: String::new(),
        children: vec![],
        scroll: false,
        footer: vec![],
        close_label: None,
        x: true,
        max_width: 512.,
        locked: false,
        back: None,
        close: None,
    }
}
impl<S: 'static> Dialog<S> {
    pub fn title(mut self, s: impl Into<String>) -> Self {
        self.title = s.into();
        self
    }
    /// Quiet text under the title.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = s.into();
        self
    }
    /// Between the header and the footer.
    pub fn child(mut self, e: El) -> Self {
        self.children.push(e);
        self
    }
    pub fn children(mut self, e: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(e);
        self
    }
    /// Lets the children take half of the window's height and scrolls the rest. The header and
    /// the footer stay.
    pub fn scroll(mut self, on: bool) -> Self {
        self.scroll = on;
        self
    }
    /// The buttons at the bottom, the main one last.
    pub fn footer(mut self, e: impl IntoIterator<Item = El>) -> Self {
        self.footer.extend(e);
        self
    }
    /// Ends the footer with an outline button that closes the dialog.
    pub fn footer_close(mut self, label: impl Into<String>) -> Self {
        self.close_label = Some(label.into());
        self
    }
    /// The close button in the corner. On unless turned off.
    pub fn close_button(mut self, on: bool) -> Self {
        self.x = on;
        self
    }
    pub fn max_width(mut self, w: f32) -> Self {
        self.max_width = w;
        self
    }
    /// Ignores Escape and presses outside, for while something is being saved.
    pub fn locked(mut self, on: bool) -> Self {
        self.locked = on;
        self
    }
    /// The key of the element that gets the keyboard focus when the dialog closes.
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
        let (w, h) = cx.window_size();
        let wide = w >= 640.;
        let mut e = col().w((w - 32.).min(self.max_width)).padding(24.).gap(16.).color(t.foreground);
        e = e.radius(radius::LG).fill(t.background).border(1., t.border).border_layout();
        e = shadow_lg(e).child(head::dialog_focus_shield());
        let center = |e: El| if wide { e } else { e.align(Align::Center) };
        let mut top = col().gap(8.);
        if !self.title.is_empty() {
            let title = text(self.title.clone()).font(font(18., 18., weight::SEMIBOLD));
            top = top.child(center(title.color(t.foreground).wrap()));
        }
        if !self.description.is_empty() {
            let more = text(self.description.clone()).font(text_sm(weight::REGULAR));
            top = top.child(center(more.color(t.muted_foreground).wrap()));
        }
        if !self.title.is_empty() || !self.description.is_empty() {
            e = e.child(top);
        }
        if self.scroll {
            let body = col().key(format!("{}-body", self.key)).mx(-24.).px(24.).max_h(h / 2.);
            e = e.child(body.children(self.children).scroll(ScrollSpec { stick_bottom: false }));
        } else {
            e = e.children(self.children);
        }
        let mut footer = self.footer;
        if let (Some(label), Some(f)) = (self.close_label, &self.close) {
            let f = f.clone();
            let b = button::button(format!("{}-done", self.key), label);
            footer.push(b.variant(button::Variant::Outline).on_press(move |s: &mut S, tx| f(s, tx)).build(t));
        }
        if !footer.is_empty() {
            e = e.child(buttons(footer, wide));
        }
        if let (true, Some(f)) = (self.x, &self.close) {
            e = e.child(close_x(&self.key, handler(f), t));
        }
        let quick = pop_curve(0.15);
        let mut d = head::Dialog::new(self.key)
            .open(true)
            .label(self.title)
            .description(self.description)
            .content(e)
            .scrim(overlay(quick, quick))
            .layer_box(stage(0.2))
            .close_disabled(self.locked);
        if let Some(key) = self.back {
            d = d.focus_return(key);
        }
        if let Some(f) = self.close {
            d = d.on_close_handler(handler(&f));
        }
        d.build(layer);
    }
}
/// Holds a dialog in the middle of the window, and grows and fades it from 95%.
pub(super) fn stage(secs: f32) -> El {
    let e = col().center().transition(Transition::scale_anchor(0.95, Vec2::new(0.5, 0.5)));
    e.transition_motion(pop_curve(secs), pop_curve(secs))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use rune::{Env, Key, KeyEvent, Mods, Runtime};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    /// State for the tests of everything that opens.
    #[derive(Default)]
    pub struct Page {
        build: Option<Build>,
        pub open: bool,
        pub ran: usize,
        pub drawer: drawer::DrawerState,
        pub hover: hover_card::HoverState,
        pub tips: tooltip::Tips,
        pub toasts: sonner::Toasts,
    }
    pub type Rig = Runtime<Page>;
    pub type Build = fn(&Page, &Theme, &mut Cx<Page>, &mut Vec<El>) -> El;
    /// A window with what `f` builds 100 from the top left.
    pub fn rig(f: Build) -> Rig {
        fn view(s: &Page, cx: &mut Cx<Page>) -> El {
            let mut layer = vec![];
            let e = s.build.unwrap()(s, &Theme::new(false), cx, &mut layer);
            head::root(col().w_full().h_full().items_start().pt(100.).pl(100.).child(e), layer)
        }
        let page = Page { build: Some(f), ..Page::default() };
        let mut rt = Runtime::new(page, view, (800., 600.), Env::new(false, 1.));
        rt.set_wall_time(at(0.));
        rt.frame(0.02);
        rt
    }
    pub fn at(secs: f64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs_f64(1e9 + secs)
    }
    /// Lets `secs` pass.
    pub fn wait(rt: &mut Rig, secs: f32) {
        for _ in 0..(secs / 0.02).ceil() as usize {
            rt.frame(0.02);
        }
    }
    pub fn press(rt: &mut Rig, k: Key) {
        rt.key(KeyEvent { key: k, mods: Mods::default() });
        wait(rt, 0.02);
    }
    pub fn rect(rt: &Rig, key: &str) -> Option<[f32; 4]> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect)
    }
    pub fn middle(rt: &Rig, key: &str) -> (f32, f32) {
        let [x, y, w, h] = rect(rt, key).unwrap_or_else(|| panic!("{key} is not there"));
        (x + w / 2., y + h / 2.)
    }
    pub fn click_at(rt: &mut Rig, (x, y): (f32, f32)) {
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        wait(rt, 0.02);
    }
    pub fn click(rt: &mut Rig, key: &str) {
        let at = middle(rt, key);
        click_at(rt, at);
    }
    pub fn focused(rt: &Rig) -> Option<String> {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
    }
    pub fn opener(t: &Theme) -> El {
        button::button("opener", "Open").on_press(|s: &mut Page, _| s.open = !s.open).build(t)
    }

    fn page(s: &Page, t: &Theme, cx: &mut Cx<Page>, layer: &mut Vec<El>) -> El {
        dialog("d", s.open)
            .title("Title")
            .footer([button::button("ok", "OK").on_press(|s: &mut Page, _| s.ran += 1).build(t)])
            .focus_return("opener")
            .on_close(|s: &mut Page, _| s.open = false)
            .build(t, cx, layer);
        opener(t)
    }
    #[test]
    fn closes_every_way_and_gives_the_focus_back() {
        let mut rt = rig(page);
        for way in 0..3 {
            click(&mut rt, "opener");
            wait(&mut rt, 0.4);
            assert!(rt.state.open, "{way}");
            // What is behind can't be reached.
            click(&mut rt, "ok");
            assert_eq!(rt.state.ran, way + 1);
            match way {
                0 => press(&mut rt, Key::Escape),
                1 => click_at(&mut rt, (20., 20.)),
                _ => click(&mut rt, "d-close"),
            }
            assert!(!rt.state.open, "{way}");
            wait(&mut rt, 0.4);
            assert_eq!(rect(&rt, "d-dialog"), None, "{way}");
            assert_eq!(focused(&rt).as_deref(), Some("opener"), "{way}");
        }
    }
    #[test]
    fn keeps_tab_inside() {
        let mut rt = rig(page);
        click(&mut rt, "opener");
        wait(&mut rt, 0.4);
        for _ in 0..4 {
            press(&mut rt, Key::Tab);
            assert!(matches!(focused(&rt).as_deref(), Some("ok" | "d-close")), "{:?}", focused(&rt));
        }
    }
}
