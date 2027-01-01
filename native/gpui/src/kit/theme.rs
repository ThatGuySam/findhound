//! The two looks in numbers. docs/looks.md holds the same values for all apps, so change
//! both together. Components read everything from here and never name a color themselves.
use gpui::{
    App, BoxShadow, FontWeight, Global, Hsla, Pixels, SharedString, WindowAppearance, hsla, px, rgb,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kit {
    #[default]
    Swift,
    Shadcn,
}
impl Kit {
    /// Unknown names mean Swift.
    pub fn named(name: &str) -> Self {
        if name == "shadcn" {
            Kit::Shadcn
        } else {
            Kit::Swift
        }
    }
    /// One value for each look.
    pub fn pick<T>(self, swift: T, shadcn: T) -> T {
        match self {
            Kit::Swift => swift,
            Kit::Shadcn => shadcn,
        }
    }
}

/// shadcn's tokens keep their names. The Swift look fills them with the macOS colors that
/// do the same job, and both share the ones a launcher needs at the end.
#[derive(Clone, Debug)]
pub struct Colors {
    pub background: Hsla,
    pub foreground: Hsla,
    pub card: Hsla,
    pub card_foreground: Hsla,
    pub popover: Hsla,
    pub popover_foreground: Hsla,
    pub primary: Hsla,
    pub primary_foreground: Hsla,
    pub secondary: Hsla,
    pub secondary_foreground: Hsla,
    pub muted: Hsla,
    pub muted_foreground: Hsla,
    pub accent: Hsla,
    pub accent_foreground: Hsla,
    pub destructive: Hsla,
    pub border: Hsla,
    pub input: Hsla,
    pub ring: Hsla,
    pub chart: [Hsla; 5],
    pub sidebar: Hsla,
    pub sidebar_foreground: Hsla,
    pub sidebar_primary: Hsla,
    pub sidebar_primary_foreground: Hsla,
    pub sidebar_accent: Hsla,
    pub sidebar_accent_foreground: Hsla,
    pub sidebar_border: Hsla,
    pub sidebar_ring: Hsla,
    /// Row under the pointer, picked row, and a button on either.
    pub hover: Hsla,
    pub picked: Hsla,
    pub control: Hsla,
    pub pressed: Hsla,
    /// Behind matched words.
    pub mark: Hsla,
    pub green: Hsla,
    pub orange: Hsla,
    /// Small text on the window: details, dates and the bottom bar.
    pub quiet: Hsla,
    /// The highlighted item of a menu, and its text.
    pub menu: Hsla,
    pub menu_foreground: Hsla,
    /// Between a dialog and the window behind it.
    pub overlay: Hsla,
    /// Inside a text field, its hint, and the selected text.
    pub field: Hsla,
    pub placeholder: Hsla,
    pub selection: Hsla,
    pub selection_foreground: Hsla,
}

/// shadcn's radius steps. Full is half the height, so there is no number for it.
#[derive(Clone, Copy, Debug)]
pub struct Radii {
    pub xs: Pixels,
    pub sm: Pixels,
    pub md: Pixels,
    pub lg: Pixels,
    pub xl: Pixels,
}

/// Heights of a control such as a button or an input.
#[derive(Clone, Copy, Debug)]
pub struct Heights {
    pub xs: Pixels,
    pub sm: Pixels,
    pub md: Pixels,
    pub lg: Pixels,
}

/// Text size and line height.
#[derive(Clone, Copy, Debug)]
pub struct Type {
    pub size: Pixels,
    pub line: Pixels,
}
#[derive(Clone, Copy, Debug)]
pub struct Types {
    pub xs: Type,
    pub sm: Type,
    pub base: Type,
    pub lg: Type,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shadow {
    None,
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
    /// Under a toast.
    Toast,
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub kit: Kit,
    pub dark: bool,
    pub color: Colors,
    pub radius: Radii,
    pub height: Heights,
    pub text: Types,
    pub font: SharedString,
    pub mono: SharedString,
}
impl Global for Theme {}

pub fn hex(color: u32, alpha: f32) -> Hsla {
    Hsla::from(rgb(color)).alpha(alpha)
}
fn black(alpha: f32) -> Hsla {
    hsla(0., 0., 0., alpha)
}
fn white(alpha: f32) -> Hsla {
    hsla(0., 0., 1., alpha)
}
pub fn clear() -> Hsla {
    hsla(0., 0., 0., 0.)
}
/// CSS color-mix in sRGB: this much of `a`, the rest of `b`.
pub fn mix(a: Hsla, b: Hsla, share: f32) -> Hsla {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    let alpha = a.a * share + b.a * (1. - share);
    let part = |x: f32, y: f32| {
        if alpha == 0. {
            0.
        } else {
            (x * a.a * share + y * b.a * (1. - share)) / alpha
        }
    };
    gpui::Rgba {
        r: part(a.r, b.r),
        g: part(a.g, b.g),
        b: part(a.b, b.b),
        a: alpha,
    }
    .into()
}

impl Theme {
    pub fn new(kit: Kit, dark: bool) -> Self {
        let step = |size: f32, line: f32| Type {
            size: px(size),
            line: px(line),
        };
        let (font, mono) = if cfg!(target_os = "macos") {
            (".SystemUIFont", "Menlo")
        } else {
            ("Inter", "DejaVu Sans Mono")
        };
        Self {
            kit,
            dark,
            color: match kit {
                Kit::Swift => swift(dark),
                Kit::Shadcn => shadcn(dark),
            },
            radius: kit.pick(
                Radii {
                    xs: px(3.5),
                    sm: px(5.),
                    md: px(7.),
                    lg: px(10.),
                    xl: px(12.),
                },
                Radii {
                    xs: px(2.),
                    sm: px(6.),
                    md: px(8.),
                    lg: px(10.),
                    xl: px(14.),
                },
            ),
            height: kit.pick(
                Heights {
                    xs: px(20.),
                    sm: px(24.),
                    md: px(28.),
                    lg: px(32.),
                },
                Heights {
                    xs: px(24.),
                    sm: px(32.),
                    md: px(36.),
                    lg: px(40.),
                },
            ),
            text: kit.pick(
                Types {
                    xs: step(11., 14.),
                    sm: step(13., 18.),
                    base: step(13.5, 18.),
                    lg: step(17., 22.),
                },
                Types {
                    xs: step(12., 16.),
                    sm: step(14., 20.),
                    base: step(16., 24.),
                    lg: step(18., 28.),
                },
            ),
            font: font.into(),
            mono: mono.into(),
        }
    }

    pub fn swift(&self) -> bool {
        self.kit == Kit::Swift
    }

    /// One value for each look.
    pub fn pick<T>(&self, swift: T, shadcn: T) -> T {
        self.kit.pick(swift, shadcn)
    }

    /// One value for light and one for dark.
    pub fn mode<T>(&self, light: T, dark: T) -> T {
        if self.dark { dark } else { light }
    }

    pub fn shadow(&self, step: Shadow) -> Vec<BoxShadow> {
        let one = |y: f32, blur: f32, spread: f32, alpha: f32| {
            BoxShadow::new(px(0.), px(y), black(alpha))
                .blur_radius(px(blur))
                .spread_radius(px(spread))
        };
        match (self.kit, step) {
            (_, Shadow::None) => vec![],
            (Kit::Shadcn, Shadow::Xs) => vec![one(1., 2., 0., 0.05)],
            (Kit::Shadcn, Shadow::Sm) => vec![one(1., 3., 0., 0.1), one(1., 2., -1., 0.1)],
            (Kit::Shadcn, Shadow::Md) => vec![one(4., 6., -1., 0.1), one(2., 4., -2., 0.1)],
            (Kit::Shadcn, Shadow::Lg) => vec![one(10., 15., -3., 0.1), one(4., 6., -4., 0.1)],
            (Kit::Shadcn, Shadow::Xl) => vec![one(20., 25., -5., 0.1), one(8., 10., -6., 0.1)],
            (Kit::Shadcn, Shadow::Toast) => vec![one(4., 12., 0., 0.1)],
            // macOS draws a hairline of shadow under buttons, and a wide soft one under
            // menus and panels.
            (Kit::Swift, Shadow::Xs | Shadow::Sm) => {
                vec![one(0.5, 1.5, 0., self.mode(0.14, 0.3))]
            }
            (Kit::Swift, Shadow::Md | Shadow::Toast) => vec![
                one(6., 18., 0., self.mode(0.18, 0.4)),
                one(0., 1., 0.5, self.mode(0.1, 0.5)),
            ],
            (Kit::Swift, Shadow::Lg | Shadow::Xl) => vec![
                one(16., 40., 0., self.mode(0.25, 0.5)),
                one(0., 1., 0.5, self.mode(0.12, 0.5)),
            ],
        }
    }
}

fn swift(dark: bool) -> Colors {
    let on = |light: Hsla, night: Hsla| if dark { night } else { light };
    let primary = on(black(0.85), white(0.85));
    let secondary = on(black(0.5), white(0.55));
    let part = |share: f32| primary.opacity(share);
    let blue = on(hex(0x007aff, 1.), hex(0x0a84ff, 1.));
    let window = on(hex(0xf6f6f6, 1.), hex(0x282828, 1.));
    let line = on(black(0.1), white(0.1));
    Colors {
        background: window,
        foreground: primary,
        card: on(black(0.025), white(0.025)),
        card_foreground: primary,
        popover: on(hex(0xf7f7f7, 1.), hex(0x2e2e2e, 1.)),
        popover_foreground: primary,
        primary: blue,
        primary_foreground: white(1.),
        secondary: on(white(1.), white(0.27)),
        secondary_foreground: primary,
        muted: part(0.09),
        muted_foreground: secondary,
        accent: part(0.09),
        accent_foreground: primary,
        destructive: on(hex(0xff3b30, 1.), hex(0xff453a, 1.)),
        border: line,
        input: on(black(0.16), white(0.18)),
        ring: blue.alpha(0.8),
        chart: [
            blue,
            on(hex(0x34c759, 1.), hex(0x30d158, 1.)),
            on(hex(0xff9500, 1.), hex(0xff9f0a, 1.)),
            on(hex(0xaf52de, 1.), hex(0xbf5af2, 1.)),
            on(hex(0xff2d55, 1.), hex(0xff375f, 1.)),
        ],
        sidebar: on(hex(0xececec, 1.), hex(0x232323, 1.)),
        sidebar_foreground: primary,
        sidebar_primary: blue,
        sidebar_primary_foreground: white(1.),
        sidebar_accent: part(0.1),
        sidebar_accent_foreground: primary,
        sidebar_border: line,
        sidebar_ring: blue.alpha(0.8),
        hover: part(0.05),
        picked: part(0.1),
        control: part(0.09),
        pressed: part(0.16),
        mark: on(hex(0xffcc00, 0.3), hex(0xffd60a, 0.3)),
        green: on(hex(0x34c759, 1.), hex(0x30d158, 1.)),
        orange: on(hex(0xff9500, 1.), hex(0xff9f0a, 1.)),
        quiet: part(0.68),
        menu: blue,
        menu_foreground: white(1.),
        overlay: black(on(black(0.2), black(0.4)).a),
        field: on(white(1.), white(0.06)),
        placeholder: on(black(0.25), white(0.25)),
        selection: on(hex(0xb3d7ff, 1.), hex(0x3f638b, 1.)),
        selection_foreground: primary,
    }
}

fn shadcn(dark: bool) -> Colors {
    let on = |light: Hsla, night: Hsla| if dark { night } else { light };
    let same = |light: u32, night: u32| hex(if dark { night } else { light }, 1.);
    let foreground = same(0x0a0a0a, 0xfafafa);
    let primary = same(0x171717, 0xe5e5e5);
    let accent = same(0xf5f5f5, 0x262626);
    let on_accent = same(0x171717, 0xfafafa);
    let quiet = same(0x737373, 0xa1a1a1);
    let border = on(hex(0xe5e5e5, 1.), white(0.1));
    Colors {
        background: same(0xffffff, 0x0a0a0a),
        foreground,
        card: same(0xffffff, 0x171717),
        card_foreground: foreground,
        popover: same(0xffffff, 0x171717),
        popover_foreground: foreground,
        primary,
        primary_foreground: same(0xfafafa, 0x171717),
        secondary: accent,
        secondary_foreground: on_accent,
        muted: accent,
        muted_foreground: quiet,
        accent,
        accent_foreground: on_accent,
        destructive: same(0xe7000b, 0xff6467),
        border,
        input: on(hex(0xe5e5e5, 1.), white(0.15)),
        ring: same(0xa1a1a1, 0x737373),
        chart: [0xd4d4d4, 0x737373, 0x525252, 0x404040, 0x262626].map(|c| hex(c, 1.)),
        sidebar: same(0xfafafa, 0x171717),
        sidebar_foreground: foreground,
        sidebar_primary: same(0x171717, 0x1447e6),
        sidebar_primary_foreground: hex(0xfafafa, 1.),
        sidebar_accent: accent,
        sidebar_accent_foreground: on_accent,
        sidebar_border: border,
        sidebar_ring: same(0xa1a1a1, 0x737373),
        hover: accent.opacity(0.5),
        picked: accent,
        control: on(hex(0x0a0a0a, 0.08), white(0.1)),
        pressed: on(hex(0x0a0a0a, 0.08), white(0.1)),
        mark: primary.alpha(if dark { 0.25 } else { 0.15 }),
        green: hex(0x22c55e, 1.),
        orange: same(0xe7000b, 0xff6467),
        quiet,
        menu: accent,
        menu_foreground: on_accent,
        overlay: black(0.5),
        // Clear on the web in light mode, where CSS keeps a shadow from showing through.
        field: on(white(1.), white(0.15 * 0.3)),
        placeholder: quiet,
        selection: primary,
        selection_foreground: same(0xfafafa, 0x171717),
    }
}

/// `cx.theme()` anywhere an App is at hand.
pub trait Themed {
    fn theme(&self) -> &Theme;
}
impl Themed for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

/// Use a look from the next frame on, in every window.
pub fn set(kit: Kit, dark: bool, cx: &mut App) {
    cx.set_global(Theme::new(kit, dark));
    cx.refresh_windows();
}

pub fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

pub const MEDIUM: FontWeight = FontWeight::MEDIUM;
pub const SEMIBOLD: FontWeight = FontWeight::SEMIBOLD;
