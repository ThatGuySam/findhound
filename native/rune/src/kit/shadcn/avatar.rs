use super::*;
use rune::{Pixels, SurfaceFit, el, row, text};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    Sm,
    #[default]
    Default,
    Lg,
}
impl Size {
    /// Width and height.
    pub fn points(self) -> f32 {
        match self {
            Self::Sm => 24.,
            Self::Default => 32.,
            Self::Lg => 40.,
        }
    }
    fn style(self) -> TextStyle {
        if self == Self::Sm { text_xs(weight::REGULAR) } else { text_sm(weight::REGULAR) }
    }
}
/// The 2 wide edge that parts an avatar from what is behind it.
fn edge(e: El, t: &Theme) -> El {
    e.box_shadow(Shadow { x: 0., y: 0., blur: 0., spread: 2., color: t.background, inset: false })
}
#[derive(Clone)]
pub struct Avatar {
    name: String,
    letters: String,
    image: Option<Pixels>,
    size: Size,
    badge: Option<(Option<Color>, Option<&'static Icon>)>,
}
/// A person or a project. `letters` show while there is no image, `name` is for screen readers.
pub fn avatar(letters: impl Into<String>, name: impl Into<String>) -> Avatar {
    Avatar { name: name.into(), letters: letters.into(), image: None, size: Size::Default, badge: None }
}
impl Avatar {
    /// Pass `None` until the image has loaded, or when it can't.
    pub fn image(mut self, p: Option<Pixels>) -> Self {
        self.image = p;
        self
    }
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    /// A dot at the bottom right, in the primary color or in `color`.
    pub fn badge(mut self, color: Option<Color>) -> Self {
        self.badge = Some((color, None));
        self
    }
    /// The dot with an icon in it. The smallest size leaves the icon out.
    pub fn badge_icon(mut self, i: &'static Icon) -> Self {
        self.badge = Some((None, Some(i)));
        self
    }
    fn face(&self, t: &Theme) -> El {
        let d = self.size.points();
        let e = row().center().size(d, d).radius(radius::FULL);
        match &self.image {
            Some(p) => e.pixels_fit(p, SurfaceFit::Fill),
            None => {
                let letters = text(self.letters.clone()).font(self.size.style());
                e.fill(t.muted).child(letters.color(t.muted_foreground).a11y_hidden())
            }
        }
    }
    pub fn build(self, t: &Theme) -> El {
        let mut e = self.face(t);
        if let Some((color, icon)) = self.badge {
            let d = match self.size {
                Size::Sm => 8.,
                Size::Default => 10.,
                Size::Lg => 12.,
            };
            let dot = row().center().size(d, d).radius(radius::FULL).fill(color.unwrap_or(t.primary));
            let icon = icon.filter(|_| self.size != Size::Sm);
            let dot = dot.children(icon.map(|i| glyph(i, 8., t.primary_foreground)));
            e = e.child(edge(dot, t).pin(None, None, Some(0.), Some(0.)));
        }
        e.role("img").label(self.name)
    }
}

pub struct AvatarGroup {
    size: Size,
    avatars: Vec<Avatar>,
    more: Option<(String, Option<&'static Icon>)>,
}
/// Avatars that overlap by 8, each on top of the one before.
pub fn avatar_group(avatars: impl IntoIterator<Item = Avatar>) -> AvatarGroup {
    AvatarGroup { size: Size::Default, avatars: avatars.into_iter().collect(), more: None }
}
impl AvatarGroup {
    /// For all of them.
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    /// A last circle with a text such as "+3".
    pub fn count(mut self, s: impl Into<String>) -> Self {
        self.more = Some((s.into(), None));
        self
    }
    /// A last circle with an icon.
    pub fn count_icon(mut self, i: &'static Icon, name: impl Into<String>) -> Self {
        self.more = Some((name.into(), Some(i)));
        self
    }
    pub fn build(self, t: &Theme) -> El {
        let size = self.size;
        let mut all: Vec<El> =
            self.avatars.into_iter().map(|a| edge(a.size(size).build(t), t)).collect();
        if let Some((words, icon)) = self.more {
            let d = size.points();
            let e = row().center().size(d, d).radius(radius::FULL).fill(t.muted);
            let e = match icon {
                Some(i) => {
                    let s = [12., 16., 20.][size as usize];
                    e.child(glyph(i, s, t.muted_foreground)).role("img").label(words)
                }
                // The count keeps its text size in every size.
                None => e.child(text(words).font(text_sm(weight::REGULAR)).color(t.muted_foreground)),
            };
            all.push(edge(e, t));
        }
        let overlap = |(i, e): (usize, El)| if i > 0 { e.ml(-8.) } else { e };
        row().center_y().role("group").children(all.into_iter().enumerate().map(overlap))
    }
}
