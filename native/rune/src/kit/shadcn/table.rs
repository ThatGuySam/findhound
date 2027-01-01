use super::*;
use rune::{Align, ScrollSpec, Tx, col, el, row, text};
use rune_headless as head;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Width {
    Fixed(f32),
    Share(f32),
}
/// A column: its heading, width and side. It takes an equal share of the room unless told.
pub struct Column {
    head: Cell,
    width: Width,
    align: Align,
    check: bool,
}
pub fn column(head: impl Into<Cell>) -> Column {
    Column { head: head.into(), width: Width::Share(1.), align: Align::Start, check: false }
}
/// A narrow column for checkboxes. `head` is the one that selects all.
pub fn check_column(head: El) -> Column {
    Column { check: true, ..column(head) }.width(24.)
}
impl Column {
    /// Points, with the 8 on both sides.
    pub fn width(mut self, points: f32) -> Self {
        self.width = Width::Fixed(points);
        self
    }
    /// How much of the free room it gets, next to the others' 1.
    pub fn share(mut self, parts: f32) -> Self {
        self.width = Width::Share(parts);
        self
    }
    pub fn end(mut self) -> Self {
        self.align = Align::End;
        self
    }
    pub fn center(mut self) -> Self {
        self.align = Align::Center;
        self
    }
}
enum Inside {
    Text(String),
    El(El),
}
/// Text, or any element.
pub struct Cell {
    inside: Inside,
    medium: bool,
    quiet: bool,
    span: usize,
}
impl From<&str> for Cell {
    fn from(s: &str) -> Self {
        s.to_string().into()
    }
}
impl From<String> for Cell {
    fn from(s: String) -> Self {
        Cell { inside: Inside::Text(s), medium: false, quiet: false, span: 1 }
    }
}
impl From<El> for Cell {
    fn from(e: El) -> Self {
        Cell { inside: Inside::El(e), medium: false, quiet: false, span: 1 }
    }
}
pub fn cell(inside: impl Into<Cell>) -> Cell {
    inside.into()
}
impl Cell {
    pub fn medium(mut self) -> Self {
        self.medium = true;
        self
    }
    /// In muted-foreground.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }
    /// Takes the place of this many columns.
    pub fn span(mut self, columns: usize) -> Self {
        self.span = columns;
        self
    }
}
pub struct Row {
    key: String,
    cells: Vec<Cell>,
    selected: bool,
    open: bool,
    acts: head::Acts,
}
/// `key` must be unique in the table.
pub fn line(key: impl Into<String>, cells: impl IntoIterator<Item = Cell>) -> Row {
    let cells = cells.into_iter().collect();
    Row { key: key.into(), cells, selected: false, open: false, acts: head::Acts::new() }
}
impl Row {
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }
    /// Keeps the hover color, for while a menu of the row is open.
    pub fn open(mut self, on: bool) -> Self {
        self.open = on;
        self
    }
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }
}
pub struct Table {
    key: String,
    label: Option<String>,
    columns: Vec<Column>,
    rows: Vec<Row>,
    footer: Vec<Row>,
    caption: Option<String>,
    empty: Option<String>,
    min_w: Option<f32>,
}
pub fn table(key: impl Into<String>, columns: impl IntoIterator<Item = Column>) -> Table {
    Table {
        key: key.into(),
        label: None,
        columns: columns.into_iter().collect(),
        rows: vec![],
        footer: vec![],
        caption: None,
        empty: None,
        min_w: None,
    }
}
impl Table {
    /// Names the table for screen readers. The caption does if there is one.
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
    pub fn rows(mut self, rows: impl IntoIterator<Item = Row>) -> Self {
        self.rows.extend(rows);
        self
    }
    /// A row below the rest, on muted.
    pub fn footer(mut self, r: Row) -> Self {
        self.footer.push(r);
        self
    }
    /// Centered under the table.
    pub fn caption(mut self, s: impl Into<String>) -> Self {
        self.caption = Some(s.into());
        self
    }
    /// Shown in a tall row when there are no rows.
    pub fn empty(mut self, s: impl Into<String>) -> Self {
        self.empty = Some(s.into());
        self
    }
    /// Scrolls sideways in less room than this.
    pub fn min_width(mut self, points: f32) -> Self {
        self.min_w = Some(points);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let layout: Vec<_> = self.columns.iter().map(|c| (c.width, c.align, c.check)).collect();
        let heads = self.columns.into_iter().map(|c| c.head).collect();
        let under = |e: El| e.border_sides([0., 0., 1., 0.], t.border).border_layout();
        let lit = |e: El| eased(e.hover_fill(t.muted.alpha(0.5)));
        let head = cells(heads, &layout, true, true, t).key("head");
        let mut body = col().w_full().child(lit(under(head::table::aria_row(head, None, Some(1), None))));
        let (count, feet) = (self.rows.len(), self.footer.len());
        if let (0, Some(s)) = (count, self.empty) {
            let s = text(s).font(text_sm(weight::REGULAR)).color(t.foreground);
            body = body.child(row().key("empty").w_full().h(96.).center().child(s));
        }
        for (i, r) in self.rows.into_iter().enumerate() {
            let press = !r.acts.is_empty();
            let mut e = cells(r.cells, &layout, false, false, t).fill(t.muted.alpha(0.));
            // A layer, so that selecting fades as hovering does.
            let on = if r.selected { 1. } else { 0. };
            let tint = el().pin(Some(0.), Some(0.), Some(0.), Some(0.)).fill(t.muted).a11y_hidden();
            e = e.child(tint.key("selected").paint_order(-1).opacity(on).opacity_motion(EASE));
            if !r.selected {
                e = lit(e);
            }
            if r.open {
                e = e.fill(t.muted.alpha(0.5));
            }
            if i + 1 < count {
                e = under(e);
            }
            if press {
                e = r.acts.apply(e.focusable(true).focus_ring(2., -2., t.ring.alpha(0.5)), true);
            }
            body = body.child(head::table::aria_row(e, Some(r.selected), Some(i + 2), None).key(r.key));
        }
        for (i, r) in self.footer.into_iter().enumerate() {
            let mut e = cells(r.cells, &layout, true, false, t);
            if i == 0 {
                e = e.border_sides([1., 0., if feet > 1 { 1. } else { 0. }, 0.], t.border);
                e = e.border_layout();
            } else if i + 1 < feet {
                e = under(e);
            }
            let e = el().w_full().fill(t.muted.alpha(0.5)).child(lit(e.w_full()));
            body = body.child(head::table::aria_row(e, None, Some(count + i + 2), None).key(r.key));
        }
        if let Some(w) = self.min_w {
            body = el().w_full().child(body.min_w(w)).key("scroll").scroll_x();
        }
        let name = self.label.or(self.caption.clone());
        let total = count + feet + 1;
        let role = head::TableRole::Table;
        let body = head::table::aria_table(body, role, name.as_deref(), Some(total), Some(layout.len()));
        let mut e = col().w_full().key(self.key).child(body);
        if let Some(s) = self.caption {
            let s = text(s).font(text_sm(weight::REGULAR)).color(t.muted_foreground);
            e = e.child(s.wrap().align(Align::Center).w_full().mt(16.));
        }
        e
    }
}
fn cells(cells: Vec<Cell>, layout: &[(Width, Align, bool)], medium: bool, head: bool, t: &Theme) -> El {
    let mut e = row().w_full().items_stretch();
    let mut at = 0;
    for c in cells {
        let taken = &layout[at.min(layout.len())..(at + c.span).min(layout.len())];
        let (mut fixed, mut share) = (0., 0.);
        for (w, ..) in taken {
            match w {
                Width::Fixed(p) => fixed += p,
                Width::Share(s) => share += s,
            }
        }
        let (align, check) = taken.first().map_or((Align::Start, false), |c| (c.1, c.2));
        let name = match &c.inside {
            Inside::Text(s) => Some(s.clone()),
            Inside::El(_) => None,
        };
        let inside = match c.inside {
            Inside::Text(s) => {
                let bold = if medium || c.medium { weight::MEDIUM } else { weight::REGULAR };
                let ink = if c.quiet { t.muted_foreground } else { t.foreground };
                text(s).font(text_sm(bold)).color(ink).truncate().shrink()
            }
            Inside::El(e) => e,
        };
        let mut one = row().center_y().pl(8.).pr(if check { 0. } else { 8. });
        one = if head { one.h(40.) } else { one.py(8.) };
        one = match align {
            Align::End => one.justify_end(),
            Align::Center => one.justify_center(),
            _ => one,
        };
        one = if share > 0. { one.grow(share).flex_basis(fixed).min_w(0.) } else { one.w(fixed) };
        one = one.child(inside);
        at += 1;
        e = e.child(if head {
            head::table::aria_column_header(one, name.unwrap_or_default(), None, Some(at))
        } else {
            head::table::aria_cell(one, false, Some(at), (c.span > 1).then_some(c.span))
        });
        at += c.span - 1;
    }
    e
}
