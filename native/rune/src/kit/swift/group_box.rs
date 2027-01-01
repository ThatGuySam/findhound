use super::{form::boxed, *};
use rune::{col, text};

/// Content in a box, with an optional small title above it.
pub fn group_box(title: Option<&str>, content: El, t: &Theme) -> El {
    let mut e = col().w_full().gap(5.).role("group");
    if let Some(s) = title {
        let name = text(s).font(font(11., 14., 400.)).color(t.primary);
        e = e.label(s).child(name.pl(8.));
    }
    e.child(boxed(col().w_full().padding(10.), t).child(content))
}
