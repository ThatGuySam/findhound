use super::*;
use button::{BODY, Size, bezel, focus_ring, prompt, tinted};
use rune::{Effect, Orientation, Spring, SpringPair, Transition, Tx, col, el, row, text};
use rune_headless as head;
use std::{cell::RefCell, rc::Rc};

/// Two small arrows, up and down.
static UP_DOWN: Icon = Icon {
    name: "swift-up-down",
    view: 16.,
    body: r#"<path d="M5.4 6.4 8 3.8l2.6 2.6M5.4 9.6 8 12.2l2.6-2.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
static CHECK: Icon = Icon {
    name: "swift-menu-check",
    view: 12.,
    body: r#"<path d="M2.4 6.6 4.9 9.5 9.6 2.7" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
const ITEM: f32 = 24.;
const INSET: f32 = 5.;
const DIVIDER: f32 = 11.;
/// From the menu's edge to the words of an item: the room for the check mark.
const WORDS: f32 = 24.;
/// From the button's edge to its words.
const EDGE: f32 = 8.;

type Draw = Rc<dyn Fn() -> El>;
#[derive(Clone)]
struct Choice {
    id: String,
    label: String,
    icon: Option<Draw>,
    divided: bool,
    disabled: bool,
}
type OnOpen = Rc<dyn Fn(rune::StateAccess<'_>, bool, &mut Tx)>;
type OnChoose = Rc<dyn Fn(rune::StateAccess<'_>, &str, &mut Tx)>;

pub struct Picker {
    key: String,
    label: String,
    value: String,
    options: Vec<Choice>,
    divide: bool,
    open: bool,
    quiet: bool,
    size: Size,
    width: Option<f32>,
    disabled: bool,
    on_open: Option<OnOpen>,
    on_choose: Option<OnChoose>,
}
/// A pop-up button: shows the chosen option, and a menu with all of them when pressed. The menu
/// opens with the chosen one right over the button. `key` must be unique in the window, `label`
/// is for screen readers, `value` is the id of the chosen option.
pub fn picker(key: impl Into<String>, label: impl Into<String>, value: impl Into<String>) -> Picker {
    Picker {
        key: key.into(),
        label: label.into(),
        value: value.into(),
        options: vec![],
        divide: false,
        open: false,
        quiet: false,
        size: Size::Regular,
        width: None,
        disabled: false,
        on_open: None,
        on_choose: None,
    }
}
impl Picker {
    fn push(mut self, id: String, label: String, icon: Option<Draw>) -> Self {
        let divided = std::mem::take(&mut self.divide) && !self.options.is_empty();
        self.options.push(Choice { id, label, icon, divided, disabled: false });
        self
    }
    pub fn option(self, id: impl Into<String>, label: impl Into<String>) -> Self {
        self.push(id.into(), label.into(), None)
    }
    /// An option with an icon, which also shows in the button. `icon` draws it, at most 20 high.
    pub fn option_icon(
        self,
        id: impl Into<String>,
        label: impl Into<String>,
        icon: impl Fn() -> El + 'static,
    ) -> Self {
        self.push(id.into(), label.into(), Some(Rc::new(icon)))
    }
    /// A line before the next option.
    pub fn divider(mut self) -> Self {
        self.divide = true;
        self
    }
    /// The last added option can't be chosen.
    pub fn option_disabled(mut self, on: bool) -> Self {
        if let Some(o) = self.options.last_mut() {
            o.disabled = on;
        }
        self
    }
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
    /// Without a border until the pointer is over it, as in settings.
    pub fn quiet(mut self, on: bool) -> Self {
        self.quiet = on;
        self
    }
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    /// Without this it is as wide as its longest option needs, or a quiet one as its own.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// Keep the given bool in your state and pass it to [`Picker::open`].
    pub fn on_open<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_open = Some(Rc::new(move |s, open, tx| f(s.downcast::<S>(), open, tx)));
        self
    }
    /// Gets the id of the option. The menu closes by itself, through `on_open`.
    pub fn on_choose<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_choose = Some(Rc::new(move |s, id, tx| f(s.downcast::<S>(), id, tx)));
        self
    }
    fn button(&self, t: &Theme) -> El {
        let (h, style) = (self.size.height(), self.size.font());
        let arrows = (h - 6.).min(18.);
        let chosen = self.options.iter().find(|o| o.id == self.value);
        let words = chosen.map(|o| o.label.clone()).unwrap_or_default();
        let mut e = soft(row().h(h).pl(EDGE).pr(3.).gap(6.).center_y(), self.size.radius());
        if let Some(draw) = chosen.and_then(|o| o.icon.clone()) {
            e = e.child(draw());
        }
        let face = text(words).font(style).color(t.primary).truncate().shrink().min_w(0.).a11y_hidden();
        let end = soft(row().size(arrows, arrows).center(), self.size.radius() - 2.);
        let end = if self.quiet {
            end.fill(t.control).child(glyph(&UP_DOWN, arrows - 3., t.primary))
        } else {
            tinted(end, t.accent).child(glyph(&UP_DOWN, arrows - 3., Color::WHITE))
        };
        e = e.child(face).child(row().grow(1.)).child(end);
        e = if self.quiet { quiet_button(e, t) } else { bezel(e, t).w(self.button_width()) };
        e = match self.width {
            Some(w) => e.w(w),
            None => e,
        };
        e = prompt(focus_ring(e, t)).press_on_down();
        if self.disabled { e.layer_opacity(0.4) } else { e }
    }
    fn button_width(&self) -> f32 {
        let style = self.size.font();
        let wide = |o: &Choice| {
            let icon = if o.icon.is_some() { 30. } else { 0. };
            rune::text::measure(&o.label, &[], style, None).0 + icon
        };
        let longest = self.options.iter().map(wide).fold(0., f32::max);
        (EDGE + longest + 12. + (self.size.height() - 6.) + 3.).ceil()
    }
    /// How far the chosen item is from the top of the menu's list.
    fn depth(&self) -> f32 {
        let at = self.options.iter().position(|o| o.id == self.value).unwrap_or(0);
        let lines = self.options[..self.options.len().min(at + 1)].iter().filter(|o| o.divided);
        at as f32 * ITEM + lines.count() as f32 * DIVIDER
    }
    /// `layer` holds what the window draws on top of everything.
    pub fn build(self, t: &Theme, layer: &mut Vec<El>) -> El {
        let trigger = self.button(t);
        let (style, theme) = (self.size.font(), *t);
        let gap = -(self.size.height() / 2. + ITEM / 2. + INSET + self.depth());
        let floating = head::FloatingPlacement::new(head::Placement::BottomStart).gap(gap).flip(false);
        let (options, menu) = (self.options.clone(), self.key.clone());
        let draw = move |o: head::SelectOptionState<'_>| {
            let item = &options[o.index];
            menu_item(head::select_option_key(&menu, &item.id), item, o.selected, style, &theme)
        };
        let min = self.width.unwrap_or_else(|| self.button_width()) + WORDS - EDGE;
        let mut b = head::Select::new(self.key)
            .label(self.label)
            .options(self.options.iter().map(|o| head::SelectOption::new(&o.id, &o.label).disabled(o.disabled)))
            .current(Some(&self.value))
            .open(self.open)
            .disabled(self.disabled)
            .press_on_return(true)
            .floating(floating)
            .trigger(trigger)
            .surface(menu_surface(col().min_w(min), t))
            .rows_container(col().key("rows").padding(INSET).items_stretch())
            .render_option(draw)
            // The words of the menu line up with those of the button.
            .wrap_anchored(|e| vanishing(e.offset(EDGE - WORDS, 0.)));
        if let Some(f) = self.on_open.clone() {
            let open = self.open;
            let g = f.clone();
            b = b.on_toggle_handler(rune::TxHandler::from_erased(move |s, tx| f(s, !open, tx)));
            b = b.on_close_handler(rune::TxHandler::from_erased(move |s, tx| g(s, false, tx)));
        }
        let (shut, choose) = (self.on_open, self.on_choose);
        b = b.on_choose_handler(Rc::new(move |mut s, id: &str, tx: &mut Tx| {
            if let Some(f) = &shut {
                f(s.reborrow(), false, tx);
            }
            if let Some(f) = &choose {
                f(s, id, tx);
            }
        }));
        b.build(layer)
    }
}
fn menu_surface(e: El, t: &Theme) -> El {
    let e = soft(e, 8.)
        .fill(rgb(if t.dark { 0x2a2a2a } else { 0xf4f4f4 }).alpha(0.88))
        .backdrop_blur(24.)
        .box_shadow(shade(0., 0., 0.5, if t.dark { 0.7 } else { 0.2 }))
        .box_shadow(shade(8., 24., 0., 0.26));
    if t.dark { e.border(0.5, Color::WHITE.alpha(0.2)) } else { e }
}
/// Menus are there at once and fade away.
fn vanishing(e: El) -> El {
    let gone = Transition {
        insertion: Effect::IDENTITY,
        removal: Effect::opacity(0.),
        springs: SpringPair::new(Spring::NONE, Spring::new(0.2, 0.)),
        ..Transition::identity()
    };
    e.transition(gone).instant_changes()
}
thread_local! {
    /// The key of the menu item that has focus. An item under a resting pointer stays hovered after
    /// the arrow keys move on, so hover alone can't say which item's words are white.
    static FOCUSED: RefCell<String> = const { RefCell::new(String::new()) };
}
fn menu_item(key: String, o: &Choice, on: bool, style: TextStyle, t: &Theme) -> El {
    let focused = FOCUSED.with_borrow(|f| *f == key);
    let lit = |e: El| match focused {
        true => e.group_color(Color::WHITE).group_motion(Curve::Instant, Curve::Instant),
        false => e,
    };
    let check = row().w(WORDS - INSET - 4.).pl(2.).a11y_hidden();
    let check = if on { check.child(lit(glyph(&CHECK, 11., t.primary))) } else { check };
    let mut e = soft(row().h(ITEM).pl(4.).pr(10.).center_y(), 5.).child(check);
    if let Some(draw) = &o.icon {
        e = e.child(lit(draw()).mr(6.));
    }
    let ink = if o.disabled { t.tertiary } else { t.primary };
    let words = text(o.label.clone()).font(style).color(ink).a11y_hidden();
    e = e.child(if o.disabled { words } else { lit(words) }).no_focus_ring();
    if o.divided {
        let line = el().h(1.).pin(Some(9.), Some(-DIVIDER / 2. - 0.5), Some(9.), None).fill(t.line);
        e = e.mt(DIVIDER).child(line);
    }
    if o.disabled {
        return e;
    }
    e.hover_group().focus_highlight(t.accent).on_focus_change_any(move |on, _| {
        FOCUSED.with_borrow_mut(|f| match on {
            true => f.clone_from(&key),
            false if *f == key => f.clear(),
            false => {}
        })
    })
}

pub struct Segmented {
    key: String,
    label: String,
    value: usize,
    items: Vec<(String, Option<&'static Icon>)>,
    size: Size,
    width: Option<f32>,
    disabled: bool,
    on_choose: Option<Rc<dyn Fn(rune::StateAccess<'_>, usize, &mut Tx)>>,
}
/// All options side by side, the chosen one on a pill that slides. `value` is its place.
pub fn segmented(key: impl Into<String>, label: impl Into<String>, value: usize) -> Segmented {
    Segmented {
        key: key.into(),
        label: label.into(),
        value,
        items: vec![],
        size: Size::Regular,
        width: None,
        disabled: false,
        on_choose: None,
    }
}
impl Segmented {
    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.items.push((label.into(), None));
        self
    }
    /// An item with only an icon. `name` is what screen readers and its tooltip say.
    pub fn item_icon(mut self, name: impl Into<String>, icon: &'static Icon) -> Self {
        self.items.push((name.into(), Some(icon)));
        self
    }
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    /// Without this every item is as wide as the widest one.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn on_choose<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        self.on_choose = Some(Rc::new(move |s, i, tx| f(s.downcast::<S>(), i, tx)));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let (n, h, r) = (self.items.len(), self.size.height(), self.size.radius());
        let groove = if t.dark { Color::WHITE.alpha(0.1) } else { Color::BLACK.alpha(0.06) };
        let raised = soft(el().key("pill").h(h - 2.), r - 1.)
            .fill(if t.dark { Color::WHITE.alpha(0.28) } else { Color::WHITE })
            .box_shadow(shade(0., 0., 0.5, 0.06))
            .box_shadow(shade(1., 2.5, 0., 0.2));
        let mut e = soft(row().key(self.key.clone()).h(h).padding(1.).equal_columns(n.max(1)), r)
            .fill(groove)
            .motion(Spring::new(0.25, 0.));
        if let Some(w) = self.width {
            e = e.w(w);
        }
        if self.value < n {
            e = e.child(raised.grid_cell(self.value));
        }
        let style = if self.size == Size::Large { BODY } else { self.size.font() };
        let items = self.items.into_iter().enumerate().map(|(i, (name, icon))| {
            let mut face = soft(row().h(h - 2.).px(10.).center(), r - 1.).grid_cell(i);
            face = focus_ring(prompt(face), t);
            if i > 0 {
                // Between two items that are both not chosen.
                let shows = i != self.value && i != self.value + 1;
                let line = el().key("line").size(1., h * 0.55).absolute(-0.5, h * 0.225 - 1.);
                face = face.child(line.fill(t.line).opacity(if shows { 1. } else { 0. }));
            }
            face = match icon {
                Some(g) => face.help(name.clone()).child(glyph(g, 14., t.primary)),
                None => face.child(text(name.clone()).font(style).color(t.primary).a11y_hidden()),
            };
            if i != self.value {
                face = face.press_color(t.secondary);
            }
            head::SegmentedItem::new(i.to_string(), name).visual(face)
        });
        let mut b = head::Segmented::new(self.key).label(self.label).items(items.collect::<Vec<_>>());
        b = b.container(e).selected_opt((self.value < n).then_some(self.value)).disabled(self.disabled);
        if let Some(f) = self.on_choose {
            b = b.on_select_handler(Rc::new(move |s, i, _: &str, tx: &mut Tx| f(s, i, tx)));
        }
        let e = b.build();
        if self.disabled { e.layer_opacity(0.4) } else { e }
    }
}

pub struct RadioGroup {
    key: String,
    label: String,
    value: usize,
    items: Vec<String>,
    across: bool,
    disabled: bool,
    on_choose: Option<Rc<dyn Fn(rune::StateAccess<'_>, usize, &mut Tx)>>,
}
/// Radio buttons below each other. `value` is the place of the chosen one.
pub fn radio_group(key: impl Into<String>, label: impl Into<String>, value: usize) -> RadioGroup {
    let (key, label) = (key.into(), label.into());
    RadioGroup { key, label, value, items: vec![], across: false, disabled: false, on_choose: None }
}
impl RadioGroup {
    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.items.push(label.into());
        self
    }
    /// Side by side instead.
    pub fn horizontal(mut self, on: bool) -> Self {
        self.across = on;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn on_choose<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        self.on_choose = Some(Rc::new(move |s, i, tx| f(s.downcast::<S>(), i, tx)));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let items = self.items.into_iter().enumerate().map(|(i, name)| {
            let on = i == self.value;
            let dot = row().center().size(14., 14.).radius(7.).group_press();
            let dot = if on {
                tinted(dot, t.accent).child(el().size(6., 6.).radius(3.).fill(Color::WHITE))
            } else {
                bezel(dot, t)
            };
            let words = text(name.clone()).font(BODY).color(t.primary).a11y_hidden();
            let face = prompt(row().center_y().gap(6.).press_group().no_focus_ring());
            head::RadioItem::new(i.to_string(), name).visual(face.child(focus_ring(dot, t)).child(words))
        });
        let (e, way) = if self.across {
            (row().gap(16.), Orientation::Horizontal)
        } else {
            (col().gap(6.).items_start(), Orientation::Vertical)
        };
        let mut b = head::RadioGroup::new(self.key).label(self.label).items(items.collect::<Vec<_>>());
        b = b.orientation(way).axis(head::RovingAxis::Both).container(e);
        b = b.selected(self.value).disabled(self.disabled);
        if let Some(f) = self.on_choose {
            b = b.on_select_handler(Rc::new(move |s, i, _: &str, tx: &mut Tx| f(s, i, tx)));
        }
        let e = b.build();
        if self.disabled { e.layer_opacity(0.4) } else { e }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};

    #[derive(Default)]
    struct App {
        open: bool,
        value: String,
        view: usize,
        radio: usize,
        low: bool,
    }
    fn view(s: &App, _: &mut Cx<App>) -> El {
        let t = &Theme::new(false, rgb(0x0a84ff));
        let mut layer = vec![];
        let sort = picker("sort", "Sort by", s.value.clone())
            .option("name", "Name")
            .option("date", "Date")
            .option("kind", "Kind")
            .option_disabled(true)
            .option("size", "Size")
            .open(s.open)
            .on_open(|s: &mut App, open, _| s.open = open)
            .on_choose(|s: &mut App, id, _| s.value = id.into());
        let view = segmented("view", "View", s.view).item("Day").item("Week").item("Month");
        let radio = radio_group("radio", "Look", s.radio).item("Light").item("Dark");
        let page = col().gap(10.).items_start().padding(20.);
        let page = if s.low { page.pt(360.) } else { page };
        let page = page
            .child(sort.build(t, &mut layer))
            .child(view.on_choose(|s: &mut App, i, _| s.view = i).build(t))
            .child(radio.on_choose(|s: &mut App, i, _| s.radio = i).build(t));
        head::root(page, layer)
    }
    fn start(app: App) -> Runtime<App> {
        let mut rt = Runtime::new(app, view, (500., 500.), Env::new(false, 1.));
        settle(&mut rt);
        rt
    }
    fn settle(rt: &mut Runtime<App>) {
        rt.frame(0.);
        rt.settle_all();
        rt.frame(1. / 60.);
    }
    fn click(rt: &mut Runtime<App>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is missing"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }
    fn press(rt: &mut Runtime<App>, key: Key) {
        rt.key(KeyEvent { key, mods: Mods::default() });
        settle(rt);
    }
    fn focused(rt: &Runtime<App>) -> Option<String> {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
    }

    #[test]
    fn menu_opens_chooses_and_closes() {
        let mut rt = start(App { value: "name".into(), ..App::default() });
        click(&mut rt, "sort-trigger");
        assert!(rt.state.open);
        click(&mut rt, "sort-option-date");
        assert_eq!((rt.state.open, rt.state.value.as_str()), (false, "date"));
        assert!(rt.find("sort-option-date").is_none());
    }
    #[test]
    fn menu_keys_skip_disabled_items_and_escape_gives_focus_back() {
        let mut rt = start(App { value: "date".into(), ..App::default() });
        press(&mut rt, Key::Tab);
        press(&mut rt, Key::Text(" ".into()));
        assert!(rt.state.open);
        press(&mut rt, Key::Down);
        assert_eq!(focused(&rt).as_deref(), Some("sort-option-size"));
        press(&mut rt, Key::Escape);
        assert_eq!((rt.state.open, rt.state.value.as_str()), (false, "date"));
        assert_eq!(focused(&rt).as_deref(), Some("sort-trigger"));
    }
    #[test]
    fn menu_stays_in_the_window() {
        let mut rt = start(App { value: "name".into(), low: true, ..App::default() });
        click(&mut rt, "sort-trigger");
        let (_, y) = rt.find("sort-option-size").unwrap();
        assert!(y + ITEM / 2. <= 500., "{y}");
    }
    #[test]
    fn arrows_choose_in_segments_and_radios() {
        let mut rt = start(App { value: "name".into(), ..App::default() });
        press(&mut rt, Key::Tab);
        press(&mut rt, Key::Tab);
        press(&mut rt, Key::Right);
        assert_eq!(rt.state.view, 1);
        press(&mut rt, Key::Tab);
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.radio, 1);
    }
}
