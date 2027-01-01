//! One page per component, to compare with the shadcn site: FINDHOUND_VIEW=kit opens it.
//! FINDHOUND_PAGE=button starts on that page.
mod accordion;
mod alert;
mod alert_dialog;
mod aspect_ratio;
mod attachment;
mod avatar;
mod badge;
mod breadcrumb;
mod bubble;
mod button;
mod button_group;
mod calendar;
mod card;
mod carousel;
mod chart;
mod checkbox;
mod collapsible;
mod combobox;
mod command;
mod context_menu;
mod date_picker;
mod dialog;
mod direction;
mod drawer;
mod dropdown_menu;
mod empty;
mod field;
mod form;
mod hover_card;
mod input;
mod input_group;
mod input_otp;
mod item;
mod kbd;
mod label;
mod marker;
mod menubar;
mod message;
mod message_scroller;
mod native_select;
mod navigation_menu;
mod pagination;
mod popover;
mod progress;
mod radio_group;
mod resizable;
mod scroll_area;
mod select;
mod separator;
mod sheet;
mod sidebar;
mod skeleton;
mod slider;
mod sonner;
mod spinner;
mod switch;
mod table;
mod tabs;
mod textarea;
mod toggle;
mod toggle_group;
mod tooltip;

use crate::kit::*;
use gpui::{
    AnyElement, AnyView, App, Context, IntoElement, ParentElement, Render, ScrollHandle, Styled,
    Window, div, prelude::*, px,
};

type Build = fn(&mut Window, &mut App) -> AnyView;
/// Alphabetical, as on the shadcn site.
const PAGES: &[(&str, Build)] = &[
    ("accordion", accordion::page),
    ("alert", alert::page),
    ("alert_dialog", alert_dialog::page),
    ("aspect_ratio", aspect_ratio::page),
    ("attachment", attachment::page),
    ("avatar", avatar::page),
    ("badge", badge::page),
    ("breadcrumb", breadcrumb::page),
    ("bubble", bubble::page),
    ("button", button::page),
    ("button_group", button_group::page),
    ("calendar", calendar::page),
    ("card", card::page),
    ("carousel", carousel::page),
    ("chart", chart::page),
    ("checkbox", checkbox::page),
    ("collapsible", collapsible::page),
    ("combobox", combobox::page),
    ("command", command::page),
    ("context_menu", context_menu::page),
    ("date_picker", date_picker::page),
    ("dialog", dialog::page),
    ("direction", direction::page),
    ("drawer", drawer::page),
    ("dropdown_menu", dropdown_menu::page),
    ("empty", empty::page),
    ("field", field::page),
    ("form", form::page),
    ("hover_card", hover_card::page),
    ("input", input::page),
    ("input_group", input_group::page),
    ("input_otp", input_otp::page),
    ("item", item::page),
    ("kbd", kbd::page),
    ("label", label::page),
    ("marker", marker::page),
    ("menubar", menubar::page),
    ("message", message::page),
    ("message_scroller", message_scroller::page),
    ("native_select", native_select::page),
    ("navigation_menu", navigation_menu::page),
    ("pagination", pagination::page),
    ("popover", popover::page),
    ("progress", progress::page),
    ("radio_group", radio_group::page),
    ("resizable", resizable::page),
    ("scroll_area", scroll_area::page),
    ("select", select::page),
    ("separator", separator::page),
    ("sheet", sheet::page),
    ("sidebar", sidebar::page),
    ("skeleton", skeleton::page),
    ("slider", slider::page),
    ("sonner", sonner::page),
    ("spinner", spinner::page),
    ("switch", switch::page),
    ("table", table::page),
    ("tabs", tabs::page),
    ("textarea", textarea::page),
    ("toggle", toggle::page),
    ("toggle_group", toggle_group::page),
    ("tooltip", tooltip::page),
];

pub struct Gallery {
    page: usize,
    view: AnyView,
    scroll: ScrollHandle,
}
impl Gallery {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let wanted = std::env::var("FINDHOUND_PAGE").unwrap_or_default();
        let page = PAGES.iter().position(|p| p.0 == wanted).unwrap_or(0);
        Self {
            page,
            view: PAGES[page].1(window, cx),
            scroll: Default::default(),
        }
    }
}
impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let list = PAGES.iter().enumerate().map(|(i, (name, _))| {
            let on = i == self.page;
            div()
                .id(("page", i))
                .px(px(8.))
                .py(px(3.))
                .rounded(t.radius.sm)
                .when(on, |el| el.bg(t.color.picked))
                .hover(|el| el.bg(t.color.hover))
                .child(*name)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.page = i;
                    this.view = PAGES[i].1(window, cx);
                    cx.notify()
                }))
        });
        let look = |kit: Kit, dark: bool, name: &'static str| {
            button(name)
                .label(name)
                .size(ButtonSize::Xs)
                .variant(if t.kit == kit && t.dark == dark {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Ghost
                })
                .on_click(move |_, _, cx| set(kit, dark, cx))
        };
        div()
            .size_full()
            .flex()
            .bg(t.color.background)
            .text_color(t.color.foreground)
            .font_family(t.font.clone())
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .child(
                div()
                    .w(px(170.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .border_r_1()
                    .border_color(t.color.border)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .p(px(8.))
                            .child(look(Kit::Swift, false, "Swift"))
                            .child(look(Kit::Swift, true, "Swift dark"))
                            .child(look(Kit::Shadcn, false, "shadcn"))
                            .child(look(Kit::Shadcn, true, "shadcn dark")),
                    )
                    .child(
                        div()
                            .id("pages")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p(px(8.))
                            .children(list),
                    ),
            )
            .child(
                div()
                    .id("page")
                    .flex_1()
                    .min_w_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .p(px(24.))
                    .child(self.view.clone()),
            )
    }
}

/// A titled part of a page.
pub fn part(title: &'static str, cx: &App) -> gpui::Div {
    let t = cx.theme();
    let title = div()
        .text_size(t.text.xs.size)
        .text_color(t.color.muted_foreground)
        .child(title);
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .mb(px(24.))
        .child(title)
}
/// Things side by side.
pub fn row(children: impl IntoIterator<Item = AnyElement>) -> gpui::Div {
    let row = div().flex().flex_wrap().items_center().gap(px(12.));
    row.children(children)
}
/// A page without state of its own.
pub struct Still(pub fn(&mut Window, &mut App) -> AnyElement);
impl Render for Still {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        (self.0)(window, cx)
    }
}
pub fn still_page(draw: fn(&mut Window, &mut App) -> AnyElement, cx: &mut App) -> AnyView {
    cx.new(|_| Still(draw)).into()
}
