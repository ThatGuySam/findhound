use super::*;
use rune::{Anim, AnimExt, LiveRegion, ScrollFade, ScrollSpec, Span, Tx, col, el, row, text};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    Highlighted,
    Added,
    Removed,
}
/// One line of code.
#[derive(Clone, Debug, Default)]
pub struct Line {
    text: String,
    mark: Mark,
    inks: Vec<Span>,
}
pub fn code_line(s: impl Into<String>) -> Line {
    Line { text: s.into(), ..Line::default() }
}
impl Line {
    pub fn mark(mut self, m: Mark) -> Self {
        self.mark = m;
        self
    }
    /// Colors part of the line, for syntax colors.
    pub fn ink(mut self, part: Range<usize>, c: Color) -> Self {
        self.inks.push(Span::new(part.start, part.end).color(c));
        self
    }
}
pub struct CodeBlock {
    key: String,
    lines: Vec<Line>,
    title: Option<(Option<&'static Icon>, String)>,
    footer: Option<El>,
    actions: Vec<El>,
    numbers: Option<usize>,
    small: bool,
    destructive: bool,
    wrap: bool,
    max_h: Option<f32>,
}
/// Code in a box. `code` may have several lines.
pub fn code_block(key: impl Into<String>, code: &str) -> CodeBlock {
    code_block_lines(key, code.trim_end_matches('\n').split('\n').map(code_line))
}
pub fn code_block_lines(key: impl Into<String>, lines: impl IntoIterator<Item = Line>) -> CodeBlock {
    CodeBlock {
        key: key.into(),
        lines: lines.into_iter().collect(),
        title: None,
        footer: None,
        actions: vec![],
        numbers: None,
        small: false,
        destructive: false,
        wrap: false,
        max_h: None,
    }
}
impl CodeBlock {
    /// A header with the file's name. Actions move into it.
    pub fn title(mut self, s: impl Into<String>) -> Self {
        self.title = Some((None, s.into()));
        self
    }
    pub fn title_icon(mut self, i: &'static Icon, s: impl Into<String>) -> Self {
        self.title = Some((Some(i), s.into()));
        self
    }
    pub fn footer(mut self, e: El) -> Self {
        self.footer = Some(e);
        self
    }
    /// Usually a [`copy_button`]. Without a title, they float at the top and show on hover.
    pub fn actions(mut self, all: impl IntoIterator<Item = El>) -> Self {
        self.actions = all.into_iter().collect();
        self
    }
    /// Numbers the lines, starting at `first`.
    pub fn line_numbers(mut self, first: usize) -> Self {
        self.numbers = Some(first);
        self
    }
    pub fn small(mut self, on: bool) -> Self {
        self.small = on;
        self
    }
    pub fn destructive(mut self, on: bool) -> Self {
        self.destructive = on;
        self
    }
    /// Wraps long lines in place of scrolling sideways.
    pub fn wrap(mut self, on: bool) -> Self {
        self.wrap = on;
        self
    }
    /// Scrolls when the code is taller.
    pub fn max_h(mut self, h: f32) -> Self {
        self.max_h = Some(h);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let side = if self.small { 12. } else { 16. };
        let (size, line) = if self.small { (12., 19.5) } else { (14., 22.75) };
        let style = TextStyle::new(size, weight::REGULAR).lh(line).mono();
        let ink = if self.destructive { t.destructive } else { t.foreground };
        let digits = self.numbers.map(|n| (n + self.lines.len()).saturating_sub(1).to_string().len());
        let gutter = digits.map_or(0., |d| (d as f32 * size * 0.6).ceil().max(24.));
        let scope = self.key.clone();
        let rows: Vec<El> = self.lines.into_iter().enumerate().map(|(i, l)| {
            let (fill, sign) = match l.mark {
                Mark::None => (t.muted.alpha(0.), None),
                Mark::Highlighted => (t.muted, None),
                Mark::Added => (t.muted, Some(("+", t.muted_foreground))),
                Mark::Removed => (t.destructive.alpha(0.1), Some(("−", t.destructive))),
            };
            let code = if l.text.is_empty() { " ".into() } else { l.text };
            let code = text(code).font(style).color(ink).spans(l.inks).selectable(true);
            let code = if self.wrap { code.wrap().grow(1.).min_w(0.) } else { code };
            let mut e = row().px(side).gap(12.).min_h(line).fill(fill).items_start();
            if let Some((s, c)) = sign {
                e = e.child(text(s).font(style).color(c).absolute(4., 0.).a11y_hidden());
            }
            if let Some(first) = self.numbers {
                let n = text((first + i).to_string()).font(style).color(t.muted_foreground);
                e = e.child(row().w(gutter).justify_end().child(n).a11y_hidden());
            }
            e.child(code)
        }).collect();
        let (top, bottom) = if self.small { (6., 8.) } else { (8., 8.) };
        let pad_top = if self.title.is_some() { top } else { side };
        let pad_bottom = if self.footer.is_some() { bottom } else { side };
        let content = col().pt(pad_top).pb(pad_bottom).children(rows);
        let content = if self.wrap { content.w_full() } else { content.grow(1.) };
        // The fade shows that a line goes on past the edge.
        let view = if self.wrap { col() } else { row() };
        let mut view = view.key(format!("{scope}-code")).w_full().min_w(0.).min_h(0.).child(content);
        view = match (self.max_h, self.wrap) {
            (None, true) => view,
            (None, false) => view.scroll_x().scroll_fade(ScrollFade::feather(40.)),
            (Some(h), true) => view.max_h(h).scroll(ScrollSpec { stick_bottom: false }).scroll_fade(ScrollFade::feather(40.)),
            (Some(h), false) => view.max_h(h).scroll_xy().scroll_fade(ScrollFade::feather(40.)),
        };
        // The code always reads left to right.
        view = view.dir(rune::Direction::Ltr).focusable(true).no_focus_ring().label("Code");
        let line_color = match (self.destructive, t.dark) {
            (true, dark) => t.destructive.alpha(if dark { 0.4 } else { 0.3 }),
            _ => t.input,
        };
        let mut e = col().key(self.key).w_full().min_w(0.).radius(radius::LG).border(1., line_color)
            .hover_group().focus_visible_within_ring(3., 0., t.ring.alpha(0.5));
        if t.dark && !self.destructive {
            e = e.fill(t.input.alpha(0.045));
        }
        let floating = self.title.is_none();
        let mut actions = (!self.actions.is_empty()).then(|| row().center_y().gap(4.).children(self.actions));
        if let Some((icon, name)) = self.title {
            let (style, mark) =
                if self.small { (text_xs(weight::MEDIUM), 14.) } else { (text_sm(weight::MEDIUM), 16.) };
            let mut head = row().w_full().min_w(0.).center_y().gap(8.).px(side).pt(side);
            let mut words = row().grow(1.).min_w(0.).center_y().gap(6.);
            if let Some(i) = icon {
                words = words.child(glyph(i, mark, ink));
            }
            head = head.child(words.child(text(name).font(style).color(ink).truncate().shrink()));
            e = e.child(head.children(actions.take().map(|a| a.my(-4.).mr(-6.))));
        }
        e = e.child(col().w_full().min_w(0.).min_h(0.).clip_rounded(radius::LG).child(view));
        if let Some(f) = self.footer {
            e = e.child(row().w_full().min_w(0.).center_y().gap(8.).px(side).pb(side).child(f));
        }
        if let (true, Some(a)) = (floating, actions) {
            let at = if self.small { 8. } else { 12. };
            let back = row().radius(radius::MD).fill(t.background).border(1., t.foreground.alpha(0.1)).child(a);
            e = e.child(
                back.pin(None, Some(at), Some(at), None)
                    .group_opacity(0., 1.).group_motion(EASE, EASE).group_focus_within(scope),
            );
        }
        e
    }
}
/// Copies `value` and shows a check for 2 seconds. Keep `copied` in the app; `set` gets its
/// new value.
pub fn copy_button<S: 'static>(
    key: impl Into<String>, value: impl Into<String>, copied: bool, set: impl Fn(&mut S, bool, &mut Tx) + 'static,
    t: &Theme,
) -> El {
    use super::button::{Size, Variant, icon_button};
    let (key, value, set) = (key.into(), value.into(), std::rc::Rc::new(set));
    let over = set.clone();
    let (icon, name) = if copied { (&lucide::CHECK, "Copied") } else { (&lucide::COPY, "Copy") };
    let press = move |s: &mut S, tx: &mut Tx| {
        tx.copy(value.clone());
        tx.announce("Copied", LiveRegion::Polite);
        set(s, true, tx);
    };
    // Nothing shows here. Its opacity ends 2 seconds after a copy, which turns the icon back.
    let wait = if copied { Anim::INSTANT.delay(2.).completion(1) } else { Anim::INSTANT };
    let clock = el().key(format!("{key}-clock")).absolute(0., 0.).w(1.).h(1.).a11y_hidden().inert()
        .opacity(if copied { 0.5 } else { 1. }).opacity_motion(wait)
        .on_anim_complete(move |s: &mut S, _, done, tx| if done { over(s, false, tx) });
    let b = icon_button(key, icon, name).variant(Variant::Ghost).size(Size::IconXs).on_press(press);
    row().child(b.build(t)).child(clock)
}
/// Quiet text for a footer.
pub fn code_note(s: impl Into<String>, t: &Theme) -> El {
    text(s.into()).font(text_xs(weight::REGULAR)).color(t.muted_foreground)
}
