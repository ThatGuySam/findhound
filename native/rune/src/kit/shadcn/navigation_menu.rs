//! Links in a row, some of which open a panel of more links as the pointer rests on them.
use super::menu::state_lens;
use super::*;
use rune::{BoolHandler, Key, KeyHandler, StateAccess, Tx, TxHandler, col, el, row, text};
use rune_headless as head;
use std::rc::Rc;
use std::time::Duration;

/// Which panel is open, and where the pointer is.
#[derive(Clone, Debug, Default)]
pub struct State {
    open: Option<usize>,
    /// The panel before this one, so the new one slides in from the right side.
    from: Option<usize>,
    bar: bool,
    panel: bool,
}
impl State {
    pub fn open(&self) -> Option<usize> {
        self.open
    }
    pub fn close(&mut self) {
        self.show(None);
    }
    fn show(&mut self, at: Option<usize>) {
        if self.open != at {
            self.from = self.open;
            self.open = at;
        }
    }
}
struct Entry {
    label: String,
    panel: Option<El>,
    press: Option<TxHandler>,
    active: bool,
    disabled: bool,
}
pub struct NavigationMenu {
    key: String,
    name: String,
    entries: Vec<Entry>,
    state: State,
    lens: head::Lens<State>,
    shared: bool,
    pointer: bool,
}
/// `key` must be unique in the window, `name` is what screen readers say.
pub fn navigation_menu<S: 'static>(
    key: impl Into<String>, name: impl Into<String>, now: &State,
    f: impl for<'a> Fn(&'a mut S) -> &'a mut State + 'static,
) -> NavigationMenu {
    NavigationMenu {
        key: key.into(),
        name: name.into(),
        entries: vec![],
        state: now.clone(),
        lens: state_lens(f),
        shared: true,
        pointer: false,
    }
}
impl NavigationMenu {
    /// Opens `panel`, which sets its own width.
    pub fn panel(mut self, label: impl Into<String>, panel: El) -> Self {
        self.entries.push(Entry { label: label.into(), panel: Some(panel), press: None, active: false, disabled: false });
        self
    }
    /// Goes somewhere at once. `active` marks the page that is open now.
    pub fn link<S: 'static>(
        mut self, label: impl Into<String>, active: bool, f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        let press = Some(TxHandler::new(f));
        self.entries.push(Entry { label: label.into(), panel: None, press, active, disabled: false });
        self
    }
    /// The entry before this call can't be used.
    pub fn disabled(mut self) -> Self {
        if let Some(e) = self.entries.last_mut() {
            e.disabled = true;
        }
        self
    }
    /// Each panel opens under its own trigger instead of sharing one (`viewport={false}`).
    pub fn apart(mut self) -> Self {
        self.shared = false;
        self
    }
    /// A small arrow under the open trigger (`NavigationMenuIndicator`).
    pub fn indicator(mut self) -> Self {
        self.pointer = true;
        self
    }
    /// The row. The open panel goes on `layer`.
    pub fn build(self, t: &Theme, layer: &mut Vec<El>) -> El {
        let NavigationMenu { key, name, entries, state, lens, shared, pointer } = self;
        // Leaving closes after 150 ms, unless the pointer got to the panel by then.
        let leave = Duration::from_millis(150);
        let watch = |panel: bool| {
            let lens = lens.clone();
            BoolHandler::from_erased(move |s: StateAccess<'_>, inside, tx: &mut Tx| {
                let state = lens(s);
                *(if panel { &mut state.panel } else { &mut state.bar }) = inside;
                if !inside && !state.panel && !state.bar && state.open.is_some() {
                    state.show(None);
                } else {
                    tx.live_only();
                }
            })
        };
        let trigger_key = |i: usize| format!("{key}-trigger-{i}");
        let panel_key = format!("{key}-panel");
        let mut bar = row()
            .key(key.clone())
            .role("navigation")
            .label(name)
            .w_fit()
            .center_y()
            .gap(4.)
            .focus_group()
            .focus_group_axis(rune::FocusGroupAxis::Horizontal)
            .hover_delays(Duration::ZERO, leave)
            .on_hover_change_handler(watch(false));
        let mut shown = None;
        for (i, e) in entries.into_iter().enumerate() {
            let open = state.open == Some(i);
            let opens = e.panel.is_some();
            let rest = if open || e.active { t.accent.alpha(0.5) } else { t.background };
            let words = text(e.label.clone()).font(text_sm(weight::MEDIUM)).color(t.foreground);
            let mut face = row()
                .key(trigger_key(i))
                .h(36.)
                .center()
                .px(16.)
                .radius(radius::MD)
                .fill(rest)
                .hover_fill(t.accent)
                .focus_fill(t.accent)
                .hover_group()
                .child(words.group_color(t.accent_foreground).a11y_hidden());
            if opens {
                // `ml-1` after the space that JSX leaves behind the label.
                let arrow = glyph(&lucide::CHEVRON_DOWN, 12., t.foreground);
                let turn = if open { std::f32::consts::PI } else { 0. };
                let arrow = arrow.rotate(turn).rotate_motion(bezier(0.3, 0.4, 0., 0.2, 1.));
                face = face.child(row().pt(2.).ml(8.).child(arrow));
            }
            face = face.focus_ring(3., 0., t.ring.alpha(0.5)).role(if opens { "button" } else { "link" });
            face = face.label(e.label).focusable(!e.disabled).disabled(e.disabled);
            if e.disabled {
                bar = bar.child(face.opacity(0.5));
                continue;
            }
            let hover = lens.clone();
            let wait = if state.open.is_some() { 0 } else { 200 };
            face = face.hover_delays(Duration::from_millis(wait), Duration::ZERO).on_hover_change_handler(
                BoolHandler::from_erased(move |s, inside, tx| {
                    let state = hover(s);
                    let to = opens.then_some(i);
                    if !inside || state.open == to {
                        return tx.live_only();
                    }
                    state.show(to);
                }),
            );
            if opens {
                let (press, keys, panel) = (lens.clone(), lens.clone(), panel_key.clone());
                face = face
                    .expanded(open)
                    .controls(panel_key.clone())
                    .on_press(TxHandler::from_erased(move |s, _| press(s).show((!open).then_some(i))))
                    .chain_on_key_handler(KeyHandler::from_erased(move |s, ev, tx| {
                        if ev.mods != rune::Mods::default() {
                            return false;
                        }
                        match ev.key {
                            Key::Down => {
                                keys(s).show(Some(i));
                                tx.focus_when_shown(panel.clone(), true);
                            }
                            Key::Escape if open => keys(s).show(None),
                            _ => return false,
                        }
                        true
                    }));
            } else if let Some(press) = e.press {
                face = face.on_press(press);
            }
            if open {
                shown = e.panel.map(|p| (i, p));
            }
            bar = bar.child(face);
        }
        let Some((at, panel)) = shown else { return bar };
        let under = trigger_key(at);
        let secs = if shared { 0.15 } else { 0.2 };
        let timing = (pop_curve(secs), pop_curve(secs));
        let shut = lens.clone();
        let back = under.clone();
        let frame = el()
            .key(if shared { panel_key.clone() } else { format!("{panel_key}-{at}") })
            .radius(radius::MD)
            .border(1., t.border)
            .fill(t.popover)
            .hit()
            .on_press(TxHandler::any(|tx| tx.live_only()))
            .preserve_focus_on_press(true)
            .hover_delays(Duration::ZERO, leave)
            .on_hover_change_handler(watch(true))
            .chain_on_escape_handler(TxHandler::from_erased(move |s, tx| {
                shut(s).show(None);
                tx.focus(back.clone(), true);
            }));
        let inner = el().key(format!("panel{at}")).pl(9.).py(9.).pr(11.).child(panel);
        let mut open = Transition::scale_anchor(if shared { 0.9 } else { 0.95 }, Vec2::new(0.5, if shared { 0. } else { 0.5 }));
        open.removal.scale = 0.95;
        let (anchor, child) = if shared {
            // Only the scale: the shared panel does not fade in.
            open.insertion.opacity = 1.;
            let way = state.from.map_or(0., |from| if at > from { 208. } else { -208. });
            let mut slide = Transition::opacity();
            slide.insertion.offset = Vec2::new(way, 0.);
            slide.removal.offset = Vec2::new(-way, 0.);
            slide.pop_layout = true;
            let slide = if state.from.is_some() { slide } else { Transition::none() };
            (key.clone(), inner.transition(slide).transition_motion(timing.0, timing.1))
        } else {
            (under.clone(), inner)
        };
        let frame = shadow_sm(frame).child(el().clip_rounded(radius::MD).child(child));
        let place = head::FloatingPlacement::new(head::Placement::BottomStart).gap(6.);
        layer.push(place.apply(frame, &anchor).transition(open).transition_motion(timing.0, timing.1));
        if pointer {
            let tip = el().size(8., 8.).corners([radius::SM, 0., 0., 0.]).fill(t.border);
            let tip = shadow_md(tip).rotate(std::f32::consts::FRAC_PI_4).absolute(4., 3.6);
            let tip = el().key(format!("{key}-tip")).size(16., 6.).clip_rounded(0.).child(tip).a11y_hidden();
            let place = head::FloatingPlacement::new(head::Placement::Bottom).gap(1.);
            layer.push(place.apply(tip, &under).transition(Transition::opacity()).transition_motion(timing.0, timing.1));
        }
        bar
    }
}
/// A link for a panel: a title over two lines of text at most. `key` must be unique in it.
pub fn nav_link<S: 'static>(
    key: impl Into<String>, title: impl Into<String>, words: impl Into<String>, active: bool, t: &Theme,
    f: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let title = title.into();
    let head = text(title.clone()).font(font(14., 14., weight::MEDIUM)).color(t.popover_foreground);
    let more = text(words.into()).font(text_sm(weight::REGULAR)).color(t.muted_foreground);
    let e = col().w_full().gap(4.).items_stretch().child(head.group_color(t.accent_foreground)).child(more.max_lines(2));
    link_face(e, active, t).key(key.into()).role("link").label(title).focusable(true).on_press(TxHandler::new(f))
}
/// A link for a panel with an icon before its text.
pub fn icon_link<S: 'static>(
    key: impl Into<String>, icon: &'static Icon, title: impl Into<String>, t: &Theme,
    f: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let title = title.into();
    let words = text(title.clone()).font(text_sm(weight::REGULAR)).color(t.popover_foreground);
    let e = row().w_full().center_y().gap(8.).child(glyph(icon, 16., t.muted_foreground));
    let e = e.child(words.group_color(t.accent_foreground));
    link_face(e, false, t).key(key.into()).role("link").label(title).focusable(true).on_press(TxHandler::new(f))
}
/// `rounded-sm p-2 transition-all hover:bg-accent`.
fn link_face(e: El, active: bool, t: &Theme) -> El {
    let rest = t.accent.alpha(if active { 0.5 } else { 0. });
    let e = e.padding(8.).radius(radius::SM).fill(rest).hover_fill(t.accent).focus_fill(t.accent).hover_group();
    eased(e).focus_ring(3., 0., t.ring.alpha(0.5))
}

#[cfg(test)]
mod tests {
    use super::super::menu::bench::*;
    use super::*;

    #[derive(Default)]
    struct App {
        nav: State,
        went: bool,
    }
    fn view(a: &App, _: &mut rune::Cx<App>) -> El {
        let t = Theme::new(false);
        let link = |id: &str| nav_link(id, id, "words", false, &t, |a: &mut App, _| a.went = true);
        let mut layer = vec![];
        let nav = navigation_menu("n", "Main", &a.nav, |a: &mut App| &mut a.nav)
            .panel("One", col().w(200.).child(link("first")))
            .panel("Two", col().w(300.).child(link("second")))
            .link("Docs", false, |a: &mut App, _| a.went = true)
            .build(&t, &mut layer);
        head::root(col().padding(20.).items_start().size(800., 600.).child(nav), layer)
    }
    #[test]
    fn panels_open_under_the_pointer_and_from_the_keys() {
        let mut w = window(App::default(), view);
        let go = |w: &mut Window<App>, key: &str| {
            let [x, y] = middle(w, key);
            w.pointer_move(x, y);
            settle(w);
        };
        go(&mut w, "n-trigger-0");
        assert_eq!(w.state.nav.open(), Some(0));
        go(&mut w, "n-trigger-1");
        assert_eq!(w.state.nav.open(), Some(1));
        go(&mut w, "second");
        assert_eq!(w.state.nav.open(), Some(1));
        w.pointer_move(700., 500.);
        settle(&mut w);
        assert_eq!(w.state.nav.open(), None);
        press(&mut w, &[Key::Tab, Key::Right, Key::Down]);
        assert_eq!((focused(&w).as_str(), w.state.nav.open()), ("second", Some(1)));
        press(&mut w, &[Key::Escape]);
        assert_eq!((focused(&w).as_str(), w.state.nav.open()), ("n-trigger-1", None));
    }
}
