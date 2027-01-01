//! Round pictures of people, with letters when there is no picture, and groups of them.
use super::*;
use gpui::{
    AnyElement, App, Hsla, ImageSource, IntoElement, ObjectFit, Pixels, RenderOnce, SharedString,
    Window, div, img, prelude::*, px,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum AvatarSize {
    Sm,
    #[default]
    Default,
    Lg,
}
impl AvatarSize {
    fn side(self, t: &Theme) -> Pixels {
        px(match self {
            AvatarSize::Sm => t.pick(20., 24.),
            AvatarSize::Default => t.pick(28., 32.),
            AvatarSize::Lg => t.pick(36., 40.),
        })
    }
}

#[derive(Clone, IntoElement)]
pub struct Avatar {
    letters: SharedString,
    name: Option<SharedString>,
    image: Option<ImageSource>,
    icon: Option<Icon>,
    size: AvatarSize,
    side: Option<Pixels>,
    grayscale: bool,
    ring: bool,
    badge: Option<AvatarBadge>,
}

/// The letters show until there is a picture, and when it can't be loaded.
pub fn avatar(letters: impl Into<SharedString>) -> Avatar {
    Avatar {
        letters: letters.into(),
        name: None,
        image: None,
        icon: None,
        size: Default::default(),
        side: None,
        grayscale: false,
        ring: false,
        badge: None,
    }
}

impl Avatar {
    pub fn image(mut self, image: impl Into<ImageSource>) -> Self {
        self.image = Some(image.into());
        self
    }
    /// Who it is, for screen readers. Leave it out where the name stands beside it.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// A symbol in place of letters.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }
    /// Any other width and height.
    pub fn side(mut self, side: Pixels) -> Self {
        self.side = Some(side);
        self
    }
    pub fn grayscale(mut self) -> Self {
        self.grayscale = true;
        self
    }
    pub fn badge(mut self, badge: AvatarBadge) -> Self {
        self.badge = Some(badge);
        self
    }
}

/// A dot at the bottom right, for a state such as online.
#[derive(Clone, Copy, Default)]
pub struct AvatarBadge {
    color: Option<Hsla>,
    icon: Option<Icon>,
}
pub fn avatar_badge() -> AvatarBadge {
    AvatarBadge::default()
}
impl AvatarBadge {
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
    /// Small avatars leave it out.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// Letters or a symbol on a muted circle.
fn circle(t: &Theme, side: Pixels, content: Result<Icon, SharedString>) -> gpui::Div {
    let c = &t.color;
    let share = f32::from(side) / 32.;
    let text = match (t.swift(), share < 0.8) {
        // macOS scales the letters with the circle.
        (true, _) => px(f32::from(side) * 0.4),
        (false, true) => t.text.xs.size,
        (false, false) => t.text.sm.size,
    };
    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .size(side)
        .rounded_full()
        // Solid, so the one behind it in a group doesn't show through.
        .bg(c.background)
        .text_size(text)
        .line_height(side)
        .font_weight(t.pick(MEDIUM, gpui::FontWeight::NORMAL))
        .text_color(c.muted_foreground)
        .child(plate(px(999.)).bg(t.pick(c.pressed, c.muted)))
        .child(match content {
            Ok(icon) => icon
                .draw(px(16. * share.clamp(0.75, 1.25)), c.muted_foreground)
                .into_any_element(),
            Err(letters) => div().relative().child(letters).into_any_element(),
        })
}

/// A band of the window's color around something, to set it apart from what is behind it.
fn band(t: &Theme) -> Plate {
    plate(px(999.)).ring(t.color.background, px(2.))
}

impl RenderOnce for Avatar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let side = self.side.unwrap_or(self.size.side(&t));
        let content = self.icon.ok_or(self.letters.clone());
        let face: AnyElement = match self.image {
            None => circle(&t, side, content).into_any_element(),
            Some(image) => {
                let fallback = {
                    let t = t.clone();
                    move || circle(&t, side, content.clone()).into_any_element()
                };
                img(image)
                    .size(side)
                    .rounded_full()
                    .object_fit(ObjectFit::Cover)
                    .grayscale(self.grayscale)
                    .with_fallback(fallback.clone())
                    .with_loading(fallback)
                    .into_any_element()
            }
        };
        let badge = self.badge.map(|badge| {
            let (dot, glyph) = match f32::from(side) {
                s if s < 26. => (8., 0.),
                s if s < 36. => (10., 8.),
                _ => (12., 8.),
            };
            let icon = badge.icon.filter(|_| glyph > 0.);
            div()
                .absolute()
                .right_0()
                .bottom_0()
                .flex()
                .items_center()
                .justify_center()
                .size(px(dot))
                .child(band(&t).bg(badge.color.unwrap_or(t.color.primary)))
                .children(icon.map(|icon| icon.draw(px(glyph), t.color.primary_foreground)))
        });
        let whole = div()
            .relative()
            .flex_none()
            .size(side)
            .when(self.ring, |el| el.child(band(&t)))
            .child(face)
            .children(badge);
        match self.name {
            None => whole.into_any_element(),
            Some(name) => whole
                .id(name.clone())
                .role(gpui::Role::Image)
                .aria_label(name)
                .into_any_element(),
        }
    }
}

/// Avatars that overlap. The count takes their size.
#[derive(IntoElement)]
pub struct AvatarGroup {
    avatars: Vec<Avatar>,
    count: Option<Result<Icon, SharedString>>,
    side: Option<Pixels>,
    grayscale: bool,
}
pub fn avatar_group() -> AvatarGroup {
    AvatarGroup {
        avatars: vec![],
        count: None,
        side: None,
        grayscale: false,
    }
}
impl AvatarGroup {
    pub fn avatar(mut self, avatar: Avatar) -> Self {
        self.avatars.push(avatar);
        self
    }
    /// How many more there are, such as +3.
    pub fn count(mut self, count: impl Into<SharedString>) -> Self {
        self.count = Some(Err(count.into()));
        self
    }
    pub fn count_icon(mut self, icon: Icon) -> Self {
        self.count = Some(Ok(icon));
        self
    }
    /// One size for all of them.
    pub fn size(mut self, side: Pixels) -> Self {
        self.side = Some(side);
        self
    }
    pub fn grayscale(mut self) -> Self {
        self.grayscale = true;
        self
    }
}

impl RenderOnce for AvatarGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let first = self.avatars.first();
        let side = self
            .side
            .or(first.and_then(|a| a.side))
            .unwrap_or_else(|| first.map(|a| a.size).unwrap_or_default().side(t));
        let count = self.count.map(|count| {
            div()
                .relative()
                .child(band(t))
                .child(circle(t, side, count))
                .into_any_element()
        });
        let avatars = self.avatars.into_iter().map(|mut avatar| {
            avatar.ring = true;
            avatar.grayscale |= self.grayscale;
            avatar.side = self.side.or(avatar.side);
            avatar.into_any_element()
        });
        // Swift overlaps by a quarter, which is 8 of 32 as well.
        let overlap = t.pick(side * -0.25, px(-8.));
        let all = avatars.chain(count).enumerate();
        div()
            .flex()
            .flex_none()
            .items_center()
            .children(all.map(|(i, el)| {
                div()
                    .flex_none()
                    .when(i > 0, |div| div.ml(overlap))
                    .child(el)
            }))
    }
}
