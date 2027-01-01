use super::{form::boxed, menu::BODY, *};
use rune::{col, text};

/// Tabs over a box that holds the open one's content.
pub fn tab_view<S: 'static>(
    key: impl Into<String>,
    names: &[&str],
    open: usize,
    content: El,
    t: &Theme,
    on_select: impl Fn(&mut S, usize, &mut Tx) + 'static,
) -> El {
    let (look, mut content) = (*t, Some(content));
    let last = names.len().saturating_sub(1);
    let (track, pill) = if t.dark {
        (rgb(0x3a3a3a), rgb(0x666666))
    } else {
        (rgb(0xe6e6e6), rgb(0xffffff))
    };
    let (tabs, panel) = head::Tabs::new(key)
        .tabs(names.iter().enumerate().map(|(i, n)| {
            let item = head::TabItem::new(i.to_string(), *n);
            if i == open { item.panel(content.take().unwrap_or_else(rune::el)) } else { item }
        }))
        .selected(open)
        .tablist(soft(row().h(24.).padding(1.), 6.).fill(track).border(0.5, t.line))
        .render_tab(move |tab| {
            let on = tab.selected;
            let mut e = soft(row().h_full().px(12.).center(), 5.)
                .child(text(tab.label).font(BODY).color(look.primary));
            if on {
                e = e.fill(pill).box_shadow(shade(0.5, 1.5, 0., 0.22));
            } else {
                e = e.press_fill(look.pressed);
                // A line between two tabs that are both closed.
                if tab.index < last && tab.index + 1 != open {
                    e = e.child(rune::el().w(1.).h(12.).absolute(0., 5.).left_frac(1.).fill(look.line));
                }
            }
            e
        })
        .on_select_tx(move |s: &mut S, i, _, tx| on_select(s, i, tx))
        .build_parts();
    // The tabs sit on the box's upper edge.
    let body = boxed(col().w_full().pt(24.).px(16.).pb(16.).mt(12.), t).children(panel);
    col().w_full().child(body).child(row().absolute(0., 0.).w_full().justify_center().child(tabs))
}
