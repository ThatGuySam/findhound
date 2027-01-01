use super::*;
use rune::{Tx, el, row, text};
use rune_headless as head;

enum Crumb {
    Link(String, head::Acts),
    Page(String),
    El(El),
}
/// The path to where you are, as links. It wraps when it is too long.
pub struct Breadcrumb {
    key: String,
    crumbs: Vec<Crumb>,
    mark: Option<&'static Icon>,
    words: Option<String>,
}
pub fn breadcrumb(key: impl Into<String>) -> Breadcrumb {
    Breadcrumb { key: key.into(), crumbs: vec![], mark: None, words: None }
}
impl Breadcrumb {
    pub fn link<S: 'static>(mut self, s: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = head::Acts::new();
        acts.press_tx(f);
        self.crumbs.push(Crumb::Link(s.into(), acts));
        self
    }
    /// Where you are now, usually last.
    pub fn page(mut self, s: impl Into<String>) -> Self {
        self.crumbs.push(Crumb::Page(s.into()));
        self
    }
    /// Your own crumb, such as a menu's trigger.
    pub fn el(mut self, e: El) -> Self {
        self.crumbs.push(Crumb::El(e));
        self
    }
    /// Three dots for steps that are left out.
    pub fn ellipsis(self, t: &Theme) -> Self {
        self.el(ellipsis(t))
    }
    /// Between the crumbs, in place of the chevron.
    pub fn separator(mut self, i: &'static Icon) -> Self {
        self.mark = Some(i);
        self
    }
    /// Text between the crumbs, such as `/`.
    pub fn separator_text(mut self, s: impl Into<String>) -> Self {
        self.words = Some(s.into());
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let style = text_sm(weight::REGULAR);
        let mut e = row().flex_wrap().center_y().gap(10.).role("navigation").label("breadcrumb");
        for (i, c) in self.crumbs.into_iter().enumerate() {
            if i > 0 {
                e = e.child(match &self.words {
                    Some(s) => text(s.clone()).font(style).color(t.muted_foreground).a11y_hidden(),
                    None => glyph(self.mark.unwrap_or(&lucide::CHEVRON_RIGHT), 14., t.muted_foreground),
                });
            }
            e = e.child(match c {
                Crumb::Link(s, acts) => {
                    let face = text(s.clone()).font(style).color(t.muted_foreground);
                    let face = face.group_color(t.foreground).group_motion(EASE, EASE);
                    let face = row().hover_group().radius(radius::SM).child(face);
                    let face = face.focus_ring(3., 0., t.ring.alpha(0.5)).cursor(rune::Cursor::Pointer);
                    head::Button::new(face).label(&s).with_acts(acts).build().role("link").key(format!("{i}-{s}"))
                }
                Crumb::Page(s) => {
                    let s = text(s).font(style).color(t.foreground);
                    s.current(rune::Current::Page)
                }
                Crumb::El(e) => e,
            });
        }
        e.key(self.key)
    }
}
/// The three dots, 36 square. Put them in a button to make them open a menu.
pub fn ellipsis(t: &Theme) -> El {
    el().size(36., 36.).center().child(glyph(&lucide::ELLIPSIS, 16., t.muted_foreground))
}
