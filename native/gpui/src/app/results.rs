//! The list: headings, rows, placeholders, and what to say when there is nothing.
use super::*;
use gpui::{Bounds, ElementId, Role, StyledText, canvas, fill, size};
use list::{Entry, INSET, ROW};
use std::ops::Range;

impl Findhound {
    pub(super) fn results(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let content = if let Some(loading) = self.data.loading {
            self.placeholders(loading.others, cx)
        } else if self.data.failed {
            let retry = cx.listener(|this, _, window, cx| {
                let query = this.data.query.clone();
                this.data = Search::load();
                this.search(&query, window, cx)
            });
            let button = button("retry")
                .label("Try Again")
                .variant(ButtonVariant::Outline);
            nothing(
                Icon::TriangleAlert,
                "Search isn’t available",
                "Findhound couldn’t reach its search engine.".into(),
            )
            .child(empty_content().child(button.on_click(retry)))
            .into_any_element()
        } else if self.data.hits.is_empty() {
            let why = match self.data.query.trim() {
                "" => "Your conversations show up here once Findhound has read them.".into(),
                query => format!("Nothing matches “{query}”. Try fewer words."),
            };
            nothing(Icon::SearchX, "No results", why).into_any_element()
        } else {
            self.list(window, cx)
        };
        div().flex().flex_col().flex_1().min_h_0().child(content)
    }

    fn placeholders(&self, others: bool, cx: &mut Context<Self>) -> AnyElement {
        let button = others.then(|| {
            let button = button("this-device")
                .label("Search This Device Only")
                .variant(ButtonVariant::Outline)
                .size(cx.theme().pick(ButtonSize::Default, ButtonSize::Sm));
            let button = button.on_click(cx.listener(|this, _, window, cx| {
                this.act(window, cx, |data| data.click_this_device())
            }));
            // The same height as a row, as a press is matched to its place.
            div()
                .flex()
                .flex_none()
                .h(px(ROW))
                .items_center()
                .justify_center()
                .child(button)
        });
        div()
            .id("loading")
            .track_scroll(&self.list)
            .role(Role::Group)
            .aria_label("Loading")
            .flex()
            .flex_col()
            .flex_1()
            .p(px(INSET))
            .overflow_hidden()
            .children((0..search::PLACEHOLDERS).map(skeleton_row))
            .children(button)
            .into_any_element()
    }

    /// Only what is on screen is drawn. Every heading and row has a fixed height, so the
    /// rest needs no measuring.
    fn list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let layout = self.data.layout.clone();
        self.data.offset = -f32::from(self.list.offset().y);
        let view = match f32::from(self.list.bounds().size.height) {
            // Nothing was drawn yet.
            0. => f32::from(window.viewport_size().height),
            height => height,
        };
        let (from, to) = (self.data.offset - ROW, self.data.offset + view + ROW);
        let (mut y, mut rows) = (INSET, vec![]);
        for entry in &layout.entries {
            if y + entry.height() > from && y < to {
                let row = match *entry {
                    Entry::Header(name) => heading(name, cx.theme()).into_any_element(),
                    Entry::Row(i) | Entry::Tall(i) => self.row(i, layout.grouped(), window, cx),
                };
                let place = div().absolute().left(px(INSET)).right(px(INSET));
                rows.push(place.top(px(y)).h(px(entry.height())).child(row));
            }
            y += entry.height();
        }
        scroll_area("results")
            .track_scroll(&self.list)
            .focusable(false)
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("rows")
                    .role(Role::ListBox)
                    .aria_label("Results")
                    .relative()
                    .w_full()
                    .h(px(layout.height()))
                    .children(rows),
            )
            .into_any_element()
    }

    fn row(
        &self,
        i: usize,
        grouped: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = cx.theme().clone();
        let c = &t.color;
        let item = &self.data.hits[i];
        let (picked, over) = (
            i == self.data.pos,
            self.pointing && self.hovered == Some(i) && !self.context.read(cx).is_open(),
        );
        let missing = !item.missing.is_empty();
        let info = &item.info;
        let badges = div()
            .flex()
            .flex_none()
            .gap(px(6.))
            .children(info.open.as_ref().map(|place| {
                badge(format!("Live in {place}"))
                    .variant(BadgeVariant::Good)
                    .small()
            }))
            .children(
                info.lost()
                    .then(|| badge("File missing").variant(BadgeVariant::Warning).small()),
            );
        let some = info.open.is_some() || info.lost();
        let small = Type {
            size: t.pick(px(11.5), px(12.)),
            line: px(16.),
        };
        let details = div()
            .flex()
            .items_center()
            .gap(px(6.))
            // As tall as a badge, so titles sit at the same height with and without one.
            .h(px(t.pick(16., 18.)))
            .text_size(small.size)
            .line_height(small.line)
            .text_color(c.quiet)
            .when(some, |el| el.child(badges))
            .child(div().flex_1().min_w_0().truncate().child(info.line()));
        let title = div()
            .text_size(t.pick(px(13.5), px(14.)))
            .line_height(px(t.pick(18., 20.)))
            .font_weight(MEDIUM)
            .text_color(if missing {
                c.muted_foreground
            } else {
                c.foreground
            })
            .child(marked(&item.title, &item.marks, &t));
        let excerpt = (!item.excerpt.is_empty()).then(|| {
            div()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(c.quiet)
                .child(marked(&item.excerpt, &item.excerpt_marks, &t))
        });
        let words = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(t.pick(2., 1.)))
            .child(title)
            .children(excerpt)
            .child(details);
        // Room for four buttons is always kept free, so a title never changes length.
        let side = t.pick(30., 32.);
        let count = list::BUTTONS as f32;
        // The preview has the buttons, and the list is narrow beside it.
        let narrow = self.pane.is_some();
        let end = div()
            .flex()
            .flex_none()
            .justify_end()
            .gap(px(2.))
            .w(px(count * side + (count - 1.) * 2.));
        let end = if picked || over {
            end.children((0..item.actions.len()).map(|n| self.action(i, n, item, picked, cx)))
        } else {
            end.text_size(small.size)
                .line_height(small.line)
                .text_color(c.quiet)
                .child(info.date(grouped))
        };
        let tile = div()
            .relative()
            .flex()
            .flex_none()
            .size(px(28.))
            .items_center()
            .justify_center()
            .when(missing, |el| el.opacity(0.5));
        let tile = match info.app().and_then(|name| self.picture(name)) {
            Some(path) => tile.child(app_icon(path, 28., 28.)),
            None => {
                let back = plate(t.pick(px(6.5), t.radius.sm)).bg(t.pick(c.control, c.muted));
                let back = match t.swift() {
                    true => back,
                    false => back.border(c.border),
                };
                let color = t.pick(c.muted_foreground, c.foreground);
                let icon = source_icon(&info.source).draw(px(t.pick(15., 16.)), color);
                tile.child(back).child(icon)
            }
        };
        let back = if picked {
            c.picked
        } else if over {
            c.hover
        } else {
            clear()
        };
        // Goes along when the button under the pointer is pressed.
        let reached = self
            .reaching
            .as_ref()
            .is_some_and(|with| with.number == self.data.number() && with.rows.contains(&i));
        let lit = f32::from(reached as u8) * 0.7;
        let lit = toward(("row", i), "reached", lit, t.quick(), window, cx);
        let edge = (lit > 0.).then(|| {
            plate(t.pick(t.radius.lg, t.radius.sm))
                .border(c.primary.opacity(lit))
                .border_widths(gpui::Edges::all(px(1.5)))
        });
        let row = div()
            .id(("row", i))
            .role(Role::ListBoxOption)
            .aria_label(format!("{}, {}", item.title, info.source))
            .aria_selected(picked)
            .relative()
            .size_full()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(10.))
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                if *over {
                    this.hovered = Some(i)
                } else if this.hovered == Some(i) {
                    this.hovered = None
                }
                cx.notify()
            }))
            .on_click(cx.listener(move |this, e: &gpui::ClickEvent, window, cx| {
                let second = e.click_count() > 1;
                let Some((number, row)) = this.data.click_row(i, second) else {
                    return this.sync(window, cx);
                };
                this.clicked = Some((e.position(), number, row));
                this.show(number, row, window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                    this.open_context(i, e.position, window, cx)
                }),
            )
            // Hover and selection change at once, in both directions.
            .child(plate(t.pick(t.radius.lg, t.radius.sm)).bg(back))
            .child(tile)
            .child(words)
            .children((!narrow).then_some(end))
            .children(edge);
        if missing {
            return tooltip(("why", i), item.missing.clone())
                .align(PopupAlign::Start)
                .size_full()
                .child(row)
                .into_any_element();
        }
        row.into_any_element()
    }

    fn action(
        &self,
        row: usize,
        n: usize,
        item: &Item,
        picked: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = cx.theme().clone();
        let id = |what: &'static str| ElementId::from((what, list::BUTTONS * row + n));
        let (label, icon) = (&item.actions[n], &item.icons[n]);
        let name = item.info.title(label, icon, &item.names[n]);
        let button = square(id("action"), &t)
            .name(name.clone())
            .on_picked(picked);
        let button = match (action_icon(icon), self.picture(icon)) {
            (Some(icon), _) => button.icon(icon).quiet(),
            (_, Some(path)) => button
                .when(t.swift(), |b| b.fit(t.text.sm, px(3.), px(15.)))
                .child(app_icon(path, 24., 20.)),
            _ => button.label(label.chars().take(1).collect::<String>()),
        };
        let button = button.on_click(cx.listener(move |this, _, window, cx| {
            // Otherwise the row would count it as well.
            cx.stop_propagation();
            this.act(window, cx, |data| data.click(row, Some(n)))
        }));
        tooltip(id("action-tip"), name)
            .child(button)
            .into_any_element()
    }

    fn open_context(&mut self, row: usize, at: At, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.data.hits.get(row).filter(|i| !i.actions.is_empty()) else {
            return;
        };
        self.target = Some(Target {
            number: self.data.number(),
            row,
            item: item.clone(),
        });
        self.context
            .update(cx, |menu, cx| menu.open_at_point(at, window, cx));
        cx.notify()
    }
}

fn heading(name: &'static str, t: &Theme) -> impl IntoElement {
    div()
        .size_full()
        .flex()
        .items_end()
        .px(px(10.))
        .pb(px(t.pick(5., 6.)))
        .text_size(t.pick(px(11.), px(12.)))
        .line_height(t.pick(px(14.), px(16.)))
        .font_weight(t.pick(SEMIBOLD, MEDIUM))
        .text_color(t.color.quiet)
        .child(name)
}

pub(super) fn nothing(icon: Icon, title: &'static str, text: String) -> Empty {
    empty().child(
        empty_header()
            .child(empty_icon(icon))
            .child(empty_title(title))
            .child(empty_description(text)),
    )
}

fn source_icon(source: &str) -> Icon {
    match source {
        "Project" => Icon::Layers,
        "Section" => Icon::Inbox,
        "Site" => Icon::Globe,
        "Device" => Icon::Monitor,
        "Files" => Icon::FileText,
        "Findhound" => Icon::TriangleAlert,
        _ => Icon::MessageSquare,
    }
}

/// One line of text with a soft highlight behind the words that matched.
fn marked(text: &str, marks: &[Range<usize>], t: &Theme) -> impl IntoElement {
    let words = StyledText::new(text.to_string());
    let (layout, marks) = (words.layout().clone(), marks.to_vec());
    let (color, radius) = (t.color.mark, t.pick(px(3.5), px(4.)));
    let (wide, high) = t.pick((px(1.5), px(0.5)), (px(1.), px(0.)));
    let back = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            for mark in &marks {
                let Some(from) = layout.position_for_index(mark.start) else {
                    continue;
                };
                // A long title is cut short, and its last mark with it.
                let to = layout
                    .position_for_index(mark.end)
                    .map_or(bounds.right(), |p| p.x.min(bounds.right()));
                if to <= from.x {
                    continue;
                }
                let at = point(from.x - wide, from.y + px(1.) - high);
                let tall = layout.line_height() - px(2.) + high * 2.;
                let area = Bounds::new(at, size(to - from.x + wide * 2., tall));
                window.paint_quad(fill(area, color).corner_radii(radius));
            }
        },
    );
    div()
        .relative()
        .child(back.absolute().inset_0())
        .child(div().truncate().child(words))
}
