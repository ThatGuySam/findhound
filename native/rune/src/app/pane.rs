//! The preview beside the list: what was said where the words are, the places that can open
//! it, and the apps that can start a chat with it. ../../../preview.rs reads the passage.
use super::{
    ask::Spot,
    results::{mark, nothing},
    *,
};
use rune::{Link, LinkPaint, ScrollSpec, Span};
use search::preview::{Action, Message, PATIENCE, Prose, when};
use shadcn::{accordion::unfaded, button, text_sm, text_xs, weight};

const PASSAGE: &str = "passage";

/// A click that opened the preview. The list gets narrow under the pointer then, so the
/// second half of a double-click can land on the preview.
pub(super) struct Click {
    number: usize,
    row: usize,
    at: (f32, f32),
    until: f64,
}

impl Model {
    /// How wide the list is in a window this wide.
    pub(super) fn list_width(&self, window: f32) -> f32 {
        if self.preview.is_some() { (window * 0.38).clamp(240., 380.) } else { window }
    }
    pub(super) fn show(&mut self, number: usize, row: usize) {
        self.close_preview();
        let wake = self.waker();
        self.preview = self.search.preview(number, row, wake);
        self.panes += 1;
    }
    pub(super) fn show_picked(&mut self) -> bool {
        if self.current().is_none_or(|i| !i.readable()) {
            return false;
        }
        self.show(self.search.number(), self.search.pos);
        true
    }
    pub(super) fn close_preview(&mut self) {
        self.preview = None;
        self.prose.clear();
        self.follow = None;
        self.double = None;
        self.revealed = 0;
        self.reaching = None;
    }
    /// A click on a row shows what it is about, and a second one opens it.
    pub(super) fn click_row(&mut self, row: usize, tx: &mut Tx) {
        let second = tx.press_clicks() > 1;
        let Some((number, row)) = self.act(|data| data.click_row(row, second)) else { return };
        let narrows = self.preview.is_none();
        self.show(number, row);
        if let (true, Some(p)) = (narrows, tx.press_point()) {
            let wait = tx.double_click_interval();
            self.double = Some(Click { number, row, at: (p.window_x, p.window_y), until: tx.clock() + wait });
            tx.wake_after(Duration::from_secs_f64(wait));
        }
    }
    /// Keep the preview on the picked row, once the picking pauses.
    pub(super) fn follow(&mut self, tx: &mut Tx) {
        if self.preview.is_some() {
            self.follow = Some(tx.clock() + FOLLOW.as_secs_f64());
            tx.wake_after(FOLLOW);
        }
    }
    pub(super) fn step(&mut self, by: isize) {
        if let Some(p) = &mut self.preview {
            p.step(by)
        }
    }
    /// True when there is something new to draw.
    pub(super) fn poll_preview(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut new = self.double.take_if(|d| d.until <= clock).is_some();
        if self.follow.take_if(|due| *due <= clock + 0.001).is_some() && self.current().is_some() {
            let picked = (self.search.number(), self.search.pos);
            if self.preview.as_ref().is_some_and(|p| (p.number, p.row) != picked) {
                self.show(picked.0, picked.1);
                new = true;
            }
        }
        let Some(p) = &mut self.preview else { return new };
        if p.poll() {
            let messages = p.passage.iter().flat_map(|x| &x.messages);
            self.prose = messages.map(|m| Prose::new(&m.text, &p.terms, &p.quote)).collect();
            new = true;
        }
        if p.passage.is_none() {
            tx.wake_after(PATIENCE.saturating_sub(p.since.elapsed()).max(Duration::from_millis(10)));
        }
        if p.reveal != self.revealed {
            // A new passage starts at its place, without sliding there from the last one.
            let (pane, message) = (format!("{PASSAGE}{}", self.panes), format!("message{}", p.at));
            if self.revealed == 0 {
                tx.scroll_center_in_instant(pane, message)
            } else {
                tx.scroll_center_in(pane, message)
            }
            self.revealed = p.reveal;
            new = true;
        }
        new
    }

    pub(super) fn pane(&self, p: &Preview, t: &Skin) -> El {
        let mut e = col()
            .key(format!("preview{}", self.panes))
            .grow(1.)
            .min_w(0.)
            .h_full()
            .role("group")
            .label(format!("Preview of {}", p.item.title))
            .child(self.pane_header(p, t))
            .child(t.line())
            .child(self.passage(p, t));
        let note = p.footnote();
        if !note.is_empty() {
            let note = text(note).font(t.detail()).color(t.quiet()).wrap();
            e = e.child(t.line()).child(col().w_full().px(16.).py(8.).child(note));
        }
        if let Some(click) = &self.double {
            let (number, row, (x, y)) = (click.number, click.row, click.at);
            let cover = el().absolute(0., 0.).w_full().h_full().focusable(false).a11y_hidden();
            e = e.child(unfaded(cover.on_press(move |s: &mut Model, tx: &mut Tx| {
                s.double = None;
                let near = |p: rune::PointerEvent| (p.window_x - x).hypot(p.window_y - y) < 5.;
                if tx.press_point().is_some_and(near) {
                    s.act(|data| data.open(number, row, 0))
                }
            })));
        }
        unfaded(e)
    }

    fn pane_header(&self, p: &Preview, t: &Skin) -> El {
        let title = text(p.item.title.clone()).font(font(14., 18., 600.)).color(t.ink());
        let title = title.wrap().max_lines(2).selectable(true).role("heading");
        let facts = text(p.facts()).font(t.detail()).color(t.quiet()).truncate();
        let close = |s: &mut Model, tx: &mut Tx| {
            s.close_preview();
            s.edit.focused = true;
            tx.focus(FIELD, false);
        };
        let close = icon_button("close-preview", &lucide::X, "Close the preview", "esc", false, t, close);
        let words = col().grow(1.).min_w(0.).gap(3.).child(title).child(facts);
        let places = p.actions.iter().enumerate().map(|(n, a)| self.place(p, n, a, t));
        let mut e = col()
            .w_full()
            .gap(10.)
            .pl(16.)
            .pr(10.)
            .py(12.)
            .child(row().w_full().gap(8.).child(words).child(close))
            .child(row().w_full().flex_wrap().gap(6.).children(places));
        // With nothing to read there is nothing to hand over.
        if let Some(background) = p.background() {
            e = e.children(self.ask_buttons(Spot::Pane, &background, t));
        }
        e
    }

    /// A button that names the place it opens, next to its icon.
    fn place(&self, p: &Preview, n: usize, action: &Action, t: &Skin) -> El {
        let (name, place) = p.names(action);
        let icon = match (symbol(&action.icon), self.picture(&action.icon)) {
            (Some(i), _) => row().center().size(24., 20.).child(glyph(i, t.pick(15., 16.), t.ink())),
            (_, Some(e)) => e,
            _ => el().size(0., 20.),
        };
        let key = format!("open{n}");
        let open = move |s: &mut Model, _: &mut Tx| {
            if let Some(p) = &s.preview {
                s.search.open_preview(p, n)
            }
        };
        let e = match t {
            Swift(t) => {
                let label = text(place).font(font(12., 15., 500.)).color(t.primary);
                let e = row().h(28.).pl(5.).pr(9.).gap(5.).center_y().child(icon).child(label);
                let e = swift::quiet_button(e, t).fill(t.control).hover_fill(t.control.alpha(t.control.a * 1.5));
                let e = swift::button::focus_ring(e, t).keyboard_focus_only();
                rune_headless::Button::new(e).label(name.clone()).on_press(open).build().key(key)
            }
            Shadcn(t) => button::button(key, place)
                .name(name.clone())
                .variant(button::Variant::Outline)
                .size(button::Size::Sm)
                .leading(icon)
                .on_press(open)
                .build(t),
        };
        e.help(name)
    }

    fn passage(&self, p: &Preview, t: &Skin) -> El {
        let page = col().w_full().grow(1.).min_h(0.);
        let Some(passage) = &p.passage else {
            let page = page.center().role("group").label("Loading");
            return if p.since.elapsed() < PATIENCE { page } else { page.child(t.spinner()) };
        };
        if passage.messages.is_empty() {
            let why = if passage.note.is_empty() { "Open it to read it." } else { &passage.note };
            return page.child(nothing(&lucide::FILE_TEXT, "Nothing to show", why, t).build());
        }
        let parts = passage.messages.iter().zip(&self.prose).enumerate();
        let parts = parts.map(|(i, (m, prose))| {
            let e = if m.skipped > 0 { gap(p.gap(m.skipped), t) } else { message(p, i, m, prose, t) };
            e.key(format!("message{i}"))
        });
        let messages = col()
            .key(format!("{PASSAGE}{}", self.panes))
            .w_full()
            .grow(1.)
            .min_h(0.)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(col().w_full().py(8.).children(parts));
        page.children(p.bar().map(|words| counter(p, words, t))).child(messages)
    }
}

/// Which match this is, and the buttons to go to the others.
fn counter(p: &Preview, words: String, t: &Skin) -> El {
    let words = text(words).font(t.detail()).color(t.quiet()).font_features([(*b"tnum", 1)]).wrap().grow(1.).min_w(0.);
    let mut e = row().w_full().min_h(32.).pl(16.).pr(10.).gap(2.).center_y().child(words);
    if p.places().len() > 1 {
        let back = |s: &mut Model, _: &mut Tx| s.step(-1);
        let next = |s: &mut Model, _: &mut Tx| s.step(1);
        e = e
            .child(icon_button("previous", &lucide::CHEVRON_UP, "Previous match", "⇧⌘G", false, t, back))
            .child(icon_button("next", &lucide::CHEVRON_DOWN, "Next match", "⌘G", false, t, next));
    }
    e
}

/// A line where messages are left out.
fn gap(count: String, t: &Skin) -> El {
    let name = format!("{count} left out");
    let line = || el().grow(1.).h(1.).fill(t.rule());
    let count = text(count).font(font(11., 14., 400.)).color(t.quiet()).font_features([(*b"tnum", 1)]);
    let e = row().w_full().px(16.).py(8.).gap(8.).center_y();
    e.child(line()).child(count).child(line()).role("group").label(name)
}

fn message(p: &Preview, i: usize, m: &Message, prose: &Prose, t: &Skin) -> El {
    let (ink, mono) = (if m.hit { t.ink() } else { t.quiet() }, 12.);
    let (style, mut spans, mut links, mut strikes) = (t.pick(font(13., 18.5, 400.), text_sm(400.)), vec![], vec![], vec![]);
    for (n, (at, s)) in prose.styles.iter().enumerate() {
        let mut span = Span::new(at.start, at.end);
        span.italic = s.italic;
        if s.bold || s.heading {
            span = span.bold();
        }
        if s.code {
            span = span.mono().size(mono);
        } else if s.heading {
            span = span.size(t.pick(13., 14.));
        }
        if s.faint {
            span = span.color(ink.alpha(0.5 * ink.a));
        }
        if let Some(url) = &s.link {
            span = match t {
                Swift(t) => span.color(t.accent),
                Shadcn(_) => span.underline(ink.alpha(0.4)),
            };
            let over = LinkPaint::new().underline(t.pick(t.bar(), ink));
            links.push(Link::new(at.clone(), format!("link{n}")).href(url).hover(over).help(url));
        }
        if s.strike {
            strikes.push((at.start, at.end, None));
        }
        spans.push(span);
    }
    let words = text(prose.text.clone())
        .font(style)
        .color(ink)
        .wrap_anywhere()
        .spans(spans)
        .strikes(strikes)
        .text_highlights(prose.marks.iter().map(|m| mark(m, t)))
        .selectable(true);
    let words = links.into_iter().fold(words, El::link);
    let mut e = col().w_full().pl(16.).pr(14.).py(7.).gap(3.);
    if let Some(speaker) = p.speaker(i) {
        let label = text(speaker.to_string()).font(t.pick(swift::HEADING, text_xs(weight::MEDIUM))).color(t.ink());
        let time = text(when(m.when)).font(font(11., 14., 400.)).color(t.quiet());
        e = e.child(row().gap(6.).center_y().child(label).child(time));
    }
    e = e.child(words.w_full());
    if p.current(i) {
        let bar = el().absolute(0., 0.).w(3.).h_full().fill(t.bar());
        e = e.fill(t.hover()).child(bar);
    }
    unfaded(e)
}
