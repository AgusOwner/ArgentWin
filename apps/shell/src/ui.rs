//! Immediate-mode drawing helpers. Modules draw every frame from the
//! current state and register what is clickable as they go; the app
//! matches the pointer against those regions.

use std::time::Instant;

use argentwin_config::Config;
use argentwin_core::geom::Rect;
use argentwin_theme::{Color, Palette};

use crate::{
    actions::Action,
    render::{Liquid, Painter},
    state::SystemState,
    tokens::Tokens,
};

/// What dragging or scrolling a region controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slider {
    Volume,
    Brightness(isize),
    /// Playback position, as a fraction of the active track. Nothing draws
    /// a seek bar since the Media page left the dashboard; the player keeps
    /// the ability for the next one.
    #[expect(dead_code, reason = "no seek bar is drawn at the moment")]
    MediaSeek,
    /// An app's volume in the mixer (its `MixerEntry::id`).
    App(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum HitKind {
    Click(Action),
    /// A vertical slider: the value follows the pointer's height.
    VSlider(Slider),
    /// A horizontal slider: the value follows the pointer's x.
    HSlider(Slider),
    /// Scrolling over the region sends `Action::Scroll` with this target.
    Scroll(Action),
    /// The colour wheel of this desktop widget, at this brightness.
    ColorWheel(usize, f32),
    /// The brightness slider of this desktop widget's colour, with its hue
    /// and saturation.
    ColorShade(usize, f32, f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub rect: Rect,
    pub kind: HitKind,
}

/// What layout needs without drawing: sizes are computed before the frame.
#[derive(Clone, Copy)]
pub struct Ctx<'a> {
    pub t: &'a Tokens,
    pub config: &'a Config,
    pub state: &'a SystemState,
}

/// Liquid glass as the configuration asks for it, in logical pixels;
/// `None` while the theme is off.
pub fn glass(config: &Config, palette: &Palette) -> Option<(Liquid, Color)> {
    if !config.theme.liquid_glass {
        return None;
    }
    let colour = palette.surface;
    let look = Liquid {
        clear: config.theme.glass_frame == "clear",
        frosted: config.theme.glass_frame == "pane",
        solid: 1.0 - config.theme.frame_transparency.clamp(0.0, 1.0),
        ..liquid(config.theme.glass_tint, colour)
    };
    Some((look, colour))
}

/// The glass's shape and softness; `colour` (the theme's surface) tells
/// whether it is for dark or light ink.
pub fn liquid(tint: f32, colour: Color) -> Liquid {
    Liquid {
        wallpaper: None,
        behind: None,
        bezel: 22.0,
        depth: 40.0,
        blur: 5.0,
        tint: tint.clamp(0.0, 1.0),
        frame: 1.0,
        clear: false,
        solid: 0.0,
        frosted: false,
        veil: 0.0,
        shared: 0.0,
        dark: 0.2126 * colour.r + 0.7152 * colour.g + 0.0722 * colour.b < 0.5,
    }
}

/// Whether the still wallpaper is what shows behind the shell: a moving one
/// (a GIF, a video, Wallpaper Engine) would not match its own picture.
pub fn still_wallpaper(config: &Config, state: &SystemState) -> bool {
    config.desktop.live_wallpaper.is_empty()
        && (!state.engine || (config.desktop.sample_screen && !config.desktop.wallpaper))
}

/// How much of the theme's colour veils a panel or a menu that shows live
/// what is behind it: enough for its words over a bright wallpaper.
pub const VEIL: f32 = 0.44;
/// The same over an app's window, whose own words would mix with them.
pub const VEIL_APP: f32 = 0.68;

/// The veil of a panel or menu about to open over `at` (screen pixels) if
/// it has to show live what is behind it: anything there that may move must
/// go on moving through the glass. `None` when all of it stands still, and
/// a softened picture of it does.
pub fn live_veil(moving: bool, at: windows::Win32::Foundation::RECT) -> Option<f32> {
    if crate::desktop::app_in(at) {
        Some(VEIL_APP)
    } else {
        moving.then_some(VEIL)
    }
}

/// Whether the desktop itself moves: its wallpaper, or the widgets that
/// follow a song.
pub fn desktop_moves(config: &Config, state: &SystemState) -> bool {
    !still_wallpaper(config, state) || state.media.as_ref().is_some_and(|track| track.playing)
}

pub struct Ui<'a, 'g> {
    pub p: &'a mut Painter<'g>,
    pub pal: &'a Palette,
    pub t: &'a Tokens,
    pub config: &'a Config,
    pub state: &'a SystemState,
    pub hits: &'a mut Vec<Hit>,
    /// The pointer in this screen's logical pixels, if over it.
    pub pointer: Option<(f32, f32)>,
    pub pressed: bool,
    pub now: Instant,
    /// Layer colour for cards inside drawers.
    pub layer: Color,
}

impl Ui<'_, '_> {
    pub fn ctx(&self) -> Ctx<'_> {
        Ctx {
            t: self.t,
            config: self.config,
            state: self.state,
        }
    }

    pub fn hovered(&self, rect: Rect) -> bool {
        self.pointer.is_some_and(|(x, y)| rect.contains(x, y))
    }

    pub fn click(&mut self, rect: Rect, action: Action) {
        self.hits.push(Hit {
            rect,
            kind: HitKind::Click(action),
        });
    }

    pub fn scroll(&mut self, rect: Rect, action: Action) {
        self.hits.push(Hit {
            rect,
            kind: HitKind::Scroll(action),
        });
    }

    pub fn slider(&mut self, rect: Rect, slider: Slider) {
        self.hits.push(Hit {
            rect,
            kind: HitKind::VSlider(slider),
        });
    }

    pub fn hslider(&mut self, rect: Rect, slider: Slider) {
        self.hits.push(Hit {
            rect,
            kind: HitKind::HSlider(slider),
        });
    }

    /// Material state layer over `rect`: `on` at 8 % when hovered, 12 %
    /// when pressed.
    pub fn state_layer(&mut self, rect: Rect, radius: f32, on: Color) -> bool {
        let hovered = self.hovered(rect);
        if hovered {
            let opacity = if self.pressed { 0.12 } else { 0.08 };
            self.p.rect(rect, radius, on.with_alpha(opacity));
        }
        hovered
    }

    /// A clickable area with a state layer.
    pub fn button(&mut self, rect: Rect, radius: f32, on: Color, action: Action) -> bool {
        self.click(rect, action);
        self.state_layer(rect, radius, on)
    }

    /// A round icon button.
    #[allow(clippy::too_many_arguments)]
    pub fn icon_button(
        &mut self,
        rect: Rect,
        glyph: char,
        size: f32,
        fill: f32,
        background: Option<Color>,
        on: Color,
        action: Action,
    ) -> bool {
        let radius = rect.w.min(rect.h) / 2.0;
        if let Some(background) = background {
            self.p.rect(rect, radius, background);
        }
        let hovered = self.button(rect, radius, on, action);
        let (cx, cy) = rect.center();
        self.p.icon(glyph, cx, cy, size, fill, on);
        hovered
    }

    pub fn card(&mut self, rect: Rect, radius: f32) {
        self.p.rect(rect, radius, self.layer);
    }
}
