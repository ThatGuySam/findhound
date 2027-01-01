//! shadcn's Marker: a quiet line between messages, such as a date or what an agent did.
use super::calendar::child_id;
use super::*;
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, ElementId, Hsla, IntoElement,
    ParentElement, RenderOnce, SharedString, Styled, StyledText, Window, div, prelude::*, px,
};
use std::time::Duration;

/// Text with a light that runs over it every two seconds, for work in progress.
pub fn shimmer(id: impl Into<ElementId>, text: impl Into<SharedString>, color: Hsla) -> Shimmer {
    Shimmer {
        id: id.into(),
        text: text.into(),
        color,
    }
}

#[derive(IntoElement)]
pub struct Shimmer {
    id: ElementId,
    text: SharedString,
    color: Hsla,
}
impl RenderOnce for Shimmer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Shimmer { id, text, color } = self;
        if still(cx) {
            return StyledText::new(text).into_any_element();
        }
        let rtl = rtl(cx);
        // Text fades towards the light in the light look, and brightens in the dark one.
        let light = if cx.theme().dark {
            Hsla {
                l: (color.l + 0.4).max(0.8),
                a: (color.a + 0.4).min(1.),
                ..color
            }
        } else {
            color.opacity(0.2)
        };
        let size = window.text_style().font_size.to_pixels(window.rem_size());
        // CSS lights 3 letters and 40 pixels to each side. An average letter is half as wide
        // as it is high.
        let reach = 3. + 40. / (f32::from(size) * 0.52);
        let lengths: Vec<usize> = text.chars().map(char::len_utf8).collect();
        // Highlights mix a see-through color with the text's. Runs take it as it is.
        let run = window.text_style().to_run(0);
        div()
            .min_w_0()
            .with_animation(
                id,
                Animation::new(Duration::from_secs(2)).repeat(),
                move |el, now| {
                    let now = if rtl { 1. - now } else { now };
                    let middle = now * (lengths.len() as f32 + 2. * reach) - reach;
                    let runs = lengths.iter().enumerate().map(|(n, len)| {
                        let share = 1. - (n as f32 + 0.5 - middle).abs() / reach;
                        gpui::TextRun {
                            len: *len,
                            color: mix(light, color, share.max(0.)),
                            ..run.clone()
                        }
                    });
                    el.child(StyledText::new(text.clone()).with_runs(runs.collect()))
                },
            )
            .into_any_element()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkerVariant {
    #[default]
    Default,
    /// Between two lines.
    Separator,
    /// With a line below.
    Border,
}

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Marker {
    id: ElementId,
    variant: MarkerVariant,
    icon: Option<Icon>,
    media: Option<AnyElement>,
    text: Option<SharedString>,
    children: Vec<AnyElement>,
    shimmer: bool,
    status: bool,
    stacked: bool,
    underlined: bool,
    click: Option<Click>,
}

pub fn marker(id: impl Into<ElementId>) -> Marker {
    Marker {
        id: id.into(),
        variant: Default::default(),
        icon: None,
        media: None,
        text: None,
        children: vec![],
        shimmer: false,
        status: false,
        stacked: false,
        underlined: false,
        click: None,
    }
}

impl Marker {
    pub fn variant(mut self, variant: MarkerVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// Something else in place of the icon, such as a spinner.
    pub fn media(mut self, media: impl IntoElement) -> Self {
        self.media = Some(media.into_any_element());
        self
    }
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }
    /// A light runs over the text, for something that is still going on.
    pub fn shimmer(mut self) -> Self {
        self.shimmer = true;
        self
    }
    /// Screen readers say it when it changes.
    pub fn status(mut self) -> Self {
        self.status = true;
        self
    }
    /// The icon above the text.
    pub fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }
    /// Draw it as a link. Needs `on_click`.
    pub fn link(mut self) -> Self {
        self.underlined = true;
        self
    }
    pub fn on_click(mut self, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.click = Some(Box::new(run));
        self
    }
}
impl ParentElement for Marker {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Marker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let clicks = self.click.is_some();
        let focus = own_focus(self.id.clone(), window, cx);
        let (state, now) = feel(self.id.clone(), clicks.then_some(&focus), window, cx);
        let t = cx.theme().clone();
        let rtl = rtl(cx);
        let c = &t.color;
        let rest = c.muted_foreground;
        let color = if clicks && now.over {
            c.foreground
        } else {
            rest
        };
        let color = toward(self.id.clone(), "text", color, t.quick(), window, cx);
        let amount = f32::from(now.ring as u8);
        let amount = toward(self.id.clone(), "ring", amount, t.quick(), window, cx);
        let separator = self.variant == MarkerVariant::Separator;
        // Messages on the Mac sets dates between lines in the small size.
        let text = if separator && t.swift() {
            t.text.xs
        } else {
            t.text.sm
        };
        let line = || div().flex_1().min_w_0().h(px(1.)).bg(c.border);
        let content = match self.text.clone() {
            Some(text) if self.shimmer => {
                Some(shimmer(child_id(&self.id, "shimmer"), text, color).into_any_element())
            }
            text => text.map(|text| text.into_any_element()),
        };
        let content = div()
            .min_w_0()
            .when(separator, |el| el.flex_none().max_w_full().text_center())
            .when(self.underlined, |el| {
                el.underline().text_decoration_color(color)
            })
            .children(content)
            .children(self.children);
        let icon = self
            .icon
            .map(|icon| {
                icon.draw(t.pick(px(14.), px(16.)), color)
                    .into_any_element()
            })
            .or(self.media);
        let role = if self.status {
            gpui::Role::Status
        } else if self.underlined {
            gpui::Role::Link
        } else if clicks {
            gpui::Role::Button
        } else {
            gpui::Role::Group
        };
        div()
            .id(self.id)
            .relative()
            .flow(rtl)
            .when(self.stacked, |el| el.flex_col())
            .w_full()
            .min_h(px(16.))
            .items_center()
            .gap(t.pick(px(6.), px(8.)))
            .text_size(text.size)
            .line_height(text.line)
            .text_color(color)
            .role(role)
            .when_some(self.text, |el, text| el.aria_label(text))
            .when(self.variant == MarkerVariant::Border, |el| {
                el.pb(px(8.)).border_b_1().border_color(c.border)
            })
            .when(amount > 0., |el| {
                let (color, width) = ring(&t, false, amount);
                let hold = div().absolute().inset(px(-2.));
                el.child(hold.child(plate(t.radius.xs).ring(color, width)))
            })
            .when(separator, |el| el.child(line().margin_end(rtl, px(4.))))
            .children(icon)
            .child(content)
            .when(separator, |el| el.child(line().margin_start(rtl, px(4.))))
            .when_some(self.click, |el, click| {
                el.track_focus(&focus).feel(&state).on_click(click)
            })
    }
}
