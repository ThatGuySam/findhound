//! Where the current page is, as a row of links.
use super::*;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
enum Between {
    Icon(Icon),
    Text(SharedString),
}

/// Parts get a chevron between them.
#[derive(IntoElement)]
pub struct Breadcrumb {
    id: ElementId,
    between: Between,
    parts: Vec<AnyElement>,
}

pub fn breadcrumb(id: impl Into<ElementId>) -> Breadcrumb {
    Breadcrumb {
        id: id.into(),
        between: Between::Icon(Icon::ChevronRight),
        parts: vec![],
    }
}

impl Breadcrumb {
    pub fn link(
        mut self,
        label: impl Into<SharedString>,
        run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        let label = label.into();
        let link = BreadcrumbLink {
            id: (ElementId::from("link"), self.parts.len().to_string()).into(),
            label,
            click: Box::new(run),
        };
        self.parts.push(link.into_any_element());
        self
    }
    /// The current page, at the end.
    pub fn page(mut self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        let page = slot(|el, t| el.text_color(t.color.foreground)).child(label);
        self.parts.push(page.into_any_element());
        self
    }
    /// Stands for the levels that are left out.
    pub fn ellipsis(mut self) -> Self {
        let dots = slot(|el, t| {
            el.flex()
                .items_center()
                .justify_center()
                .size(px(t.pick(20., 36.)))
                .child(Icon::Ellipsis.draw(px(t.pick(14., 16.)), t.color.muted_foreground))
        });
        self.parts.push(dots.into_any_element());
        self
    }
    /// Anything else, such as a button that opens a menu.
    pub fn child(mut self, part: impl IntoElement) -> Self {
        self.parts.push(part.into_any_element());
        self
    }
    /// What stands between the parts, in place of the chevron.
    pub fn separator(mut self, icon: Icon) -> Self {
        self.between = Between::Icon(icon);
        self
    }
    pub fn separator_text(mut self, text: impl Into<SharedString>) -> Self {
        self.between = Between::Text(text.into());
        self
    }
}

impl RenderOnce for Breadcrumb {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let quiet = t.color.muted_foreground;
        let between = |i: usize| {
            (i > 0).then(|| match &self.between {
                Between::Icon(icon) => icon
                    .draw(px(t.pick(11., 14.)), quiet.opacity(t.pick(0.8, 1.)))
                    .into_any_element(),
                Between::Text(text) => text.clone().into_any_element(),
            })
        };
        let mut all = vec![];
        for (i, part) in self.parts.into_iter().enumerate() {
            all.extend(between(i));
            all.push(part);
        }
        div()
            .id(self.id)
            .role(gpui::Role::Navigation)
            .aria_label("Breadcrumb")
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(t.pick(5., 10.)))
            .text_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .text_color(quiet)
            .children(all)
    }
}

#[derive(IntoElement)]
struct BreadcrumbLink {
    id: ElementId,
    label: SharedString,
    click: Click,
}
impl RenderOnce for BreadcrumbLink {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = own_focus(self.id.clone(), window, cx);
        let (state, now) = feel(self.id.clone(), Some(&focus), window, cx);
        let t = cx.theme().clone();
        let c = &t.color;
        let color = if now.over || now.ring {
            c.foreground
        } else {
            c.muted_foreground
        };
        let color = toward(self.id.clone(), "text", color, t.quick(), window, cx);
        let ring = ring(&t, false, f32::from(now.ring as u8));
        div()
            .id(self.id)
            .relative()
            .role(gpui::Role::Link)
            .aria_label(self.label.clone())
            .track_focus(&focus)
            .feel(&state)
            .text_color(color)
            .when(now.ring, |el| {
                el.child(plate(t.radius.xs).ring(ring.0, ring.1))
            })
            .child(div().relative().child(self.label))
            .on_click(self.click)
    }
}
