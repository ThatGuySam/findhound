use super::sonner::{Feel, Show, acts, both, icon_of};
use super::*;
pub use super::sonner::{Kind, Position, Toast, Toaster, Toasts, toast};
use button::{Size, Variant};
use rune::{Tx, col, row, text};
use rune_headless as head;
use std::rc::Rc;

/// The toasts of shadcn's Base UI kit: wider, rounder and with real buttons. It takes the same
/// [`Toasts`] as [`sonner::toaster`]. Build it in every view, empty or not, so that the last one
/// can leave. `bind` finds `toasts` in the app's state.
pub fn toaster<'a, S: 'static>(
    key: impl Into<String>, toasts: &'a Toasts, bind: impl Fn(&mut S) -> &mut Toasts + 'static,
) -> Toaster<'a, S> {
    Toaster::new(key.into(), toasts, Rc::new(bind), FEEL).close_button(true)
}
const FEEL: Feel = Feel {
    width: 384.,
    inset: 16.,
    gap: 12.,
    shrink: 0.1,
    even: true,
    from: 1.5,
    curve: bezier(0.5, 0.22, 1., 0.36, 1.),
    radius: 18.,
    shadow: shadow_lg,
    colors: |_, t| (t.popover, t.border, t.popover_foreground),
    content,
};
fn content(s: Show, t: &Theme) -> El {
    let ink = if s.toast.kind == Kind::Error { t.destructive } else { t.popover_foreground };
    let mut e = row().padding(16.).gap(12.).center_y();
    if let Some(i) = icon_of(s.toast.kind, 16., ink) {
        e = e.child(i);
    }
    let title = text(s.toast.title.clone()).font(text_sm(weight::MEDIUM)).color(t.popover_foreground);
    let mut words = col().gap(4.).grow(1.).min_w(0.).child(title.wrap());
    if !s.toast.description.is_empty() {
        let more = text(s.toast.description.clone()).font(text_sm(weight::REGULAR));
        words = words.child(more.color(t.muted_foreground).wrap());
    }
    e = e.child(words);
    let press = |key: &str, label: String, v: Variant, f: rune::TxHandler| {
        let b = button::button(format!("{}-{key}", s.key), label).variant(v).size(Size::Sm);
        b.on_press_handler(both(f, s.dismiss.clone())).build(t)
    };
    if let Some((label, f)) = s.toast.cancel.clone() {
        e = e.child(press("cancel", label, Variant::Ghost, f));
    }
    if let Some((label, f)) = s.toast.action.clone() {
        e = e.child(press("action", label, Variant::Outline, f));
    }
    if s.close {
        let x = glyph(&lucide::X, 16., t.muted_foreground).group_color(t.foreground);
        let b = row().center().w(32.).h(32.).radius(radius::MD).hover_group();
        let b = b.child(x.group_motion(EASE, EASE));
        let b = b.hover_fill(if t.dark { t.accent.alpha(0.5) } else { t.accent });
        let b = head::Button::new(eased(focus_ring(b, t))).label("Close toast");
        let b = b.with_acts(acts(s.dismiss.clone()));
        e = e.child(b.build().key(format!("{}-close", s.key)));
    }
    e
}
