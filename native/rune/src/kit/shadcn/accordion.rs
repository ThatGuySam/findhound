use super::*;
use rune::{TextDecoration, Tx, col, el, row, text};
use rune_headless as head;
use std::{f32::consts::PI, rc::Rc};

/// `animate-accordion-down` and `animate-accordion-up`.
pub const SLIDE: Curve = Curve::tween(0.2, Easing::EASE_OUT);
/// Settles in about the 200 ms of shadcn.
pub const TURN: rune::Spring = rune::Spring::new(0.18, 0.);

pub struct Panel {
    id: String,
    title: String,
    content: El,
    disabled: bool,
}
/// One section. `id` names it in the list of open ones.
pub fn panel(id: impl Into<String>, title: impl Into<String>, content: El) -> Panel {
    Panel { id: id.into(), title: title.into(), content, disabled: false }
}
impl Panel {
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
}
type Change = Rc<dyn Fn(rune::StateAccess<'_>, Vec<String>, &mut Tx)>;
/// Sections that open and close. The app keeps the ids of the open ones.
pub struct Accordion {
    key: String,
    open: Vec<String>,
    panels: Vec<Panel>,
    multiple: bool,
    fixed: bool,
    change: Option<Change>,
}
/// Opens one section at a time, unless `multiple`.
pub fn accordion(key: impl Into<String>, open: &[String]) -> Accordion {
    Accordion {
        key: key.into(),
        open: open.to_vec(),
        panels: vec![],
        multiple: false,
        fixed: false,
        change: None,
    }
}
impl Accordion {
    pub fn panel(mut self, p: Panel) -> Self {
        self.panels.push(p);
        self
    }
    pub fn multiple(mut self) -> Self {
        self.multiple = true;
        self
    }
    /// The open section can't be closed, only replaced by another.
    pub fn always_one(mut self) -> Self {
        self.fixed = true;
        self
    }
    /// Gets the new list of open ids.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, Vec<String>, &mut Tx) + 'static) -> Self {
        self.change = Some(Rc::new(move |s, ids, tx| {
            if let Some(s) = s.cast::<S>() {
                f(s, ids, tx)
            }
        }));
        self
    }
    fn after(&self, id: &str) -> Vec<String> {
        let was = self.open.iter().any(|o| o == id);
        match (self.multiple, was) {
            (true, true) => self.open.iter().filter(|o| *o != id).cloned().collect(),
            (true, false) => self.open.iter().cloned().chain([id.into()]).collect(),
            (false, true) if !self.fixed => vec![],
            (false, _) => vec![id.into()],
        }
    }
    pub fn build(mut self, t: &Theme) -> El {
        let trigger = |id: &str| format!("{}-{id}", self.key);
        let stops: Vec<_> = self.panels.iter().map(|p| (trigger(&p.id), p.disabled)).collect();
        let mut e = col().w_full().role("group");
        let count = self.panels.len();
        for (i, p) in std::mem::take(&mut self.panels).into_iter().enumerate() {
            let open = self.open.contains(&p.id);
            let key = trigger(&p.id);
            let head = trigger_row(text_sm(weight::MEDIUM), &p.title, open, t);
            let mut d = head::Disclosure::new(&key, open)
                .trigger_key(&key)
                .content_key(format!("{key}-content"))
                .label(p.title)
                .disabled(p.disabled)
                .trigger(if p.disabled { head.opacity(0.5) } else { head });
            if let Some(f) = self.change.clone() {
                let next = self.after(&p.id);
                d = d.on_toggle_handler(rune::TxHandler::from_erased(move |s, tx| f(s, next.clone(), tx)));
            }
            let body = col().w_full().pb(16.).child(p.content);
            let body = slide(body, open).key(format!("{key}-content")).role("region").labelled_by(&key);
            let mut one = col().w_full().child(d.build_parts().0).child(body);
            if i + 1 < count {
                one = one.border_sides([0., 0., 1., 0.], t.border).border_layout();
            }
            e = e.child(one.key(format!("{key}-item")));
        }
        e.key(self.key).on_key_handler(rune::KeyHandler::from_erased(move |_, ev, tx| {
            let at = stops.iter().position(|s| tx.focused() == Some(s.0.as_str()));
            let Some(at) = at else { return false };
            let mut nav = head::RovingFocus::vertical().active(Some(at)).type_ahead_enabled(false);
            let (dir, now) = (tx.key_direction(), tx.clock());
            let to = nav.handle_key(ev, dir, now, stops.len(), |_| "", |i| stops[i].1);
            let head::RovingOutcome::Moved(i) = to else { return false };
            tx.focus(stops[i].0.clone(), true);
            true
        }))
    }
}
fn trigger_row(style: TextStyle, title: &str, open: bool, t: &Theme) -> El {
    let line = TextDecoration::underline(0..title.len()).color(t.foreground);
    let words = |c: Color| text(title.to_string()).font(style).color(c).wrap();
    // Hover underlines every line of the title, so a clear copy of it carries the underline.
    let under = words(t.foreground.alpha(0.)).text_decoration(line).a11y_hidden();
    let under = under.pin(Some(0.), Some(0.), Some(0.), None).group_opacity(0., 1.);
    let under = under.group_motion(rune::Anim::INSTANT, rune::Anim::INSTANT);
    let chevron = glyph(&lucide::CHEVRON_DOWN, 16., t.muted_foreground);
    let chevron = chevron.icon_rotation(if open { PI } else { 0. }).motion(TURN);
    row()
        .w_full()
        .items_start()
        .gap(16.)
        .py(16.)
        .radius(radius::MD)
        .hover_group()
        .child(el().grow(1.).min_w(0.).child(words(t.foreground).w_full()).child(under))
        .child(row().pt(2.).child(chevron))
        .focus_ring(3., 0., t.ring.alpha(0.5))
}
/// Comes and goes at once. By default Rune fades whatever a view adds or leaves out.
pub fn unfaded(e: El) -> El {
    e.transition(Transition::none()).mount_whole()
}
/// Shows `e` at its full height when `open`, and slides it shut otherwise. Closed content
/// keeps its state, but can't be reached with the keyboard or a screen reader.
pub fn slide(e: El, open: bool) -> El {
    let e = col().w_full().child(e).animated_height_auto(open, SLIDE);
    if open { e } else { e.inert().a11y_hidden() }
}
#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, Runtime};
    struct App {
        open: Vec<String>,
        multiple: bool,
    }
    fn view(s: &App, _: &mut Cx<App>) -> El {
        let one = |id: &str| panel(id, id, el().key(format!("{id}-body")).h(40.));
        let a = accordion("a", &s.open).panel(one("x")).panel(one("y").disabled(true)).panel(one("z"));
        let a = if s.multiple { a.multiple() } else { a };
        a.on_change(|s: &mut App, ids, _| s.open = ids).build(&Theme::new(false))
    }
    fn app(multiple: bool) -> Runtime<App> {
        let mut rt = Runtime::new(App { open: vec!["x".into()], multiple }, view, (300., 400.), Env::new(true, 1.));
        rt.frame(0.05);
        rt
    }
    fn press(rt: &mut Runtime<App>, key: Key) {
        rt.key(key.into());
        rt.frame(0.02);
    }
    #[test]
    fn arrows_skip_disabled_sections_and_enter_opens_one() {
        for (multiple, want) in [(false, vec!["z"]), (true, vec!["x", "z"])] {
            let mut rt = app(multiple);
            press(&mut rt, Key::Tab);
            press(&mut rt, Key::Down);
            press(&mut rt, Key::Enter);
            assert_eq!(rt.state.open, want);
            press(&mut rt, Key::Enter);
            assert_eq!(rt.state.open, want[..want.len() - 1]);
        }
    }
    #[test]
    fn the_rows_below_slide_for_200_ms() {
        let mut rt = app(false);
        let top = |rt: &Runtime<App>| {
            rt.elements().iter().find(|e| e.key.as_deref() == Some("a-y")).unwrap().rect[1]
        };
        let open = top(&rt);
        rt.pointer_down(20., 20.);
        rt.pointer_up(20., 20.);
        for _ in 0..5 {
            rt.frame(0.02);
        }
        let mid = top(&rt);
        for _ in 0..10 {
            rt.frame(0.02);
        }
        let shut = top(&rt);
        // The body is 40 with 16 under it.
        assert_eq!(open - shut, 56.);
        assert!(mid < open && mid > shut, "{mid} is not on its way");
    }
}
