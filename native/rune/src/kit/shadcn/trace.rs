use super::marker::{shimmer, spin};
use super::*;
use rune::{Tx, col, row, text};
use rune_headless as head;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Done,
    /// The title shimmers.
    Running,
    Error,
    Pending,
}
/// One step of work: an icon, a title and a quiet detail.
pub struct Line {
    title: String,
    detail: Option<String>,
    icon: Option<&'static Icon>,
    spinner: bool,
    status: Status,
    press: Option<(String, head::Acts)>,
}
pub fn trace_line(title: impl Into<String>) -> Line {
    let status = Status::Done;
    Line { title: title.into(), detail: None, icon: None, spinner: false, status, press: None }
}
/// Steps under each other.
pub fn trace(lines: impl IntoIterator<Item = El>) -> El {
    col().w_full().min_w(0.).gap(8.).items_start().children(lines)
}
impl Line {
    /// How long it took, or how many.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.detail = Some(s.into());
        self
    }
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// A turning circle in place of the icon.
    pub fn spinner(mut self, on: bool) -> Self {
        self.spinner = on;
        self
    }
    pub fn status(mut self, s: Status) -> Self {
        self.status = s;
        self
    }
    pub fn on_press<S: 'static>(mut self, key: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = head::Acts::new();
        acts.press_tx(f);
        self.press = Some((key.into(), acts));
        self
    }
    fn row(&self, live: bool, t: &Theme) -> El {
        let style = text_sm(weight::REGULAR);
        let bad = self.status == Status::Error;
        let ink = if bad { t.destructive } else { t.muted_foreground };
        let over = if bad { t.destructive } else { t.foreground };
        let paint = |e: El| if live { e.group_color(over).group_motion(EASE, EASE) } else { e };
        let mut e = row().min_w(0.).max_w_full().shrink().center_y().gap(8.);
        if self.spinner {
            e = e.child(paint(spin(16., ink)));
        } else if let Some(i) = self.icon {
            e = e.child(paint(glyph(i, 16., ink)));
        }
        e = e.child(if self.status == Status::Running {
            shimmer(self.title.clone(), style, ink, t)
        } else {
            paint(text(self.title.clone()).font(style).color(ink).truncate().shrink())
        });
        if let Some(d) = &self.detail {
            let quiet = t.muted_foreground.alpha(0.7);
            e = e.child(text(d.clone()).font(style.features("'tnum' 1")).color(quiet));
        }
        if self.status == Status::Pending { e.opacity(0.6) } else { e }
    }
    pub fn build(mut self, t: &Theme) -> El {
        let Some((key, acts)) = self.press.take() else { return self.row(false, t) };
        let e = focus_ring(row().max_w_full().radius(radius::MD).hover_group().child(self.row(true, t)), t);
        head::Button::new(e).label(self.title).with_acts(acts).build().key(key)
    }
    /// A line that opens `inside` below it. `f` gets the new state.
    pub fn collapsible<S: 'static>(
        self, key: impl Into<String>, open: bool, inside: El, f: impl Fn(&mut S, bool, &mut Tx) + 'static,
        t: &Theme,
    ) -> El {
        let key = key.into();
        let ink = if self.status == Status::Error { t.destructive } else { t.muted_foreground };
        let turn = if open { std::f32::consts::FRAC_PI_2 } else { 0. };
        let arrow = glyph(&lucide::CHEVRON_RIGHT, 16., ink).group_color(t.foreground)
            .group_motion(EASE, EASE).rotate(turn).rotate_motion(EASE).mirror_in_rtl();
        let line = row().max_w_full().gap(4.).center_y().radius(radius::MD).hover_group()
            .child(self.row(true, t)).child(arrow);
        let inner = row().w_full().min_w(0.).pt(8.).pb(4.).pl(7.).child(
            col().grow(1.).min_w(0.).pl(17.).pr(4.).border_sides([0., 0., 0., 1.], t.border).child(inside),
        );
        let (trigger, _) = head::Disclosure::new(key.clone(), open)
            .trigger(focus_ring(line, t))
            .label(self.title.clone())
            .on_toggle_tx(move |s: &mut S, tx| f(s, !open, tx))
            .build_parts();
        let body = col().w_full().animated_height_auto(open, EASE_200);
        let body = if open { body } else { body.a11y_hidden().inert() };
        col().key(key).w_full().min_w(0.).items_start().child(trigger).child(body.child(inner))
    }
}
/// Tailwind's default curve over 200 ms.
const EASE_200: Curve = bezier(0.2, 0.4, 0., 0.2, 1.);
