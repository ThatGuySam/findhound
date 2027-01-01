use super::{menu::BODY, *};
use rune::{col, text};

pub struct ResultRow {
    icon: Option<El>,
    title: El,
    details: Option<El>,
    trailing: Option<El>,
    picked: bool,
    over: Option<bool>,
}
/// One search result, 50 high: an icon, two lines and room for four buttons.
pub fn result(title: El) -> ResultRow {
    ResultRow { icon: None, title, details: None, trailing: None, picked: false, over: None }
}
impl ResultRow {
    /// 28 by 28.
    pub fn icon(mut self, e: El) -> Self {
        self.icon = Some(e);
        self
    }
    /// One line, 16 high, which may start with a badge.
    pub fn details(mut self, e: El) -> Self {
        self.details = Some(e);
        self
    }
    /// The date, or the buttons of the selected row and the row under the pointer.
    pub fn trailing(mut self, e: El) -> Self {
        self.trailing = Some(e);
        self
    }
    pub fn picked(mut self, on: bool) -> Self {
        self.picked = on;
        self
    }
    /// Whether the pointer is on it. Without this the row finds out by itself.
    pub fn over(mut self, on: bool) -> Self {
        self.over = Some(on);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let mut words = col().grow(1.).min_w(0.).gap(2.).child(self.title);
        if let Some(d) = self.details {
            words = words.child(row().w_full().h(16.).center_y().child(d));
        }
        let fill = match (self.picked, self.over) {
            (true, _) => t.picked,
            (_, Some(true)) => t.hover,
            _ => t.hover.alpha(0.),
        };
        let mut e = soft(row().w_full().h(50.).px(10.).gap(12.).center_y(), radius::ROW)
            .fill(fill)
            .motion(rune::Spring::NONE);
        if !self.picked && self.over.is_none() {
            e = e.hover_fill(t.hover).hover_motion(Curve::Instant, Curve::Instant);
        }
        if let Some(i) = self.icon {
            e = e.child(i);
        }
        let mut end = row().w(126.).gap(2.).justify_end().center_y();
        if let Some(c) = self.trailing {
            end = end.child(c);
        }
        e.child(words).child(end)
    }
}
/// Over a group of results, 30 high.
pub fn heading(s: &str, t: &Theme) -> El {
    let name = text(s).font(HEADING).color(t.quiet);
    col().w_full().h(30.).px(10.).pb(5.).justify_end().child(name).role("heading")
}

pub struct Choice {
    pub id: String,
    pub label: String,
    pub icon: Option<&'static Icon>,
}
pub fn choice(id: impl Into<String>, label: impl Into<String>) -> Choice {
    Choice { id: id.into(), label: label.into(), icon: None }
}
impl Choice {
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }
}
/// A list with one selected row in the accent color. Arrow keys move the selection.
pub fn selection<S: 'static>(
    key: &str,
    label: &str,
    items: impl IntoIterator<Item = Choice>,
    selected: Option<&str>,
    t: &Theme,
    on_select: impl Fn(&mut S, &str, &mut Tx) + 'static,
) -> El {
    let pick = std::rc::Rc::new(on_select);
    let mut e = col().key(key).w_full().padding(6.).role("listbox").label(label).focus_group().focus_follows();
    for c in items {
        let on = selected == Some(&*c.id);
        let (ink, mark) = if on { (Color::WHITE, Color::WHITE) } else { (t.primary, t.accent) };
        let mut r = soft(row().key(format!("{key}-{}", c.id)).w_full().h(28.).px(8.).gap(7.).center_y(), 5.)
            .fill(if on { t.accent } else { Color::TRANSPARENT })
            .motion(rune::Spring::NONE)
            .role("option")
            .focusable(true)
            .focus_selected(on)
            .no_focus_ring();
        if let Some(i) = c.icon {
            r = r.child(glyph(i, 16., mark));
        }
        let (pick, id) = (pick.clone(), c.id);
        r = r
            .child(text(c.label).font(BODY).color(ink).truncate().shrink())
            .on_press(move |s: &mut S, tx: &mut Tx| pick(s, &id, tx));
        e = e.child(r);
    }
    e
}
