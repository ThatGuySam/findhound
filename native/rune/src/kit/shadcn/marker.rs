use super::*;
use rune::{LoopSpec, Span, Tx, el, rich, row, text};

/// A band of light that crosses the text every 2 seconds, for work in progress. It holds still
/// under Reduce Motion.
pub fn shimmer(label: impl Into<String>, style: TextStyle, ink: Color, t: &Theme) -> El {
    let label: String = label.into();
    let lit = if t.dark { rgb(0xffffff) } else { t.background.alpha(0.8) };
    let fill = |e: El| e.pin(Some(0.), Some(0.), Some(0.), Some(0.));
    // Four nested windows give the light soft edges. Each slides across while the copy inside
    // slides back, so only the light moves. They rest past the end, where they are cut off.
    let windows = [0.15, 0.24, 0.33, 0.42].map(|inset: f32| {
        let wide = 1. - 2. * inset;
        let copy = text(label.clone()).font(style).color(lit.alpha(lit.a * 0.4)).truncate();
        let copy = row().w_frac(1. / wide).child(copy);
        let copy = copy.looping(LoopSpec::slide(2., [1. - inset, 0.], [-1. - inset, 0.]));
        let window = row().w_frac(wide).clip_x().child(copy);
        let band = row().w_frac(1.).child(row().w_frac(inset)).child(window);
        let band = band.looping(LoopSpec::slide(2., [-2., 0.], [0., 0.]));
        fill(row().child(row().w_frac(1.)).child(band))
    });
    let band = fill(row().a11y_hidden().inert().children(windows));
    row().min_w(0.).shrink().clip_x().child(text(label).font(style).color(ink).truncate()).child(band)
}
/// The turning circle, 16 wide in most places.
pub(super) fn spin(size: f32, ink: Color) -> El {
    glyph(&lucide::LOADER_CIRCLE, size, ink).looping(LoopSpec::rotation(1.).essential(true))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    #[default]
    Default,
    /// A line on both sides.
    Separator,
    /// A line below.
    Border,
}
pub struct Marker {
    label: String,
    variant: Variant,
    icon: Option<&'static Icon>,
    running: bool,
    spinner: bool,
    press: Option<(String, rune_headless::Acts)>,
}
/// A quiet line between messages: a date, a status, a tool that ran.
pub fn marker(label: impl Into<String>) -> Marker {
    let variant = Variant::Default;
    Marker { label: label.into(), variant, icon: None, running: false, spinner: false, press: None }
}
impl Marker {
    pub fn variant(mut self, v: Variant) -> Self {
        self.variant = v;
        self
    }
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }
    pub fn spinner(mut self, on: bool) -> Self {
        self.spinner = on;
        self
    }
    /// Shimmers the text.
    pub fn running(mut self, on: bool) -> Self {
        self.running = on;
        self
    }
    /// Turns the text into an underlined link.
    pub fn on_press<S: 'static>(mut self, key: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = rune_headless::Acts::new();
        acts.press_tx(f);
        self.press = Some((key.into(), acts));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let style = text_sm(weight::REGULAR);
        let ink = t.muted_foreground;
        let mut mid = row().gap(8.).center_y().min_w(0.).shrink();
        if self.spinner {
            mid = mid.child(spin(16., ink));
        } else if let Some(i) = self.icon {
            mid = mid.child(glyph(i, 16., ink));
        }
        let said = self.label.clone();
        mid = mid.child(match self.press {
            Some((key, acts)) => {
                let line = Span { underline: Some(ink), ..Span::new(0, self.label.len()) };
                let link = rich(self.label, vec![line]).font(style).color(ink).wrap();
                let link = link.group_color(t.foreground).group_motion(EASE, EASE);
                let link = focus_ring(row().hover_group().radius(radius::SM).shrink().child(link), t);
                rune_headless::Button::new(link).label(said).with_acts(acts).build().role("link").key(key)
            }
            None if self.running => shimmer(self.label, style, ink, t),
            None => text(self.label).font(style).color(ink).wrap().shrink(),
        });
        let rule = || el().h(1.).grow(1.).min_w(0.).fill(t.border);
        let line = row().w_full().min_h(16.).center_y().gap(8.);
        match self.variant {
            Variant::Default => line.child(mid),
            Variant::Separator => line.child(rule().mr(4.)).child(mid).child(rule().ml(4.)),
            Variant::Border => line.child(mid).pb(8.).border_sides([0., 0., 1., 0.], t.border),
        }
    }
}
