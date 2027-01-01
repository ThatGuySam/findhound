//! The list: headings, rows, placeholders, and what to say when there is nothing.
use super::*;
use rune::{PointerEvent, ScrollPos, ScrollSpec, TextHighlight, TextStyle};
use search::list::{BUTTONS, Entry, INSET, ROW};
use shadcn::{accordion::unfaded, badge, button, text_sm, text_xs, weight};

impl Model {
    pub(super) fn results(&self, t: &Skin) -> El {
        let data = &self.search;
        let page = col().w_full().grow(1.).min_h(0.);
        if let Some(loading) = data.loading {
            return page.child(placeholders(loading.others, t));
        }
        if data.failed {
            let again = |s: &mut Model, _: &mut Tx| {
                let query = s.search.query.clone();
                s.search = Search::load();
                s.search.filter(&query);
            };
            let why = "Findhound couldn’t reach its search engine.";
            return page.child(nothing(&lucide::TRIANGLE_ALERT, "Search isn’t available", why, t).again(again));
        }
        if data.hits.is_empty() {
            let why = match data.query.trim() {
                "" => "Your conversations show up here once Findhound has read them.".into(),
                query => format!("Nothing matches “{query}”. Try fewer words."),
            };
            return page.child(nothing(&lucide::SEARCH_X, "No results", &why, t).build());
        }
        page.child(self.list(t))
    }

    /// Only what is on screen is built. Every heading and row has a fixed height.
    fn list(&self, t: &Skin) -> El {
        let layout = &self.search.layout;
        let (t, grouped) = (*t, layout.grouped());
        let rows = col()
            .key("rows")
            .w_full()
            .role("listbox")
            .label("Results")
            .virtual_rows(
                layout.entries.len(),
                ROW,
                |s: &Model, i| match s.search.layout.entries[i] {
                    Entry::Header(name) => name.into(),
                    Entry::Row(i) | Entry::Tall(i) => format!("hit{i}").into(),
                },
                move |s: &Model, i| match s.search.layout.entries[i] {
                    Entry::Header(name) => heading(name, &t),
                    e @ (Entry::Row(i) | Entry::Tall(i)) => s.row(i, e.height(), grouped, &t),
                },
            )
            .virtual_row_heights(|s: &Model, i| s.search.layout.entries[i].height());
        col()
            .key(LIST)
            .w_full()
            .grow(1.)
            .min_h(0.)
            .padding(INSET)
            .scroll(ScrollSpec { stick_bottom: false })
            .on_scroll_offset_state(|s: &mut Model, pos: ScrollPos, tx| {
                (s.search.offset, s.room) = (pos.offset[1], pos.viewport[1]);
                if !s.point() {
                    tx.live_only()
                }
            })
            .on_pointer_move_local(|s: &mut Model, e: PointerEvent, tx| {
                s.pointer = Some(e.window_y - TOP);
                if !s.point() {
                    tx.live_only()
                }
            })
            .on_hover_change(|s: &mut Model, on, tx| {
                if !on {
                    s.pointer = None;
                }
                if !s.point() {
                    tx.live_only()
                }
            })
            .child(rows)
    }

    fn row(&self, i: usize, high: f32, grouped: bool, t: &Skin) -> El {
        let Some(item) = self.search.hits.get(i) else { return el() };
        let info = &item.info;
        let (picked, over) = (i == self.search.pos, self.hovered == Some(i));
        let missing = !item.missing.is_empty();

        let quiet = match t {
            Swift(t) => t.quiet,
            Shadcn(t) => t.muted_foreground,
        };
        let ink = if missing { quiet } else { t.ink() };
        let title = match t {
            Swift(t) => swift::marked::marked(&item.title, &item.marks, swift::TITLE, ink, t),
            Shadcn(_) => {
                let words = text(item.title.clone()).font(text_sm(weight::MEDIUM)).color(ink).truncate();
                words.text_highlights(item.marks.iter().map(|m| mark(m, t)))
            }
        };
        let excerpt = (!item.excerpt.is_empty()).then(|| {
            let words = text(item.excerpt.clone()).font(font(12., 16., 400.)).color(quiet).truncate();
            words.text_highlights(item.excerpt_marks.iter().map(|m| mark(m, t)))
        });
        let small = t.detail();
        let mut details = row().w_full().h(t.pick(16., 18.)).gap(6.).center_y();
        if let Some(place) = &info.open {
            details = details.child(live(place, picked, t));
        }
        if info.lost() {
            details = details.child(match t {
                Swift(t) => swift::badge::badge("File missing", Some(&swift::badge::WARNING), t.orange, t),
                Shadcn(t) => badge::badge("File missing")
                    .variant(badge::Variant::Outline)
                    .icon(&lucide::TRIANGLE_ALERT)
                    .ink(t.destructive)
                    .compact()
                    .build(t),
            });
        }
        let line = text(info.line()).font(small).color(quiet).truncate().grow(1.).min_w(0.);
        let words = col().grow(1.).min_w(0.).gap(t.pick(2., 1.)).child(title);
        let words = words.children(excerpt).child(details.child(line));

        // Room for four buttons is always kept free, so a title never changes length.
        let side = t.pick(30., 32.);
        let end = row().w(BUTTONS as f32 * (side + 2.) - 2.).gap(2.).justify_end().center_y();
        let end = if picked || over {
            end.children((0..item.actions.len()).map(|n| unfaded(self.action(i, n, item, picked, t))))
        } else {
            end.child(unfaded(text(info.date(grouped)).font(small).color(quiet)))
        };

        let image = info.app().and_then(|name| self.app_icon(name, 28.));
        let tile = image.unwrap_or_else(|| match t {
            Swift(t) => swift::tile::tile(source_icon(&info.source), t),
            Shadcn(t) => row()
                .center()
                .size(28., 28.)
                .radius(shadcn::radius::SM)
                .fill(t.muted)
                .border(1., t.border)
                .child(glyph(source_icon(&info.source), 16., t.foreground)),
        });
        let tile = if missing { tile.opacity(0.5) } else { tile };

        let back = match t {
            Swift(t) => match (picked, over) {
                (true, _) => t.picked,
                (_, true) => t.hover,
                _ => t.hover.alpha(0.),
            },
            Shadcn(t) => t.accent.alpha(match (picked, over) {
                (true, _) => 1.,
                (_, true) => 0.5,
                _ => 0.,
            }),
        };
        let e = row().w_full().h(high).px(10.).gap(12.).center_y().fill(back);
        let e = match t {
            Swift(_) => swift::soft(e, swift::radius::ROW),
            Shadcn(_) => e.radius(shadcn::radius::SM),
        };
        // What the pointed at button would hand over.
        let reached = self.reaching.as_ref().is_some_and(|b| b.number == self.search.number() && b.rows.contains(&i));
        let outline = el().absolute(0., 0.).w_full().h_full().inert();
        let outline = outline.border(1.5, t.bar()).opacity(if reached { 0.7 } else { 0. }).opacity_motion(swift::FADE);
        let outline = match t {
            Swift(_) => swift::soft(outline, swift::radius::ROW),
            Shadcn(_) => outline.radius(shadcn::radius::SM),
        };
        // Selection, hover and new results change at once.
        let e = unfaded(e.motion(rune::Spring::NONE))
            .child(tile)
            .child(words)
            // The preview has the buttons, and the list is narrow beside it.
            .children(self.preview.is_none().then_some(end))
            .child(outline)
            .role("option")
            .label(format!("{}, {}", item.title, info.source))
            .a11y_selected(picked)
            .focusable(false)
            .on_pressing_change(move |s: &mut Model, down, _| s.pressing(i, down))
            .on_press(move |s: &mut Model, tx: &mut Tx| s.click_row(i, tx))
            .on_secondary_press(move |s: &mut Model, at, _| s.open_context(i, at));
        if missing { e.help(item.missing.clone()) } else { e }
    }

    /// A button at the end of a row, with only the icon of what it opens.
    fn action(&self, i: usize, n: usize, item: &Item, picked: bool, t: &Skin) -> El {
        let (label, icon) = (&item.actions[n], &item.icons[n]);
        let name = item.info.title(label, icon, &item.names[n]);
        let key = format!("hit{i}-{n}");
        let face = |size: f32, color: Color, style: TextStyle| match (symbol(icon), self.picture(icon)) {
            (Some(i), _) => glyph(i, size, color),
            (_, Some(e)) => e,
            _ => text(label.chars().take(1).collect::<String>()).font(style).color(color),
        };
        let run = move |s: &mut Model, _: &mut Tx| s.act(|data| data.click(i, Some(n)));
        let e = match t {
            Swift(t) => swift::icon_button(key, face(15., t.secondary, swift::FOOTER), &name, t, run),
            Shadcn(t) => {
                let ink = t.foreground;
                let b = button::button(key, "")
                    .name(name.clone())
                    .variant(button::Variant::Ghost)
                    .size(button::Size::IconSm)
                    .child(face(16., ink, text_sm(weight::MEDIUM)));
                let b = if picked { b.hover_fill(on_accent(t)) } else { b };
                b.on_press(run).build(t)
            }
        };
        e.help(name).on_pressing_change(move |s: &mut Model, down, _| s.pressing(i, down))
    }
}

/// Behind matched words.
pub(super) fn mark(at: &std::ops::Range<usize>, t: &Skin) -> TextHighlight {
    match t {
        Swift(t) => TextHighlight::new(at.clone(), t.mark).radius(3.5).pad(1.5).vpad(0.5),
        Shadcn(t) => {
            let color = t.primary.alpha(if t.dark { 0.25 } else { 0.15 });
            TextHighlight::new(at.clone(), color).radius(4.).pad(1.)
        }
    }
}

/// Shows on accent, where the usual hover would not.
fn on_accent(t: &shadcn::Theme) -> Color {
    if t.dark { Color::WHITE.alpha(0.1) } else { kit::rgb(0x0a0a0a).alpha(0.08) }
}

/// Where a result is open now.
fn live(place: &str, picked: bool, t: &Skin) -> El {
    let label = format!("Live in {place}");
    match t {
        Swift(t) => swift::badge::badge(&label, None, t.green, t),
        Shadcn(t) => {
            let b = badge::badge(label).variant(badge::Variant::Secondary).dot(kit::rgb(0x22c55e)).compact();
            if picked { b.fill(on_accent(t)).build(t) } else { b.build(t) }
        }
    }
}

fn heading(name: &str, t: &Skin) -> El {
    match t {
        Swift(t) => swift::list::heading(name, t),
        Shadcn(t) => {
            let name = text(name.to_string()).font(text_xs(weight::MEDIUM)).color(t.muted_foreground);
            col().w_full().h(search::list::HEADER).px(10.).pb(6.).justify_end().child(name.role("heading"))
        }
    }
}

/// What a result without an app icon is.
fn source_icon(source: &str) -> &'static Icon {
    match source {
        "Project" => &lucide::LAYERS,
        "Section" => &lucide::INBOX,
        "Site" => &lucide::GLOBE,
        "Device" => &lucide::MONITOR,
        "Files" => &lucide::FILE_TEXT,
        "Findhound" => &lucide::TRIANGLE_ALERT,
        _ => &lucide::MESSAGE_SQUARE,
    }
}

/// Rows that stand in for results while records load, in the same places as the results.
fn placeholders(others: bool, t: &Skin) -> El {
    let slot = |i: usize| {
        let e = match t {
            Swift(t) => swift::placeholder::placeholder(i, t),
            Shadcn(t) => {
                let bar = |w: f32, h: f32| shadcn::skeleton::skeleton(h).w(w).build(t);
                let lines = col().gap(7.).child(bar(190. + (i * 67 % 130) as f32, 12.)).child(bar(120., 10.));
                row().w_full().h(ROW).px(10.).gap(12.).center_y().child(bar(28., 28.)).child(lines)
            }
        };
        unfaded(e.key(format!("wait{i}")))
    };
    let mut e = col().key("waiting").w_full().grow(1.).min_h(0.).padding(INSET).clip_y();
    e = e.children((0..search::PLACEHOLDERS).map(slot));
    if others {
        let label = "Search This Device Only";
        let run = |s: &mut Model, _: &mut Tx| s.act(|data| data.click_this_device());
        let button = match t {
            Swift(t) => swift::button::button("this-device", label).on_press(run).build(t),
            Shadcn(t) => button::button("this-device", label)
                .variant(button::Variant::Outline)
                .size(button::Size::Sm)
                .on_press(run)
                .build(t),
        };
        let button = button.on_pressing_change(|s: &mut Model, down, _| s.pressing(search::PLACEHOLDERS, down));
        // As high as a row, because a press is matched to its place.
        e = e.child(unfaded(row().w_full().h(ROW).center().child(button)));
    }
    unfaded(e).role("group").label("Loading")
}

/// A page with an icon and a sentence instead of a list.
pub(super) struct Nothing<'a> {
    icon: &'static Icon,
    title: &'a str,
    why: &'a str,
    skin: &'a Skin,
}
pub(super) fn nothing<'a>(icon: &'static Icon, title: &'a str, why: &'a str, skin: &'a Skin) -> Nothing<'a> {
    Nothing { icon, title, why, skin }
}
impl Nothing<'_> {
    pub fn build(self) -> El {
        self.with(None)
    }
    pub fn again(self, run: impl Fn(&mut Model, &mut Tx) + 'static) -> El {
        let label = "Try Again";
        let button = match self.skin {
            Swift(t) => swift::button::button("retry", label).on_press(run).build(t),
            Shadcn(t) => {
                let b = button::button("retry", label).variant(button::Variant::Outline).size(button::Size::Sm);
                b.on_press(run).build(t)
            }
        };
        self.with(Some(button))
    }
    fn with(self, action: Option<El>) -> El {
        let e = match self.skin {
            Swift(t) => {
                let e = swift::unavailable::unavailable(self.title).symbol(self.icon).text(self.why);
                if let Some(a) = action { e.action(a) } else { e }.build(t)
            }
            Shadcn(t) => {
                let e = shadcn::empty::empty(self.title).icon(self.icon).description(self.why);
                if let Some(a) = action { e.action(a) } else { e }.build(t)
            }
        };
        unfaded(e)
    }
}
