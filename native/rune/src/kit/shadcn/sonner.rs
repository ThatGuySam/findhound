use super::*;
use rune::{BoolHandler, Live, LiveRegion, LoopSpec, Phase, Tx, TxHandler, col, el, row, text};
use rune_headless as head;
use rune_headless::toast::{ToastEvent, ToastStack, ToastTimer};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Seconds a toast stays when it doesn't say.
pub const LIFE: f64 = 4.;
/// How many show. Those behind them wait.
const SHOWN: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// No icon.
    #[default]
    Default,
    Success,
    Info,
    Warning,
    Error,
    /// Turns until the toast is replaced with [`Toasts::update`].
    Loading,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    #[default]
    BottomRight,
}
impl Position {
    fn top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopCenter | Self::TopRight)
    }
}
#[derive(Clone)]
pub struct Toast {
    pub(super) kind: Kind,
    pub(super) title: String,
    pub(super) description: String,
    pub(super) action: Option<(String, TxHandler)>,
    pub(super) cancel: Option<(String, TxHandler)>,
    life: Option<f64>,
    pub(super) fixed: bool,
}
/// A short message. Show it with [`Toasts::show`].
pub fn toast(title: impl Into<String>) -> Toast {
    Toast {
        kind: Kind::Default,
        title: title.into(),
        description: String::new(),
        action: None,
        cancel: None,
        life: Some(LIFE),
        fixed: false,
    }
}
impl Toast {
    pub fn kind(mut self, k: Kind) -> Self {
        self.kind = k;
        self
    }
    /// A second, quieter line.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = s.into();
        self
    }
    /// A button. It closes the toast after running `f`.
    pub fn action<S: 'static>(
        mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.action = Some((label.into(), TxHandler::new(f)));
        self
    }
    /// A quieter button before the action. It closes the toast after running `f`.
    pub fn cancel<S: 'static>(
        mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.cancel = Some((label.into(), TxHandler::new(f)));
        self
    }
    /// How long it stays.
    pub fn secs(mut self, s: f64) -> Self {
        self.life = Some(s);
        self
    }
    /// It stays until it is closed.
    pub fn stays(mut self) -> Self {
        self.life = None;
        self
    }
    /// Only the app can close it: no swipe and no close button.
    pub fn fixed(mut self) -> Self {
        self.fixed = true;
        self
    }
    fn life(&self) -> Option<f64> {
        self.life.filter(|_| self.kind != Kind::Loading)
    }
}
#[derive(Clone)]
struct Item {
    toast: Toast,
    pull: Live<[f32; 2]>,
    /// The way it is being swiped out.
    swipe: Option<Side>,
}
/// The toasts of one window, kept in the app's state.
#[derive(Clone, Default)]
pub struct Toasts {
    stack: ToastStack<Item>,
    issued: u64,
}
fn unix(t: SystemTime) -> f64 {
    t.duration_since(UNIX_EPOCH).map_or(0., |d| d.as_secs_f64())
}
impl Toasts {
    /// Shows `toast` in front of the others. The answer names it for [`Self::update`] and
    /// [`Self::dismiss`].
    pub fn show(&mut self, toast: Toast, tx: &mut Tx) -> u64 {
        self.issued += 1;
        let secs = toast.life();
        let options = Item { toast, pull: Live::new([0.; 2]), swipe: None };
        let (key, now) = (self.issued.to_string(), unix(tx.wall_time()));
        let _ = self.stack.step(ToastEvent::Shown { key, options, secs, now });
        tx.animated();
        self.stack.front().map_or(0, |e| e.id)
    }
    /// Replaces a toast where it is, such as a loading one with how it went. Shows a new one if
    /// it is gone.
    pub fn update(&mut self, id: u64, toast: Toast, tx: &mut Tx) -> u64 {
        let paused = self.stack.stack().expanded();
        let now = unix(tx.wall_time());
        let Some(e) = self.stack.entries_mut().iter_mut().find(|e| e.id == id) else {
            return self.show(toast, tx);
        };
        e.timer = match toast.life() {
            None => ToastTimer::Forever,
            Some(left) if paused => ToastTimer::Paused { left },
            Some(s) => ToastTimer::Running { due: now + s },
        };
        e.options.toast = toast;
        tx.animated();
        id
    }
    pub fn dismiss(&mut self, id: u64, tx: &mut Tx) {
        self.step(tx, |now| ToastEvent::Dismissed { id: Some(id), now });
    }
    /// Closes them all.
    pub fn clear(&mut self, tx: &mut Tx) {
        self.step(tx, |now| ToastEvent::Dismissed { id: None, now });
    }
    pub fn len(&self) -> usize {
        self.stack.entries().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn step(&mut self, tx: &mut Tx, event: impl Fn(f64) -> ToastEvent<Item>) {
        let _ = self.stack.step(event(unix(tx.wall_time())));
        tx.animated();
    }
    fn item(&mut self, id: u64) -> Option<&mut Item> {
        self.stack.entries_mut().iter_mut().find(|e| e.id == id).map(|e| &mut e.options)
    }
}
/// What a toast's content is drawn from.
pub(super) struct Show<'a> {
    pub key: String,
    pub toast: &'a Toast,
    pub dismiss: TxHandler,
    pub rich: bool,
    pub close: bool,
}
/// How a stack looks and moves.
pub(super) struct Feel {
    pub width: f32,
    pub inset: f32,
    pub gap: f32,
    /// How much smaller each toast is than the one in front of it.
    pub shrink: f32,
    /// A whole gap of each toast shows behind the next, and all leave the way they came.
    pub even: bool,
    /// How far outside its place a toast starts, in its own heights.
    pub from: f32,
    pub curve: Curve,
    pub radius: f32,
    pub shadow: fn(El) -> El,
    pub colors: fn(&Show, &Theme) -> (Color, Color, Color),
    pub content: fn(Show, &Theme) -> El,
}
const FEEL: Feel = Feel {
    width: 356.,
    inset: 24.,
    gap: 14.,
    shrink: 0.05,
    even: false,
    from: 1.,
    curve: pop_curve(0.4),
    radius: radius::LG,
    shadow: |e| e.box_shadow(shade(4., 12., 0., 0.1)),
    colors,
    content,
};
type Bind<S> = Rc<dyn Fn(&mut S) -> &mut Toasts>;
pub struct Toaster<'a, S> {
    key: String,
    toasts: &'a Toasts,
    bind: Bind<S>,
    feel: Feel,
    at: Position,
    rich: bool,
    close: bool,
    expand: bool,
}
/// Where the toasts show. Build it in every view, empty or not, so that the last one can leave.
/// `bind` finds `toasts` in the app's state.
pub fn toaster<'a, S: 'static>(
    key: impl Into<String>, toasts: &'a Toasts, bind: impl Fn(&mut S) -> &mut Toasts + 'static,
) -> Toaster<'a, S> {
    Toaster::new(key.into(), toasts, Rc::new(bind), FEEL)
}
impl<'a, S: 'static> Toaster<'a, S> {
    pub(super) fn new(key: String, toasts: &'a Toasts, bind: Bind<S>, feel: Feel) -> Self {
        Self { key, toasts, bind, feel, at: Position::BottomRight, rich: false, close: false, expand: false }
    }
    pub fn position(mut self, p: Position) -> Self {
        self.at = p;
        self
    }
    /// Green, blue, amber and red toasts for the kinds that have one.
    pub fn rich_colors(mut self, on: bool) -> Self {
        self.rich = on;
        self
    }
    /// A round close button on the corner of each toast.
    pub fn close_button(mut self, on: bool) -> Self {
        self.close = on;
        self
    }
    /// Never stacks them behind each other.
    pub fn expand(mut self, on: bool) -> Self {
        self.expand = on;
        self
    }
    pub fn build(self, t: &Theme, cx: &Cx<S>, layer: &mut Vec<El>) {
        let (Self { key, toasts, bind, feel, at, .. }, top) = (&self, self.at.top());
        let w = cx.window_width();
        let narrow = w <= 600.;
        let (width, inset) = if narrow { (w - 32., 16.) } else { (feel.width, feel.inset) };
        let edge = Some(inset);
        let (left, right) = match at {
            _ if narrow => (edge, None),
            Position::TopLeft | Position::BottomLeft => (edge, None),
            Position::TopRight | Position::BottomRight => (None, edge),
            _ => (Some((w - width) / 2.), None),
        };
        let (above, below) = if top { (edge, None) } else { (None, edge) };
        let mut region = col().key(key.clone()).w(width).pin(left, above, right, below);
        region = region.role("region").label("Notifications");
        let b = bind.clone();
        region = region.on_hover_change_handler(BoolHandler::new(move |s: &mut S, on, tx: &mut Tx| {
            b(s).step(tx, |now| match on {
                true => ToastEvent::PointerOver { now },
                false => ToastEvent::PointerLeft { now },
            });
        }));

        let all = toasts.stack.entries();
        let open = self.expand || toasts.stack.stack().expanded();
        let named = |id: u64| format!("{key}-{id}");
        // Measured after the first frame. Until then one or two lines are a good guess.
        let height = |i: usize| {
            let guess = if all[i].options.toast.description.is_empty() { 53.5 } else { 73.5 };
            cx.layout_size(&format!("{}-body", named(all[i].id))).map_or(guess, |s| s[1])
        };
        let front = if all.is_empty() { 0. } else { height(all.len() - 1) };
        // 1 away from the window's edge.
        let up = if top { 1. } else { -1. };
        let (mut ahead, mut tall) = (0., 0.);
        let mut boxes = vec![];
        for i in (0..all.len()).rev() {
            let (e, n) = (&all[i], all.len() - 1 - i);
            let own = height(i);
            let seen = open || n == 0;
            let small = n as f32 * feel.shrink;
            let shy = if feel.even { front * small / 2. } else { 0. };
            let lift = if open { ahead } else { n as f32 * feel.gap + shy };
            ahead += own + feel.gap;
            if n < SHOWN {
                // The pointer anywhere in here, gaps too, keeps the stack open.
                tall = lift + if seen { own } else { front };
            }
            let show = Show {
                key: named(e.id),
                toast: &e.options.toast,
                dismiss: {
                    let (b, id) = (bind.clone(), e.id);
                    TxHandler::new(move |s: &mut S, tx: &mut Tx| b(s).dismiss(id, tx))
                },
                rich: self.rich,
                close: self.close && !e.options.toast.fixed,
            };
            let (fill, line, _) = (feel.colors)(&show, t);
            let role = if e.options.toast.kind == Kind::Error { "alert" } else { "status" };
            let mut body = (feel.content)(show, t).key(format!("{}-body", named(e.id))).w_full();
            body = body.opacity(if seen { 1. } else { 0. }).opacity_motion(feel.curve);
            let mut one = col().key(named(e.id)).w_full().h(if seen { own } else { front });
            one = one.pin(Some(0.), top.then_some(lift), Some(0.), (!top).then_some(lift));
            one = (feel.shadow)(one.radius(feel.radius).fill(fill).border(1., line));
            one = one.role(role).live_region(LiveRegion::Polite).label(e.options.toast.title.clone());
            one = one.frame_motion(feel.curve);
            one = one.scale(if open { 1. } else { 1. - small }).scale_motion(feel.curve);
            one = one.opacity(if n < SHOWN { 1. } else { 0. }).opacity_motion(feel.curve);
            one = one.child(if seen { body } else { body.inert().a11y_hidden() });
            if n >= SHOWN {
                one = one.inert();
            }
            one = leaving(one, feel, up, seen, lift, own, e.options.swipe);
            one = one.live_offset(e.options.pull.smooth_with(feel.curve));
            if !e.options.toast.fixed {
                one = swiped(one, self.at, e.id, e.options.pull.clone(), bind.clone());
            }
            boxes.push(one);
        }
        boxes.reverse();
        // The toasts hang on a line at the window's edge, which stays put as the region grows.
        let line = col().h(0.).pin(Some(0.), top.then_some(0.), Some(0.), (!top).then_some(0.));
        let line = line.key(format!("{key}-line")).frame_motion(Curve::Instant).children(boxes);
        region = region.h(tall).frame_motion(Curve::Instant).child(line);
        if let Some(due) = toasts.stack.next_due() {
            cx.wake_at_wall_time(UNIX_EPOCH + Duration::from_secs_f64(due + 0.001));
            if unix(cx.wall_time()) >= due {
                let b = bind.clone();
                let tick = el().key(format!("{key}-due-{due}")).a11y_hidden().pin(Some(0.), Some(0.), None, None);
                region = region.child(tick.on_mount(move |s: &mut S, tx| {
                    b(s).step(tx, |now| ToastEvent::Tick { now });
                }));
            }
        }
        layer.push(region);
    }
}
/// How a toast comes in, and how it leaves from where it is now.
fn leaving(e: El, feel: &Feel, up: f32, seen: bool, lift: f32, own: f32, swipe: Option<Side>) -> El {
    let mut way = Transition::opacity();
    way.insertion.offset_fraction = Vec2::new(0., -up * feel.from);
    if let Some(side) = swipe {
        way.removal.offset_fraction = match side {
            Side::Top => Vec2::new(0., -1.),
            Side::Right => Vec2::new(1., 0.),
            Side::Bottom => Vec2::new(0., 1.),
            Side::Left => Vec2::new(-1., 0.),
        };
        let fast = Curve::tween(0.2, Easing::EASE_OUT);
        return e.transition(way).transition_motion(feel.curve, fast);
    }
    if seen || feel.even {
        way.removal.offset_fraction = Vec2::new(0., -up * feel.from);
        return e.transition(way).transition_motion(feel.curve, feel.curve);
    }
    // From behind the front one it sinks in place.
    way.removal.offset = Vec2::new(0., -up * (lift + own * 0.4));
    e.transition(way)
        .transition_motion(feel.curve, pop_curve(0.5))
        .transition_opacity_motion(feel.curve, pop_curve(0.2))
}
/// Dragging a toast toward its edge of the window closes it.
fn swiped<S: 'static>(e: El, at: Position, id: u64, pull: Live<[f32; 2]>, bind: Bind<S>) -> El {
    let across = match at {
        Position::TopLeft | Position::BottomLeft => Some(Side::Left),
        Position::TopRight | Position::BottomRight => Some(Side::Right),
        _ => None,
    };
    let along = if at.top() { Side::Top } else { Side::Bottom };
    e.claims_drag_axis(true).on_drag(move |s: &mut S, d, tx| {
        let flat = d.dx.abs() > d.dy.abs();
        let (gone, side) = match (flat, across) {
            (true, Some(Side::Left)) => (-d.dx, Side::Left),
            (true, Some(_)) => (d.dx, Side::Right),
            (true, None) => (-d.dx.abs(), along),
            (false, _) => (if at.top() { -d.dy } else { d.dy }, along),
        };
        let toasts = bind(s);
        let Some(item) = toasts.item(id) else { return };
        match d.phase {
            Phase::Down => toasts.step(tx, |now| ToastEvent::Pressed { now }),
            Phase::Move => {
                // Against its way out it only gives a little.
                let give = |v: f32| v / (1.5 + v.abs() / 20.);
                let v = if flat { d.dx } else { d.dy };
                let v = if gone > 0. { v } else { give(v) };
                pull.snap(if flat { [v, 0.] } else { [0., v] });
                let swipe = (gone > 0.).then_some(side);
                if item.swipe == swipe {
                    tx.live_only();
                }
                item.swipe = swipe;
            }
            Phase::Up => {
                let v = d.velocity();
                let speed = if flat { v[0].abs() } else { v[1].abs() };
                let out = !d.cancelled() && gone > 0. && (gone >= 45. || speed > 110.);
                if !out {
                    item.swipe = None;
                    pull.set([0.; 2]);
                }
                toasts.step(tx, |now| ToastEvent::Released { now });
                if out {
                    toasts.dismiss(id, tx);
                }
            }
        }
    })
}
/// Fill, border and text.
fn colors(s: &Show, t: &Theme) -> (Color, Color, Color) {
    let c = |light: [u32; 3], dark: [u32; 3]| {
        let [a, b, c] = if t.dark { dark } else { light };
        (rgb(a), rgb(b), rgb(c))
    };
    match s.toast.kind {
        Kind::Success if s.rich => c([0xecfdf3, 0xbffcd9, 0x008a2e], [0x001f0f, 0x003d1c, 0x59f3a6]),
        Kind::Info if s.rich => c([0xf0f8ff, 0xdde7fd, 0x0973dc], [0x000d1f, 0x19233e, 0x5896f3]),
        Kind::Warning if s.rich => c([0xfffcf0, 0xfbeeb1, 0xdc7609], [0x1d1f00, 0x2e2e00, 0xf3cf58]),
        Kind::Error if s.rich => c([0xfff0f0, 0xffe0e1, 0xe60000], [0x2d0607, 0x4d0408, 0xff9ea1]),
        _ => (t.popover, t.border, t.popover_foreground),
    }
}
/// The icon of a kind, in `ink`.
pub(super) fn icon_of(k: Kind, size: f32, ink: Color) -> Option<El> {
    let i = match k {
        Kind::Default => return None,
        Kind::Success => &lucide::CIRCLE_CHECK,
        Kind::Info => &lucide::INFO,
        Kind::Warning => &lucide::TRIANGLE_ALERT,
        Kind::Error => &lucide::OCTAGON_X,
        Kind::Loading => {
            let e = glyph(&lucide::LOADER_CIRCLE, size, ink);
            return Some(e.looping(LoopSpec::rotation(1.).essential(true)));
        }
    };
    Some(glyph(i, size, ink))
}
/// A handler that runs `first`, then `then`.
pub(super) fn both(first: TxHandler, then: TxHandler) -> TxHandler {
    TxHandler::from_erased(move |mut s, tx| {
        first.call(s.reborrow(), tx);
        then.call(s, tx);
    })
}
/// A control with one thing to do.
pub(super) fn acts(f: TxHandler) -> head::Acts {
    let mut acts = head::Acts::new();
    acts.press_handler(f);
    acts
}
fn content(s: Show, t: &Theme) -> El {
    let (fill, line, ink) = colors(&s, t);
    let rich = ink != t.popover_foreground;
    // The border takes 1 of these.
    let mut e = row().padding(17.).gap(6.).center_y();
    if let Some(i) = icon_of(s.toast.kind, 16., ink) {
        e = e.child(i.ml(-4.).mr(4.));
    }
    let title = text(s.toast.title.clone()).font(font(13., 19.5, weight::MEDIUM)).color(ink);
    let mut words = col().gap(2.).grow(1.).min_w(0.).child(title.wrap());
    if !s.toast.description.is_empty() {
        let quiet = if t.dark { rgb(0xe8e8e8) } else { rgb(0x3f3f3f) };
        let more = text(s.toast.description.clone()).font(font(13., 18.2, weight::REGULAR));
        words = words.child(more.color(if rich { ink } else { quiet }).wrap());
    }
    e = e.child(words);
    let small = |key: &str, label: String, f: TxHandler, fill: Color, ink: Color| {
        let name = text(label.clone()).font(font(12., 18., weight::MEDIUM)).color(ink);
        let b = row().center().h(24.).px(8.).radius(4.).fill(fill).child(name);
        let b = b.focus_ring(2., 0., rgb(0x000000).alpha(0.4));
        let b = head::Button::new(b).label(label).with_acts(acts(both(f, s.dismiss.clone()))).build();
        b.key(format!("{}-{key}", s.key))
    };
    if let Some((label, f)) = s.toast.cancel.clone() {
        let fill = if t.dark { rgb(0xffffff).alpha(0.3) } else { rgb(0x000000).alpha(0.08) };
        e = e.child(small("cancel", label, f, fill, ink));
    }
    if let Some((label, f)) = s.toast.action.clone() {
        e = e.child(small("action", label, f, t.popover_foreground, t.popover));
    }
    if s.close {
        let b = row().center().w(20.).h(20.).radius(radius::FULL).fill(fill).border(1., line);
        let b = b.child(glyph(&lucide::X, 12., ink)).focus_ring(2., 0., rgb(0x000000).alpha(0.4));
        let b = head::Button::new(b).label("Close toast").with_acts(acts(s.dismiss.clone())).build();
        let b = eased(if rich { b } else { b.hover_fill(t.muted) });
        e = e.child(b.key(format!("{}-close", s.key)).pin(Some(-7.), Some(-7.), None, None));
    }
    e
}

#[cfg(test)]
mod tests {
    use super::super::dialog::tests::*;
    use super::*;

    fn page(s: &Page, t: &Theme, cx: &mut Cx<Page>, layer: &mut Vec<El>) -> El {
        toaster("t", &s.toasts, |s: &mut Page| &mut s.toasts).close_button(true).build(t, cx, layer);
        let show = |key: &str, toast: Toast| {
            let press = move |s: &mut Page, tx: &mut Tx| _ = s.toasts.show(toast.clone(), tx);
            button::button(key, key).on_press(press).build(t)
        };
        let undo = toast("Deleted").stays().action("Undo", |s: &mut Page, _| s.ran += 1);
        let finish = |s: &mut Page, tx: &mut Tx| _ = s.toasts.update(1, toast("Done"), tx);
        row()
            .gap(8.)
            .child(show("plain", toast("Saved")))
            .child(show("undo", undo))
            .child(show("load", toast("Loading").kind(Kind::Loading)))
            .child(button::button("finish", "Finish").on_press(finish).build(t))
    }
    /// Moves the clock to `secs`.
    fn clock(rt: &mut Rig, secs: f64) {
        rt.set_wall_time(at(secs));
        wait(rt, 0.1);
    }
    #[test]
    fn leaves_by_itself_unless_pointed_at() {
        let mut rt = rig(page);
        click(&mut rt, "plain");
        clock(&mut rt, 3.);
        assert_eq!(rt.state.toasts.len(), 1);
        let (x, y) = middle(&rt, "t-1");
        rt.pointer_move(x, y);
        wait(&mut rt, 0.1);
        clock(&mut rt, 60.);
        assert_eq!(rt.state.toasts.len(), 1);
        // One second was left.
        rt.pointer_move(10., 10.);
        wait(&mut rt, 0.1);
        clock(&mut rt, 60.5);
        assert_eq!(rt.state.toasts.len(), 1);
        clock(&mut rt, 61.5);
        assert!(rt.state.toasts.is_empty());
        // It fades and slides before it is gone.
        wait(&mut rt, 0.6);
        assert_eq!(rect(&rt, "t-1"), None);
    }
    #[test]
    fn loading_waits_for_its_end() {
        let mut rt = rig(page);
        click(&mut rt, "load");
        clock(&mut rt, 100.);
        assert_eq!(rt.state.toasts.len(), 1);
        click(&mut rt, "finish");
        clock(&mut rt, 103.);
        assert_eq!(rt.state.toasts.len(), 1);
        clock(&mut rt, 105.);
        assert!(rt.state.toasts.is_empty());
    }
    #[test]
    fn buttons_and_swipes_close_it() {
        let mut rt = rig(page);
        click(&mut rt, "undo");
        wait(&mut rt, 0.6);
        click(&mut rt, "t-1-action");
        assert_eq!((rt.state.toasts.len(), rt.state.ran), (0, 1));
        click(&mut rt, "undo");
        wait(&mut rt, 0.6);
        click(&mut rt, "t-2-close");
        assert!(rt.state.toasts.is_empty() && rt.state.ran == 1);
        click(&mut rt, "undo");
        wait(&mut rt, 0.6);
        for (by, left) in [(-90., 1), (30., 1), (60., 0)] {
            let (x, y) = middle(&rt, "t-3");
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            for i in 1..=10 {
                rt.pointer_move(x + by * i as f32 / 10., y);
                wait(&mut rt, 0.02);
            }
            wait(&mut rt, 0.3);
            rt.pointer_up(x + by, y);
            wait(&mut rt, 0.6);
            assert_eq!(rt.state.toasts.len(), left, "{by}");
        }
    }
}
