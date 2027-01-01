use super::*;
use rune::{Orientation, Tx, col, el, row, text};
use rune_headless as head;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    /// A filled bar with a raised tab.
    #[default]
    Default,
    /// No fill, and a line at the open tab.
    Line,
}
pub struct Tab {
    label: String,
    icon: Option<&'static Icon>,
    disabled: bool,
    icon_only: bool,
}
pub fn tab(label: impl Into<String>) -> Tab {
    Tab { label: label.into(), icon: None, disabled: false, icon_only: false }
}
impl Tab {
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Hides the label, which screen readers still say.
    pub fn icon_only(mut self) -> Self {
        self.icon_only = true;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
}
/// A row or column of tabs with the open panel beside it. Arrow keys move between tabs.
pub struct Tabs {
    key: String,
    open: usize,
    tabs: Vec<Tab>,
    variant: Variant,
    vertical: bool,
    wide: bool,
    label: Option<String>,
    panel: Option<El>,
    select: Option<head::ItemHandler>,
}
pub fn tabs(key: impl Into<String>, open: usize, tabs: impl IntoIterator<Item = Tab>) -> Tabs {
    Tabs {
        key: key.into(),
        open,
        tabs: tabs.into_iter().collect(),
        variant: Variant::Default,
        vertical: false,
        wide: false,
        label: None,
        panel: None,
        select: None,
    }
}
impl Tabs {
    pub fn variant(mut self, v: Variant) -> Self {
        self.variant = v;
        self
    }
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    /// Fills the width, with every tab as wide as the next.
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }
    /// What the tabs are for, said by screen readers.
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
    /// The content of the open tab.
    pub fn panel(mut self, e: El) -> Self {
        self.panel = Some(e);
        self
    }
    /// Gets the index of the chosen tab.
    pub fn on_select<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        self.select = Some(std::rc::Rc::new(move |s, i, _, tx| {
            if let Some(s) = s.cast::<S>() {
                f(s, i, tx)
            }
        }));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let line = self.variant == Variant::Line;
        let mut list = if self.vertical { col() } else { row().h(36.).center_y() };
        list = list.px(3.).key(format!("{}-list", self.key));
        if self.vertical {
            list = list.py(3.);
        }
        list = if line { list.gap(4.) } else { list.radius(radius::LG).fill(t.muted) };
        if self.wide {
            list = list.w_full();
        }
        let way = if self.vertical { Orientation::Vertical } else { Orientation::Horizontal };
        let mut h = head::Tabs::new(&self.key).orientation(way).selected(self.open).tablist(list);
        if let Some(l) = self.label {
            h = h.label(l);
        }
        if let Some(f) = self.select {
            h = h.on_select_handler(f);
        }
        let mut panel = self.panel;
        for (i, tab) in self.tabs.into_iter().enumerate() {
            let on = i == self.open;
            let face = face(&tab, on, line, self.vertical, self.wide, t);
            let mut one = head::TabItem::new(i.to_string(), &tab.label).disabled(tab.disabled).trigger(face);
            if on && let Some(p) = panel.take() {
                one = one.panel(p);
            }
            h = h.tab(one);
        }
        let (list, panel) = h.build_parts();
        let e = if self.vertical { row().items_start() } else { col().items_start() };
        let mut e = e.w_full().gap(8.).key(self.key).child(list);
        if let Some(p) = panel {
            let p = accordion::unfaded(p);
            e = e.child(if self.vertical { p.grow(1.).min_w(0.) } else { p.w_full() });
        }
        e
    }
}
fn face(tab: &Tab, on: bool, line: bool, vertical: bool, wide: bool, t: &Theme) -> El {
    let rest = if t.dark { t.muted_foreground } else { t.foreground.alpha(0.6) };
    let ink = if on { t.foreground } else { rest };
    let paint = |e: El| {
        let e = e.color(ink).text_color_motion(EASE).group_motion(EASE, EASE);
        if tab.disabled { e } else { e.group_color(t.foreground) }
    };
    // The border is one more on each side.
    let mut e = row().center_y().gap(6.).px(9.).radius(radius::MD).hover_group();
    e = if vertical { e.h(30.).w_full() } else { e.h(29.).justify_center() };
    if wide && !vertical {
        e = e.grow(1.);
    }
    let shown = if on { 1. } else { 0. };
    let mark = el().a11y_hidden().opacity(shown).opacity_motion(EASE).key("mark");
    e = e.child(if line {
        let mark = mark.fill(t.foreground);
        if vertical {
            mark.pin(None, Some(1.), Some(-3.), Some(1.)).w(2.)
        } else {
            mark.pin(Some(1.), None, Some(1.), Some(-4.)).h(2.)
        }
    } else {
        let mark = mark.pin(Some(0.), Some(0.), Some(0.), Some(0.)).radius(radius::MD);
        shadow_sm(if t.dark {
            mark.fill(t.input.alpha(0.045)).border(1., t.input)
        } else {
            mark.fill(t.background)
        })
    });
    if let Some(i) = tab.icon {
        e = e.child(paint(glyph(i, 16., ink)));
    }
    if !tab.icon_only {
        e = e.child(paint(text(tab.label.clone()).font(text_sm(weight::MEDIUM))));
    }
    if tab.disabled {
        e = e.opacity(0.5);
    }
    focus_ring(e, t)
}
#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, Runtime};
    fn view(s: &usize, _: &mut Cx<usize>) -> El {
        let all = [tab("One"), tab("Two").disabled(true), tab("Three")];
        let e = tabs("t", *s, all).panel(el().key("body").h(10.));
        e.on_select(|s: &mut usize, i, _| *s = i).build(&Theme::new(false))
    }
    #[test]
    fn arrows_open_the_next_tab_that_can_open() {
        let mut rt = Runtime::new(0, view, (400., 200.), Env::new(true, 1.));
        rt.frame(0.05);
        for (key, want) in [(Key::Tab, 0), (Key::Right, 2), (Key::Right, 0), (Key::End, 2), (Key::Home, 0)] {
            rt.key(key.clone().into());
            rt.frame(0.05);
            assert_eq!(rt.state, want, "after {key:?}");
        }
    }
}
