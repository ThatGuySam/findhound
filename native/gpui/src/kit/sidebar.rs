//! shadcn's Sidebar with all its variants, and the source list macOS apps have at the side.
//! The provider lays out the sidebar and the page, and keeps what is open.
use super::accordion::turned;
use super::dialog::{Changed, Door, door, part_id};
use super::*;
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Div, Edges, ElementId, Hsla, IntoElement,
    MouseButton, ParentElement, Pixels, RenderOnce, Role, SharedString, Stateful, Styled,
    Subscription, Window, deferred, div, prelude::*, px,
};
use gpui_base::MotionReveal;
use std::{rc::Rc, sync::Arc, time::Duration};

type Run = Rc<dyn Fn(&mut Window, &mut App)>;
type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SidebarVariant {
    /// Against the edge, with a line to the page.
    #[default]
    Sidebar,
    /// A card of its own beside the page.
    Floating,
    /// The page is the card, and the sidebar lies behind it.
    Inset,
}

/// What is left of it when it closes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SidebarCollapse {
    #[default]
    Offcanvas,
    Icon,
    /// It can't close.
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SidebarItemSize {
    Sm,
    #[default]
    Default,
    Lg,
}

/// Opens and closes the sidebar. The sidebar and the page both get a copy.
#[derive(Clone)]
pub struct SidebarState {
    id: ElementId,
    wide: Door,
    sheet: Door,
    narrow: bool,
}
impl SidebarState {
    fn door(&self) -> &Door {
        if self.narrow { &self.sheet } else { &self.wide }
    }
    pub fn is_open(&self, cx: &App) -> bool {
        self.door().is_open(cx)
    }
    /// The window is too narrow for both, so the sidebar opens over the page.
    pub fn is_narrow(&self) -> bool {
        self.narrow
    }
    pub fn set_open(&self, open: bool, window: &mut Window, cx: &mut App) {
        self.door().set(open, window, cx)
    }
    pub fn toggle(&self, window: &mut Window, cx: &mut App) {
        self.door().toggle(window, cx)
    }
}

/// The button that opens and closes it. Put it anywhere in the page.
pub fn sidebar_trigger(state: &SidebarState) -> SidebarTrigger {
    SidebarTrigger {
        state: state.clone(),
        icon: Icon::PanelLeft,
    }
}
#[derive(IntoElement)]
pub struct SidebarTrigger {
    state: SidebarState,
    icon: Icon,
}
impl SidebarTrigger {
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }
}
impl RenderOnce for SidebarTrigger {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        // 28 in both looks, which is between shadcn's button sizes.
        let size = cx.theme().pick(ButtonSize::Icon, ButtonSize::IconSm);
        button(part_id(&state.id, "trigger"))
            .variant(ButtonVariant::Ghost)
            .size(size)
            .icon(self.icon)
            .name("Toggle Sidebar")
            .on_click(move |_, window, cx| state.toggle(window, cx))
    }
}

struct Extra {
    icon: Icon,
    name: SharedString,
    run: Run,
}

/// A row under another one.
pub struct SidebarSubItem {
    id: SharedString,
    label: SharedString,
    icon: Option<Icon>,
    size: SidebarItemSize,
    active: bool,
    disabled: bool,
    click: Option<Click>,
}
pub fn sidebar_sub_item(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
) -> SidebarSubItem {
    SidebarSubItem {
        id: id.into(),
        label: label.into(),
        icon: None,
        size: Default::default(),
        active: false,
        disabled: false,
        click: None,
    }
}

/// A row: an icon, a label, and what may stand behind it.
pub struct SidebarItem {
    row: SidebarSubItem,
    media: Option<AnyElement>,
    detail: Option<SharedString>,
    trailing: Option<Icon>,
    outline: bool,
    badge: Option<SharedString>,
    action: Option<Extra>,
    on_hover: bool,
    tooltip: Option<SharedString>,
    sub: Vec<SidebarSubItem>,
    folds: Option<bool>,
}
pub fn sidebar_item(id: impl Into<SharedString>, label: impl Into<SharedString>) -> SidebarItem {
    SidebarItem {
        row: sidebar_sub_item(id, label),
        media: None,
        detail: None,
        trailing: None,
        outline: false,
        badge: None,
        action: None,
        on_hover: false,
        tooltip: None,
        sub: vec![],
        folds: None,
    }
}

impl SidebarSubItem {
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// Small text at the same height. There is no large one.
    pub fn size(mut self, size: SidebarItemSize) -> Self {
        self.size = size;
        self
    }
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_click(mut self, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.click = Some(Rc::new(run));
        self
    }
}
impl SidebarItem {
    pub fn icon(mut self, icon: Icon) -> Self {
        self.row.icon = Some(icon);
        self
    }
    /// Instead of an icon, such as a logo or a picture. 32 × 32 in a large row, where it is
    /// what stays when the sidebar shrinks to icons.
    pub fn media(mut self, media: impl IntoElement) -> Self {
        self.media = Some(media.into_any_element());
        self
    }
    /// A second, smaller line under the label.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    pub fn trailing(mut self, icon: Icon) -> Self {
        self.trailing = Some(icon);
        self
    }
    pub fn size(mut self, size: SidebarItemSize) -> Self {
        self.row.size = size;
        self
    }
    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }
    pub fn active(mut self, active: bool) -> Self {
        self.row.active = active;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.row.disabled = disabled;
        self
    }
    pub fn badge(mut self, text: impl Into<SharedString>) -> Self {
        self.badge = Some(text.into());
        self
    }
    /// A small button at the end of the row.
    pub fn action(
        mut self,
        icon: Icon,
        name: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some(Extra {
            icon,
            name: name.into(),
            run: Rc::new(run),
        });
        self
    }
    /// Show the action only while the pointer or the focus is in the row.
    pub fn action_on_hover(mut self) -> Self {
        self.on_hover = true;
        self
    }
    /// What shows beside the icon when only icons are left. Without this, the label.
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }
    pub fn sub(mut self, item: SidebarSubItem) -> Self {
        self.sub.push(item);
        self
    }
    /// Pressing the row shows and hides the rows under it.
    pub fn collapsible(mut self, open: bool) -> Self {
        self.folds = Some(open);
        self
    }
    pub fn on_click(mut self, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.row.click = Some(Rc::new(run));
        self
    }
}

enum Piece {
    Item(Box<SidebarItem>),
    Other(AnyElement),
    Skeleton(usize),
}

pub struct SidebarGroup {
    label: Option<SharedString>,
    action: Option<Extra>,
    folds: Option<bool>,
    hides: bool,
    pieces: Vec<Piece>,
}
/// Rows that belong together. The label may be empty.
pub fn sidebar_group(label: impl Into<SharedString>) -> SidebarGroup {
    let label = label.into();
    SidebarGroup {
        label: (!label.is_empty()).then_some(label),
        action: None,
        folds: None,
        hides: false,
        pieces: vec![],
    }
}
impl SidebarGroup {
    pub fn item(mut self, item: SidebarItem) -> Self {
        self.pieces.push(Piece::Item(Box::new(item)));
        self
    }
    pub fn child(mut self, element: impl IntoElement) -> Self {
        self.pieces.push(Piece::Other(element.into_any_element()));
        self
    }
    /// This many gray rows, for while the real ones load.
    pub fn skeleton(mut self, rows: usize) -> Self {
        self.pieces.push(Piece::Skeleton(rows));
        self
    }
    /// A small button beside the label.
    pub fn action(
        mut self,
        icon: Icon,
        name: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some(Extra {
            icon,
            name: name.into(),
            run: Rc::new(run),
        });
        self
    }
    /// Pressing the label shows and hides the group.
    pub fn collapsible(mut self, open: bool) -> Self {
        self.folds = Some(open);
        self
    }
    /// Leave it out when only icons are left.
    pub fn hide_as_icons(mut self) -> Self {
        self.hides = true;
        self
    }
}

enum Block {
    Group(SidebarGroup),
    Separator,
}

pub struct Sidebar {
    side: Edge,
    variant: SidebarVariant,
    collapse: SidebarCollapse,
    width: Option<Pixels>,
    header: Vec<Piece>,
    body: Vec<Block>,
    footer: Vec<Piece>,
    rail: bool,
}
pub fn sidebar() -> Sidebar {
    Sidebar {
        side: Edge::Left,
        variant: Default::default(),
        collapse: Default::default(),
        width: None,
        header: vec![],
        body: vec![],
        footer: vec![],
        rail: false,
    }
}
impl Sidebar {
    /// Left or right.
    pub fn side(mut self, side: Edge) -> Self {
        self.side = side;
        self
    }
    pub fn variant(mut self, variant: SidebarVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn collapsible(mut self, collapse: SidebarCollapse) -> Self {
        self.collapse = collapse;
        self
    }
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(width.into());
        self
    }
    /// The header and footer stay while the groups scroll.
    pub fn header(mut self, element: impl IntoElement) -> Self {
        self.header.push(Piece::Other(element.into_any_element()));
        self
    }
    pub fn header_item(mut self, item: SidebarItem) -> Self {
        self.header.push(Piece::Item(Box::new(item)));
        self
    }
    pub fn footer(mut self, element: impl IntoElement) -> Self {
        self.footer.push(Piece::Other(element.into_any_element()));
        self
    }
    pub fn footer_item(mut self, item: SidebarItem) -> Self {
        self.footer.push(Piece::Item(Box::new(item)));
        self
    }
    pub fn group(mut self, group: SidebarGroup) -> Self {
        self.body.push(Block::Group(group));
        self
    }
    pub fn separator(mut self) -> Self {
        self.body.push(Block::Separator);
        self
    }
    /// A strip along the edge that opens and closes it too.
    pub fn rail(mut self) -> Self {
        self.rail = true;
        self
    }
}

type Build = Box<dyn FnOnce(&SidebarState, &mut Window, &mut App) -> Sidebar>;
type Page = Box<dyn FnOnce(&SidebarState, &mut Window, &mut App) -> AnyElement>;

/// Fills its parent with a sidebar and a page.
#[derive(IntoElement)]
pub struct SidebarProvider {
    id: ElementId,
    open: Option<bool>,
    start: bool,
    changed: Option<Changed>,
    breakpoint: Option<Pixels>,
    shortcut: bool,
    sidebar: Option<Build>,
    page: Option<Page>,
}
pub fn sidebar_provider(id: impl Into<ElementId>) -> SidebarProvider {
    SidebarProvider {
        id: id.into(),
        open: None,
        start: true,
        changed: None,
        breakpoint: None,
        shortcut: true,
        sidebar: None,
        page: None,
    }
}
impl SidebarProvider {
    /// Keep the state yourself. Without this it remembers.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }
    pub fn default_open(mut self, open: bool) -> Self {
        self.start = open;
        self
    }
    pub fn on_open_change(mut self, run: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.changed = Some(Rc::new(run));
        self
    }
    /// In a window narrower than this the sidebar opens as a sheet.
    pub fn breakpoint(mut self, width: impl Into<Pixels>) -> Self {
        self.breakpoint = Some(width.into());
        self
    }
    /// Whether ⌘B, or Ctrl B, opens and closes it.
    pub fn shortcut(mut self, shortcut: bool) -> Self {
        self.shortcut = shortcut;
        self
    }
    pub fn sidebar(
        mut self,
        build: impl FnOnce(&SidebarState, &mut Window, &mut App) -> Sidebar + 'static,
    ) -> Self {
        self.sidebar = Some(Box::new(build));
        self
    }
    pub fn content<E: IntoElement>(
        mut self,
        build: impl FnOnce(&SidebarState, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.page = Some(Box::new(|state, window, cx| {
            build(state, window, cx).into_any_element()
        }));
        self
    }
}

/// Listens for the shortcut for as long as the provider is drawn.
struct Shortcut {
    state: Option<SidebarState>,
    _listener: Subscription,
}

/// What rows need to know about the sidebar they are in.
#[derive(Clone)]
struct Inside {
    id: ElementId,
    side: Edge,
    /// 1 at full width, 0 when only icons are left.
    full: f32,
    icons: bool,
}
impl Inside {
    fn key(&self, name: impl Into<SharedString>) -> ElementId {
        ElementId::NamedChild(Arc::new(self.id.clone()), name.into())
    }
}

/// How wide the sidebar is, how much room the page leaves it, and how far it is outside.
fn spread(collapse: SidebarCollapse, card: bool, full: f32, icons: f32, p: f32) -> (f32, f32, f32) {
    match collapse {
        SidebarCollapse::None => (full, full, 0.),
        SidebarCollapse::Offcanvas => (full, full * p, full * (1. - p)),
        SidebarCollapse::Icon => {
            let room = icons + if card { 16. } else { 0. };
            // A floating card's own border needs 2 more.
            let least = room + if card { 2. } else { 0. };
            (least + (full - least) * p, room + (full - room) * p, 0.)
        }
    }
}

impl RenderOnce for SidebarProvider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let c = &t.color;
        let breakpoint = self.breakpoint.unwrap_or(px(t.pick(560., 768.)));
        let narrow = window.viewport_size().width < breakpoint;
        let wide = door(&self.id, self.open, self.start, self.changed, window, cx);
        let over_page = part_id(&self.id, "sheet");
        let state = SidebarState {
            id: self.id.clone(),
            wide,
            sheet: door(&over_page, None, false, None, window, cx),
            narrow,
        };
        let listens = self.shortcut;
        let shortcut = window.use_keyed_state(part_id(&self.id, "shortcut"), cx, |window, cx| {
            let (this, here) = (cx.weak_entity(), window.window_handle());
            Shortcut {
                state: None,
                _listener: cx.intercept_keystrokes(move |event, window, cx| {
                    let (key, held) = (&event.keystroke.key, event.keystroke.modifiers);
                    let only = held.secondary(cx) && held.number_of_modifiers() == 1;
                    if key != "b" || !only || window.window_handle() != here {
                        return;
                    }
                    let Ok(Some(state)) =
                        this.read_with(cx, |this: &Shortcut, _| this.state.clone())
                    else {
                        return;
                    };
                    cx.stop_propagation();
                    state.toggle(window, cx)
                }),
            }
        });
        shortcut.update(cx, |this, _| {
            this.state = listens.then(|| state.clone());
        });

        let bar = match self.sidebar {
            Some(build) => build(&state, window, cx),
            None => sidebar(),
        };
        let page = self.page.map(|build| build(&state, window, cx));
        let root = div()
            .id(self.id.clone())
            .relative()
            .size_full()
            .flex()
            .overflow_hidden()
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .text_color(c.foreground);
        let fixed = bar.collapse == SidebarCollapse::None;
        let right = bar.side == Edge::Right;
        if narrow && !fixed {
            let inside = Inside {
                id: over_page.clone(),
                side: bar.side,
                full: 1.,
                icons: false,
            };
            let set = state.sheet.clone();
            let sheet = sheet(part_id(&over_page, "panel"))
                .open(state.is_open(cx))
                .on_open_change(move |open, window, cx| set.set(open, window, cx))
                .side(bar.side)
                .width(px(288.))
                .background(c.sidebar)
                .title("Sidebar")
                .description("Displays the mobile sidebar.")
                .bare()
                .content(move |_, window, cx| inner(bar, &inside, window, cx));
            return root
                .child(div().flex_1().min_w_0().h_full().children(page))
                .child(sheet);
        }

        let open = fixed || state.is_open(cx);
        let timing = match t.swift() {
            true => over(250, ease_in_out()),
            false => over(200, gpui_base::Easing::Linear),
        };
        let p = f32::from(open as u8);
        let p = toward(self.id.clone(), "open", p, timing, window, cx);
        let icons = bar.collapse == SidebarCollapse::Icon;
        let inset = bar.variant == SidebarVariant::Inset;
        let card = bar.variant != SidebarVariant::Sidebar && !fixed;
        let full = bar.width.map_or(t.pick(220., 256.), f32::from);
        let (width, room, out) = spread(bar.collapse, card, full, 48., p);
        let inside = Inside {
            id: part_id(&self.id, "bar"),
            side: bar.side,
            full: if icons { p } else { 1. },
            icons: icons && !open,
        };
        let edge = |el: Div, at: f32| {
            if right {
                el.right(px(at))
            } else {
                el.left(px(at))
            }
        };
        let skin = match bar.variant {
            _ if fixed => plate(px(0.)).bg(c.sidebar),
            SidebarVariant::Sidebar => {
                let mut line = Edges::all(px(0.));
                if right {
                    line.left = px(1.)
                } else {
                    line.right = px(1.)
                }
                plate(px(0.))
                    .bg(c.sidebar)
                    .border(c.sidebar_border)
                    .border_widths(line)
            }
            SidebarVariant::Floating => plate(t.radius.lg)
                .bg(c.sidebar)
                .border(c.sidebar_border)
                .shadow(Shadow::Sm),
            SidebarVariant::Inset => plate(px(0.)),
        };
        let rail = (bar.rail && !fixed).then(|| {
            let hidden = bar.collapse == SidebarCollapse::Offcanvas && !open;
            rail(&state, right, open, hidden, &inside, window, cx)
                .map(|el| {
                    let at = px(width - out - 8.);
                    if right { el.right(at) } else { el.left(at) }
                })
                .into_any_element()
        });
        let floating = bar.variant == SidebarVariant::Floating;
        let bar = (width > out).then(|| {
            edge(div(), -out)
                .absolute()
                .top_0()
                .bottom_0()
                .w(px(width))
                .when(card, |el| el.p(px(8.)))
                .child(
                    div()
                        .relative()
                        .size_full()
                        .child(skin)
                        // A pointer on the sidebar is not on the page under it.
                        .occlude()
                        .when(floating, |el| el.p(px(1.)))
                        .child(inner(bar, &inside, window, cx)),
                )
        });
        let gap = div().flex_none().h_full().w(px(room));
        let beside = px(8. * (1. - p));
        let page = div()
            .relative()
            .flex_1()
            .min_w_0()
            .when(!inset, |el| {
                el.h_full().child(plate(px(0.)).bg(c.background))
            })
            .when(inset, |el| {
                let (near, far) = (beside, px(8.));
                el.my(px(8.))
                    .ml(if right { far } else { near })
                    .mr(if right { near } else { far })
                    .child(
                        plate(t.radius.xl)
                            .bg(c.background)
                            .border(t.pick(c.border, clear()))
                            .shadow(Shadow::Sm),
                    )
            })
            .children(page);
        let (first, second) = if right { (page, gap) } else { (gap, page) };
        root.when(inset, |el| el.bg(c.sidebar))
            .child(first)
            .child(second)
            .children(bar)
            .children(rail)
    }
}

/// 16 wide, centered on the edge.
fn rail(
    state: &SidebarState,
    right: bool,
    open: bool,
    hidden: bool,
    inside: &Inside,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let t = cx.theme().clone();
    let id = inside.key("rail");
    let (feeling, now) = feel(id.clone(), None, window, cx);
    let lit = f32::from(now.over as u8);
    let lit = toward(id.clone(), "line", lit, t.quick(), window, cx);
    let state = state.clone();
    // Once the sidebar is gone, the strip itself shows where it is.
    let line = if hidden { 14. } else { 7. };
    div()
        .id(id)
        .absolute()
        .top_0()
        .bottom_0()
        .w(px(16.))
        .map(|el| {
            if open != right {
                el.cursor_w_resize()
            } else {
                el.cursor_e_resize()
            }
        })
        .when(hidden, |el| el.bg(t.color.sidebar.opacity(lit)))
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .map(|el| {
                    if right {
                        el.right(px(line))
                    } else {
                        el.left(px(line))
                    }
                })
                .w(px(2.))
                .bg(t.color.sidebar_border.opacity(lit)),
        )
        .feel(&feeling)
        .role(Role::Button)
        .aria_label("Toggle Sidebar")
        .on_click(move |_, window, cx| state.toggle(window, cx))
}

fn inner(bar: Sidebar, inside: &Inside, window: &mut Window, cx: &mut App) -> AnyElement {
    let t = cx.theme().clone();
    let ends = |pieces: Vec<Piece>, window: &mut Window, cx: &mut App| {
        (!pieces.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(8.))
                .p(px(8.))
                .children(pieces.into_iter().map(|p| piece(p, inside, window, cx)))
        })
    };
    let header = ends(bar.header, window, cx);
    let footer = ends(bar.footer, window, cx);
    let blocks: Vec<AnyElement> = bar
        .body
        .into_iter()
        .enumerate()
        .filter_map(|(i, block)| match block {
            Block::Separator => Some(
                div()
                    .flex_none()
                    .mx(px(8.))
                    .h(px(1.))
                    .bg(t.color.sidebar_border)
                    .into_any_element(),
            ),
            Block::Group(group) if group.hides && inside.icons => None,
            Block::Group(group) => Some(show_group(group, i, inside, window, cx)),
        })
        .collect();
    let mut area = scroll_area(inside.key("scroll"))
        .focusable(false)
        .flex_1()
        .min_h_0()
        .w_full();
    if inside.icons {
        area = area.bars(ScrollBars::Never);
    }
    div()
        .id(inside.key("inner"))
        .size_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .text_size(t.text.sm.size)
        .line_height(t.text.sm.line)
        .text_color(t.color.sidebar_foreground)
        .role(Role::Navigation)
        .aria_label("Sidebar")
        .children(header)
        .child(
            area.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(t.pick(4., 8.)))
                    .children(blocks),
            ),
        )
        .children(footer)
        .into_any_element()
}

fn piece(piece: Piece, inside: &Inside, window: &mut Window, cx: &mut App) -> AnyElement {
    match piece {
        Piece::Item(item) => show_item(*item, inside, window, cx),
        Piece::Other(element) => element,
        Piece::Skeleton(rows) => skeletons(rows, inside, cx),
    }
}

fn show_group(
    group: SidebarGroup,
    index: usize,
    inside: &Inside,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let t = cx.theme().clone();
    let c = &t.color;
    let name = group.label.clone().unwrap_or_default();
    let id = inside.key(format!("group {index} {name}"));
    let folds = group.folds;
    let door = door(&id, None, folds.unwrap_or(true), None, window, cx);
    // Icons alone have no label to open their group with.
    let open = folds.is_none() || door.is_open(cx) || inside.icons;
    let at = f32::from(open as u8);
    let at = toward(id.clone(), "open", at, over(200, ease_out()), window, cx);
    let high = t.pick(24., 32.);
    let label = group.label.filter(|_| inside.full > 0.).map(|label| {
        let focus = own_focus(id.clone(), window, cx);
        let (feeling, now) = feel(part_id(&id, "label"), Some(&focus), window, cx);
        let chevron = folds.map(|_| {
            let color = c.sidebar_foreground.opacity(0.7 * inside.full);
            turned(Icon::ChevronRight, t.pick(12., 16.), color, at * 0.25)
        });
        let text = t.pick(c.muted_foreground, c.sidebar_foreground.opacity(0.7));
        div()
            .id(part_id(&id, "label"))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(high))
            // It moves up and out, and the rows follow.
            .mt(px(-high * (1. - inside.full)))
            .px(px(8.))
            .text_size(t.text.xs.size)
            .line_height(t.text.xs.line)
            .font_weight(t.pick(SEMIBOLD, MEDIUM))
            .text_color(text.opacity(inside.full))
            .when(folds.is_some(), |el| {
                let door = door.clone();
                let back = now.over && !t.swift();
                el.child(row_plate(&t, back, now.ring))
                    .track_focus(&focus)
                    .feel(&feeling)
                    .role(Role::Button)
                    .aria_expanded(open)
                    .aria_label(label.clone())
                    .on_click(move |_, window, cx| door.toggle(window, cx))
            })
            .child(div().truncate().child(label))
            .children(chevron)
    });
    let action = group.action.filter(|_| !inside.icons).map(|extra| {
        let top = 8. + (high - 20.) / 2.;
        small_button(part_id(&id, "action"), extra, 1., window, cx)
            .0
            .top(px(top))
            .right(px(12.))
    });
    let rows = div().flex().flex_col().gap(px(t.pick(1., 4.))).children(
        group
            .pieces
            .into_iter()
            .map(|p| piece(p, inside, window, cx)),
    );
    div()
        .id(id.clone())
        .relative()
        .flex()
        .flex_col()
        .flex_none()
        .w_full()
        .p(px(8.))
        .role(Role::Group)
        .aria_label(name)
        .children(label)
        .map(|el| match folds {
            None => el.child(rows),
            // Room for the focus rings, which the fold would cut off.
            Some(_) => el.child(div().mx(px(-4.)).child(MotionReveal::new(
                part_id(&id, "rows"),
                at,
                rows.w_full().px(px(4.)).py(px(3.)).into_any_element(),
            ))),
        })
        .children(action)
        .into_any_element()
}

fn row_plate(t: &Theme, filled: bool, ringed: bool) -> Plate {
    let c = &t.color;
    let mut shape = plate(t.pick(t.radius.sm, t.radius.md));
    if filled {
        shape = shape.bg(c.sidebar_accent)
    }
    if ringed {
        shape = shape.ring(c.sidebar_ring, px(2.))
    }
    shape
}

/// The 20 × 20 button of a row or a group, and whether the pointer is on it.
fn small_button(
    id: ElementId,
    extra: Extra,
    amount: f32,
    window: &mut Window,
    cx: &mut App,
) -> (Stateful<Div>, Feel) {
    let t = cx.theme().clone();
    let c = &t.color;
    let focus = own_focus(id.clone(), window, cx);
    let (feeling, now) = feel(id.clone(), Some(&focus), window, cx);
    let amount = if now.over || now.ring { 1. } else { amount };
    let rest = t.pick(c.muted_foreground, c.sidebar_foreground);
    let color = if now.over {
        c.sidebar_accent_foreground
    } else {
        rest
    };
    let run = extra.run;
    let el = div()
        .id(id)
        .absolute()
        .flex()
        .items_center()
        .justify_center()
        .size(px(20.))
        .child(row_plate(&t, now.over, now.ring))
        .child(extra.icon.draw(px(t.pick(13., 16.)), color.opacity(amount)))
        .occlude()
        .track_focus(&focus)
        // The row under it must not count this as its own press.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .feel(&feeling)
        .role(Role::Button)
        .aria_label(extra.name)
        .on_click(move |_, window, cx| run(window, cx));
    (el, now)
}

/// Up and down go through the rows, as in a macOS source list.
fn walks(el: Stateful<Div>, t: &Theme) -> Stateful<Div> {
    if !t.swift() {
        return el;
    }
    el.on_key_down(|event, window, cx| {
        if event.keystroke.modifiers.modified() {
            return;
        }
        match event.keystroke.key.as_str() {
            "down" => window.focus_next(cx),
            "up" => window.focus_prev(cx),
            _ => return,
        }
        cx.stop_propagation()
    })
}

fn show_item(item: SidebarItem, inside: &Inside, window: &mut Window, cx: &mut App) -> AnyElement {
    use SidebarItemSize::*;
    let t = cx.theme().clone();
    let c = &t.color;
    let mac = t.swift();
    let row = item.row;
    let id = inside.key(row.id.clone());
    let button = part_id(&id, "button");
    let focus = own_focus(button.clone(), window, cx);
    let (feeling, mut now) = feel(button.clone(), Some(&focus), window, cx);
    if row.disabled {
        now = Feel::default()
    }
    let full = inside.full;
    let between = |icons: f32, wide: f32| icons + (wide - icons) * full;
    let high = match row.size {
        Sm => t.pick(24., 28.),
        Default => t.pick(28., 32.),
        Lg => t.pick(44., 48.),
    };
    let least = match row.size {
        Lg => 32.,
        _ => t.pick(28., 32.),
    };
    let high = between(least, high);
    let pad = match row.size {
        Lg => between(0., t.pick(6., 8.)),
        _ => between(8., t.pick(6., 8.)),
    };
    let glyph = px(16.);
    let text = match row.size {
        Sm => t.text.xs,
        _ => t.text.sm,
    };

    let folds = item.folds.filter(|_| !item.sub.is_empty());
    let door = door(&id, None, folds.unwrap_or(true), None, window, cx);
    let open = folds.is_none() || door.is_open(cx);
    let at = f32::from(open as u8);
    let at = toward(id.clone(), "open", at, over(200, ease_out()), window, cx);

    let top = px((high - 20.) / 2.);
    let action_id = part_id(&id, "action");
    let has_action = item.action.is_some();
    let action = item.action.filter(|_| !inside.icons).map(|extra| {
        let (_, on_it) = feel(action_id.clone(), None, window, cx);
        let shown = !item.on_hover || now.over || now.ring || on_it.over;
        let amount = f32::from(shown as u8);
        let amount = toward(action_id.clone(), "shown", amount, t.quick(), window, cx);
        small_button(action_id, extra, amount, window, cx)
            .0
            .top(top)
            .right(px(4.))
    });
    let badge = item.badge.filter(|_| !inside.icons).map(|badge| {
        div()
            .absolute()
            .top(top)
            .right(px(if has_action { 28. } else { 4. }))
            .h(px(20.))
            .min_w(px(20.))
            .px(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .text_size(t.text.xs.size)
            .line_height(t.text.xs.line)
            .font_weight(t.pick(gpui::FontWeight::NORMAL, MEDIUM))
            .text_color(
                t.pick(c.muted_foreground, c.sidebar_foreground)
                    .opacity(full),
            )
            .child(badge)
    });
    let behind = match (has_action, badge.is_some()) {
        _ if inside.icons => pad,
        (true, true) => 56.,
        (false, false) => pad,
        _ => 32.,
    };

    let filled = row.active || if mac { now.down } else { now.over || now.down };
    let color = if filled {
        c.sidebar_accent_foreground
    } else {
        c.sidebar_foreground
    };
    let mut shape = row_plate(&t, filled, now.ring);
    if item.outline {
        let line = if filled && !mac {
            c.sidebar_accent
        } else {
            c.sidebar_border
        };
        if !filled {
            shape = shape.bg(t.pick(c.secondary, c.background))
        }
        if !now.ring {
            shape = shape.ring(line, px(1.))
        }
    }
    let icon = row.icon.map(|icon| {
        let color = if mac { c.sidebar_primary } else { color };
        icon.draw(glyph, color).flex_none().into_any_element()
    });
    let media = item
        .media
        .map(|m| div().flex_none().child(m).into_any_element());
    let label = div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .child(
            div()
                .truncate()
                .when(row.active || item.detail.is_some(), |el| {
                    el.font_weight(MEDIUM)
                })
                .child(row.label.clone()),
        )
        .children(item.detail.map(|detail| {
            div()
                .truncate()
                .text_size(t.text.xs.size)
                .line_height(t.text.xs.line)
                .when(mac, |el| el.text_color(c.muted_foreground))
                .child(detail)
        }));
    let chevron = folds.map(|_| {
        let color = t.pick(c.muted_foreground, color);
        turned(Icon::ChevronRight, t.pick(12., 16.), color, at * 0.25).flex_none()
    });
    let trailing = item
        .trailing
        .map(|icon| icon.draw(glyph, color).flex_none());

    let tip = item.tooltip.unwrap_or_else(|| row.label.clone());
    let tip = tooltip_beside(
        &button,
        tip,
        inside.icons && (now.over && !now.down || now.ring),
        inside.side,
        window,
        cx,
    );
    let click = row.click.clone();
    let press = move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
        if folds.is_some() {
            door.toggle(window, cx)
        }
        if let Some(click) = &click {
            click(event, window, cx)
        }
    };
    let main = div()
        .id(button)
        .relative()
        .w_full()
        .h(px(high))
        .role(Role::Button)
        .aria_label(row.label)
        .aria_selected(row.active)
        .when(folds.is_some(), |el| el.aria_expanded(open))
        .when(row.disabled, |el| el.opacity(0.5))
        .when(!row.disabled, |el| {
            walks(el.track_focus(&focus), &t)
                .feel(&feeling)
                .on_click(press)
        })
        .child(shape)
        .child(
            div()
                .size_full()
                .flex()
                .items_center()
                .gap(px(t.pick(6., 8.)))
                .overflow_hidden()
                .pl(px(pad))
                .pr(px(behind))
                .text_size(text.size)
                .line_height(text.line)
                .text_color(color)
                .children(media)
                .children(icon)
                .child(label)
                .children(trailing)
                .children(chevron),
        )
        .children(tip);

    let sub = (!item.sub.is_empty() && !inside.icons).then(|| {
        let rows: Vec<_> = item
            .sub
            .into_iter()
            .map(|sub| show_sub(sub, &id, window, cx))
            .collect();
        let list = div()
            .flex()
            .flex_col()
            .gap(px(t.pick(1., 4.)))
            .when(mac, |el| el.pl(px(22.)).pt(px(1.)))
            .when(!mac, |el| {
                el.mx(px(14.))
                    .px(px(10.))
                    .py(px(2.))
                    .border_l_1()
                    .border_color(c.sidebar_border)
            })
            .children(rows);
        match folds {
            None => list.into_any_element(),
            Some(_) => {
                let id = part_id(&id, "sub");
                let list = div().w_full().child(list).into_any_element();
                MotionReveal::new(id, at, list).into_any_element()
            }
        }
    });
    div()
        .id(id)
        .relative()
        .w_full()
        .flex_none()
        .child(main)
        .children(badge)
        .children(action)
        .children(sub)
        .into_any_element()
}

fn show_sub(
    sub: SidebarSubItem,
    owner: &ElementId,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let t = cx.theme().clone();
    let c = &t.color;
    let id = ElementId::NamedChild(Arc::new(owner.clone()), sub.id);
    let focus = own_focus(id.clone(), window, cx);
    let (feeling, mut now) = feel(id.clone(), Some(&focus), window, cx);
    if sub.disabled {
        now = Feel::default()
    }
    let mac = t.swift();
    let filled = sub.active || if mac { now.down } else { now.over || now.down };
    let text = match sub.size {
        SidebarItemSize::Sm => t.text.xs,
        _ => t.text.sm,
    };
    let icon = sub.icon.map(|icon| {
        let color = t.pick(c.sidebar_primary, c.sidebar_accent_foreground);
        icon.draw(px(t.pick(14., 16.)), color).flex_none()
    });
    div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .gap(px(t.pick(6., 8.)))
        .w_full()
        .h(px(t.pick(24., 28.)))
        .px(px(8.))
        .text_size(text.size)
        .line_height(text.line)
        .text_color(if filled {
            c.sidebar_accent_foreground
        } else {
            c.sidebar_foreground
        })
        .role(Role::Button)
        .aria_label(sub.label.clone())
        .aria_selected(sub.active)
        .child(row_plate(&t, filled, now.ring))
        .children(icon)
        .child(div().flex_1().min_w_0().truncate().child(sub.label))
        .when(sub.disabled, |el| el.opacity(0.5))
        .when(!sub.disabled, |el| {
            walks(el.track_focus(&focus), &t)
                .feel(&feeling)
                .when_some(sub.click, |el, click| {
                    el.on_click(move |event, window, cx| click(event, window, cx))
                })
        })
        .into_any_element()
}

/// The name of a row that shows only its icon. Drawn last, so that nothing cuts it off.
fn tooltip_beside(
    id: &ElementId,
    text: SharedString,
    shown: bool,
    side: Edge,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let t = cx.theme().clone();
    let c = &t.color;
    let seen = presence(part_id(id, "tip"), shown, t.pop(), window, cx);
    if !seen.should_render() {
        return None;
    }
    let p = seen.progress;
    let mac = t.swift();
    let (back, front): (Hsla, Hsla) = t.pick(
        (c.popover, c.popover_foreground),
        (c.foreground, c.background),
    );
    let mut shape = plate(t.pick(t.radius.sm, t.radius.md))
        .bg(back)
        .scale(0.95 + 0.05 * p);
    if mac {
        shape = shape.border(c.border).shadow(Shadow::Md)
    }
    let left = side == Edge::Right;
    // A square on its corner, half under the box.
    let arrow = gpui::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let half = px(5.);
            let (at, mid) = (bounds.origin.x, bounds.center().y);
            let tip = if left { at + half } else { at - half };
            let mut path = gpui::PathBuilder::fill();
            path.move_to(gpui::point(at, mid - half));
            path.line_to(gpui::point(tip, mid));
            path.line_to(gpui::point(at, mid + half));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, back)
            }
        },
    )
    .absolute()
    .top_0()
    .bottom_0()
    .w(px(0.));
    let arrow = if left {
        arrow.right_0()
    } else {
        arrow.left_0()
    };
    let slide = px(8. * (1. - p));
    let tip = div()
        .relative()
        .flex_none()
        .px(px(t.pick(8., 12.)))
        .py(px(t.pick(4., 6.)))
        .opacity(p)
        .text_size(t.text.xs.size)
        .line_height(t.text.xs.line)
        .text_color(front)
        .whitespace_nowrap()
        .map(|el| {
            if left {
                el.left(slide)
            } else {
                el.right(slide)
            }
        })
        .child(shape)
        .when(!mac, |el| el.child(arrow))
        .child(text);
    Some(
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .map(|el| {
                let away = gpui::relative(1.);
                if left { el.right(away) } else { el.left(away) }
            })
            .px(px(t.pick(8., 5.)))
            .flex()
            .items_center()
            .child(deferred(tip).with_priority(gpui_base::TOP_PRIORITY))
            .into_any_element(),
    )
}

/// CSS `animate-pulse`: down to half and back in two seconds.
fn pulse(at: f32) -> f32 {
    let way = 1. - (at * 2. - 1.).abs();
    1. - 0.5 * ease_in_out().sample(way)
}

fn skeletons(rows: usize, inside: &Inside, cx: &App) -> AnyElement {
    let t = cx.theme().clone();
    let c = &t.color;
    let still = still(cx);
    // Uneven like real labels, and the same on every frame.
    const SHARE: [f32; 5] = [0.72, 0.56, 0.86, 0.64, 0.78];
    let icons = inside.icons;
    let rows = (0..rows).map(|i| {
        let bar = || {
            div()
                .rounded(t.pick(t.radius.xs, t.radius.md))
                .bg(t.pick(c.muted, c.accent))
        };
        let row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(t.pick(28., 32.)))
            .px(px(8.))
            .overflow_hidden()
            .child(bar().flex_none().size(px(16.)))
            .when(!icons, |el| {
                let share = gpui::relative(SHARE[i % SHARE.len()]);
                let room = div().flex_1().min_w_0();
                el.child(room.child(bar().h(px(t.pick(12., 16.))).w(share)))
            });
        if still {
            return row.into_any_element();
        }
        let round = Animation::new(Duration::from_secs(2)).repeat();
        row.with_animation(inside.key(format!("skeleton {i}")), round, |el, at| {
            el.opacity(pulse(at))
        })
        .into_any_element()
    });
    div()
        .flex()
        .flex_col()
        .gap(px(t.pick(1., 4.)))
        .children(rows)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_for_every_way_to_close() {
        use SidebarCollapse::*;
        assert_eq!(spread(None, false, 256., 48., 0.), (256., 256., 0.));
        assert_eq!(spread(Offcanvas, true, 256., 48., 1.), (256., 256., 0.));
        assert_eq!(spread(Offcanvas, false, 256., 48., 0.), (256., 0., 256.));
        assert_eq!(spread(Icon, false, 256., 48., 0.), (48., 48., 0.));
        assert_eq!(spread(Icon, true, 256., 48., 0.), (66., 64., 0.));
        assert_eq!(spread(Icon, true, 256., 48., 1.), (256., 256., 0.));
    }

    #[test]
    fn pulse_dips_to_half() {
        assert_eq!(pulse(0.), 1.);
        assert!((pulse(0.5) - 0.5).abs() < 0.01);
        assert_eq!(pulse(1.), 1.);
    }
}
