use super::{menu::BODY, *};
use rune::{col, el, text};

/// The boxes that grouped forms, `GroupBox` and tab views put their content in.
pub fn boxed(e: El, t: &Theme) -> El {
    let (fill, edge) = if t.dark {
        (Color::WHITE.alpha(0.04), Color::WHITE.alpha(0.08))
    } else {
        (Color::BLACK.alpha(0.025), Color::BLACK.alpha(0.07))
    };
    soft(e, 10.).fill(fill).border(0.5, edge)
}
/// A grouped form: its sections below each other. Put it in a scroll view if it may not fit.
pub fn form(sections: impl IntoIterator<Item = El>) -> El {
    col().w_full().padding(20.).gap(20.).children(sections)
}

#[derive(Default)]
pub struct Section {
    header: Option<String>,
    footer: Option<(String, bool)>,
    rows: Vec<El>,
}
/// Rows in one rounded box, with a line between them.
pub fn section() -> Section {
    Section::default()
}
impl Section {
    pub fn header(mut self, s: impl Into<String>) -> Self {
        self.header = Some(s.into());
        self
    }
    /// Small text below the box.
    pub fn footer(mut self, s: impl Into<String>) -> Self {
        self.footer = Some((s.into(), false));
        self
    }
    /// The same in red, for something that went wrong.
    pub fn error(mut self, s: impl Into<String>) -> Self {
        self.footer = Some((s.into(), true));
        self
    }
    pub fn row(mut self, e: El) -> Self {
        self.rows.push(e);
        self
    }
    pub fn rows(mut self, e: impl IntoIterator<Item = El>) -> Self {
        self.rows.extend(e);
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let mut e = col().w_full().role("group");
        if let Some(h) = self.header {
            let head = text(h.clone()).font(font(13., 16., 600.)).color(t.primary).wrap();
            e = e.label(h).child(head.role("heading").px(10.).pb(8.));
        }
        if !self.rows.is_empty() {
            let mut list = boxed(col().w_full(), t);
            for (i, r) in self.rows.into_iter().enumerate() {
                if i > 0 {
                    list = list.child(row().w_full().px(10.).child(el().grow(1.).h(1.).fill(t.line)));
                }
                list = list.child(r);
            }
            e = e.child(list);
        }
        if let Some((s, bad)) = self.footer {
            let color = if bad { t.red } else { t.secondary };
            let s = text(s).font(font(11., 14., 400.)).color(color).wrap().px(10.).pt(8.);
            e = e.child(if bad { s.role("alert") } else { s });
        }
        e
    }
}

pub struct Row {
    label: String,
    icon: Option<El>,
    detail: Option<String>,
    trailing: Option<El>,
    disabled: bool,
}
/// A label with its control at the right.
pub fn field(label: impl Into<String>) -> Row {
    Row { label: label.into(), icon: None, detail: None, trailing: None, disabled: false }
}
impl Row {
    /// Before the label.
    pub fn icon(mut self, e: El) -> Self {
        self.icon = Some(e);
        self
    }
    /// A smaller line below the label.
    pub fn detail(mut self, s: impl Into<String>) -> Self {
        self.detail = Some(s.into());
        self
    }
    pub fn trailing(mut self, e: El) -> Self {
        self.trailing = Some(e);
        self
    }
    /// Plain text at the right, like `LabeledContent`.
    pub fn value(self, s: impl Into<String>, t: &Theme) -> Self {
        self.trailing(text(s.into()).font(BODY).color(t.secondary).selectable(true))
    }
    /// Dims the label. Disable the control itself too.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let ink = if self.disabled { t.tertiary } else { t.primary };
        let mut words = col().grow(1.).min_w(0.).gap(2.).child(text(self.label).font(BODY).color(ink).wrap());
        if let Some(d) = self.detail {
            let ink = if self.disabled { t.tertiary } else { t.secondary };
            words = words.child(text(d).font(font(11., 14., 400.)).color(ink).wrap());
        }
        let mut e = row().w_full().min_h(38.).px(10.).py(8.).gap(8.).center_y();
        if let Some(i) = self.icon {
            e = e.child(i);
        }
        e = e.child(words);
        if let Some(c) = self.trailing {
            e = e.child(c);
        }
        e
    }
}
