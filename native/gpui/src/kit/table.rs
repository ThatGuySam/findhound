//! Rows and columns. All rows share the widths of the table's columns.
use super::*;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, Pixels, RenderOnce, SharedString, Window,
    div, prelude::*, px,
};

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Center,
    Right,
}

/// Takes an equal part of the free width unless told otherwise.
#[derive(Clone)]
pub struct Column {
    title: SharedString,
    width: Option<Pixels>,
    share: f32,
    side: Side,
    strong: bool,
}
pub fn column(title: impl Into<SharedString>) -> Column {
    Column {
        title: title.into(),
        width: None,
        share: 1.,
        side: Side::Left,
        strong: false,
    }
}
impl Column {
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
    /// How much of the free width it takes, compared to the others.
    pub fn share(mut self, share: f32) -> Self {
        self.share = share;
        self
    }
    pub fn center(mut self) -> Self {
        self.side = Side::Center;
        self
    }
    /// For numbers and actions.
    pub fn right(mut self) -> Self {
        self.side = Side::Right;
        self
    }
    /// Medium text, for the column that names the row.
    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }
}

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
pub struct TableRow {
    id: ElementId,
    cells: Vec<(usize, AnyElement)>,
    selected: bool,
    click: Option<Click>,
}
pub fn table_row(id: impl Into<ElementId>) -> TableRow {
    TableRow {
        id: id.into(),
        cells: vec![],
        selected: false,
        click: None,
    }
}
impl TableRow {
    pub fn cell(self, cell: impl IntoElement) -> Self {
        self.span(1, cell)
    }
    /// A cell that fills this many columns.
    pub fn span(mut self, columns: usize, cell: impl IntoElement) -> Self {
        self.cells.push((columns, cell.into_any_element()));
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    pub fn on_click(mut self, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.click = Some(Box::new(run));
        self
    }
}

#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    columns: Vec<Column>,
    header: bool,
    rows: Vec<TableRow>,
    footer: Vec<TableRow>,
    caption: Option<AnyElement>,
    min_width: Option<Pixels>,
}
pub fn table(id: impl Into<ElementId>, columns: impl IntoIterator<Item = Column>) -> Table {
    Table {
        id: id.into(),
        columns: columns.into_iter().collect(),
        header: true,
        rows: vec![],
        footer: vec![],
        caption: None,
        min_width: None,
    }
}
impl Table {
    pub fn without_header(mut self) -> Self {
        self.header = false;
        self
    }
    pub fn row(mut self, row: TableRow) -> Self {
        self.rows.push(row);
        self
    }
    pub fn rows(mut self, rows: impl IntoIterator<Item = TableRow>) -> Self {
        self.rows.extend(rows);
        self
    }
    /// A row at the end, such as a total.
    pub fn footer(mut self, row: TableRow) -> Self {
        self.footer.push(row);
        self
    }
    pub fn caption(mut self, caption: impl IntoElement) -> Self {
        self.caption = Some(caption.into_any_element());
        self
    }
    /// It scrolls sideways in a place with less room than this.
    pub fn min_width(mut self, width: Pixels) -> Self {
        self.min_width = Some(width);
        self
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Head,
    Body,
    Foot,
}

#[derive(IntoElement)]
struct Line {
    row: TableRow,
    columns: std::rc::Rc<Vec<Column>>,
    kind: Kind,
    border: bool,
}

impl RenderOnce for Line {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.row.id;
        let focus = own_focus(id.clone(), window, cx);
        let (state, now) = feel(id.clone(), Some(&focus), window, cx);
        let t = cx.theme().clone();
        let c = &t.color;
        let live = self.row.click.is_some();
        let swift = t.swift();
        // shadcn lights up every row, macOS only those that do something.
        let lit = self.kind == Kind::Body && now.over && (live || !swift);
        let half = c.muted.opacity(0.5);
        let background = match (self.kind, self.row.selected, lit) {
            (Kind::Foot, _, _) => t.pick(clear(), half),
            (_, true, _) => t.pick(c.picked, c.muted),
            (_, _, true) => t.pick(c.hover, half),
            _ => clear(),
        };
        let background = match swift {
            true => background,
            false => toward(id.clone(), "bg", background, t.quick(), window, cx),
        };
        let text = if self.kind == Kind::Head {
            t.pick(t.text.xs, t.text.sm)
        } else {
            t.text.sm
        };
        let mut next = 0;
        let cells = self
            .row
            .cells
            .into_iter()
            .enumerate()
            .map(|(i, (span, cell))| {
                let end = (next + span).min(self.columns.len());
                let spanned = &self.columns[next.min(end)..end];
                next = end;
                let share: f32 = spanned
                    .iter()
                    .filter(|c| c.width.is_none())
                    .map(|c| c.share)
                    .sum();
                let fixed: Pixels = spanned.iter().filter_map(|c| c.width).sum();
                let side = spanned.first().map_or(Side::Left, |c| c.side);
                let strong = spanned.first().is_some_and(|c| c.strong);
                let role = match self.kind {
                    Kind::Head => gpui::Role::ColumnHeader,
                    _ => gpui::Role::Cell,
                };
                div()
                    .id(i)
                    .role(role)
                    .relative()
                    .flex()
                    .items_center()
                    .min_w_0()
                    .flex_basis(fixed)
                    .flex_grow(share)
                    .flex_shrink(if share > 0. { 1. } else { 0. })
                    .px(px(8.))
                    .py(px(t.pick(4., 8.)))
                    .overflow_hidden()
                    .map(|el| match side {
                        Side::Left => el,
                        Side::Center => el.justify_center(),
                        Side::Right => el.justify_end(),
                    })
                    .when(strong && self.kind == Kind::Body && !swift, |el| {
                        el.font_weight(MEDIUM)
                    })
                    .child(cell)
            });
        let base = div()
            .id(id)
            .role(gpui::Role::Row)
            .relative()
            .flex()
            .items_center()
            .w_full()
            .min_h(px(match self.kind {
                Kind::Head => t.pick(26., 40.),
                _ => t.pick(28., 36.),
            }))
            .text_size(text.size)
            .line_height(text.line)
            .whitespace_nowrap()
            .map(|el| match self.kind {
                Kind::Head => el
                    .font_weight(MEDIUM)
                    .text_color(t.pick(c.muted_foreground, c.foreground)),
                Kind::Body => el.aria_selected(self.row.selected),
                Kind::Foot => el.font_weight(MEDIUM),
            })
            .child(plate(t.pick(t.radius.sm, px(0.))).bg(background))
            .children(cells)
            .when(!live && self.kind == Kind::Body, |el| el.feel(&state))
            .when_some(self.row.click, |el, click| {
                el.track_focus(&focus).feel(&state).on_click(click)
            })
            // Inside the row, as the table cuts off what sticks out.
            .when(live && now.ring, |el| {
                let ring = plate(t.pick(t.radius.sm, px(0.))).border(c.ring);
                el.child(ring.border_widths(gpui::Edges::all(px(2.))))
            });
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(base)
            .when(self.border, |el| el.child(separator()))
    }
}

impl RenderOnce for Table {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let columns = std::rc::Rc::new(self.columns);
        let line = |row: TableRow, kind: Kind, border: bool| Line {
            row,
            columns: columns.clone(),
            kind,
            border,
        };
        let head = self.header.then(|| {
            let titles = columns.iter().map(|c| c.title.clone());
            line(
                titles.fold(table_row("head"), TableRow::cell),
                Kind::Head,
                true,
            )
        });
        let last = self.rows.len().saturating_sub(1);
        let foot = !self.footer.is_empty();
        let count = self.rows.len();
        let rows = self.rows.into_iter().enumerate();
        let body = rows.map(|(i, row)| line(row, Kind::Body, !t.swift() && i < last));
        let swift = t.swift();
        let foot = foot.then(|| {
            div()
                .w_full()
                .when(swift, |el| el.pt(px(4.)))
                .child(separator())
                .children(
                    self.footer
                        .into_iter()
                        .map(|row| line(row, Kind::Foot, false)),
                )
        });
        let caption = self.caption.map(|caption| {
            div()
                .w_full()
                .mt(px(t.pick(10., 16.)))
                .text_center()
                .text_color(t.color.muted_foreground)
                .text_size(t.pick(t.text.xs, t.text.sm).size)
                .child(caption)
        });
        let all = div()
            .flex()
            .flex_col()
            .w_full()
            .when_some(self.min_width, |el, width| el.min_w(width))
            .children(head)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .when(swift && self.header, |el| el.pt(px(4.)))
                    .children(body),
            )
            .children(foot);
        div()
            .id(self.id)
            .role(gpui::Role::Table)
            .aria_row_count(count)
            .aria_column_count(columns.len())
            .w_full()
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .child(div().id("scroll").w_full().overflow_x_scroll().child(all))
            .children(caption)
    }
}
