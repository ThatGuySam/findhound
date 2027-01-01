use super::{button::*, *};
use rune::{Anim, Cursor, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, row, text};
use rune_headless as head;
use std::f32::consts::{FRAC_PI_2, PI};

/// 200 ms, linear: the width, and the headings that fade with it.
pub const SLIDE: Curve = Curve::tween(0.2, Easing::LINEAR);
const WIDE: f32 = 256.;
const WIDE_SHEET: f32 = 288.;
const NARROW: f32 = 48.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    /// Against the window's edge, with a line beside it.
    #[default]
    Sidebar,
    /// A raised panel with room around it.
    Floating,
    /// On the window's background, with the page as a raised panel.
    Inset,
}
/// What happens when it closes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Collapsible {
    /// It slides out of sight.
    #[default]
    Offcanvas,
    /// It narrows to its icons, whose names show as tooltips.
    Icon,
    /// It can't close.
    None,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Default,
    /// With a line around it.
    Outline,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    Sm,
    #[default]
    Default,
    Lg,
}
enum Lead {
    Icon(&'static Icon),
    El(El),
}
struct Action {
    icon: &'static Icon,
    name: String,
    on_hover: bool,
    open: bool,
    acts: head::Acts,
}
impl Action {
    /// 20 square. `place` puts it inside its row.
    fn build(self, key: &str, t: &Theme, place: impl Fn(El) -> El) -> El {
        let icon = glyph(self.icon, 16., t.sidebar_foreground).group_color(t.sidebar_accent_foreground);
        let e = el().size(20., 20.).center().radius(radius::MD).hover_group().child(icon);
        let e = at_once(e.fill(t.sidebar_accent.alpha(0.)).hover_fill(t.sidebar_accent));
        let e = e.focus_ring(2., 0., t.sidebar_ring);
        let mut b = head::Button::new(e).label(self.name).with_acts(self.acts);
        if self.open {
            b = b.expanded(true);
        }
        let e = b.build().key(format!("{key}-action"));
        let mut e = place(accordion::unfaded(e));
        if self.on_hover && !self.open {
            e = e.group_opacity(0., 1.).group_focus_within(format!("{key}-item"));
        }
        e
    }
}
/// A link one level down.
pub struct SubItem {
    key: String,
    label: String,
    icon: Option<&'static Icon>,
    active: bool,
    small: bool,
    disabled: bool,
    acts: head::Acts,
}
pub fn sub_item(key: impl Into<String>, label: impl Into<String>) -> SubItem {
    let (key, label) = (key.into(), label.into());
    let acts = head::Acts::new();
    SubItem { key, label, icon: None, active: false, small: false, disabled: false, acts }
}
impl SubItem {
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }
    pub fn active(mut self, on: bool) -> Self {
        self.active = on;
        self
    }
    /// Text of 12 in place of 14.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }
    fn build(self, t: &Theme) -> El {
        let ink = if self.active { t.sidebar_accent_foreground } else { t.sidebar_foreground };
        let style = if self.small { text_xs(weight::REGULAR) } else { text_sm(weight::REGULAR) };
        let mut e = row().w_full().h(28.).px(8.).gap(8.).center_y();
        if let Some(i) = self.icon {
            e = e.child(glyph(i, 16., t.sidebar_accent_foreground));
        }
        let words = text(self.label.clone()).font(style).color(ink).truncate();
        e = e.child(words.shrink().group_color(t.sidebar_accent_foreground));
        link(e, self.active, self.disabled, t).label(self.label).with_acts(self.acts).build().key(self.key)
    }
}
/// A row of the menu, with what belongs to it.
pub struct MenuItem {
    key: String,
    label: String,
    second: Option<String>,
    lead: Option<Lead>,
    trailing: Option<&'static Icon>,
    look: Look,
    size: Size,
    active: bool,
    open: bool,
    quiet: bool,
    disabled: bool,
    tooltip: Option<String>,
    badge: Option<String>,
    action: Option<Action>,
    sub: Vec<SubItem>,
    folds: Option<bool>,
    acts: head::Acts,
}
/// `key` must be unique in the window.
pub fn menu_item(key: impl Into<String>, label: impl Into<String>) -> MenuItem {
    MenuItem {
        key: key.into(),
        label: label.into(),
        second: None,
        lead: None,
        trailing: None,
        look: Look::Default,
        size: Size::Default,
        active: false,
        open: false,
        quiet: false,
        disabled: false,
        tooltip: None,
        badge: None,
        action: None,
        sub: vec![],
        folds: None,
        acts: head::Acts::new(),
    }
}
impl MenuItem {
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.lead = Some(Lead::Icon(i));
        self
    }
    /// A 32 square tile or avatar in front, for rows of size `Lg`.
    pub fn lead(mut self, e: El) -> Self {
        self.lead = Some(Lead::El(e));
        self
    }
    /// A small line below the label, for rows of size `Lg`.
    pub fn second_line(mut self, s: impl Into<String>) -> Self {
        self.second = Some(s.into());
        self
    }
    /// An icon at the end, such as `chevrons-up-down` for a menu.
    pub fn trailing(mut self, i: &'static Icon) -> Self {
        self.trailing = Some(i);
        self
    }
    pub fn look(mut self, l: Look) -> Self {
        self.look = l;
        self
    }
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    /// The page that is open.
    pub fn active(mut self, on: bool) -> Self {
        self.active = on;
        self
    }
    /// Keeps the hover color, for while a menu of the row is open.
    pub fn open(mut self, on: bool) -> Self {
        self.open = on;
        self
    }
    /// At 70%, for a last row such as More.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// Shown beside the icon of a narrow sidebar: the label unless set.
    pub fn tooltip(mut self, s: impl Into<String>) -> Self {
        self.tooltip = Some(s.into());
        self
    }
    /// A count at the end.
    pub fn badge(mut self, s: impl Into<String>) -> Self {
        self.badge = Some(s.into());
        self
    }
    /// A small button at the end. `name` is what screen readers say.
    pub fn action<S: 'static>(
        mut self,
        icon: &'static Icon,
        name: impl Into<String>,
        f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        let mut acts = head::Acts::new();
        acts.press_tx(f);
        self.action = Some(Action { icon, name: name.into(), on_hover: false, open: false, acts });
        self
    }
    /// Shows the action only with the pointer or keyboard on the row, or while `open`.
    pub fn action_on_hover(mut self, open: bool) -> Self {
        if let Some(a) = &mut self.action {
            a.on_hover = true;
            a.open = open;
        }
        self
    }
    /// Links below, always shown.
    pub fn sub(mut self, items: impl IntoIterator<Item = SubItem>) -> Self {
        self.sub.extend(items);
        self
    }
    /// Links below that show when `open`, and a chevron that turns. Toggle it in `on_press`.
    pub fn folds(mut self, open: bool, items: impl IntoIterator<Item = SubItem>) -> Self {
        self.folds = Some(open);
        self.sub(items)
    }
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }
    fn build(self, t: &Theme, narrow: bool) -> El {
        let lit = self.active || self.open;
        let mut ink = if lit { t.sidebar_accent_foreground } else { t.sidebar_foreground };
        if self.quiet {
            ink = ink.alpha(0.7);
        }
        let over = |e: El| if self.quiet { e } else { e.group_color(t.sidebar_accent_foreground) };
        let bold = if self.active { weight::MEDIUM } else { weight::REGULAR };
        let (h, style, top) = match self.size {
            Size::Sm => (28., text_xs(bold), 4.),
            Size::Default => (32., text_sm(bold), 6.),
            Size::Lg => (48., text_sm(bold), 10.),
        };
        let tight = narrow && self.size == Size::Lg;
        let end = if self.action.is_some() && !narrow { 32. } else { 8. };
        let mut inside = row().w_full().h_full().center_y().gap(8.).clip_x();
        inside = inside.pl(if tight { 0. } else { 8. }).pr(if tight { 0. } else { end });
        inside = match self.lead {
            Some(Lead::Icon(i)) => inside.child(over(glyph(i, 16., ink))),
            Some(Lead::El(e)) => inside.child(e),
            None => inside,
        };
        // In a narrow row the text stays past the edge, where it is cut.
        let words = |e: El| if narrow { e } else { e.grow(1.).min_w(0.) };
        let first = text(self.label.clone());
        inside = inside.child(match self.second {
            Some(s) => {
                let first = first.font(font(14., 17.5, weight::MEDIUM)).color(ink).truncate();
                let second = text(s).font(font(12., 15., weight::REGULAR)).color(ink).truncate();
                words(col().child(over(first)).child(over(second)))
            }
            None => words(over(first.font(style).color(ink).truncate())),
        });
        if let Some(i) = self.trailing {
            inside = inside.child(over(glyph(i, 16., ink)));
        }
        if let Some(open) = self.folds {
            let turn = if open { FRAC_PI_2 } else { 0. };
            let chevron = glyph(&lucide::CHEVRON_RIGHT, 16., ink).icon_rotation(turn).motion(accordion::TURN);
            inside = inside.child(over(chevron));
        }
        let mut face = el().w_full().child(inside);
        face = face.animated_height(if narrow { 32. } else { h }, EASE);
        if self.look == Look::Outline {
            let edge = el().pin(Some(-1.), Some(-1.), Some(-1.), Some(-1.)).radius(radius::MD + 1.);
            let edge = edge.border(1., t.sidebar_border).group_border(t.sidebar_accent).a11y_hidden();
            face = face.child(edge);
        }
        let fill = if self.look == Look::Outline { t.background } else { t.sidebar_accent.alpha(0.) };
        let mut b = link(face.fill(fill), lit, self.disabled, t).label(&self.label).with_acts(self.acts);
        if let Some(open) = self.folds {
            b = b.expanded(open);
        }
        let mut b = b.build().key(self.key.clone());
        if self.active {
            b = b.current(rune::Current::Page);
        }
        if narrow {
            b = b.help(self.tooltip.unwrap_or(self.label)).help_side(Side::Right).help_delay(0.);
        }
        let mut line = el().w_full().key(format!("{}-item", self.key)).hover_group().child(b);
        if let (false, Some(s)) = (narrow, self.badge) {
            let s = text(s).font(text_xs(weight::MEDIUM).features("'tnum' 1")).color(ink);
            let s = over(s);
            let badge = row().h(20.).min_w(20.).px(4.).center().child(s);
            let badge = badge.pin(None, Some(top), Some(4.), None).inert();
            line = line.child(accordion::unfaded(badge));
        }
        if let (false, Some(a)) = (narrow, self.action) {
            line = line.child(a.build(&self.key, t, |e| e.pin(None, Some(top), Some(4.), None)));
        }
        let mut e = col().w_full().child(line);
        if !self.sub.is_empty() {
            let links = col().grow(1.).min_w(0.).gap(4.).pl(11.).pr(10.).py(2.);
            let links = links.children(self.sub.into_iter().map(|s| s.build(t)));
            let links = links.border_sides([0., 0., 0., 1.], t.sidebar_border);
            let sub = row().w_full().pl(15.).pr(13.).child(links);
            let key = format!("{}-sub", self.key);
            let open = self.folds.unwrap_or(true) && !narrow;
            e = e.child(accordion::slide(sub, open).key(key));
        }
        e
    }
}
/// Hover here has no fade, as in shadcn.
fn at_once(e: El) -> El {
    e.hover_motion(Anim::INSTANT, Anim::INSTANT).press_motion(Anim::INSTANT, Anim::INSTANT)
}
fn link(e: El, lit: bool, disabled: bool, t: &Theme) -> head::Button {
    let e = e.radius(radius::MD).hover_group().hover_fill(t.sidebar_accent).press_fill(t.sidebar_accent);
    let e = at_once(e).focus_ring(2., 0., t.sidebar_ring);
    let e = if lit { e.fill(t.sidebar_accent) } else { e };
    let e = if disabled { e.opacity(0.5) } else { e };
    head::Button::new(e).disabled(disabled)
}
enum Block {
    Menu(Vec<MenuItem>),
    El(El),
}
/// Rows under a small heading.
pub struct Group {
    label: Option<String>,
    action: Option<Action>,
    folds: Option<(bool, head::Acts)>,
    hide: bool,
    blocks: Vec<Block>,
}
pub fn group(items: impl IntoIterator<Item = MenuItem>) -> Group {
    let blocks = vec![Block::Menu(items.into_iter().collect())];
    Group { label: None, action: None, folds: None, hide: false, blocks }
}
impl Group {
    pub fn label(mut self, s: impl Into<String>) -> Self {
        self.label = Some(s.into());
        self
    }
    /// A small button beside the heading.
    pub fn action<S: 'static>(
        mut self,
        icon: &'static Icon,
        name: impl Into<String>,
        f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        let mut acts = head::Acts::new();
        acts.press_tx(f);
        self.action = Some(Action { icon, name: name.into(), on_hover: false, open: false, acts });
        self
    }
    /// Makes the heading a button that shows and hides the rows.
    pub fn folds<S: 'static>(mut self, open: bool, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = head::Acts::new();
        acts.press_tx(f);
        self.folds = Some((open, acts));
        self
    }
    /// Leaves the whole group out of a narrow sidebar.
    pub fn hide_when_narrow(mut self) -> Self {
        self.hide = true;
        self
    }
    /// Anything else below the rows, such as [`skeleton`].
    pub fn el(mut self, e: El) -> Self {
        self.blocks.push(Block::El(e));
        self
    }
    fn build(self, key: String, t: &Theme, narrow: bool) -> El {
        // Parts that a narrow sidebar leaves out come and go at once.
        let e = col().w_full().px(8.).py(8.).key(key.clone());
        let mut e = accordion::unfaded(e);
        let blocks = blocks(self.blocks, t, narrow);
        let mut body = col().w_full().children(blocks);
        if let Some(s) = self.label {
            let ink = t.sidebar_foreground.alpha(0.7);
            let words = text(s.clone()).font(text_xs(weight::MEDIUM)).color(ink);
            let mut line = row().w_full().h(32.).px(8.).center_y().radius(radius::MD).child(words);
            if let Some((open, acts)) = self.folds {
                let chevron = glyph(&lucide::CHEVRON_DOWN, 16., ink);
                let chevron = chevron.icon_rotation(if open { PI } else { 0. }).motion(accordion::TURN);
                line = line.justify_between().hover_group().child(chevron).focus_ring(2., 0., t.sidebar_ring);
                line = at_once(line.fill(t.sidebar_accent.alpha(0.)).hover_fill(t.sidebar_accent));
                line = head::Button::new(line).label(&s).expanded(open).disabled(narrow).with_acts(acts).build();
                line = line.key(format!("{key}-label"));
                body = accordion::slide(body, open || narrow).key(format!("{key}-body"));
            }
            // It moves up behind the rows above while it fades.
            let line = line.pin(Some(0.), None, Some(0.), Some(0.));
            let line = line.opacity(if narrow { 0. } else { 1. }).opacity_motion(SLIDE);
            let line = if narrow { line.a11y_hidden().inert() } else { line };
            e = e.child(el().w_full().animated_height(if narrow { 0. } else { 32. }, SLIDE).child(line));
        }
        e = e.child(body);
        if let (false, Some(a)) = (narrow, self.action) {
            e = e.child(a.build(&key, t, |e| e.pin(None, Some(14.), Some(12.), None)));
        }
        e
    }
}
fn blocks(blocks: Vec<Block>, t: &Theme, narrow: bool) -> Vec<El> {
    let one = |b| match b {
        Block::Menu(items) => {
            let items = items.into_iter().map(|i| i.build(t, narrow));
            col().w_full().gap(4.).role("list").children(items)
        }
        Block::El(e) => e,
    };
    blocks.into_iter().map(one).collect()
}
enum Part {
    Group(Group),
    Line,
}
/// A sidebar and the page beside it.
pub struct Sidebar {
    key: String,
    open: bool,
    right: bool,
    variant: Variant,
    collapsible: Collapsible,
    sheet: bool,
    header: Vec<Block>,
    parts: Vec<Part>,
    footer: Vec<Block>,
    rail: bool,
    toggle: Option<rune::TxHandler>,
}
pub fn sidebar(key: impl Into<String>, open: bool) -> Sidebar {
    Sidebar {
        key: key.into(),
        open,
        right: false,
        variant: Variant::Sidebar,
        collapsible: Collapsible::Offcanvas,
        sheet: false,
        header: vec![],
        parts: vec![],
        footer: vec![],
        rail: false,
        toggle: None,
    }
}
impl Sidebar {
    pub fn variant(mut self, v: Variant) -> Self {
        self.variant = v;
        self
    }
    pub fn collapsible(mut self, c: Collapsible) -> Self {
        self.collapsible = c;
        self
    }
    /// Puts it on the right.
    pub fn right(mut self) -> Self {
        self.right = true;
        self
    }
    /// For windows under 768 wide: it opens over the page, as a sheet.
    pub fn sheet(mut self, on: bool) -> Self {
        self.sheet = on;
        self
    }
    pub fn header_menu(mut self, items: impl IntoIterator<Item = MenuItem>) -> Self {
        self.header.push(Block::Menu(items.into_iter().collect()));
        self
    }
    pub fn header_el(mut self, e: El) -> Self {
        self.header.push(Block::El(e));
        self
    }
    pub fn footer_menu(mut self, items: impl IntoIterator<Item = MenuItem>) -> Self {
        self.footer.push(Block::Menu(items.into_iter().collect()));
        self
    }
    pub fn footer_el(mut self, e: El) -> Self {
        self.footer.push(Block::El(e));
        self
    }
    /// Groups scroll between header and footer.
    pub fn group(mut self, g: Group) -> Self {
        self.parts.push(Part::Group(g));
        self
    }
    /// A line between groups.
    pub fn separator(mut self) -> Self {
        self.parts.push(Part::Line);
        self
    }
    /// Lets a press on its edge open and close it.
    pub fn rail(mut self) -> Self {
        self.rail = true;
        self
    }
    /// For the rail, and for closing the sheet.
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.toggle = Some(rune::TxHandler::new(f));
        self
    }
    /// The whole window: the sidebar with `page` beside it.
    pub fn build(mut self, page: El, t: &Theme, layer: &mut Vec<El>) -> El {
        let fixed = self.collapsible == Collapsible::None;
        let (open, right, inset) = (self.open || fixed, self.right, self.variant == Variant::Inset);
        let narrow = !open && self.collapsible == Collapsible::Icon && !self.sheet;
        let (key, toggle, rail) = (self.key.clone(), self.toggle.take(), self.rail);
        let mut page = col().key("page").grow(1.).min_w(0.).items_stretch().fill(t.background).child(page);
        let mut e = row().w_full().h_full().items_stretch().clip_x().key(key.clone());
        if inset {
            e = e.fill(t.sidebar);
            if !self.sheet {
                // On the sidebar's side there is room only when it is closed.
                let near = if open { 0. } else { 8. };
                let (l, r) = if right { (8., near) } else { (near, 8.) };
                page = shadow_sm(page.my(8.).ml(l).mr(r).radius(radius::XL));
            }
        }
        if self.sheet && !fixed {
            if open {
                let (edge, line) = match right {
                    true => (rune::Edge::Trailing, [0., 0., 0., 1.]),
                    false => (rune::Edge::Leading, [0., 1., 0., 0.]),
                };
                let gentle = |secs| bezier(secs, 0.4, 0., 0.2, 1.);
                let (enter, exit) = (gentle(0.5), gentle(0.3));
                let shade = el().pin(Some(0.), Some(0.), Some(0.), Some(0.)).fill(rgb(0x000000).alpha(0.5));
                let shade = shade.transition(Transition::opacity()).transition_motion(enter, exit);
                let id = format!("{key}-sheet");
                layer.push(shade.key(head::scrim_key(&id)).a11y_hidden());
                let surface = el().w(WIDE_SHEET).fill(t.sidebar).child(self.inside(t, false));
                let surface = shadow_lg(surface).border_sides(line, t.border);
                let surface = head::Dialog::new(id).label("Sidebar").content(surface).build_panel();
                let surface = surface.pin((!right).then_some(0.), Some(0.), right.then_some(0.), Some(0.));
                let surface = match toggle {
                    Some(f) => surface.modal_handler(true, f),
                    None => surface.modal_trap(),
                };
                // It stays solid until it is out of the window.
                let slide = Transition::move_edge(edge).fade_last(0.01);
                layer.push(surface.transition(slide).transition_motion(enter, exit));
            }
            return e.child(page);
        }
        let apart = self.variant != Variant::Sidebar;
        let room = if apart { 16. } else { 0. };
        let (gap, wide) = match (open, self.collapsible) {
            (true, _) => (WIDE, WIDE),
            (_, Collapsible::Icon) => (NARROW + room, NARROW + room + if apart { 2. } else { 0. }),
            _ => (0., WIDE),
        };
        let hidden = !open && !narrow;
        let (variant, collapsible) = (self.variant, self.collapsible);
        let mut surface = el().w_full().h_full().fill(t.sidebar).child(self.inside(t, narrow));
        if variant == Variant::Floating {
            surface = shadow_sm(surface.radius(radius::LG).border(1., t.sidebar_border));
        }
        let mut side = el().h_full().key("side").child(surface).paint_order(1);
        if apart {
            side = side.px(8.).py(8.);
        } else if !fixed {
            let line = if right { [0., 0., 0., 1.] } else { [0., 1., 0., 0.] };
            // Over the surface, which would cover a border of its parent.
            let edge = el().pin(Some(0.), Some(0.), Some(0.), Some(0.)).border_sides(line, t.border);
            side = side.child(edge.a11y_hidden());
        }
        // A sidebar that slides out keeps to the page's edge, one that narrows to the window's.
        let to_page = collapsible == Collapsible::Offcanvas;
        side = if to_page != right {
            side.pin(None, Some(0.), Some(0.), Some(0.))
        } else {
            side.pin(Some(0.), Some(0.), None, Some(0.))
        };
        side = side.animated_width(wide, SLIDE);
        if hidden {
            side = side.inert().a11y_hidden();
        }
        let mut slot = el().h_full().key("sidebar").paint_order(1).animated_width(gap, SLIDE).child(side);
        if rail && !fixed {
            let soft = Curve::tween(0.15, Easing::LINEAR);
            let line = el().w(2.).fill(t.sidebar_border.alpha(0.)).group_fill(t.sidebar_border);
            let line = line.group_motion(soft, soft).a11y_hidden();
            // Half of it is past the edge. With the sidebar out of sight its line is at the end.
            let x = if hidden { 16. } else { 8. };
            let line = line.pin(Some(x), Some(0.), None, Some(0.));
            let mut strip = el().w(16.).hover_group().cursor(Cursor::ResizeEw).paint_order(2).child(line);
            if hidden {
                let over = strip.fill(t.sidebar.alpha(0.)).hover_fill(t.sidebar);
                strip = over.hover_motion(soft, soft);
            }
            strip = strip.label("Toggle Sidebar").focusable(false);
            if let Some(f) = toggle {
                strip = strip.on_press(f);
            }
            slot = slot.child(if right {
                strip.pin(Some(-8.), Some(0.), None, Some(0.))
            } else {
                strip.pin(None, Some(0.), Some(-8.), Some(0.))
            });
        }
        if right { e.child(page).child(slot) } else { e.child(slot).child(page) }
    }
    fn inside(&mut self, t: &Theme, narrow: bool) -> El {
        let mut e = col().w_full().h_full().role("navigation").label("Sidebar");
        let end = |b: Vec<Block>| {
            (!b.is_empty()).then(|| col().w_full().gap(8.).px(8.).py(8.).children(blocks(b, t, narrow)))
        };
        if let Some(h) = end(std::mem::take(&mut self.header)) {
            e = e.child(h.key("header"));
        }
        let mut list = col().key(format!("{}-content", self.key)).w_full().grow(1.).min_h(0.).gap(8.);
        for (i, p) in std::mem::take(&mut self.parts).into_iter().enumerate() {
            match p {
                Part::Group(g) if narrow && g.hide => {}
                Part::Group(g) => list = list.child(g.build(format!("{}-group-{i}", self.key), t, narrow)),
                Part::Line => list = list.child(separator(t)),
            }
        }
        list = if narrow { list.clip_y() } else { list.scroll(ScrollSpec { stick_bottom: false }) };
        e = e.child(list);
        if let Some(f) = end(std::mem::take(&mut self.footer)) {
            e = e.child(f.key("footer"));
        }
        e
    }
}
/// A line with 8 free on both sides.
pub fn separator(t: &Theme) -> El {
    row().w_full().px(8.).a11y_hidden().child(el().grow(1.).h(1.).fill(t.sidebar_border))
}
/// The button that opens and closes it, for the page's header.
pub fn trigger<S: 'static>(key: impl Into<String>, t: &Theme, f: impl Fn(&mut S, &mut Tx) + 'static) -> El {
    let b = icon_button(key, &lucide::PANEL_LEFT, "Toggle Sidebar");
    b.variant(button::Variant::Ghost).on_press(f).build(t).size(28., 28.)
}
/// Whether this is ⌘B, or Control-B elsewhere. Ask in the app's key handler.
pub fn is_shortcut(ev: &KeyEvent) -> bool {
    ev.is_command('b') && !ev.mods.shift && !ev.mods.alt
}
/// A search field for the header, 32 high.
pub fn input<S: 'static>(
    key: impl Into<String>,
    edit: &TextEdit,
    hint: impl Into<String>,
    t: &Theme,
    lens: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    let hint = hint.into();
    let field = head::TextField::input(edit, text_sm(weight::REGULAR)).single_line().label(&hint);
    let field = field.placeholder(hint, t.muted_foreground).on_edit(lens).build();
    let field = field.key(key.into()).color(t.foreground).caret(t.foreground, t.primary.alpha(0.25));
    let fill = if t.dark { t.input.alpha(0.045) } else { t.background };
    let field = field.w_full().h(32.).px(12.).py(6.).radius(radius::MD).fill(fill).border(1., t.input);
    focus_ring(field, t)
}
/// Stands in for a row while it loads. `part` is the width of its bar, from 0.5 to 0.9.
pub fn skeleton(icon: bool, part: f32, t: &Theme) -> El {
    let bar = || {
        let pulse = rune::LoopSpec::opacity(2., 0., 0.5, 1.);
        el().h(16.).radius(radius::MD).fill(t.accent).looping(pulse)
    };
    let mut e = row().w_full().h(32.).px(8.).gap(8.).center_y().a11y_hidden();
    if icon {
        e = e.child(bar().w(16.));
    }
    e.child(row().grow(1.).min_w(0.).child(bar().w_frac(part)))
}
#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, Runtime};
    struct App {
        open: bool,
        kind: Collapsible,
        sheet: bool,
    }
    fn view(s: &App, _: &mut Cx<App>) -> El {
        let t = Theme::new(false);
        let mut layer = vec![];
        let bar = sidebar("bar", s.open).collapsible(s.kind).sheet(s.sheet).rail();
        let bar = bar.group(group([menu_item("one", "One").icon(&lucide::HOUSE)]).label("All"));
        let bar = bar.on_toggle(|s: &mut App, _| s.open = !s.open);
        let page = bar.build(el().key("body").w_full().h(10.), &t, &mut layer);
        head::root(page, layer)
    }
    fn app(open: bool, kind: Collapsible, sheet: bool) -> Runtime<App> {
        let mut rt = Runtime::new(App { open, kind, sheet }, view, (800., 400.), Env::new(true, 1.));
        rt.frame(0.05);
        rt
    }
    fn place(rt: &Runtime<App>, key: &str) -> Option<[f32; 4]> {
        rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect)
    }
    fn wait(rt: &mut Runtime<App>, secs: f32) {
        for _ in 0..(secs / 0.02) as usize {
            rt.frame(0.02);
        }
    }
    #[test]
    fn the_rail_slides_it_out_in_200_ms_and_back() {
        let mut rt = app(true, Collapsible::Offcanvas, false);
        assert_eq!(place(&rt, "body").unwrap()[0], 256.);
        rt.pointer_down(260., 200.);
        rt.pointer_up(260., 200.);
        wait(&mut rt, 0.1);
        let x = place(&rt, "body").unwrap()[0];
        assert!(x > 60. && x < 200., "{x} is not on its way");
        wait(&mut rt, 0.3);
        assert_eq!(place(&rt, "body").unwrap()[0], 0.);
        rt.pointer_down(3., 200.);
        rt.pointer_up(3., 200.);
        wait(&mut rt, 0.4);
        assert_eq!(place(&rt, "body").unwrap()[0], 256.);
    }
    #[test]
    fn narrow_rows_are_squares() {
        let rt = app(false, Collapsible::Icon, false);
        assert_eq!(place(&rt, "one"), Some([8., 8., 32., 32.]));
        assert_eq!(place(&rt, "body").unwrap()[0], 48.);
    }
    #[test]
    fn escape_closes_the_sheet() {
        let mut rt = app(true, Collapsible::Offcanvas, true);
        assert_eq!(place(&rt, "body").unwrap()[0], 0.);
        assert!(place(&rt, "one").is_some());
        rt.key(Key::Escape.into());
        wait(&mut rt, 0.6);
        assert!(!rt.state.open && place(&rt, "one").is_none());
    }
    #[test]
    fn only_command_b_is_the_shortcut() {
        let cmd = rune::Mods { cmd: true, ..Default::default() };
        assert!(is_shortcut(&KeyEvent { key: Key::Command('b'), mods: cmd }));
        assert!(!is_shortcut(&KeyEvent { key: Key::Command('k'), mods: cmd }));
        assert!(!is_shortcut(&Key::Text("b".into()).into()));
    }
}
