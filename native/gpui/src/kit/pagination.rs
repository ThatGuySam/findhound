//! Buttons for the pages of a long list.
use super::*;
use gpui::{App, ElementId, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px};
use std::rc::Rc;

type Change = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Pages count from 1.
#[derive(IntoElement)]
pub struct Pagination {
    id: ElementId,
    page: usize,
    count: usize,
    around: usize,
    numbers: bool,
    ends: bool,
    icons: bool,
    previous: SharedString,
    next: SharedString,
    change: Option<Change>,
}

pub fn pagination(id: impl Into<ElementId>, page: usize, count: usize) -> Pagination {
    Pagination {
        id: id.into(),
        page,
        count,
        around: 1,
        numbers: true,
        ends: true,
        icons: false,
        previous: "Previous".into(),
        next: "Next".into(),
        change: None,
    }
}

impl Pagination {
    pub fn on_change(mut self, run: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(run));
        self
    }
    /// How many pages to show on each side of the current one. 1 unless set.
    pub fn around(mut self, around: usize) -> Self {
        self.around = around;
        self
    }
    /// Only the numbers.
    pub fn without_ends(mut self) -> Self {
        self.ends = false;
        self
    }
    /// Only the two buttons at the ends.
    pub fn without_numbers(mut self) -> Self {
        self.numbers = false;
        self
    }
    /// The buttons at the ends show only their arrow.
    pub fn icons_only(mut self) -> Self {
        self.icons = true;
        self
    }
    pub fn labels(
        mut self,
        previous: impl Into<SharedString>,
        next: impl Into<SharedString>,
    ) -> Self {
        (self.previous, self.next) = (previous.into(), next.into());
        self
    }
}

/// The pages to show, with None where some are left out. The number of parts only changes
/// with the count, so that the buttons stay in place while moving through the pages.
fn visible(page: usize, count: usize, around: usize) -> Vec<Option<usize>> {
    // First, last, current, what is around it and two gaps.
    let room = around * 2 + 5;
    if count <= room {
        return (1..=count).map(Some).collect();
    }
    let page = page.clamp(1, count);
    let edge = room - 2;
    let (from, to) = if page <= around + 3 {
        (1, edge)
    } else if page + around + 2 >= count {
        (count - edge + 1, count)
    } else {
        (page - around, page + around)
    };
    let mut all = vec![];
    if from > 1 {
        all.extend([Some(1), None]);
    }
    all.extend((from..=to).map(Some));
    if to < count {
        all.extend([None, Some(count)]);
    }
    all
}

impl RenderOnce for Pagination {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let go = |button: Button, page: usize| match self.change.clone() {
            Some(change) => button.on_click(move |_, window, cx| change(page, window, cx)),
            None => button,
        };
        let end = |name: &SharedString, icon: Icon, forward: bool| {
            let to = if forward {
                self.page + 1
            } else {
                self.page.saturating_sub(1)
            };
            let base = button(if forward { "next" } else { "previous" })
                .variant(ButtonVariant::Ghost)
                .name(format!("{name} page"))
                .disabled(to < 1 || to > self.count);
            let base = match (self.icons, forward) {
                (true, _) => base.icon(icon).size(ButtonSize::Icon),
                (false, true) => base.label(name.clone()).trailing(icon).tight(),
                (false, false) => base.label(name.clone()).icon(icon).tight(),
            };
            go(base, to)
        };
        let numbers =
            visible(self.page, self.count, self.around)
                .into_iter()
                .map(|page| match page {
                    None => div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(t.height.md)
                        .child(Icon::Ellipsis.draw(px(t.pick(14., 16.)), t.color.foreground))
                        .into_any_element(),
                    Some(page) => {
                        let current = page == self.page;
                        let base = button(("page", page))
                            .size(ButtonSize::Icon)
                            .name(if current {
                                format!("Page {page}, current")
                            } else {
                                format!("Page {page}")
                            })
                            .variant(if current {
                                ButtonVariant::Outline
                            } else {
                                ButtonVariant::Ghost
                            })
                            .child(div().relative().child(page.to_string()));
                        go(base, page).into_any_element()
                    }
                });
        div()
            .id(self.id.clone())
            .role(gpui::Role::Navigation)
            .aria_label("Pagination")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(t.pick(2., 4.)))
            .when(self.ends, |el| {
                el.child(end(&self.previous, Icon::ChevronLeft, false))
            })
            .when(self.numbers, |el| el.children(numbers))
            .when(self.ends, |el| {
                el.child(end(&self.next, Icon::ChevronRight, true))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::visible;

    #[test]
    fn leaves_out_the_middle() {
        let show = |page, count| {
            let part = |p: Option<usize>| p.map_or("…".into(), |p| p.to_string());
            let all: Vec<_> = visible(page, count, 1).into_iter().map(part).collect();
            all.join(" ")
        };
        assert_eq!(show(1, 0), "");
        assert_eq!(show(2, 7), "1 2 3 4 5 6 7");
        assert_eq!(show(1, 10), "1 2 3 4 5 … 10");
        assert_eq!(show(4, 10), "1 2 3 4 5 … 10");
        assert_eq!(show(5, 10), "1 … 4 5 6 … 10");
        assert_eq!(show(6, 10), "1 … 5 6 7 … 10");
        assert_eq!(show(7, 10), "1 … 6 7 8 9 10");
        assert_eq!(show(99, 10), "1 … 6 7 8 9 10");
    }
}
