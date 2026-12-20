//! Material You colours for the shell.
//!
//! A source colour (picked from the wallpaper, Windows' accent colour or a
//! fixed value) becomes a full Material 3 scheme: surfaces, containers and
//! the primary/secondary/tertiary roles with their "on" colours. Everything
//! the shell draws picks a role from [`Palette`], never a literal colour, so
//! changing the wallpaper recolours the whole shell.

use material_colors::{
    color::Rgb, dynamic_color::Variant as McVariant, image::extract_color, scheme::Scheme,
    theme::ThemeBuilder,
};
use serde::{Deserialize, Serialize};

/// A straight (non-premultiplied) RGBA colour, each channel in 0–1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    #[must_use]
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    #[must_use]
    pub fn from_u32(rgb: u32) -> Self {
        Self::rgba(
            ((rgb >> 16) & 0xff) as f32 / 255.0,
            ((rgb >> 8) & 0xff) as f32 / 255.0,
            (rgb & 0xff) as f32 / 255.0,
            1.0,
        )
    }

    fn from_rgb(rgb: Rgb) -> Self {
        Self::rgba(
            f32::from(rgb.red) / 255.0,
            f32::from(rgb.green) / 255.0,
            f32::from(rgb.blue) / 255.0,
            1.0,
        )
    }

    #[must_use]
    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    /// This colour let through: its own transparency times `amount`.
    #[must_use]
    pub fn fade(self, amount: f32) -> Self {
        Self {
            a: self.a * amount,
            ..self
        }
    }

    /// Mixes `amount` of `other` into this colour.
    #[must_use]
    pub fn mix(self, other: Self, amount: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * amount;
        Self::rgba(
            l(self.r, other.r),
            l(self.g, other.g),
            l(self.b, other.b),
            l(self.a, other.a),
        )
    }

    /// Material state layer: `layer` drawn over this colour at `opacity`.
    #[must_use]
    pub fn state(self, layer: Self, opacity: f32) -> Self {
        let a = self.a;
        self.mix(layer.with_alpha(a), opacity)
    }

    #[must_use]
    pub fn hex(self) -> String {
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("{:02x}{:02x}{:02x}", c(self.r), c(self.g), c(self.b))
    }
}

/// The Material 3 colour roles the shell uses.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Palette {
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,
    pub secondary: Color,
    pub on_secondary: Color,
    pub secondary_container: Color,
    pub on_secondary_container: Color,
    pub tertiary: Color,
    pub on_tertiary: Color,
    pub tertiary_container: Color,
    pub on_tertiary_container: Color,
    pub error: Color,
    pub on_error: Color,
    pub error_container: Color,
    pub on_error_container: Color,
    pub surface: Color,
    pub surface_dim: Color,
    pub surface_bright: Color,
    pub surface_container_lowest: Color,
    pub surface_container_low: Color,
    pub surface_container: Color,
    pub surface_container_high: Color,
    pub surface_container_highest: Color,
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub outline: Color,
    pub outline_variant: Color,
    pub inverse_surface: Color,
    pub inverse_on_surface: Color,
    pub inverse_primary: Color,
    pub shadow: Color,
    pub scrim: Color,
}

impl Palette {
    fn from_scheme(s: &Scheme) -> Self {
        let c = Color::from_rgb;
        Self {
            primary: c(s.primary),
            on_primary: c(s.on_primary),
            primary_container: c(s.primary_container),
            on_primary_container: c(s.on_primary_container),
            secondary: c(s.secondary),
            on_secondary: c(s.on_secondary),
            secondary_container: c(s.secondary_container),
            on_secondary_container: c(s.on_secondary_container),
            tertiary: c(s.tertiary),
            on_tertiary: c(s.on_tertiary),
            tertiary_container: c(s.tertiary_container),
            on_tertiary_container: c(s.on_tertiary_container),
            error: c(s.error),
            on_error: c(s.on_error),
            error_container: c(s.error_container),
            on_error_container: c(s.on_error_container),
            surface: c(s.surface),
            surface_dim: c(s.surface_dim),
            surface_bright: c(s.surface_bright),
            surface_container_lowest: c(s.surface_container_lowest),
            surface_container_low: c(s.surface_container_low),
            surface_container: c(s.surface_container),
            surface_container_high: c(s.surface_container_high),
            surface_container_highest: c(s.surface_container_highest),
            on_surface: c(s.on_surface),
            on_surface_variant: c(s.on_surface_variant),
            outline: c(s.outline),
            outline_variant: c(s.outline_variant),
            inverse_surface: c(s.inverse_surface),
            inverse_on_surface: c(s.inverse_on_surface),
            inverse_primary: c(s.inverse_primary),
            shadow: c(s.shadow),
            scrim: c(s.scrim),
        }
    }
}

impl Palette {
    /// The same scheme for liquid glass: cards and wells become thin light
    /// over the pane instead of solid colours, and the ink gets crisper.
    #[must_use]
    pub fn liquid(self, dark: bool) -> Self {
        let white = Color::rgba(1.0, 1.0, 1.0, 1.0);
        let light = white.mix(self.primary, if dark { 0.10 } else { 0.04 });
        let steps = if dark {
            [0.04, 0.06, 0.09, 0.13, 0.17]
        } else {
            [0.18, 0.24, 0.32, 0.42, 0.52]
        };
        let ink = if dark {
            white
        } else {
            Color::rgba(0.0, 0.0, 0.0, 1.0)
        };
        let on_surface = self.on_surface.mix(ink, 0.6);
        Self {
            surface_container_lowest: light.with_alpha(steps[0]),
            surface_container_low: light.with_alpha(steps[1]),
            surface_container: light.with_alpha(steps[2]),
            surface_container_high: light.with_alpha(steps[3]),
            surface_container_highest: light.with_alpha(steps[4]),
            on_surface,
            on_surface_variant: self.on_surface_variant.mix(on_surface, 0.55),
            outline_variant: on_surface.with_alpha(0.2),
            ..self
        }
    }
}

/// How the scheme spreads the source colour over the roles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Variant {
    #[default]
    TonalSpot,
    Vibrant,
    Expressive,
    Neutral,
    Monochrome,
    Fidelity,
    Content,
    Rainbow,
    FruitSalad,
}

impl Variant {
    pub const ALL: [Self; 9] = [
        Self::TonalSpot,
        Self::Vibrant,
        Self::Expressive,
        Self::Neutral,
        Self::Monochrome,
        Self::Fidelity,
        Self::Content,
        Self::Rainbow,
        Self::FruitSalad,
    ];

    const fn material(self) -> McVariant {
        match self {
            Self::TonalSpot => McVariant::TonalSpot,
            Self::Vibrant => McVariant::Vibrant,
            Self::Expressive => McVariant::Expressive,
            Self::Neutral => McVariant::Neutral,
            Self::Monochrome => McVariant::Monochrome,
            Self::Fidelity => McVariant::Fidelity,
            Self::Content => McVariant::Content,
            Self::Rainbow => McVariant::Rainbow,
            Self::FruitSalad => McVariant::FruitSalad,
        }
    }

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::TonalSpot => "tonalSpot",
            Self::Vibrant => "vibrant",
            Self::Expressive => "expressive",
            Self::Neutral => "neutral",
            Self::Monochrome => "monochrome",
            Self::Fidelity => "fidelity",
            Self::Content => "content",
            Self::Rainbow => "rainbow",
            Self::FruitSalad => "fruitSalad",
        }
    }
}

/// The colours the user picked by hand (0xRRGGBB); the ones left out come
/// from the scheme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Custom {
    pub primary: Option<u32>,
    pub secondary: Option<u32>,
    pub tertiary: Option<u32>,
    pub surface: Option<u32>,
    pub text: Option<u32>,
}

/// The least contrast the user's text keeps, so nothing becomes unreadable
/// (Settings included, where it is put right).
const MIN_TEXT_CONTRAST: f32 = 4.5;
/// The same for large, bold text (WCAG's large text).
const MIN_LARGE_TEXT_CONTRAST: f32 = 3.0;

impl Color {
    const BLACK: Self = Self::rgba(0.0, 0.0, 0.0, 1.0);
    const WHITE: Self = Self::rgba(1.0, 1.0, 1.0, 1.0);

    /// WCAG relative luminance.
    fn luminance(self) -> f32 {
        let l = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * l(self.r) + 0.7152 * l(self.g) + 0.0722 * l(self.b)
    }

    fn contrast(self, other: Self) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Black or white, whichever reads better on this colour.
    fn ink(self) -> Self {
        if self.contrast(Self::WHITE) >= self.contrast(Self::BLACK) {
            Self::WHITE
        } else {
            Self::BLACK
        }
    }

    /// This colour, moved towards black or white only as far as it takes to
    /// read on `ground`.
    fn readable_on(self, ground: Self) -> Self {
        self.with_contrast(ground, MIN_TEXT_CONTRAST)
    }

    /// The same for large, bold text (a clock's digits), which reads with
    /// less contrast: the colour is kept whenever it reads.
    #[must_use]
    pub fn legible_large_on(self, ground: Self) -> Self {
        self.with_contrast(ground, MIN_LARGE_TEXT_CONTRAST)
    }

    /// Whether large, bold text or a shape in this colour stands out on
    /// `ground` as it is.
    #[must_use]
    pub fn stands_out_on(self, ground: Self) -> bool {
        self.contrast(ground) >= MIN_LARGE_TEXT_CONTRAST
    }

    /// This colour, lighter on a dark `ground` or darker on a light one.
    #[must_use]
    pub fn towards_ink_of(self, ground: Self, amount: f32) -> Self {
        self.mix(ground.ink(), amount)
    }

    fn with_contrast(self, ground: Self, least: f32) -> Self {
        let ink = ground.ink();
        (0..=20)
            .map(|step| self.mix(ink, step as f32 / 20.0))
            .find(|c| c.contrast(ground) >= least)
            .unwrap_or(ink)
    }
}

impl Palette {
    /// The scheme with the user's own colours in it, exactly as picked.
    fn customized(mut self, custom: &Custom) -> Self {
        if let Some(surface) = custom.surface.map(Color::from_u32) {
            let ink = surface.ink();
            let step = |amount| surface.mix(ink, amount);
            self.surface = surface;
            self.surface_dim = surface;
            self.surface_bright = step(0.18);
            self.surface_container_lowest = step(0.02);
            self.surface_container_low = step(0.04);
            self.surface_container = step(0.07);
            self.surface_container_high = step(0.11);
            self.surface_container_highest = step(0.15);
            self.outline = step(0.5);
            self.outline_variant = step(0.25);
            self.on_surface = step(0.9).readable_on(surface);
            self.on_surface_variant = step(0.72).readable_on(surface);
            self.inverse_surface = step(0.9);
            self.inverse_on_surface = surface;
        }
        // Each accent with its ink, and a container between it and the surface.
        let surface = self.surface;
        let accent = |rgb: u32| {
            let colour = Color::from_u32(rgb);
            let container = surface.mix(colour, 0.35);
            let on = colour.mix(container.ink(), 0.6).readable_on(container);
            (colour, colour.ink(), container, on)
        };
        if let Some(rgb) = custom.primary {
            (
                self.primary,
                self.on_primary,
                self.primary_container,
                self.on_primary_container,
            ) = accent(rgb);
        }
        if let Some(rgb) = custom.secondary {
            (
                self.secondary,
                self.on_secondary,
                self.secondary_container,
                self.on_secondary_container,
            ) = accent(rgb);
        }
        if let Some(rgb) = custom.tertiary {
            (
                self.tertiary,
                self.on_tertiary,
                self.tertiary_container,
                self.on_tertiary_container,
            ) = accent(rgb);
        }
        self.with_text(custom.text)
    }

    fn with_text(mut self, text: Option<u32>) -> Self {
        if let Some(text) = text.map(Color::from_u32) {
            self.on_surface = text.readable_on(self.surface);
            self.on_surface_variant = text.mix(self.surface, 0.22).readable_on(self.surface);
        }
        self
    }
}

/// A resolved colour theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub source: Color,
    pub dark: bool,
    pub variant: Variant,
    pub palette: Palette,
}

impl Theme {
    /// Builds the scheme for `source` (0xRRGGBB).
    #[must_use]
    pub fn from_source(source: u32, dark: bool, variant: Variant) -> Self {
        let theme = ThemeBuilder::with_source(Rgb::from_u32(source))
            .variant(variant.material())
            .build();
        let scheme = if dark {
            &theme.schemes.dark
        } else {
            &theme.schemes.light
        };
        Self {
            source: Color::from_u32(source),
            dark,
            variant,
            palette: Palette::from_scheme(scheme),
        }
    }

    /// The theme with the user's own colours. A background of their own also
    /// decides whether it counts as dark.
    #[must_use]
    pub fn customized(mut self, custom: &Custom) -> Self {
        self.palette = self.palette.customized(custom);
        if custom.surface.is_some() {
            self.dark = self.palette.surface.ink() == Color::WHITE;
        }
        self
    }

    /// The theme for liquid glass, the user's text colour kept as picked.
    #[must_use]
    pub fn liquid(mut self, custom: &Custom) -> Self {
        self.palette = self.palette.liquid(self.dark).with_text(custom.text);
        self
    }
}

impl Default for Theme {
    fn default() -> Self {
        // Caelestia's signature blue, used until a wallpaper is read.
        Self::from_source(DEFAULT_SOURCE, true, Variant::TonalSpot)
    }
}

pub const DEFAULT_SOURCE: u32 = 0x9c_cb_fb;

/// The most suitable source colour among `pixels` (0xRRGGBB each).
/// Downscale the image to about 128×128 first: quantising takes time in
/// proportion to the pixel count.
#[must_use]
pub fn source_from_pixels(pixels: &[u32]) -> Option<u32> {
    if pixels.is_empty() {
        return None;
    }
    // A picture that is mostly pale (a wallpaper with a white sky) would
    // give a washed-out scheme: when enough pixels carry colour, pick
    // among those, as Material You scores colours by how much they stand
    // out and not only by how many pixels they take.
    let colourful: Vec<u32> = pixels.iter().copied().filter(|&p| chroma(p) > 38).collect();
    let pick: &[u32] = if colourful.len() * 10 >= pixels.len() {
        &colourful
    } else {
        pixels
    };
    let rgb: Vec<Rgb> = pick.iter().map(|&p| Rgb::from_u32(p)).collect();
    Some(extract_color(&rgb).as_u32())
}

/// How far a 0xRRGGBB colour is from grey, in 0-255 steps.
fn chroma(p: u32) -> u32 {
    let (r, g, b) = ((p >> 16) & 0xff, (p >> 8) & 0xff, p & 0xff);
    r.max(g).max(b) - r.min(g).min(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_scheme_has_dark_surface_and_light_text() {
        let theme = Theme::from_source(0x4285f4, true, Variant::TonalSpot);
        let p = theme.palette;
        assert!(p.surface.r + p.surface.g + p.surface.b < 0.6);
        assert!(p.on_surface.r + p.on_surface.g + p.on_surface.b > 2.0);
    }

    #[test]
    fn liquid_cards_let_the_glass_through() {
        for dark in [true, false] {
            let p = Theme::from_source(0x4285f4, dark, Variant::TonalSpot)
                .palette
                .liquid(dark);
            assert!(p.surface_container_highest.a < 0.6);
            // The surface itself stays solid: the shell tells dark from
            // light by it.
            assert!((p.surface.a - 1.0).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn custom_colours_are_used_as_picked() {
        let custom = Custom {
            primary: Some(0xd3_2f_2f),
            secondary: Some(0x00_ff_88),
            tertiary: Some(0x12_34_56),
            surface: Some(0xff_f0_e0),
            text: Some(0x20_10_40),
        };
        let theme = Theme::from_source(0xd3_2f_2f, true, Variant::TonalSpot).customized(&custom);
        for p in [theme.palette, theme.liquid(&custom).palette] {
            assert_eq!(p.primary.hex(), "d32f2f");
            assert_eq!(p.secondary.hex(), "00ff88");
            assert_eq!(p.tertiary.hex(), "123456");
            assert_eq!(p.surface.hex(), "fff0e0");
            assert_eq!(p.on_surface.hex(), "201040");
        }
        assert!(!theme.dark, "a pale background is a light theme");
    }

    #[test]
    fn custom_text_always_reads() {
        for rgb in [0x00_00_00, 0x80_80_80, 0xff_ff_ff, 0xd3_2f_2f] {
            let custom = Custom {
                primary: Some(rgb),
                surface: Some(rgb),
                text: Some(rgb),
                ..Custom::default()
            };
            let p = Theme::from_source(rgb, true, Variant::TonalSpot)
                .customized(&custom)
                .palette;
            for (text, ground) in [
                (p.on_surface, p.surface),
                (p.on_surface_variant, p.surface),
                (p.on_primary, p.primary),
                (p.on_primary_container, p.primary_container),
            ] {
                assert!(text.contrast(ground) >= MIN_TEXT_CONTRAST, "{rgb:06x}");
            }
        }
    }

    #[test]
    fn large_text_keeps_a_colour_that_reads() {
        let black = Color::from_u32(0x00_00_00);
        // A strong red reads on black as it is.
        assert_eq!(
            Color::from_u32(0xd3_2f_2f).legible_large_on(black).hex(),
            "d32f2f"
        );
        // A dark grey does not: it is lightened just enough.
        let grey = Color::from_u32(0x31_31_31).legible_large_on(black);
        assert!(grey.contrast(black) >= MIN_LARGE_TEXT_CONTRAST);
        assert!(grey.contrast(black) < MIN_LARGE_TEXT_CONTRAST + 0.5);
        assert!(!Color::from_u32(0x31_31_31).stands_out_on(black));
        assert!(Color::from_u32(0xd3_2f_2f).stands_out_on(black));
    }

    #[test]
    fn no_custom_colours_leave_the_scheme_alone() {
        let theme = Theme::from_source(0x4285f4, true, Variant::Vibrant);
        assert_eq!(theme.customized(&Custom::default()), theme);
    }

    #[test]
    fn light_scheme_is_light() {
        let theme = Theme::from_source(0x4285f4, false, Variant::Vibrant);
        let p = theme.palette;
        assert!(p.surface.r + p.surface.g + p.surface.b > 2.4);
    }

    #[test]
    fn picks_dominant_colour() {
        let mut pixels = vec![0x20_40_d0u32; 900];
        pixels.extend(std::iter::repeat_n(0xff_ff_ffu32, 100));
        let source = source_from_pixels(&pixels).unwrap_or_default();
        let blue = source & 0xff;
        let red = source >> 16;
        assert!(blue > red, "{source:06x}");
    }

    #[test]
    fn a_pale_picture_keeps_its_colour() {
        // Mostly pale, with a real colour in a tenth of it (a wallpaper
        // with a white sky and pink blossoms).
        let mut pixels = vec![0xff_ff_ffu32; 900];
        pixels.extend(std::iter::repeat_n(0xe0_70_a0u32, 100));
        let source = source_from_pixels(&pixels).unwrap_or_default();
        let (red, green) = (source >> 16, (source >> 8) & 0xff);
        assert!(red > green, "{source:06x}");
    }
}
