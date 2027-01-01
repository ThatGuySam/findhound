use super::{button::*, *};
use rune::{Current, Tx, el, row};
use std::rc::Rc;

/// Links to pages, with dots for the ones left out. Pages count from 1.
pub struct Pagination {
    key: String,
    page: usize,
    count: usize,
    around: usize,
    icons_only: bool,
    numbers: bool,
    select: Option<Go>,
}
type Go = Rc<dyn Fn(rune::StateAccess<'_>, usize, &mut Tx)>;
pub fn pagination(key: impl Into<String>, page: usize, count: usize) -> Pagination {
    let key = key.into();
    Pagination { key, page, count, around: 1, icons_only: false, numbers: true, select: None }
}
impl Pagination {
    /// How many neighbors of the current page to show on each side: 1 unless set.
    pub fn around(mut self, pages: usize) -> Self {
        self.around = pages;
        self
    }
    /// Leaves out the words Previous and Next.
    pub fn icons_only(mut self) -> Self {
        self.icons_only = true;
        self
    }
    /// Only Previous and Next.
    pub fn no_numbers(mut self) -> Self {
        self.numbers = false;
        self
    }
    /// Gets the page to go to.
    pub fn on_select<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        self.select = Some(Rc::new(move |s, page, tx| {
            if let Some(s) = s.cast::<S>() {
                f(s, page, tx)
            }
        }));
        self
    }
    fn go(&self, e: El, page: usize) -> El {
        let on = page >= 1 && page <= self.count;
        let Some(f) = self.select.clone().filter(|_| on) else { return e };
        e.on_press(rune::TxHandler::from_erased(move |s, tx| f(s, page, tx)))
    }
    fn step(&self, back: bool, t: &Theme) -> El {
        let (word, name) = if back {
            ("Previous", "Go to previous page")
        } else {
            ("Next", "Go to next page")
        };
        let arrow = if back { &lucide::CHEVRON_LEFT } else { &lucide::CHEVRON_RIGHT };
        let end = if back { self.page <= 1 } else { self.page >= self.count };
        let b = if self.icons_only { icon_button(name, arrow, name) } else { button(name, word) };
        let b = b.variant(Variant::Ghost).disabled(end);
        let e = match (self.icons_only, back) {
            (true, _) => b.build(t),
            (_, true) => b.icon(arrow).build(t).gap(4.),
            (_, false) => b.trailing(arrow).build(t).gap(4.),
        };
        let to = if back { self.page.saturating_sub(1) } else { self.page + 1 };
        if end { e.label(name) } else { self.go(e.label(name), to) }
    }
    pub fn build(self, t: &Theme) -> El {
        let mut e = row().center_y().gap(4.).child(self.step(true, t));
        let shown = if self.numbers { pages(self.page, self.count, self.around) } else { vec![] };
        for (i, p) in shown.into_iter().enumerate() {
            let one = match p {
                Some(p) => {
                    let on = p == self.page;
                    let b = button(format!("page-{p}"), p.to_string()).size(Size::Icon);
                    let b = b.variant(if on { Variant::Outline } else { Variant::Ghost }).build(t);
                    // More than three digits need more room than a square.
                    let b = if p > 999 { b.w_fit().px(10.) } else { b };
                    self.go(if on { b.current(Current::Page) } else { b }, p)
                }
                None => {
                    let dots = glyph(&lucide::ELLIPSIS, 16., t.foreground);
                    el().key(format!("dots-{i}")).size(36., 36.).center().child(dots)
                }
            };
            e = e.child(accordion::unfaded(one));
        }
        let e = e.child(self.step(false, t));
        row().w_full().justify_center().role("navigation").label("pagination").key(self.key).child(e)
    }
}
/// The first, the last and those around `page`. `None` stands for a gap of two or more.
pub fn pages(page: usize, count: usize, around: usize) -> Vec<Option<usize>> {
    let mut out = vec![];
    let mut last = 0;
    for p in 1..=count {
        if p != 1 && p != count && p.abs_diff(page) > around {
            continue;
        }
        match p - last {
            1 => {}
            2 => out.push(Some(p - 1)),
            _ => out.push(None),
        }
        out.push(Some(p));
        last = p;
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gaps_stand_for_two_pages_or_more() {
        let show = |page, count| {
            let p = pages(page, count, 1).into_iter();
            p.map(|p| p.map_or("…".into(), |p| p.to_string())).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(show(1, 10), "1 2 … 10");
        assert_eq!(show(4, 10), "1 2 3 4 5 … 10");
        assert_eq!(show(5, 10), "1 … 4 5 6 … 10");
        assert_eq!(show(2, 3), "1 2 3");
        assert_eq!(show(1, 0), "");
    }
}
