use super::{super::lucide, *};
use head::{SortDir, TableRole};
use rune::{col, el, text};
use std::rc::Rc;

pub struct Column {
    id: String,
    title: String,
    width: Option<f32>,
    trailing: bool,
    sorts: bool,
}
/// A column that takes the room the others leave.
pub fn column(id: impl Into<String>, title: impl Into<String>) -> Column {
    Column { id: id.into(), title: title.into(), width: None, trailing: false, sorts: false }
}
impl Column {
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    /// Lines up at the right, as for numbers.
    pub fn trailing(mut self) -> Self {
        self.trailing = true;
        self
    }
    /// A press on its title sorts by it.
    pub fn sorts(mut self) -> Self {
        self.sorts = true;
        self
    }
    fn place(&self, e: El) -> El {
        let e = match self.width {
            Some(w) => e.w(w),
            None => e.grow(1.).min_w(0.).flex_basis(0.),
        };
        if self.trailing { e.justify_end() } else { e }
    }
}
type OnSort<S> = Rc<dyn Fn(&mut S, &str, SortDir, &mut Tx)>;
type OnSelect<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;
pub struct Table<S> {
    key: String,
    label: String,
    columns: Vec<Column>,
    rows: Vec<(String, Vec<String>)>,
    sort: Option<(String, SortDir)>,
    selected: Option<String>,
    on_sort: Option<OnSort<S>>,
    on_select: Option<OnSelect<S>>,
}
/// A macOS table with a header, every other row tinted and one selected row. The app keeps the
/// order and the selection, and passes the rows in that order.
pub fn table<S: 'static>(key: impl Into<String>, label: impl Into<String>) -> Table<S> {
    Table {
        key: key.into(),
        label: label.into(),
        columns: vec![],
        rows: vec![],
        sort: None,
        selected: None,
        on_sort: None,
        on_select: None,
    }
}
impl<S: 'static> Table<S> {
    pub fn column(mut self, c: Column) -> Self {
        self.columns.push(c);
        self
    }
    /// One text for each column.
    pub fn row<T: Into<String>>(
        mut self,
        id: impl Into<String>,
        cells: impl IntoIterator<Item = T>,
    ) -> Self {
        self.rows.push((id.into(), cells.into_iter().map(Into::into).collect()));
        self
    }
    /// The column it is sorted by now.
    pub fn sort(mut self, column: impl Into<String>, dir: SortDir) -> Self {
        self.sort = Some((column.into(), dir));
        self
    }
    pub fn selected(mut self, id: Option<&str>) -> Self {
        self.selected = id.map(Into::into);
        self
    }
    /// Gets the column and the direction to sort in. The same column turns around.
    pub fn on_sort(mut self, f: impl Fn(&mut S, &str, SortDir, &mut Tx) + 'static) -> Self {
        self.on_sort = Some(Rc::new(f));
        self
    }
    pub fn on_select(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let (paper, other) = if t.dark {
            (rgb(0x1e1e1e), Color::WHITE.alpha(0.05))
        } else {
            (Color::WHITE, rgb(0xf4f5f5))
        };
        let sort = self.sort.as_ref().map(|s| (&*s.0, s.1));
        let mut header = row().w_full().h(28.).px(4.).center_y();
        for (i, c) in self.columns.iter().enumerate() {
            let now = sort.filter(|s| s.0 == c.id).map(|s| s.1);
            let weight = if now.is_some() { 600. } else { 500. };
            let ink = if now.is_some() { t.primary } else { t.secondary };
            let name = text(c.title.clone()).font(font(11., 14., weight)).color(ink).truncate().shrink();
            let mut cell = c.place(row().h_full().px(8.).gap(4.).center_y()).child(name);
            if let Some(dir) = now {
                let arrow = if dir.is_ascending() { &lucide::CHEVRON_UP } else { &lucide::CHEVRON_DOWN };
                cell = if c.trailing { cell } else { cell.child(row().grow(1.)) };
                cell = cell.child(glyph(arrow, 11., t.secondary));
            }
            if i > 0 {
                cell = cell.child(el().w(1.).h(16.).absolute(0., 6.).fill(t.line));
            }
            if let (true, Some(f)) = (c.sorts, self.on_sort.clone()) {
                let (id, dir) = (c.id.clone(), head::table::next_sort(sort, &c.id));
                cell = cell
                    .key(format!("{}-sort-{id}", self.key))
                    .focusable(true)
                    .press_fill(t.control)
                    .press_motion(Curve::Instant, Curve::Instant)
                    .on_press(move |s: &mut S, tx: &mut Tx| f(s, &id, dir, tx));
            }
            header = header.child(head::table::aria_column_header(cell, c.title.clone(), now, Some(i + 1)));
        }
        let mut body = col().w_full().role("rowgroup").focus_group().focus_follows();
        let (count, columns) = (self.rows.len(), self.columns.len());
        for (n, (id, cells)) in self.rows.into_iter().enumerate() {
            let on = self.selected.as_ref() == Some(&id);
            let fill = match (on, n % 2) {
                (true, _) => t.accent,
                (_, 1) => other,
                _ => Color::TRANSPARENT,
            };
            let ink = if on { Color::WHITE } else { t.primary };
            let mut line = row().w_full().h(24.).px(4.).center_y().fill(fill).motion(rune::Spring::NONE);
            for (i, (c, s)) in self.columns.iter().zip(cells).enumerate() {
                let s = text(s).font(menu::BODY).color(ink).truncate().shrink();
                let cell = c.place(row().px(8.)).child(s);
                line = line.child(head::table::aria_cell(cell, true, Some(i + 1), None));
            }
            line = line.key(format!("{}-row-{id}", self.key));
            if let Some(f) = self.on_select.clone() {
                line = line
                    .focusable(true)
                    .no_focus_ring()
                    .on_press(move |s: &mut S, tx: &mut Tx| f(s, &id, tx));
            }
            body = body.child(head::table::aria_row(line, Some(on), Some(n + 2), None));
        }
        let header = head::table::aria_row(header, None, Some(1), None);
        let e = soft(col().w_full(), 6.).clip_rounded(6.).fill(paper).border(0.5, t.line.alpha(0.16));
        let e = e.child(header).child(divider::divider(t)).child(body);
        head::table::aria_table(e, TableRole::Grid, Some(&self.label), Some(count + 1), Some(columns))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};

    #[derive(Default)]
    struct App {
        on: String,
        sort: Option<(String, SortDir)>,
    }
    fn view(s: &App, _: &mut Cx<App>) -> El {
        let mut t = table("t", "Files")
            .column(column("name", "Name").sorts())
            .row("a", ["A"])
            .row("b", ["B"])
            .selected(Some(&s.on))
            .on_sort(|s: &mut App, id, dir, _| s.sort = Some((id.into(), dir)))
            .on_select(|s: &mut App, id, _| s.on = id.into());
        if let Some((id, dir)) = &s.sort {
            t = t.sort(id.clone(), *dir);
        }
        t.build(&Theme::new(false, Color::BLACK))
    }
    #[test]
    fn titles_sort_and_arrows_select() {
        let mut rt = Runtime::new(App::default(), view, (300., 200.), Env::new(true, 1.));
        rt.frame(0.);
        let click = |rt: &mut Runtime<App>, y| {
            rt.pointer_down(20., y);
            rt.pointer_up(20., y);
            rt.frame(0.1);
        };
        click(&mut rt, 10.);
        assert_eq!(rt.state.sort, Some(("name".into(), SortDir::Ascending)));
        click(&mut rt, 10.);
        assert_eq!(rt.state.sort, Some(("name".into(), SortDir::Descending)));
        click(&mut rt, 40.);
        assert_eq!(rt.state.on, "a");
        rt.key(KeyEvent { key: Key::Down, mods: Mods::default() });
        rt.frame(0.1);
        assert_eq!(rt.state.on, "b");
    }
}
